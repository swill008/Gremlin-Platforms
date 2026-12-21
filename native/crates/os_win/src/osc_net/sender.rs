// SPDX-License-Identifier: GPL-3.0-only

//! The OSC sender: [`UdpOscSender`] (core's `OscSender` over UDP) and the datagram it builds
//! from a request.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::os_errors::{getaddrinfo_text, plain_reason, winerror_text};
use gremlin_core::osc::{self, Message, Value};
use gremlin_core::output::{OscArg, OscRequest, OscSender, OscType, OscValue};
use gremlin_core::py_repr::str_repr as py_repr;
use gremlin_core::trace::{OscArea, OscOpts, Tracer};

use super::{
    non_finite, py_float, tag_of, tracer_of, value_text, Kind, LimitedLog, OscRoutes, OscShared,
    Taps,
};
use crate::osc_traffic::Direction;

/// Core's OSC output over UDP. One socket per destination, kept until [`Self::close_all`].
#[derive(Debug)]
pub struct UdpOscSender {
    shared: OscShared,
    routes: OscRoutes,
    running: Arc<AtomicBool>,
    clients: HashMap<SocketAddr, UdpSocket>,
    log: LimitedLog,
    last_refusal: Option<String>,
    tracer: Taps,
    /// Test mode only (13 S56): refuse any host but 127.0.0.1 and ::1.
    loopback_only: bool,
}

impl UdpOscSender {
    pub fn new(shared: OscShared, routes: OscRoutes) -> Self {
        Self {
            shared,
            routes,
            running: Arc::new(AtomicBool::new(false)),
            clients: HashMap::new(),
            log: LimitedLog::default(),
            last_refusal: None,
            tracer: Taps(None),
            loopback_only: false,
        }
    }

    /// Test mode (13 S56): while on, a send to a host other than the literal 127.0.0.1 or ::1
    /// is refused and traced.
    pub fn set_loopback_only(&mut self, on: bool) {
        self.loopback_only = on;
    }

    /// Traces through `tracer` instead of the program's own.
    pub fn with_tracer(mut self, tracer: Tracer) -> Self {
        self.tracer = Taps(Some(tracer));
        self
    }

    fn output_on(&self) -> bool {
        tracer_of(&self.tracer.0).osc_on(OscArea::Output)
    }

    /// Nothing is sent while no profile runs.
    pub fn set_running(&mut self, running: bool) {
        self.running.store(running, Ordering::Relaxed);
        if !running {
            self.close_all();
        } else {
            self.log.reset();
        }
    }

    pub fn set_routes(&mut self, routes: OscRoutes) {
        self.routes = routes;
    }

    /// Why the last `send` refused; None when it went or failed on the wire.
    #[cfg(test)]
    pub fn last_refusal(&self) -> Option<&str> {
        self.last_refusal.as_deref()
    }

    /// Closes every UDP socket (Stop).
    pub fn close_all(&mut self) {
        let closed = self.clients.len();
        self.clients.clear();
        if closed > 0 && self.output_on() {
            tracer_of(&self.tracer.0).osc(
                OscArea::Output,
                &format!("clients closed ({closed})"),
                OscOpts::default(),
            );
        }
    }

    /// Where the target goes: (host as typed, port, name), or why not. The host is looked up
    /// on the send path, as a socket does.
    fn resolve(&self, target: &str) -> Result<(String, u16, String), String> {
        if target == "reply" {
            if !self.routes.reply_to_sender {
                return Err("Reply to sender is Off".to_owned());
            }
            return self
                .shared
                .last_sender()
                .map(|peer| (peer.ip().to_string(), peer.port(), "reply".to_owned()))
                .ok_or_else(|| "no reply address yet".to_owned());
        }
        let Some(found) = self.routes.targets.iter().find(|t| t.id == target) else {
            return Err(format!("no target named {target}"));
        };
        let name = if found.name.is_empty() {
            &found.id
        } else {
            &found.name
        };
        let host = found.host.trim();
        if host.is_empty() || found.port == 0 {
            return Err(format!("target {name} has no host or port"));
        }
        Ok((host.to_owned(), found.port, name.clone()))
    }

    /// The socket for `to`, and whether this call opened it.
    fn client(&mut self, to: SocketAddr) -> io::Result<(&UdpSocket, bool)> {
        match self.clients.entry(to) {
            Entry::Occupied(held) => Ok((held.into_mut(), false)),
            Entry::Vacant(slot) => {
                let any = if to.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
                Ok((slot.insert(UdpSocket::bind(any)?), true))
            }
        }
    }

