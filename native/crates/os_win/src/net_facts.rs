// SPDX-License-Identifier: GPL-3.0-only

//! What the OSC checks (09 S194) read about this PC's network, changing nothing: the program
//! holding a UDP port, the PC's addresses and whether Windows Firewall has an allow rule for
//! the program.
//!
//! The firewall answer is read from the rules Windows keeps in the registry
//! (`...\FirewallPolicy\FirewallRules`, readable without administrator rights), so no firewall
//! COM calls are needed. A rule counts when it is active, inbound, an Allow, for this program
//! file, and for UDP or any protocol.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GET_ADAPTERS_ADDRESSES_FLAGS, IP_ADAPTER_ADDRESSES_LH,
    IP_ADAPTER_UNICAST_ADDRESS_LH,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
};

/// Where Windows keeps its firewall rules, one text value per rule.
const RULES_KEY: &str =
    r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
/// Rules read at most (a PC has a few hundred).
const MAX_RULES: u32 = 20_000;
/// `REG_SZ`.
const REG_SZ: u32 = 1;
/// `GetAdaptersAddresses` flags: skip anycast (2), multicast (4) and DNS server (8) lists.
const SKIP_LISTS: u32 = 2 | 4 | 8;
/// `ERROR_BUFFER_OVERFLOW`: the buffer was too small, the size needed is in the size argument.
const BUFFER_OVERFLOW: u32 = 111;
/// `IfOperStatusUp`.
const OPER_UP: i32 = 1;
/// `IF_TYPE_SOFTWARE_LOOPBACK`.
const IF_LOOPBACK: u32 = 24;

/// The name of a program with a UDP socket on `port` (its file name, or "a program" when
/// Windows won't say), None when nobody is found or the lookup fails.
pub fn port_owner(port: u16) -> Option<String> {
    crate::osc_net::port_holder(port).map(|(name, _pid)| name)
}

/// The addresses of this PC on adapters that are up, loopback and IPv6 link-local ones left
/// out, as text, without duplicates. Empty when Windows can't say.
pub fn addresses() -> Vec<String> {
    let mut size = 16 * 1024_u32;
    for _ in 0..4 {
        // 8-byte units: the adapter records need that alignment.
        let mut buffer = vec![0_u64; (size as usize).div_ceil(8)];
        let mut bytes = u32::try_from(buffer.len() * 8).unwrap_or(size);
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: `first` points at `bytes` writable bytes that outlive the call; the other
        // pointers are None or a valid out value.
        let status = unsafe {
            GetAdaptersAddresses(
                0,
                GET_ADAPTERS_ADDRESSES_FLAGS(SKIP_LISTS),
                None,
                Some(first),
                &raw mut bytes,
            )
        };
        if status == 0 {
            return walk_adapters(first);
        }
        if status != BUFFER_OVERFLOW {
            return Vec::new();
        }
        size = bytes;
    }
    Vec::new()
}

/// The unicast addresses of every adapter in the list that starts at `first`.
fn walk_adapters(first: *const IP_ADAPTER_ADDRESSES_LH) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut adapter = first;
    while !adapter.is_null() {
        // SAFETY: the list was written by `GetAdaptersAddresses` into a buffer the caller
        // still holds; every `Next` is null or inside it.
        let record = unsafe { &*adapter };
        if record.OperStatus.0 == OPER_UP && record.IfType != IF_LOOPBACK {
            let mut unicast: *const IP_ADAPTER_UNICAST_ADDRESS_LH = record.FirstUnicastAddress;
            while !unicast.is_null() {
                // SAFETY: as above.
                let entry = unsafe { &*unicast };
                let address = entry.Address;
                if !address.lpSockaddr.is_null() && address.iSockaddrLength > 0 {
                    // SAFETY: `lpSockaddr` holds `iSockaddrLength` bytes inside the buffer.
                    let raw = unsafe {
                        std::slice::from_raw_parts(
                            address.lpSockaddr.cast::<u8>().cast_const(),
                            address.iSockaddrLength as usize,
                        )
                    };
                    if let Some(ip) = sockaddr_ip(raw).filter(usable) {
                        let text = ip.to_string();
                        if !found.contains(&text) {
                            found.push(text);
                        }
                    }
                }
                unicast = entry.Next;
            }
        }
        adapter = record.Next;
    }
    found
}

/// The IP of a raw `SOCKADDR_IN` (family 2) or `SOCKADDR_IN6` (family 23); None for anything else.
pub(crate) fn sockaddr_ip(raw: &[u8]) -> Option<IpAddr> {
    let family = u16::from_le_bytes([*raw.first()?, *raw.get(1)?]);
    match family {
        2 => {
            let octets: [u8; 4] = raw.get(4..8)?.try_into().ok()?;
            Some(IpAddr::V4(Ipv4Addr::from(octets)))
        }
        23 => {
            let octets: [u8; 16] = raw.get(8..24)?.try_into().ok()?;
            Some(IpAddr::V6(Ipv6Addr::from(octets)))
        }
        _ => None,
    }
}

