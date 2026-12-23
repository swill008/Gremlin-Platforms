// SPDX-License-Identifier: GPL-3.0-only

//! The start flags' reader (01 S220, 13 S135, S136): every case fails on the old code, which had
//! no reader (the flags were not read and Qt got every argument).

use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

// S220: Qt's own -qmljsdebugger is ignored without --qml-debug. Old code: QtApplication::create
// got argv as it was, so a shortcut's `-qmljsdebugger=port:3768` reached Qt.
#[test]
fn without_the_flag_every_qmljsdebugger_form_is_dropped_from_qt() {
    let argv = args(&[
        "gremlin_platforms.exe",
        "-qmljsdebugger=port:3768",
        "--profile",
        "a.xml",
        "--qmljsdebugger=port:3769,host:0.0.0.0",
        "-qmljsdebugger",
        "port:3770",
        "--enable",
    ]);
    let flags = StartFlags::read(&argv[1..], false);
    assert_eq!(flags.qml_debug, None);
    assert_eq!(
        flags.qt_argv(&argv),
        args(&["gremlin_platforms.exe", "--profile", "a.xml", "--enable"])
    );
}

// S220: with --qml-debug a Qt tool's argument configures the server, always on 127.0.0.1.
#[test]
fn with_the_flag_a_qt_tools_argument_gets_the_host_127_0_0_1() {
    let argv = args(&[
        "gremlin_platforms.exe",
        "--qml-debug=profiler",
        "-qmljsdebugger=port:3768,block,services:CanvasFrameRate,EngineControl",
    ]);
    let flags = StartFlags::read(&argv[1..], true);
    assert_eq!(
        flags.qt_argv(&argv),
        args(&[
            "gremlin_platforms.exe",
            "--qml-debug=profiler",
            "-qmljsdebugger=port:3768,block,services:CanvasFrameRate,EngineControl,host:127.0.0.1",
        ])
    );
    let other = args(&[
        "x.exe",
        "--qml-debug",
        "-qmljsdebugger=port:9,host:192.168.1.5",
    ]);
    let flags = StartFlags::read(&other[1..], false);
    assert_eq!(
        flags.qt_argv(&other).last().map(String::as_str),
        Some("-qmljsdebugger=port:9,host:127.0.0.1")
    );
    // A local socket form has no host to fix.
    assert_eq!(
        local_host("file:gremlin-tool-1234"),
        "file:gremlin-tool-1234"
    );
}

#[test]
fn the_debug_flag_reads_its_set_and_connection_and_refuses_unknown_ones() {
    let read = |list: &[&str]| StartFlags::read(&args(list), false);
    assert_eq!(
        read(&["--qml-debug"]).qml_debug,
        Some(QmlDebugAsk {
            services: Services::All,
            transport: Transport::Tcp
        })
    );
    let flags = read(&[
        "--qml-debug=profiler,inspector,profiler",
        "--qml-debug-transport=local:gremlin-tool-1234",
    ]);
    let ask = flags.qml_debug.expect("asked");
    assert_eq!(
        ask.services,
        Services::Named(vec![Service::Profiler, Service::Inspector])
    );
    assert_eq!(
        ask.services.qt_keys(),
        "CanvasFrameRate,EngineControl,DebugMessages,QmlInspector"
    );
    assert_eq!(ask.transport, Transport::Local("gremlin-tool-1234".into()));
    assert_eq!(
        read(&["--qml-debug", "--qml-debug-transport=native"])
            .qml_debug
            .map(|a| a.transport),
        Some(Transport::Native)
    );
    // An unknown set name or connection refuses the whole flag: the server stays off.
    let cases: [&[&str]; 5] = [
        &["--qml-debug=profiler,everything"],
        &["--qml-debug", "--qml-debug-transport=local:short"],
        &["--qml-debug", "--qml-debug-transport=local:has space in it"],
        &["--qml-debug", "--qml-debug-transport=udp"],
        &["--qml-debug-transport=tcp"],
    ];
    for list in cases {
        let flags = read(list);
        assert_eq!(flags.qml_debug, None, "{list:?}");
        assert_eq!(flags.refused.len(), 1, "{list:?}: {:?}", flags.refused);
    }
    assert_eq!(Services::All.qt_keys(), "");
    assert_eq!(Services::All.names(), ["all"]);
}

