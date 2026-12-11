// SPDX-License-Identifier: GPL-3.0-only

//! `gremlin.user_script`'s plugin classes: each names the callback parameter it provides
//! (`keyword`) and `install` binds it, as in Python. The host binds `vjoy`, `joy`,
//! `keyboard` and `osc` itself when it calls a callback; these classes are for a script that
//! uses them directly. Their objects ask the host running at the time (`CurrentIo`).

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::proxies::{ScriptJoystick, ScriptKeyboard, ScriptOsc, ScriptVJoy};
use crate::services::{CurrentIo, CurrentOsc};

fn bind(
    py: Python<'_>,
    callback: Py<PyAny>,
    partial_fn: &Bound<'_, PyAny>,
    keyword: &str,
    value: Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let kwargs = PyDict::new(py);
    kwargs.set_item(keyword, value)?;
    Ok(partial_fn.call((callback,), Some(&kwargs))?.unbind())
}

macro_rules! plugin {
    ($class:ident, $name:literal, $keyword:literal, $attr:ident, $make:expr, $ty:ty) => {
        #[pyclass(frozen, module = "gremlin.user_script", name = $name)]
        pub struct $class {
            #[pyo3(get)]
            keyword: String,
        }

        #[pymethods]
        impl $class {
            #[new]
            fn new() -> Self {
                Self {
                    keyword: $keyword.into(),
                }
            }

            /// `partial_fn(callback, <keyword>=<the object>)`.
            fn install(
                &self,
                py: Python<'_>,
                callback: Py<PyAny>,
                partial_fn: &Bound<'_, PyAny>,
            ) -> PyResult<Py<PyAny>> {
                let object: $ty = $make;
                bind(
                    py,
                    callback,
                    partial_fn,
                    $keyword,
                    Bound::new(py, object)?.into_any(),
                )
            }

            #[classattr]
            fn $attr() -> $ty {
                $make
            }
        }
    };
}

plugin!(
    VJoyPlugin,
    "VJoyPlugin",
    "vjoy",
    vjoy,
    ScriptVJoy::new(Arc::new(CurrentIo)),
    ScriptVJoy
);
plugin!(
    JoystickPlugin,
    "JoystickPlugin",
    "joy",
    joystick,
    ScriptJoystick::new(Arc::new(CurrentIo)),
    ScriptJoystick
);
plugin!(
    KeyboardPlugin,
    "KeyboardPlugin",
    "keyboard",
    keyboard,
    ScriptKeyboard::new(Arc::new(CurrentIo)),
    ScriptKeyboard
);

/// `OscPlugin` has no class attribute in Python (it binds the module's `osc`).
#[pyclass(frozen, module = "gremlin.user_script", name = "OscPlugin")]
pub struct OscPlugin {
    #[pyo3(get)]
    keyword: String,
}

#[pymethods]
impl OscPlugin {
    #[new]
    fn new() -> Self {
        Self {
            keyword: "osc".into(),
        }
    }

    fn install(
        &self,
        py: Python<'_>,
        callback: Py<PyAny>,
        partial_fn: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let osc = Bound::new(py, ScriptOsc::new(Arc::new(CurrentOsc)))?;
        bind(py, callback, partial_fn, "osc", osc.into_any())
    }
}
