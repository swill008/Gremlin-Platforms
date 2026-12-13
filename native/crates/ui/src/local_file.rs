// SPDX-License-Identifier: GPL-3.0-only

//! `QUrl(text).toLocalFile()`: the one reading of a `file:` URL in the program. What a URL
//! means is Qt's rule, so the program asks Qt (`backends::hidhide::qt_local_file`) and no
//! module keeps a hand-written copy of it. Without Qt (the Qt-free build, which is not the
//! program) no `file:` URL names a file; the tests that read `file:` text need `qt_base`.

/// The local file a `file:` URL names, "" when it names none.
pub fn local_file(url: &str) -> String {
    #[cfg(feature = "qt_base")]
    {
        crate::backends::hidhide::qt_local_file(url)
    }
    #[cfg(not(feature = "qt_base"))]
    {
        let _ = url;
        String::new()
    }
}