    fn refuse(&mut self, target: &str, address: &str, reason: String) -> bool {
        if self.output_on() {
            // A refusal: never capped, limited per target and address.
            tracer_of(&self.tracer.0).osc(
                OscArea::Output,
                &format!("send refused: {reason}"),
                OscOpts {
                    blocked: true,
                    key: Some(&format!("{target} {address}")),
                    ..OscOpts::default()
                },
            );
        }
        self.last_refusal = Some(reason);
        false
    }
}

impl OscSender for UdpOscSender {
    fn refusal(&self) -> Option<String> {
        self.last_refusal.clone()
    }

    fn send(&mut self, request: OscRequest) -> bool {
        self.last_refusal = None;
        let address = request.address.trim().to_owned();
        let target = request.target.clone();
        if !address.starts_with('/') {
            return self.refuse(
                &target,
                &address,
                format!("{address} is not an OSC address"),
            );
        }
        if !self.routes.output_enabled {
            return self.refuse(&target, &address, "OSC output is Off".to_owned());
        }
        if !self.running.load(Ordering::Relaxed) {
            return self.refuse(&target, &address, "the profile isn't running".to_owned());
        }
        let (host, port, name) = match self.resolve(&target) {
            Ok(found) => found,
            Err(reason) => return self.refuse(&target, &address, reason),
        };
        if self.loopback_only && !matches!(host.as_str(), "127.0.0.1" | "::1") {
            return self.refuse(
                &target,
                &address,
                "test mode sends only to this PC".to_owned(),
            );
        }
        let traced = self.output_on().then(|| tracer_of(&self.tracer.0).clone());
        let wire = build_datagram(&self.shared, &address, &request.args, traced.as_ref());
        let mut opened = false;
        // Err holds (the plain words shown, the full Windows text for the keyed log line).
        let sent = wire
            .map_err(|e| (e.to_string(), String::new()))
            .and_then(|datagram| {
                let lookup = |e: io::Error| (plain_reason(&e).into_owned(), getaddrinfo_text(&e));
                let to = (host.as_str(), port)
                    .to_socket_addrs()
                    .map_err(lookup)?
                    .next()
                    .ok_or_else(|| lookup(io::Error::from_raw_os_error(11001)))?;
                let socket_err = |e: io::Error| (plain_reason(&e).into_owned(), winerror_text(&e));
                let (socket, new) = self.client(to).map_err(socket_err)?;
                opened = new;
                socket.send_to(&datagram.bytes, to).map_err(socket_err)?;
                Ok(datagram)
            });
        let sent = sent.map(|datagram| {
            // The Monitor shows what went (`_note_out`).
            self.shared.traffic().note(
                Direction::Out,
                &address,
                &datagram.values,
                &format!("{host}:{port}"),
                &[],
            );
            datagram.shown
        });
        if let (true, Some(tracer)) = (opened, &traced) {
            tracer.osc(
                OscArea::Output,
                &format!("client {host}:{port} open"),
                OscOpts::default(),
            );
        }
        match sent {
            Ok((tags, shown)) => {
                if let Some(tracer) = &traced {
                    let source = if request.source.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", request.source)
                    };
                    tracer.osc(
                        OscArea::Output,
                        &format!("out {name} {host}:{port} {address} {tags} {shown}{source}"),
                        OscOpts {
                            rate: true,
                            key: Some(&format!("{target} {address}")),
                            ..OscOpts::default()
                        },
                    );
                }
                true
            }
            Err((error, full)) => {
                let text = format!("OSC: could not send {address} to {host}:{port}: {error}");
                let key = format!("osc-send {target}");
                // The system log keeps Windows' full text; the user's log the plain words.
                let system_text = if full.is_empty() {
                    text.clone()
                } else {
                    format!("{text} ({full})")
                };
                self.log.log("system", &key, log::Level::Warn, &system_text);
                self.log.log("user", &key, log::Level::Warn, &text);
                if let Some(tracer) = &traced {
                    tracer.osc(
                        OscArea::Output,
                        &format!("send error {name} {host}:{port}: {error}"),
                        OscOpts {
                            warning: true,
                            key: Some(&target),
                            ..OscOpts::default()
                        },
                    );
                }
                false
            }
        }
    }
}

/// A message ready to go: its bytes, its trace words and the values sent.
struct Datagram {
    bytes: Vec<u8>,
    /// (type tags, values shown).
    shown: (String, String),
    values: Vec<Value>,
}

