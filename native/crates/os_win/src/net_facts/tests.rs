// SPDX-License-Identifier: GPL-3.0-only

//! 09 S194: a port held by another socket gives its program; the PC's addresses; the firewall
//! rule text. Each test needs `net_facts`, which does not exist on today's code (they do not
//! compile there).

use std::net::UdpSocket;

use super::*;

#[test]
fn a_port_held_by_another_socket_gives_its_program() {
    let holder = UdpSocket::bind("127.0.0.1:0").expect("a local UDP socket");
    let port = holder.local_addr().expect("its address").port();
    let owner = port_owner(port).expect("the owner table names the holder");
    assert!(!owner.is_empty());
}

#[test]
fn a_port_nobody_holds_gives_none() {
    // Bind and drop: the port is free again. Another test may grab it in between, so
    // a few fresh ports are tried and one free answer is enough.
    let free = (0..5).any(|_| {
        let port = {
            let socket = UdpSocket::bind("127.0.0.1:0").expect("a local UDP socket");
            socket.local_addr().expect("its address").port()
        };
        port_owner(port).is_none()
    });
    assert!(free);
}

#[test]
fn addresses_never_list_loopback_or_link_local() {
    for text in addresses() {
        let ip: IpAddr = text.parse().expect("each address is an IP");
        assert!(usable(&ip), "{text} should have been left out");
    }
}

#[test]
fn a_raw_socket_address_reads_as_an_ip() {
    let mut v4 = vec![2, 0, 0, 0, 192, 168, 1, 20];
    v4.extend([0; 8]);
    assert_eq!(sockaddr_ip(&v4), Some("192.168.1.20".parse().expect("ip")));
    let mut v6 = vec![23, 0, 0, 0, 0, 0, 0, 0];
    v6.extend([0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(sockaddr_ip(&v6), Some("2001:db8::1".parse().expect("ip")));
    assert_eq!(sockaddr_ip(&[1, 0, 0, 0]), None, "another family");
    assert_eq!(sockaddr_ip(&[2, 0, 0]), None, "too short");
}

#[test]
fn only_real_addresses_are_usable() {
    for (text, shown) in [
        ("192.168.1.20", true),
        ("127.0.0.1", false),
        ("0.0.0.0", false),
        ("fe80::1", false),
        ("::1", false),
        ("2001:db8::1", true),
    ] {
        let ip: IpAddr = text.parse().expect("ip");
        assert_eq!(usable(&ip), shown, "{text}");
    }
}

const EXE: &str = r"C:\Program Files\Gremlin\gremlin.exe";

#[test]
fn an_active_inbound_allow_rule_for_the_program_counts() {
    let rule = r"v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=17|App=C:\Program Files\Gremlin\gremlin.exe|Name=Gremlin|";
    assert_eq!(rule_verdict(rule, EXE), Some(true));
    assert_eq!(
        rule_verdict(rule, &EXE.to_lowercase()),
        Some(true),
        "file names ignore case"
    );
    let any_protocol =
        r"v2.31|Action=Allow|Active=TRUE|Dir=In|App=C:\Program Files\Gremlin\gremlin.exe|";
    assert_eq!(rule_verdict(any_protocol, EXE), Some(true));
}

#[test]
fn other_rules_do_not_count() {
    let base = |what: &str| {
        let mut rule = String::from("v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=17|");
        rule.push_str(what);
        rule
    };
    let other = base(r"App=C:\Other\other.exe|");
    assert_eq!(rule_verdict(&other, EXE), None, "another program");
    let mut blocked = base(&format!("App={EXE}|"));
    blocked = blocked.replace("Action=Allow", "Action=Block");
    assert_eq!(rule_verdict(&blocked, EXE), Some(false), "a block rule");
    let off = base(&format!("App={EXE}|")).replace("Active=TRUE", "Active=FALSE");
    assert_eq!(rule_verdict(&off, EXE), None, "a rule that is off");
    let out = base(&format!("App={EXE}|")).replace("Dir=In", "Dir=Out");
    assert_eq!(rule_verdict(&out, EXE), None, "an outbound rule");
    let tcp = base(&format!("App={EXE}|")).replace("Protocol=17", "Protocol=6");
    assert_eq!(rule_verdict(&tcp, EXE), None, "a TCP rule");
    assert_eq!(rule_verdict("", EXE), None, "no rule text");
}

#[test]
fn registry_text_stops_at_the_end_mark() {
    let bytes: Vec<u8> = "a|b"
        .encode_utf16()
        .chain([0, 0x41])
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(utf16_text(&bytes), "a|b");
}

#[test]
fn a_program_path_with_variables_is_expanded() {
    let dir = std::env::var("SystemRoot").expect("Windows sets SystemRoot");
    let rule = r"v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=17|App=%SystemRoot%\g\x.exe|";
    let exe = format!(r"{}\g\X.EXE", dir);
    assert_eq!(rule_verdict(rule, &exe), Some(true));
}

#[test]
fn a_rule_without_a_program_covers_every_program() {
    let rule = "v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=17|Name=All|";
    assert_eq!(rule_verdict(rule, EXE), Some(true));
    let block = rule.replace("Allow", "Block");
    assert_eq!(
        rule_verdict(&block, EXE),
        Some(false),
        "block wins in the caller"
    );
}

#[test]
fn a_rule_without_a_program_that_is_tied_to_something_else_does_not_count() {
    let base = "v2.31|Action=Allow|Active=TRUE|Dir=In|";
    for extra in [
        "PFN=Microsoft.Foo_8wekyb3d8bbwe|",
        "AppPkgId=S-1-15-2-1|",
        "Svc=Spooler|",
        "LUAuth=O:LSD:(A;;CC;;;S-1-5-21)|",
        "LPort=5353|",
        "RA4=10.0.0.0/8|",
    ] {
        let rule = format!("{base}{extra}");
        assert_eq!(rule_verdict(&rule, EXE), None, "{extra}");
        let block = rule.replace("Allow", "Block");
        assert_eq!(rule_verdict(&block, EXE), None, "{extra} block");
    }
}
