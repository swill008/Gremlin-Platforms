//! Spike: a cxx-qt QObject inside a PyO3 extension, loaded into a PySide6 process.

pub mod spike;

use pyo3::prelude::*;
use std::ffi::{c_char, c_void, CString};

extern "C" {
    fn spike_qt_version(out: *mut u8, len: usize) -> usize;
    fn spike_qtcore_path(out: *mut u8, len: usize) -> usize;
    fn spike_new_object() -> *mut c_void;
    fn spike_set_context_property(engine: *mut c_void, name: *const c_char, obj: *mut c_void) -> bool;
    fn spike_qobject_info(obj: *mut c_void, out: *mut u8, len: usize) -> usize;
    fn spike_qml_type_id(uri: *const c_char, name: *const c_char) -> i32;
}

fn read(f: impl FnOnce(*mut u8, usize) -> usize) -> String {
    let mut buf = vec![0u8; 2048];
    let n = f(buf.as_mut_ptr(), buf.len());
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

/// Register the crate and its QML module (Gremlin.Spike) with Qt's global type registry.
#[pyfunction]
fn init_qml() {
    cxx_qt::init_crate!(gremlin_spike);
    cxx_qt::init_qml_module!("Gremlin.Spike");
}

#[pyfunction]
fn qt_version() -> String {
    read(|p, l| unsafe { spike_qt_version(p, l) })
}

#[pyfunction]
fn qtcore_path() -> String {
    read(|p, l| unsafe { spike_qtcore_path(p, l) })
}

/// Make a SpikeObject owned by the caller; returns its QObject* as an integer.
#[pyfunction]
fn new_object() -> usize {
    unsafe { spike_new_object() as usize }
}

#[pyfunction]
fn set_context_property(engine: usize, name: &str, obj: usize) -> bool {
    let name = CString::new(name).unwrap();
    unsafe { spike_set_context_property(engine as *mut c_void, name.as_ptr(), obj as *mut c_void) }
}

#[pyfunction]
fn qobject_info(obj: usize) -> String {
    read(|p, l| unsafe { spike_qobject_info(obj as *mut c_void, p, l) })
}

#[pyfunction]
fn qml_type_id(uri: &str, name: &str) -> i32 {
    let u = CString::new(uri).unwrap();
    let n = CString::new(name).unwrap();
    unsafe { spike_qml_type_id(u.as_ptr(), n.as_ptr()) }
}

#[pymodule]
fn gremlin_spike(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(init_qml, m)?)?;
    m.add_function(wrap_pyfunction!(qt_version, m)?)?;
    m.add_function(wrap_pyfunction!(qtcore_path, m)?)?;
    m.add_function(wrap_pyfunction!(new_object, m)?)?;
    m.add_function(wrap_pyfunction!(set_context_property, m)?)?;
    m.add_function(wrap_pyfunction!(qobject_info, m)?)?;
    m.add_function(wrap_pyfunction!(qml_type_id, m)?)?;
    Ok(())
}
