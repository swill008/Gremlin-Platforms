// SPDX-License-Identifier: GPL-3.0-only

//! The real network for [`super::Discovery`]: `mdns-sd` (multicast DNS on UDP 5353 through
//! its own daemon thread, like python-zeroconf's own sockets) and the PC's facts.
//!
//! Tests never open a [`MdnsTransport`] (it would bind multicast sockets and talk on the
//! LAN); they test the conversions below ([`change_from_event`], [`service_info`]) and the
//! logic of `Discovery` over a fake transport.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::sync::Event;
use gremlin_core::threads::{self, ThreadHandle};
use mdns_sd::{
    instance_name_unescaped, DaemonEvent, Receiver, ScopedIp, ServiceDaemon, ServiceEvent,
    ServiceInfo,
};

use super::{Announcement, Browser, Change, HostInfo, Session, Sink, Transport};

/// How long the forwarder waits for an event before it looks at its stop flag.
const POLL: Duration = Duration::from_millis(100);
/// How long a close, unregister or cancel waits for the daemon.
const DAEMON_WAIT: Duration = Duration::from_secs(2);

/// `zeroconf.Zeroconf()` over `mdns-sd`.
#[derive(Debug, Default, Clone, Copy)]
pub struct MdnsTransport;

impl Transport for MdnsTransport {
    fn open(&self) -> Result<Box<dyn Session>, String> {
        let daemon = ServiceDaemon::new().map_err(|e| e.to_string())?;
        let monitor = daemon.monitor().map_err(|e| e.to_string())?;
        Ok(Box::new(MdnsSession {
            daemon,
            monitor,
            registered: None,
        }))
    }
}

struct MdnsSession {
    daemon: ServiceDaemon,
    /// The daemon's own events: name changes after a conflict.
    monitor: Receiver<DaemonEvent>,
    /// The announced name as `mdns-sd` writes it (escaped).
    registered: Option<String>,
}

impl Session for MdnsSession {
    fn register(&mut self, announcement: &Announcement) -> Result<String, String> {
        let info = service_info(announcement)?;
        let escaped = info.get_fullname().to_owned();
        self.daemon.register(info).map_err(|e| e.to_string())?;
        self.registered = Some(escaped);
        Ok(announcement.name.clone())
    }

