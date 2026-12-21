//! Removing picture files while Windows still has one open (03 #42): the one owner of the
//! wait. A card's picture is read on another thread just after a change shows it, and
//! Windows refuses to delete a file being read; only that refusal is waited out.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crate::clock::Clock;

/// How long a held file is retried.
const WAIT: Duration = Duration::from_secs(1);
/// The pause between tries.
const STEP: Duration = Duration::from_millis(25);

/// Whether an error says the file is held open (a permission or sharing refusal). Windows
/// reports a file another program has open as a sharing violation (error 32), which Rust
/// does not call `PermissionDenied`; Python's mapping does (`PermissionError`), so that is used.
pub fn is_held_open(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied
        || crate::os_errors::os_error_class(error) == "PermissionError"
}

/// Runs `remove(paths)`, trying again every 25 ms for up to a second while `held(&error)`
/// says a file is held open; any other error is returned at once. Waits on `clock`.
pub fn remove_files_soon<E>(
    clock: &dyn Clock,
    paths: &[PathBuf],
    remove: impl Fn(&[PathBuf]) -> Result<(), E>,
    held: impl Fn(&E) -> bool,
) -> Result<(), E> {
    let deadline = clock.monotonic() + WAIT;
    loop {
        match remove(paths) {
            Ok(()) => return Ok(()),
            Err(error) if held(&error) && clock.monotonic() <= deadline => clock.sleep(STEP),
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::clock::SystemClock;

    fn kind_error(kind: io::ErrorKind) -> io::Error {
        io::Error::from(kind)
    }

    /// Fails on the old core rule, which retried every error for a second: a missing file
    /// must be tried once.
    #[test]
    fn a_missing_file_is_returned_at_once() {
        let tries = Cell::new(0);
        let result = remove_files_soon(
            &SystemClock,
            &[PathBuf::from("gone.png")],
            |_| {
                tries.set(tries.get() + 1);
                Err(kind_error(io::ErrorKind::NotFound))
            },
            is_held_open,
        );
        assert!(result.is_err());
        assert_eq!(tries.get(), 1);
    }

    #[test]
    fn a_file_another_program_has_open_counts_as_held() {
        // ERROR_SHARING_VIOLATION (32) and ERROR_LOCK_VIOLATION (33): what DeleteFile gives
        // for a picture another program is reading. Fails on the first version of this file,
        // which looked at PermissionDenied only.
        assert!(is_held_open(&io::Error::from_raw_os_error(32)));
        assert!(is_held_open(&io::Error::from_raw_os_error(33)));
        assert!(!is_held_open(&io::Error::from_raw_os_error(2)));
    }

    #[test]
    fn a_held_file_is_tried_again_until_it_goes() {
        let tries = Cell::new(0);
        let result = remove_files_soon(
            &SystemClock,
            &[PathBuf::from("held.png")],
            |_| {
                tries.set(tries.get() + 1);
                if tries.get() < 3 {
                    Err(kind_error(io::ErrorKind::PermissionDenied))
                } else {
                    Ok(())
                }
            },
            is_held_open,
        );
        assert!(result.is_ok());
        assert_eq!(tries.get(), 3);
    }
}
