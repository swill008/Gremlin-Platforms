use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("Gremlin.Spike"))
        .qt_module("Qml")
        .files(["src/spike.rs"])
        .cpp_file("src/shim.cpp")
        .include_dir("include")
        .build();
}