// S135: only the checked list, slow ones only in test copies, values checked.
#[test]
fn qt_switches_come_only_from_the_checked_list() {
    let flags = StartFlags::read(
        &args(&[
            "--qt-env",
            "QSG_RENDER_LOOP=basic",
            "--qt-env=QSG_SAMPLES=4",
            "--qt-env",
            "QSG_INFO=1",
            "--qt-env",
            "QSG_SAMPLES=3",
            "--qt-env",
            "QV4_MM_AGGRESSIVE_GC=1",
            "--qt-env",
            "QSG_ATLAS_WIDTH=4096",
            "--qt-env",
            "GREMLIN_QT_GLYPH_CACHE_LOG=1",
        ]),
        false,
    );
    assert_eq!(
        flags.qt_env,
        [
            ("QSG_RENDER_LOOP".to_owned(), "basic".to_owned()),
            ("QSG_SAMPLES".to_owned(), "4".to_owned()),
            ("QSG_ATLAS_WIDTH".to_owned(), "4096".to_owned()),
            ("GREMLIN_QT_GLYPH_CACHE_LOG".to_owned(), "1".to_owned()),
        ]
    );
    assert_eq!(flags.refused.len(), 3, "{:?}", flags.refused);
    assert!(flags.refused[0].contains("QSG_INFO is not on the list"));
    assert!(flags.refused[1].contains("takes 0, 2, 4, 8"));
    assert!(flags.refused[2].contains("slow"));
    // The program's own switch is a logging rule, not a Qt variable.
    assert_eq!(
        flags.qt_variables().collect::<Vec<_>>(),
        [
            ("QSG_RENDER_LOOP", "basic"),
            ("QSG_SAMPLES", "4"),
            ("QSG_ATLAS_WIDTH", "4096")
        ]
    );
    assert_eq!(flags.qt_start_rules(), [GLYPH_CACHE_RULE]);
    // A test copy takes the slow one.
    let test = StartFlags::read(&args(&["--qt-env", "QV4_MM_AGGRESSIVE_GC=1"]), true);
    assert_eq!(test.qt_env.len(), 1);
    assert!(test.refused.is_empty());
    assert!(matches!(
        check_qt_env("QT_D3D_MAX_FRAME_LATENCY", "5", false),
        Err(QtEnvRefusal::BadValue(_))
    ));
    assert_eq!(check_qt_env("QT_D3D_MAX_FRAME_LATENCY", "0", false), Ok(()));
    assert!(matches!(
        check_qt_env("QSG_ATLAS_HEIGHT", "+64", false),
        Err(QtEnvRefusal::BadValue(_))
    ));
}

// S136: a bad --test-home ends the start; --test-screen needs --test-home.
#[test]
fn the_test_home_must_be_absolute_and_the_screen_needs_it() {
    let flags = StartFlags::read(&args(&["--test-home", r"E:\RustBuild\mem\x"]), false);
    assert_eq!(flags.test_home, Some(PathBuf::from(r"E:\RustBuild\mem\x")));
    assert_eq!(flags.test_home_error(), None);
    let flags = StartFlags::read(
        &args(&[r"--test-home=E:\h", "--test-screen", r"\\.\DISPLAY2"]),
        false,
    );
    assert_eq!(flags.test_screen.as_deref(), Some(r"\\.\DISPLAY2"));
    let relative = StartFlags::read(&args(&["--test-home", "home"]), false);
    assert_eq!(relative.test_home, None);
    assert!(relative.test_home_error().is_some());
    let alone = StartFlags::read(&args(&["--test-screen", "x"]), false);
    assert_eq!(alone.test_screen, None);
    assert_eq!(alone.refused, ["--test-screen: only with --test-home"]);
    assert_eq!(alone.test_home_error(), None);
}

