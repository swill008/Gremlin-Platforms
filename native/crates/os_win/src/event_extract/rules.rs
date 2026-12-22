// SPDX-License-Identifier: GPL-3.0-only

//! What the Windows error extract takes (01 S239, setting 41 a): one table of channel,
//! provider and event numbers, used for the Event Log query and again for the check of what
//! came back, plus the plain-text reading of one rendered event.

use super::iso;

/// The Event Log channels read.
pub(super) const CHANNELS: [&str; 2] = ["Application", "System"];

/// What else an event must show to count.
#[derive(Clone, Copy)]
enum Needs {
    Nothing,
    /// The text names this program.
    Program,
    /// The text names a HID or game device, or vJoy, ViGEm or HidHide (setting 41 a).
    Device,
    /// The text names the vJoy, HidHide or ViGEmBus service.
    Service,
}

struct Rule {
    channel: &'static str,
    provider: &'static str,
    ids: &'static [u32],
    needs: Needs,
}

const RULES: [Rule; 9] = [
    // This program's crashes and hangs.
    Rule {
        channel: "Application",
        provider: "Application Error",
        ids: &[1000],
        needs: Needs::Program,
    },
    Rule {
        channel: "Application",
        provider: "Windows Error Reporting",
        ids: &[1001],
        needs: Needs::Program,
    },
    Rule {
        channel: "Application",
        provider: "Application Hang",
        ids: &[1002],
        needs: Needs::Program,
    },
    // "Display driver stopped responding".
    Rule {
        channel: "System",
        provider: "Display",
        ids: &[4101],
        needs: Needs::Nothing,
    },
    // Devices configured, started, failing to start, removed.
    Rule {
        channel: "System",
        provider: "Microsoft-Windows-Kernel-PnP",
        ids: &[400, 410, 411, 420, 430],
        needs: Needs::Device,
    },
    // Start failures of the vJoy, HidHide and ViGEmBus services.
    Rule {
        channel: "System",
        provider: "Service Control Manager",
        ids: &[
            7000, 7001, 7009, 7011, 7022, 7023, 7024, 7026, 7031, 7032, 7034,
        ],
        needs: Needs::Service,
    },
    // Windows Update installs (19 installed, 20 failed).
    Rule {
        channel: "System",
        provider: "Microsoft-Windows-WindowsUpdateClient",
        ids: &[19, 20],
        needs: Needs::Nothing,
    },
    // Blue screens.
    Rule {
        channel: "System",
        provider: "BugCheck",
        ids: &[1001],
        needs: Needs::Nothing,
    },
    Rule {
        channel: "System",
        provider: "Microsoft-Windows-WER-SystemErrorReporting",
        ids: &[1001],
        needs: Needs::Nothing,
    },
];

/// One event as read from its XML.
pub(super) struct Raw {
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    pub time: String,
    pub provider: String,
    pub id: u32,
    pub level: u32,
    /// The event's data fields, tags removed, one line.
    pub text: String,
}

/// The XPath that asks `channel` for the rules' events since `since_secs`.
pub(super) fn xpath(channel: &str, since_secs: i64) -> String {
    let rules: Vec<String> = RULES
        .iter()
        .filter(|r| r.channel == channel)
        .map(|r| {
            let ids: Vec<String> = r.ids.iter().map(|i| format!("EventID={i}")).collect();
            format!(
                "(Provider[@Name='{}'] and ({}))",
                r.provider,
                ids.join(" or ")
            )
        })
        .collect();
    format!(
        "*[System[({}) and TimeCreated[@SystemTime>='{}']]]",
        rules.join(" or "),
        iso::format_query(since_secs)
    )
}

/// True when the event is one of the rules' for `channel`.
pub(super) fn wanted(channel: &str, raw: &Raw) -> bool {
    let lower = raw.text.to_ascii_lowercase();
    RULES.iter().any(|r| {
        r.channel == channel
            && r.provider == raw.provider
            && r.ids.contains(&raw.id)
            && match r.needs {
                Needs::Nothing => true,
                Needs::Program => lower.contains("gremlin"),
                Needs::Device => [
                    "hid\\",
                    "hid-compliant",
                    "game controller",
                    "joystick",
                    "vjoy",
                    "vigem",
                    "hidhide",
                ]
                .iter()
                .any(|k| lower.contains(k)),
                Needs::Service => ["vjoy", "hidhide", "vigembus"]
                    .iter()
                    .any(|k| lower.contains(k)),
            }
    })
}

/// The words for an event level number.
pub(super) fn level_name(level: u32) -> &'static str {
    match level {
        1 => "critical",
        2 => "error",
        3 => "warning",
        _ => "information",
    }
}

/// The slice of `xml` that is the opening tag `<name ...>` (up to its `>`).
fn open_tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("<{name}");
    let mut from = 0;
    while let Some(at) = xml[from..].find(&needle) {
        let start = from + at;
        let after = xml[start + needle.len()..].chars().next()?;
        if after.is_whitespace() || after == '>' || after == '/' {
            let end = xml[start..].find('>')? + start;
            return Some(&xml[start..end]);
        }
        from = start + needle.len();
    }
    None
}

/// The value of attribute `name` in an opening tag (single or double quotes).
fn attribute(tag: &str, name: &str) -> Option<String> {
    for quote in ['\'', '"'] {
        let needle = format!(" {name}={quote}");
        if let Some(at) = tag.find(&needle) {
            let rest = &tag[at + needle.len()..];
            return Some(rest[..rest.find(quote)?].to_owned());
        }
    }
    None
}

/// The text between `<name ...>` and `</name>`.
fn element(xml: &str, name: &str) -> Option<String> {
    let tag = open_tag(xml, name)?;
    let start = xml.find(tag)? + tag.len() + 1;
    let end = xml[start..].find(&format!("</{name}>"))? + start;
    Some(xml[start..end].trim().to_owned())
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The text of `xml` with its tags removed, whitespace collapsed to single spaces.
fn plain(xml: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in xml.chars() {
        match c {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    unescape(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// One rendered event (`EvtRenderEventXml`) read: its time, provider, number, level and data.
pub(super) fn parse(xml: &str) -> Option<Raw> {
    let provider = attribute(open_tag(xml, "Provider")?, "Name")?;
    let id = element(xml, "EventID")?.parse().ok()?;
    let level = element(xml, "Level")
        .and_then(|l| l.parse().ok())
        .unwrap_or(4);
    let stamp = attribute(open_tag(xml, "TimeCreated")?, "SystemTime")?;
    let secs = iso::parse(stamp.get(..19)?)?;
    let data = xml.split_once("</System>").map_or("", |(_, rest)| rest);
    Some(Raw {
        time: iso::format(secs),
        provider: unescape(&provider),
        id,
        level,
        text: plain(data),
    })
}
