// SPDX-License-Identifier: GPL-3.0-only

//! Show Zip File (01 S253): File Explorer opens with the saved zip selected, so it can be
//! dragged into an upload. A real port: it refuses in a test and outside the real program
//! (`gremlin_core::real_mode`).

/// Explorer's argument that opens the file's folder with the file selected.
pub(super) fn select_arg(path: &str) -> String {
    format!("/select,\"{}\"", path.replace('/', "\\"))
}

/// Opens File Explorer with `path` selected; nothing in a test or outside the real program.
pub(super) fn show(path: &str) {
    if cfg!(test) || gremlin_core::real_mode::refused() || path.is_empty() {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer reads its own command line: the quotes stay as written (raw_arg).
        if let Err(e) = std::process::Command::new("explorer.exe")
            .raw_arg(select_arg(path))
            .spawn()
        {
            log::warn!(target: "system", "Show Zip File: File Explorer didn't start: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::select_arg;

    /// Fails to build on the old code (no Show Zip File).
    #[test]
    fn explorer_is_asked_to_select_the_zip() {
        assert_eq!(
            select_arg(r"C:\Users\x\Desktop\Gremlin diagnostics.zip"),
            r#"/select,"C:\Users\x\Desktop\Gremlin diagnostics.zip""#
        );
        assert_eq!(select_arg("E:/out/d.zip"), r#"/select,"E:\out\d.zip""#);
    }
}