#[test]
fn switches_take_no_value_and_who_asked_is_cut_to_80_characters() {
    let long = format!("--asked-by={}", "x".repeat(100));
    let flags = StartFlags::read(
        &args(&[
            "--qml-census",
            "--release-hidden-graphics=1",
            "--shared-graphics-device",
            &long,
        ]),
        false,
    );
    assert!(flags.qml_census && flags.shared_graphics_device);
    assert!(!flags.release_hidden_graphics);
    assert_eq!(flags.refused, ["--release-hidden-graphics: takes no value"]);
    assert_eq!(flags.who().chars().count(), ASKED_BY_MAX);
    assert_eq!(StartFlags::default().who(), "command line");
}

// S220 "never remembered", S135 "next start only": a restart drops the running copy's debug
// and Qt switches and passes only the next start's own. Old code: the restart kept argv as it was.
#[test]
fn the_next_start_gets_only_the_flags_asked_for_it() {
    let argv = args(&[
        "gremlin_platforms.exe",
        "--profile",
        "a b.xml",
        "--qml-debug=profiler",
        "--qml-debug-transport=native",
        "--qt-env",
        "QSG_SAMPLES=4",
        "--qt-env=QSG_RENDER_LOOP=basic",
        "--asked-by=someone",
        "-qmljsdebugger=port:1",
        "--start-minimized",
    ]);
    // A plain restart: none of them.
    assert_eq!(
        next_start_args(&argv, &NextStart::default()),
        args(&["--profile", "a b.xml", "--start-minimized"])
    );
    let next = NextStart {
        qml_debug: Some(QmlDebugAsk {
            services: Services::Named(vec![Service::Profiler]),
            transport: Transport::Local("gremlin-tool-1234".into()),
        }),
        qt_env: vec![("QSG_NO_DEPTH_BUFFER".into(), "1".into())],
        asked_by: "control API (program.restart)".into(),
    };
    let got = next_start_args(&argv, &next);
    assert_eq!(
        got,
        args(&[
            "--profile",
            "a b.xml",
            "--start-minimized",
            "--qml-debug=profiler",
            "--qml-debug-transport=local:gremlin-tool-1234",
            "--qt-env",
            "QSG_NO_DEPTH_BUFFER=1",
            "--asked-by=control API (program.restart)",
        ])
    );
    // The next start reads them back as they were asked.
    let read = StartFlags::read(&got, false);
    assert_eq!(read.qml_debug, next.qml_debug);
    assert_eq!(read.qt_env, next.qt_env);
    assert_eq!(read.who(), "control API (program.restart)");
    assert!(read.refused.is_empty(), "{:?}", read.refused);
    // All services and TCP: the plain flag.
    let all = NextStart {
        qml_debug: Some(QmlDebugAsk {
            services: Services::All,
            transport: Transport::Tcp,
        }),
        ..NextStart::default()
    };
    assert_eq!(next_start_args(&argv[..1], &all), ["--qml-debug"]);
}

#[test]
fn every_rule_name_is_unique_and_only_one_is_slow() {
    let mut names: Vec<&str> = QT_ENV_RULES.iter().map(|r| r.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), QT_ENV_RULES.len());
    let slow: Vec<&str> = QT_ENV_RULES
        .iter()
        .filter(|r| r.slow)
        .map(|r| r.name)
        .collect();
    assert_eq!(slow, ["QV4_MM_AGGRESSIVE_GC"]);
}