/// An address worth showing: not loopback, not unspecified, not IPv6 link-local.
pub(crate) fn usable(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_unspecified(),
        IpAddr::V6(v6) => {
            !v6.is_loopback() && !v6.is_unspecified() && (v6.segments()[0] & 0xffc0) != 0xfe80
        }
    }
}

/// Whether Windows Firewall lets the program file `exe` receive UDP: an active inbound Allow
/// rule for it (or with no program, which covers every program) and no matching Block rule,
/// since Block wins. None when the rules can't be read.
pub fn firewall_rule_for(exe: &Path) -> Option<bool> {
    let exe = exe.to_string_lossy().into_owned();
    let (mut allowed, mut blocked) = (false, false);
    let read = for_each_rule(&mut |rule| {
        match rule_verdict(rule, &exe) {
            Some(true) => allowed = true,
            Some(false) => blocked = true,
            None => {}
        }
        !blocked
    });
    read.then_some(allowed && !blocked)
}

/// One firewall rule's text (`v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=17|App=...|`):
/// Some(true) when it is an active inbound Allow for UDP covering `exe`, Some(false) when it
/// is such a Block, None when it does not apply. A rule with no `App=` covers every program,
/// unless it is tied to something else (Store app, service, users) or limited to ports or
/// addresses; an `App=` value is expanded for `%NAME%` variables and compared without regard to case.
pub(crate) fn rule_verdict(rule: &str, exe: &str) -> Option<bool> {
    let (mut allow, mut active, mut inbound, mut udp) = (None, false, false, true);
    let mut app = true;
    let mut narrowed = false;
    for part in rule.split('|') {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        match key {
            "Action" => allow = Some(value.eq_ignore_ascii_case("Allow")),
            "Active" => active = value.eq_ignore_ascii_case("TRUE"),
            "Dir" => inbound = value.eq_ignore_ascii_case("In"),
            "App" => app = same_file(&expand_variables(value), exe),
            // 17 is UDP, 256 is any protocol; no Protocol key also means any.
            "Protocol" => udp = matches!(value, "17" | "256"),
            // Tied to a Store app, a service or users, or limited to ports or addresses.
            "PFN" | "AppPkgId" | "Svc" | "LUAuth" | "RUAuth" | "LPort" | "LPort2_10" | "RPort"
            | "RPort2_10" | "LA4" | "LA6" | "RA4" | "RA6" | "RA42" | "RA62" | "LA42" | "LA62" => {
                narrowed = true
            }
            _ => {}
        }
    }
    if active && inbound && app && udp && !narrowed {
        allow
    } else {
        None
    }
}

/// `text` with each `%NAME%` replaced by that environment variable; an unknown name stays.
pub(crate) fn expand_variables(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => match std::env::var(&after[..end]) {
                Ok(value) if end > 0 => {
                    out.push_str(&value);
                    rest = &after[end + 1..];
                }
                _ => {
                    out.push('%');
                    rest = after;
                }
            },
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn same_file(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.replace('/', "\\").to_lowercase();
    plain(a) == plain(b)
}

/// The text of a registry value's UTF-16 bytes, up to the first end mark.
pub(crate) fn utf16_text(data: &[u8]) -> String {
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key is owned by this value and closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Gives each firewall rule's text to `visit` until it returns false. False when the rules
/// key can't be opened.
fn for_each_rule(visit: &mut dyn FnMut(&str) -> bool) -> bool {
    let mut hkey = HKEY::default();
    // SAFETY: `hkey` is a valid out pointer; the path string lives for the call.
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(RULES_KEY),
            None,
            KEY_READ,
            &mut hkey,
        )
    };
    if rc != ERROR_SUCCESS {
        return false;
    }
    let key = Key(hkey);
    let mut name = vec![0_u16; 16_384];
    let mut data = vec![0_u8; 16_384];
    for index in 0..MAX_RULES {
        let mut name_len = u32::try_from(name.len()).unwrap_or(0);
        let mut data_len = u32::try_from(data.len()).unwrap_or(0);
        let mut kind = 0_u32;
        // SAFETY: `name` and `data` are writable for the lengths given and outlive the call.
        let rc = unsafe {
            RegEnumValueW(
                key.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        if rc == ERROR_NO_MORE_ITEMS {
            break;
        }
        // A value too long for the buffer, or not text, is skipped.
        if rc != ERROR_SUCCESS || kind != REG_SZ {
            continue;
        }
        let end = (data_len as usize).min(data.len());
        if !visit(&utf16_text(&data[..end])) {
            break;
        }
    }
    true
}

#[cfg(test)]
mod tests;