    fn unregister(&mut self, _name: &str) -> Result<(), String> {
        let Some(escaped) = self.registered.take() else {
            return Ok(());
        };
        let status = self
            .daemon
            .unregister(&escaped)
            .map_err(|e| e.to_string())?;
        // Bounded: a daemon that is gone must not hold the worker.
        status
            .recv_timeout(DAEMON_WAIT)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn browse(&mut self, service_type: &str, sink: Sink) -> Result<Box<dyn Browser>, String> {
        let events = self
            .daemon
            .browse(service_type)
            .map_err(|e| e.to_string())?;
        let stop = Arc::new(Event::new());
        let forward_stop = Arc::clone(&stop);
        let monitor = self.monitor.clone();
        let thread = threads::start(
            "OSC discovery browse",
            move || forward(&events, &monitor, &sink, &forward_stop),
            Some(threads::stop_on(&stop)),
        )
        .map_err(|e| e.to_string())?;
        Ok(Box::new(MdnsBrowser {
            daemon: self.daemon.clone(),
            service_type: service_type.to_owned(),
            stop,
            thread,
        }))
    }

    fn close(&mut self) -> Result<(), String> {
        let status = self.daemon.shutdown().map_err(|e| e.to_string())?;
        status
            .recv_timeout(DAEMON_WAIT)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

struct MdnsBrowser {
    daemon: ServiceDaemon,
    service_type: String,
    stop: Arc<Event>,
    thread: ThreadHandle,
}

impl Browser for MdnsBrowser {
    fn cancel(&mut self) -> Result<(), String> {
        self.stop.set();
        let stopped = self.daemon.stop_browse(&self.service_type);
        // The forwarder ends within one POLL; bounded like everything else.
        self.thread.wait(DAEMON_WAIT);
        stopped.map_err(|e| e.to_string())
    }
}

/// The browse thread: events from the daemon to the sink, until stopped.
fn forward(
    events: &Receiver<ServiceEvent>,
    monitor: &Receiver<DaemonEvent>,
    sink: &Sink,
    stop: &Event,
) {
    while !stop.is_set() {
        while let Ok(event) = monitor.try_recv() {
            if let DaemonEvent::NameChange(change) = event {
                sink(Change::Renamed {
                    from: unescaped_full(&change.original),
                    to: unescaped_full(&change.new_name),
                });
            }
        }
        match events.recv_timeout(POLL) {
            Ok(event) => {
                if let Some(change) = change_from_event(&event) {
                    sink(change);
                }
            }
            Err(mdns_sd::RecvTimeoutError::Timeout) => {}
            Err(mdns_sd::RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// "a\.b._osc._udp.local." to "a.b._osc._udp.local." (python-zeroconf does not escape dots
/// in the instance name).
fn unescaped_full(fullname: &str) -> String {
    let instance = instance_name_unescaped(fullname);
    // The type and domain follow the first unescaped dot.
    let mut chars = fullname.char_indices();
    let mut rest = "";
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '.' => {
                rest = &fullname[i + 1..];
                break;
            }
            _ => {}
        }
    }
    if rest.is_empty() {
        instance
    } else {
        format!("{instance}.{rest}")
    }
}

/// One browse event as a [`Change`]: resolved services and removals (found-only events are
/// ignored: python-zeroconf's handler also needs the resolved data before it acts).
///
/// A device with several IPv4 addresses lists them in ascending order, so the row's host is
/// the lowest one (python-zeroconf lists them in the order the A records arrived; `mdns-sd`
/// keeps a set, so there is no arrival order to copy).
pub fn change_from_event(event: &ServiceEvent) -> Option<Change> {
    match event {
        ServiceEvent::ServiceResolved(info) => {
            let mut v4: Vec<Ipv4Addr> = Vec::new();
            let mut other: Vec<IpAddr> = Vec::new();
            for ip in info.get_addresses() {
                match ip {
                    ScopedIp::V4(v) => v4.push(*v.addr()),
                    other_ip => other.push(other_ip.to_ip_addr()),
                }
            }
            v4.sort();
            let addresses = v4
                .into_iter()
                .map(IpAddr::V4)
                .chain(other)
                .collect::<Vec<_>>();
            Some(Change::Resolved {
                name: unescaped_full(info.get_fullname()),
                service_type: info.ty_domain.clone(),
                port: info.get_port(),
                addresses,
            })
        }
        ServiceEvent::ServiceRemoved(_, fullname) => Some(Change::Removed {
            name: unescaped_full(fullname),
        }),
        _ => None,
    }
}

/// The `ServiceInfo` for an announcement: no TXT properties, only the addresses given
/// (none means none, as in Python; `mdns-sd`'s automatic addresses stay off).
pub fn service_info(a: &Announcement) -> Result<ServiceInfo, String> {
    let suffix = format!(".{}", a.service_type);
    let label = a.name.strip_suffix(&suffix).unwrap_or(&a.name);
    let addresses: Vec<IpAddr> = a.addresses.iter().copied().map(IpAddr::V4).collect();
    ServiceInfo::new(
        &a.service_type,
        label,
        &a.server,
        &addresses[..],
        a.port,
        None::<HashMap<String, String>>,
    )
    .map_err(|e| e.to_string())
}

/// The real [`HostInfo`].
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemHost;

impl HostInfo for SystemHost {
    fn pc_name(&self) -> String {
        host_name()
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "this PC".to_owned())
    }

    fn local_ipv4_addresses(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let mut add = |ip: String| {
            if !ip.is_empty() && !found.contains(&ip) {
                found.push(ip);
            }
        };
        // The route probe and the name lookup reach the network (DNS): real mode only
        // (SAFETY-REAL-MODE). Without it only the two fixed entries below are given.
        if gremlin_core::real_mode::refused() {
            add("127.0.0.1".to_owned());
            add("0.0.0.0".to_owned());
            return found;
        }
        // The address the route out would use: a UDP connect sends nothing.
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect("8.8.8.8:80").is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    add(addr.ip().to_string());
                }
            }
        }
        if let Some(name) = host_name() {
            use std::net::ToSocketAddrs;
            if let Ok(addrs) = (name.as_str(), 0_u16).to_socket_addrs() {
                for addr in addrs {
                    if addr.is_ipv4() {
                        add(addr.ip().to_string());
                    }
                }
            }
        }
        add("127.0.0.1".to_owned());
        add("0.0.0.0".to_owned());
        found
    }
}

/// `socket.gethostname()`: CPython's Windows build asks `GetComputerNameExW` for the physical DNS
/// host name, whole when it is longer than 15 characters (it retries on `ERROR_MORE_DATA`).
fn host_name() -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::System::SystemInformation::{
        ComputerNamePhysicalDnsHostname, GetComputerNameExW,
    };

    let mut size = 0_u32;
    // SAFETY: a null buffer with a size pointer only asks for the length needed.
    unsafe {
        let _ = GetComputerNameExW(ComputerNamePhysicalDnsHostname, None, &raw mut size);
    }
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0_u16; size as usize + 1];
    let mut len = u32::try_from(buffer.len()).ok()?;
    // SAFETY: `buffer` is writable for `len` UTF-16 units and outlives the call.
    unsafe {
        GetComputerNameExW(
            ComputerNamePhysicalDnsHostname,
            Some(PWSTR(buffer.as_mut_ptr())),
            &raw mut len,
        )
        .ok()?;
    }
    Some(String::from_utf16_lossy(&buffer[..len as usize]))
}