// 13 S135 "next start only": the restarted copy gets this start's Qt switches neither as
// arguments nor in its environment (`process_env::set` reaches the process environment a child
// inherits). Fails on the old code: the restart kept argv as it was and had no env_remove.
#[test]
fn a_restart_keeps_this_starts_qt_switches_out_of_the_new_copy() {
    let argv = args(&[
        "gremlin_platforms.exe",
        "--qt-env",
        "QSG_SAMPLES=4",
        "--qt-env",
        "GREMLIN_QT_GLYPH_CACHE_LOG=1",
        "--enable",
    ]);
    let command = crate::shell::startup::restart_command(
        &argv,
        std::path::Path::new(r"C:\G\gremlin_platforms.exe"),
        None,
    );
    assert_eq!(command.args, ["--enable"]);
    assert_eq!(command.env_remove, ["QSG_SAMPLES"]);
}

// 01 S232, 13 S157: the two test switches are read by this reader, off by default, and take no
// value. Fails on the old code: StartFlags had no `trim_after_close` or `qml_debug_ready`
// (does not compile).
#[test]
fn the_trim_and_debug_ready_switches_are_read_and_off_by_default() {
    let flags = StartFlags::read(&args(&["--trim-after-close", "--qml-debug-ready"]), false);
    assert!(flags.trim_after_close && flags.qml_debug_ready);
    assert!(flags.refused.is_empty(), "{:?}", flags.refused);
    let plain = StartFlags::read(&args(&["--enable"]), false);
    assert!(!plain.trim_after_close && !plain.qml_debug_ready);
    let valued = StartFlags::read(&args(&["--trim-after-close=1"]), false);
    assert!(!valued.trim_after_close);
    assert_eq!(valued.refused, ["--trim-after-close: takes no value"]);
}

// 02 S155: the program passes its QML debug, census and test-home flags on to the Input
// Tester, as the tester's reader takes them; the program's own flags and the tester's own
// `--memory-lines` are not passed. Fails on the old code: there was no `tester_args` (does not
// compile; the tester was started with `--gremlin-dir` only).
#[test]
fn the_tester_gets_the_shared_flags_only() {
    let flags = StartFlags::read(
        &args(&[
            "--qml-debug=inspector",
            "--qml-census",
            "--test-home",
            r"E:\RustBuild\mem\x",
            "--memory-lines",
            "--trim-after-close",
            "--qt-env",
            "QSG_SAMPLES=4",
            "--profile",
            "a.xml",
        ]),
        false,
    );
    let passed = flags.tester_args();
    assert_eq!(
        passed,
        args(&[
            "--qml-debug=inspector",
            "--qml-census",
            "--test-home",
            r"E:\RustBuild\mem\x",
        ])
    );
    let read = gremlin_core::tool_flags::ToolFlags::read(&passed);
    assert_eq!(read.qml_debug, flags.qml_debug);
    assert_eq!(read.test_home, flags.test_home);
    assert!(read.qml_census && !read.memory_lines);
    // Without the flags nothing is passed on (setting 15).
    assert!(StartFlags::read(&args(&["--enable"]), false)
        .tester_args()
        .is_empty());
}

// 01 S241: a restart called off (the unsaved-work question cancelled) leaves nothing for a later
// start. Old code: no `clear_next_start` (fails to compile).
#[test]
fn clearing_the_next_start_leaves_nothing_for_a_later_start() {
    set_next_start(NextStart {
        qml_debug: Some(QmlDebugAsk {
            services: Services::All,
            transport: Transport::Tcp,
        }),
        ..NextStart::default()
    });
    clear_next_start();
    assert_eq!(take_next_start(), None);
}

// To-do 246: the Debug menu's QML Debug Server item and `qml.debug.start` ask one rule before
// anything is ended. Old code: no `restart_refusal` (fails to compile); the menu item ended a
// test copy, whose restart then failed.
#[test]
fn a_restart_is_refused_in_a_test_copy_and_allowed_elsewhere() {
    assert_eq!(restart_refusal("qml.debug.start", false), None);
    let text = restart_refusal("qml.debug.start", true).expect("refused in test mode");
    assert!(
        text.starts_with("qml.debug.start is refused in test mode"),
        "{text}"
    );
}
