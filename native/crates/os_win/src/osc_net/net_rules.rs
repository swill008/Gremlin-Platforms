// SPDX-License-Identifier: GPL-3.0-only

//! The OSC listener's network rules: the allowed senders (S160) and the bind errors (OX2),
//! with the program holding a port that is in use. Split out of `osc_net` (pure move).

use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use gremlin_core::os_errors::{winerror_strerror, winerror_text};
use gremlin_core::py_repr::str_repr as py_repr;

/// One allow-list entry: an address or a CIDR range (`ipaddress.ip_network(strict=False)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    addr: IpAddr,
    prefix: u8,
}

fn mask_v4(prefix: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)
}

/// The prefix length of a dotted mask: a netmask (`255.255.255.0`), else a hostmask
/// (`0.0.0.255`), as Python's `ip_network` reads them; None for anything else.
fn dotted_prefix(text: &str) -> Option<u8> {
    let bits = u32::from(text.parse::<Ipv4Addr>().ok()?);
    if bits.leading_ones() + bits.trailing_zeros() == 32 {
        return u8::try_from(bits.leading_ones()).ok();
    }
    let host = !bits;
    if host.leading_ones() + host.trailing_zeros() == 32 {
        return u8::try_from(host.leading_ones()).ok();
    }
    None
}

fn mask_v6(prefix: u8) -> u128 {
    u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0)
}

impl Network {
    /// "192.168.1.5" or "192.168.1.0/24"; host bits of a range are dropped. None when it is
    /// neither an address nor a range.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (host, prefix) = match text.split_once('/') {
            Some((host, prefix)) => (host, Some(prefix)),
            None => (text, None),
        };
        let addr: IpAddr = host.parse().ok()?;
        let width = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => width,
            // "10.0.0.0/255.255.255.0" and "10.0.0.0/0.0.0.255" (IPv4 only).
            Some(p) if addr.is_ipv4() && p.contains('.') => dotted_prefix(p)?,
            Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
                p.parse::<u8>().ok().filter(|p| *p <= width)?
            }
            Some(_) => return None,
        };
        let addr = match addr {
            IpAddr::V4(a) => IpAddr::V4(Ipv4Addr::from(u32::from(a) & mask_v4(prefix))),
            IpAddr::V6(a) => IpAddr::V6(Ipv6Addr::from(u128::from(a) & mask_v6(prefix))),
        };
        Some(Self { addr, prefix })
    }

    /// Same address family and inside the range.
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                u32::from(ip) & mask_v4(self.prefix) == u32::from(net)
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                u128::from(ip) & mask_v6(self.prefix) == u128::from(net)
            }
            _ => false,
        }
    }
}

/// The normal form of one entry, or None (`osc_device_file.sender_entry`). A typed "/32" is
/// kept as "/32".
pub fn sender_entry(text: &str) -> Option<String> {
    let net = Network::parse(text)?;
    Some(if text.contains('/') {
        format!("{}/{}", net.addr, net.prefix)
    } else {
        net.addr.to_string()
    })
}

/// The allow-list cleaned: normal form, bad entries and repeats dropped, order kept
/// (`osc_device_file.clean_senders`).
pub fn clean_senders(entries: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in entries {
        if let Some(text) = sender_entry(entry) {
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

/// The warning for an entry that is no address or range (Python `%r` shows the text).
pub fn allow_entry_warning(entry: &str) -> String {
    format!(
        "OSC: allow-list entry {} is not an IP or range",
        py_repr(entry)
    )
}

/// Who may send (`osc.sender_allowed`): an empty list lets everyone in; otherwise the
/// address, or its IPv4 form when it is an IPv4-mapped IPv6 address, must be inside an entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AllowList {
    configured: bool,
    nets: Vec<Network>,
}

impl AllowList {
    /// A bad entry is warned about (once per start) and ignored; a list that holds only bad
    /// entries still refuses everybody, as Python does.
    pub fn parse(entries: &[String]) -> Self {
        let mut nets = Vec::new();
        for entry in entries {
            match Network::parse(entry) {
                Some(net) => nets.push(net),
                None => log::warn!(target: "system", "{}", allow_entry_warning(entry)),
            }
        }
        Self {
            configured: !entries.is_empty(),
            nets,
        }
    }

    pub fn allows(&self, ip: IpAddr) -> bool {
        if !self.configured {
            return true;
        }
        let mapped = match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4),
            IpAddr::V4(_) => None,
        };
        self.nets
            .iter()
            .any(|net| net.contains(ip) || mapped.is_some_and(|m| net.contains(m)))
    }

    /// For a host as text: a "%scope" suffix is cut; text that is no address is refused when a
    /// list is set.
    #[cfg(test)]
    pub fn allows_host(&self, host: &str) -> bool {
        if !self.configured {
            return true;
        }
        host.split('%')
            .next()
            .and_then(|h| h.trim().parse::<IpAddr>().ok())
            .is_some_and(|ip| self.allows(ip))
    }
}

// -- bind errors (OX2) ---------------------------------------------------------------

