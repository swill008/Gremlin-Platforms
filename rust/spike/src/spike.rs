//! The QObject under test: a property pair, invokables and signals.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qtypes.h");
        type qint64 = cxx_qt_lib::qint64;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<QVariant>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("spike_types.h");
        type qint32 = super::QInt32;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, counter)]
        #[qproperty(QString, message)]
        type SpikeObject = super::SpikeObjectRust;

        #[qinvokable]
        fn add(self: &SpikeObject, a: i32, b: i32) -> i32;

        #[qinvokable]
        fn bump(self: Pin<&mut SpikeObject>);

        #[qinvokable]
        fn start_thread_emit(self: Pin<&mut SpikeObject>);

        #[qinvokable]
        fn describe_variant(self: &SpikeObject, value: &QVariant) -> QString;

        #[qinvokable]
        fn describe_map(self: &SpikeObject, value: &QMap_QString_QVariant) -> QString;

        #[qinvokable]
        fn describe_list(self: &SpikeObject, value: &QList_QVariant) -> QString;

        #[qsignal]
        fn bumped(self: Pin<&mut SpikeObject>, value: i32);

        /// Same value, typed with Qt's typedefs (names PySide6 can convert).
        #[qsignal]
        fn bumped_q32(self: Pin<&mut SpikeObject>, value: qint32);

        #[qsignal]
        fn bumped_q64(self: Pin<&mut SpikeObject>, value: qint64);

        #[qsignal]
        fn thread_done(self: Pin<&mut SpikeObject>, text: QString, on_main: bool);
    }

    impl cxx_qt::Threading for SpikeObject {}
}

use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QVariant};

/// Qt's `qint32` (a typedef of int), so moc writes "qint32" not "::std::int32_t".
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct QInt32(pub i32);

unsafe impl cxx::ExternType for QInt32 {
    type Id = cxx::type_id!("qint32");
    type Kind = cxx::kind::Trivial;
}

#[derive(Default)]
pub struct SpikeObjectRust {
    counter: i32,
    message: QString,
}

extern "C" {
    fn spike_on_qt_main_thread() -> bool;
    fn spike_variant_describe(value: *const core::ffi::c_void, out: *mut u8, len: usize) -> usize;
}

impl qobject::SpikeObject {
    fn add(&self, a: i32, b: i32) -> i32 {
        a + b
    }

    fn bump(mut self: Pin<&mut Self>) {
        let next = *self.counter() + 1;
        self.as_mut().set_counter(next);
        self.as_mut().bumped(next);
        self.as_mut().bumped_q32(QInt32(next));
        self.as_mut().bumped_q64(cxx_qt_lib::qint64::from(next as i64));
    }

    fn start_thread_emit(self: Pin<&mut Self>) {
        let handle = self.qt_thread();
        std::thread::spawn(move || {
            let worker_on_main = unsafe { spike_on_qt_main_thread() };
            let worker = format!("{:?}", std::thread::current().id());
            handle
                .queue(move |mut obj| {
                    let on_main = unsafe { spike_on_qt_main_thread() };
                    let text = QString::from(&format!(
                        "from rust thread {worker} (worker_on_main={worker_on_main})"
                    ));
                    obj.as_mut().set_message(text.clone());
                    obj.as_mut().thread_done(text, on_main);
                })
                .ok();
        });
    }

    fn describe_map(&self, value: &cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>) -> QString {
        let keys: Vec<String> = value.iter().map(|(k, _v)| k.to_string()).collect();
        QString::from(&format!("map keys(in order)={}", keys.join(",")))
    }

    fn describe_list(&self, value: &cxx_qt_lib::QList<QVariant>) -> QString {
        let items: Vec<String> = value.iter().map(|v| self.describe_variant(v).to_string()).collect();
        QString::from(&format!("list len={} items=[{}]", value.len(), items.join(" | ")))
    }

    fn describe_variant(&self, value: &QVariant) -> QString {
        let mut buf = vec![0u8; 512];
        let n = unsafe {
            spike_variant_describe(
                value as *const QVariant as *const core::ffi::c_void,
                buf.as_mut_ptr(),
                buf.len(),
            )
        };
        let _ = self.rust();
        QString::from(&String::from_utf8_lossy(&buf[..n]).into_owned())
    }
}
