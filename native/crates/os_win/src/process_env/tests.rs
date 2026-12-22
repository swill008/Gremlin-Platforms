use super::*;

extern "C" {
    /// The C runtime's own read, the one Qt's `qgetenv` ends in: 0 when it answered.
    fn _wgetenv_s(size: *mut usize, buffer: *mut u16, capacity: usize, name: *const u16) -> i32;
}

/// The value the C runtime holds for `name`, None when it holds none.
fn c_runtime_value(name: &str) -> Option<String> {
    let name_w = wide(OsStr::new(name));
    let mut buffer = [0u16; 256];
    let mut size = 0usize;
    // SAFETY: the buffer and the name are valid for the call; `size` receives the length
    // with the NUL.
    let code = unsafe {
        _wgetenv_s(
            &mut size,
            buffer.as_mut_ptr(),
            buffer.len(),
            name_w.as_ptr(),
        )
    };
    (code == 0 && size > 0).then(|| String::from_utf16_lossy(&buffer[..size - 1]))
}

/// 13 S136: the value reaches the C runtime (where Qt reads) and Rust's reader. A Rust
/// `std::env::set_var` alone leaves the C runtime without it. Compiles on the old code? No:
/// the module is new; the old code's equivalent (`set_var`) fails the first assertion.
#[test]
fn a_variable_set_here_is_seen_by_the_c_runtime_and_by_rust() {
    let name = "GREMLIN_PROCESS_ENV_TEST_A";
    assert_eq!(c_runtime_value(name), None);
    set(name, OsStr::new("offscreen")).unwrap();
    assert_eq!(c_runtime_value(name).as_deref(), Some("offscreen"));
    assert_eq!(std::env::var(name).as_deref(), Ok("offscreen"));
    set(name, OsStr::new("again")).unwrap();
    assert_eq!(c_runtime_value(name).as_deref(), Some("again"));
}

/// The proof of the cause: Rust's own `set_var` does not reach the C runtime copy.
#[test]
fn rust_set_var_alone_does_not_reach_the_c_runtime() {
    let name = "GREMLIN_PROCESS_ENV_TEST_B";
    // The C runtime makes its copy on its first read: take it before the change.
    assert_eq!(c_runtime_value(name), None);
    std::env::set_var(name, "x");
    assert_eq!(std::env::var(name).as_deref(), Ok("x"));
    assert_eq!(c_runtime_value(name), None);
}

#[test]
fn a_bad_name_is_refused() {
    assert!(set("", OsStr::new("x")).is_err());
    assert!(set("A=B", OsStr::new("x")).is_err());
}
