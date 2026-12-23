// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server's lines (01 S220), one text for both programs (02 S155): the program's
//! Warning line in system.log and the Live Log (it adds who asked), and the Input Tester's line in
//! tester.log. Qt-free.

/// The warning line's words while the server is on: `QML debug server on: services <names>,
/// <address>` (`services` as `qml.debug.status` shows them, `["all"]` for all).
pub fn on_text(services: &[String], address: &str) -> String {
    format!(
        "QML debug server on: services {}, {address}",
        services.join(", ")
    )
}

/// The line when the server could not start over `transport` ("tcp", "local:<name>", ...).
pub fn failed_text(transport: &str) -> String {
    format!("The QML debug server couldn't start ({transport}); it stays off")
}

#[cfg(test)]
mod tests;
