// SPDX-License-Identifier: GPL-3.0-only

//! Text in the console's OEM code page, as Python's `bytes.decode("oem", errors="replace")`
//! reads it (`codecs.code_page_decode(CP_OEMCP, ...)`): what a console program such as
//! `pnputil` prints.

use windows::Win32::Globalization::{
    IsDBCSLeadByteEx, MultiByteToWideChar, CP_OEMCP, MB_ERR_INVALID_CHARS,
};

/// Converts `bytes` with the OEM code page, strictly; `None` when any byte is invalid.
fn convert(bytes: &[u8]) -> Option<Vec<u16>> {
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    // SAFETY: a size query, then a conversion into a buffer of that size; the input
    // slice outlives both calls.
    unsafe {
        let n = MultiByteToWideChar(CP_OEMCP, MB_ERR_INVALID_CHARS, bytes, None);
        if n <= 0 {
            return None;
        }
        let mut wide = vec![0u16; n as usize];
        let m = MultiByteToWideChar(CP_OEMCP, MB_ERR_INVALID_CHARS, bytes, Some(&mut wide));
        if m <= 0 {
            return None;
        }
        wide.truncate(m as usize);
        Some(wide)
    }
}

/// `bytes.decode("oem", errors="replace")`: a byte (or a lead byte with its trail byte)
/// the code page cannot read becomes U+FFFD.
pub fn decode_oem(bytes: &[u8]) -> String {
    if bytes.is_ascii() {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    if let Some(wide) = convert(bytes) {
        return String::from_utf16_lossy(&wide);
    }
    let mut wide: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        // SAFETY: a plain lookup of one byte in the OEM code page.
        let lead = unsafe { IsDBCSLeadByteEx(CP_OEMCP, bytes[i]) }.is_ok();
        let size = if lead && i + 1 < bytes.len() { 2 } else { 1 };
        match convert(&bytes[i..i + size]) {
            Some(part) => wide.extend(part),
            None => wide.push(0xfffd),
        }
        i += size;
    }
    String::from_utf16_lossy(&wide)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Globalization::GetOEMCP;

    #[test]
    fn ascii_is_unchanged() {
        assert_eq!(decode_oem(b"Failed 5\r\n"), "Failed 5\r\n");
        assert_eq!(decode_oem(b""), "");
    }

    #[test]
    fn a_byte_above_ascii_is_read_in_the_oem_code_page_not_as_utf8() {
        // SAFETY: GetOEMCP has no arguments.
        let page = unsafe { GetOEMCP() };
        if page == 437 || page == 850 {
            // 0x82 is "é" in both; 0x81 is "ü".
            assert_eq!(decode_oem(&[0x82, 0x81]), "\u{e9}\u{fc}");
        } else {
            assert!(!decode_oem(&[0x82]).contains('\u{fffd}'));
        }
        // UTF-8 bytes read as UTF-8 would give "é"; the OEM code page does not.
        assert_ne!(decode_oem("\u{e9}".as_bytes()), "\u{e9}");
    }
}