const ADDR_IN_USE: i32 = 10048;
const ADDR_NOT_AVAIL: i32 = 10049;
const ACCESS: i32 = 10013;

/// The text under "The program couldn't use host:port for OSC." (`osc.bind_error_detail`): the OS text
/// and, for a port in use, the program holding it. Looks the holder up on Windows.
pub fn bind_error_detail(port: u16, error: &io::Error) -> String {
    let holder = if is_in_use(error) {
        port_holder(port)
    } else {
        None
    };
    format_bind_detail(
        &winerror_text(error),
        is_in_use(error),
        port,
        holder.as_ref(),
    )
}

pub(super) fn is_in_use(error: &io::Error) -> bool {
    error.kind() == ErrorKind::AddrInUse || error.raw_os_error() == Some(ADDR_IN_USE)
}

/// The pure formatter behind [`bind_error_detail`]: `holder` is (program name, PID).
pub fn format_bind_detail(
    os_text: &str,
    in_use: bool,
    port: u16,
    holder: Option<&(String, u32)>,
) -> String {
    let mut detail = os_text.trim_end().to_owned();
    if !detail.is_empty() && !detail.ends_with('.') {
        detail.push('.');
    }
    if in_use {
        match holder {
            None => detail.push_str(&format!(" Port {port} is in use by another program.")),
            Some((name, pid)) => {
                detail.push_str(&format!(" Port {port} is in use by {name} (PID {pid})."));
            }
        }
    }
    detail
}

/// Why the port did not open, in a few words (`osc.bind_error_reason`, the Home OSC card).
pub fn bind_error_reason(host: &str, port: u16, error: &io::Error) -> String {
    let code = error.raw_os_error();
    if is_in_use(error) {
        format!("port {port} is in use")
    } else if code == Some(ADDR_NOT_AVAIL) || error.kind() == ErrorKind::AddrNotAvailable {
        format!("{host} isn't an address of this PC")
    } else if code == Some(ACCESS) {
        format!("Windows refused port {port}")
    } else {
        winerror_strerror(error)
            .trim()
            .trim_end_matches('.')
            .to_owned()
    }
}

/// (program name, PID) of a program with a UDP socket on `port`, from the OS's UDP owner
/// table; None when nobody is found or the lookup fails (`osc.port_holder`).
pub fn port_holder(port: u16) -> Option<(String, u32)> {
    let pid = udp_owner_pids(port).into_iter().next()?;
    Some((
        process_name(pid).unwrap_or_else(|| "a program".to_owned()),
        pid,
    ))
}

/// Words per row of the owner table: IPv4 address, port, PID; IPv6 address (4), scope, port, PID.
pub(super) fn table_pids(words: &[u32], row_words: usize, port: u16) -> Vec<u32> {
    let Some((&count, rows)) = words.split_first() else {
        return Vec::new();
    };
    rows.chunks_exact(row_words)
        .take(count as usize)
        .filter(|row| u16::from_be((row[row_words - 2] & 0xFFFF) as u16) == port)
        .map(|row| row[row_words - 1])
        .collect()
}

fn udp_owner_pids(port: u16) -> Vec<u32> {
    use windows::Win32::NetworkManagement::IpHelper::{GetExtendedUdpTable, UDP_TABLE_OWNER_PID};
    use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

    let mut found = Vec::new();
    for (family, row_words) in [(u32::from(AF_INET.0), 3_usize), (u32::from(AF_INET6.0), 7)] {
        let mut size = 0_u32;
        // SAFETY: a null table with a size pointer only asks for the size needed.
        unsafe {
            GetExtendedUdpTable(None, &raw mut size, false, family, UDP_TABLE_OWNER_PID, 0);
        }
        if size == 0 {
            continue;
        }
        // The table can grow between the two calls: leave room and let the call refuse.
        let mut buffer = vec![0_u32; (size as usize).div_ceil(4) + 64];
        let mut bytes = u32::try_from(buffer.len() * 4).unwrap_or(size);
        // SAFETY: `buffer` is writable for `bytes` bytes and outlives the call.
        let status = unsafe {
            GetExtendedUdpTable(
                Some(buffer.as_mut_ptr().cast()),
                &raw mut bytes,
                false,
                family,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if status != 0 {
            continue;
        }
        found.extend(table_pids(&buffer, row_words, port));
    }
    found
}

fn process_name(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    // SAFETY: OpenProcess takes plain values; a failure comes back as Err.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = vec![0_u16; 1024];
    let mut size = 1024_u32;
    // SAFETY: `buffer` holds `size` UTF-16 units and outlives the call; the handle is open.
    let queried = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buffer.as_mut_ptr()),
            &raw mut size,
        )
    };
    // SAFETY: `handle` came from OpenProcess above and is closed once.
    unsafe {
        let _ = CloseHandle(handle);
    }
    queried.ok()?;
    let path = String::from_utf16_lossy(&buffer[..size as usize]);
    let name = path.rsplit(['\\', '/']).next().unwrap_or("").to_owned();
    (!name.is_empty()).then_some(name)
}