/// The datagram for a request (`osc_output.send`'s conversion).
fn build_datagram(
    shared: &OscShared,
    address: &str,
    args: &[OscArg],
    tracer: Option<&Tracer>,
) -> Result<Datagram, osc::OscError> {
    let mut values = Vec::with_capacity(args.len());
    let mut shown = Vec::with_capacity(args.len());
    for (index, arg) in args.iter().enumerate() {
        let (value, text) = convert(shared, arg, address, index, tracer)?;
        values.push(value);
        shown.push(text);
    }
    let tags = format!(",{}", values.iter().map(tag_of).collect::<String>());
    let bytes = osc::encode_message(&Message {
        address: address.to_owned(),
        args: values.clone(),
    })?;
    Ok(Datagram {
        bytes,
        shown: (tags, shown.join(" ")),
        values,
    })
}

/// The text the short way: 1 rather than 1.0 (`osc_output._text`).
fn short_text(number: f64) -> String {
    if !number.is_finite() {
        non_finite(number)
    } else if number.is_finite() && number.fract() == 0.0 {
        format!("{number:.0}")
    } else {
        format!("{number}")
    }
}

fn text_of(value: &OscValue) -> String {
    match value {
        OscValue::Text(text) => text.clone(),
        OscValue::Number(number) => short_text(*number),
    }
}

/// The OSC library's rule: an int of more than 31 bits goes
/// as a 64-bit `h`, so -2147483648 does too; past 64 bits the build fails.
#[allow(clippy::cast_possible_truncation)]
fn int_value(number: f64) -> Result<Value, osc::OscError> {
    let rounded = number.round_ties_even();
    if rounded.is_nan() {
        return Err(osc::OscError(
            "cannot convert float NaN to integer".to_owned(),
        ));
    }
    if rounded.is_infinite() {
        return Err(osc::OscError(
            "cannot convert float infinity to integer".to_owned(),
        ));
    }
    let two31 = 2_147_483_648.0_f64;
    let two63 = 9_223_372_036_854_775_808.0_f64;
    if rounded > -two31 && rounded < two31 {
        Ok(Value::Int(rounded as i32))
    } else if rounded >= -two63 && rounded < two63 {
        Ok(Value::Int64(rounded as i64))
    } else {
        Err(osc::OscError(
            "Could not build the message: Wrong argument value passed: 'q' format requires              -9223372036854775808 <= number <= 9223372036854775807"
                .to_owned(),
        ))
    }
}

/// The value as the argument's type; "Auto" is the type last received at the address, else
/// float; text that does not read as a number is sent as text (`osc_output.convert`). With
/// the value as the trace shows it.
fn convert(
    shared: &OscShared,
    arg: &OscArg,
    address: &str,
    index: usize,
    tracer: Option<&Tracer>,
) -> Result<(Value, String), osc::OscError> {
    let kind = match arg.kind {
        OscType::Int => Kind::Int,
        OscType::Float => Kind::Float,
        OscType::Bool => Kind::Bool,
        OscType::Text => Kind::Text,
        OscType::Auto => shared.received_kind(address, index).unwrap_or(Kind::Float),
    };
    let as_text = |text: String| {
        let shown = py_repr(&text);
        Ok((Value::Str(text), shown))
    };
    let bool_value = |on: bool| {
        (
            if on { Value::True } else { Value::False },
            if on { "True" } else { "False" }.to_owned(),
        )
    };
    let number = match (&arg.value, kind) {
        (_, Kind::Text) => return as_text(text_of(&arg.value)),
        (OscValue::Number(n), _) => Some(*n),
        (OscValue::Text(text), Kind::Bool) => match text.trim().to_lowercase().as_str() {
            "true" | "yes" | "on" => return Ok(bool_value(true)),
            "false" | "no" | "off" | "" => return Ok(bool_value(false)),
            other => gremlin_core::pyfloat::python_float(other),
        },
        (OscValue::Text(text), _) => gremlin_core::pyfloat::python_float(text),
    };
    // `int(round(nan))` raises ValueError, so NaN as an int is sent as text, like a word.
    let number = number.filter(|n| !(kind == Kind::Int && n.is_nan()));
    let Some(number) = number else {
        if let Some(tracer) = tracer {
            let name = match kind {
                Kind::Int => "int",
                Kind::Float => "float",
                _ => "bool",
            };
            let value = match &arg.value {
                OscValue::Text(text) => py_repr(text),
                OscValue::Number(n) => py_float(*n),
            };
            tracer.osc(
                OscArea::Output,
                &format!("{address} value {value} is not {name}: sent as text"),
                OscOpts {
                    rate: true,
                    key: Some(&format!("convert {address}")),
                    ..OscOpts::default()
                },
            );
        }
        return as_text(text_of(&arg.value));
    };
    match kind {
        Kind::Int => {
            let value = int_value(number)?;
            let shown = value_text(&value);
            Ok((value, shown))
        }
        Kind::Bool => Ok(bool_value(number != 0.0)),
        #[allow(clippy::cast_possible_truncation)]
        _ => Ok((Value::Float(number as f32), py_float(number))),
    }
}
