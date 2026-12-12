// SPDX-License-Identifier: GPL-3.0-only

//! Which file a path names, as Python's `os.stat(path)` gives it on Windows: `st_ino` (the
//! NTFS file id, 128 bits from `FILE_ID_INFO`) and `st_dev` (the volume serial number). Two
//! reads that give the same pair read the same file; a file replaced under its name (a
//! rename over it) gives another id. History's read cache uses it as Python's `_lines` did.

use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FileIdInfo, GetFileInformationByHandleEx, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_INFO,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

/// `FILE_READ_ATTRIBUTES`: what `os.stat` opens the file with (no read access needed).
const READ_ATTRIBUTES: u32 = 0x80;

/// (`st_ino`, `st_dev`) of the file at `path`; `None` when it can't be opened or asked.
pub fn file_identity(path: &Path) -> Option<(u128, u64)> {
    let file = std::fs::OpenOptions::new()
        .access_mode(READ_ATTRIBUTES)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
        .ok()?;
    let mut info = FILE_ID_INFO::default();
    let size = u32::try_from(std::mem::size_of::<FILE_ID_INFO>()).ok()?;
    // SAFETY: the handle is the open file's for this call; `info` is a FILE_ID_INFO of
    // `size` bytes that the call fills.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileIdInfo,
            std::ptr::from_mut(&mut info).cast(),
            size,
        )
    }
    .ok()?;
    Some((
        u128::from_le_bytes(info.FileId.Identifier),
        info.VolumeSerialNumber,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_replaced_under_its_name_is_another_file() {
        let dir = std::env::temp_dir().join(format!("gremlin-file-id-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.jsonl");
        std::fs::write(&path, "one\n").unwrap();
        let first = file_identity(&path).expect("an id");
        std::fs::write(&path, "one\ntwo\n").unwrap();
        assert_eq!(
            file_identity(&path),
            Some(first),
            "written in place: same file"
        );
        let other = dir.join("settings.jsonl.tmp");
        std::fs::write(&other, "one\ntwo\n").unwrap();
        std::fs::rename(&other, &path).unwrap();
        let second = file_identity(&path).expect("an id");
        assert_ne!(second.0, first.0, "replaced: another file");
        assert_eq!(second.1, first.1, "same volume");
        assert_eq!(file_identity(&dir.join("missing")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
