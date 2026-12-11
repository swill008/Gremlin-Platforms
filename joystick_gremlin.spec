# -*- mode: python ; coding: utf-8 -*-

import os

action_plugins_files = []
for root, _, files in os.walk("action_plugins"):
    for fname in files:
        if fname.endswith(".pyc"):
            continue
        action_plugins_files.append((os.path.join(root, fname), root))

datas = [
    ("gfx", "gfx"),
    ("qml", "qml"),
    ("theme", "theme"),
    ("device_db.json", "."),
    ("version.json", "."),
    # Third-party licence notices (dill, spdlog, Qt, ...).
    ("licenses", "licenses"),
    # Release notes for the Updated banner and What's New (01 S183).
    ("release-notes", "release-notes"),
]
datas.extend(action_plugins_files)
binaries = [
    ("vjoy/vJoyInterface.dll", "."),
    ("dill/dill.dll", "."),
    ("dill/dill.dll", "dill"),
    ("vjoy/vJoyInterface.dll", "vjoy"),
    ("vigem/ViGEmClient.dll", "vigem"),
]

hidden_imports = [
    # The Rust UI module (tools/build_ui.py), imported in gremlin/rust_ui.py load().
    "gremlin.gremlin_ui",
    # Device Mapping Editor File > Print (imported where it is used).
    "PySide6.QtPrintSupport",
    "action_plugins",
    "action_plugins.axis_delta",
    "action_plugins.axis_delta.model",
    "action_plugins.axis_sensitivity",
    "action_plugins.axis_sensitivity.model",
    "action_plugins.chain",
    "action_plugins.chain.model",
    "action_plugins.change_mode",
    "action_plugins.change_mode.model",
    "action_plugins.common",
    "action_plugins.condition",
    "action_plugins.condition.model",
    "action_plugins.condition.comparator",
    "action_plugins.condition.condition",
    "action_plugins.description",
    "action_plugins.description.model",
    "action_plugins.double_tap",
    "action_plugins.double_tap.model",
    "action_plugins.dual_axis_deadzone",
    "action_plugins.dual_axis_deadzone.model",
    "action_plugins.hat_buttons",
    "action_plugins.hat_buttons.model",
    "action_plugins.load_profile",
    "action_plugins.load_profile.model",
    "action_plugins.macro",
    "action_plugins.macro.model",
    "action_plugins.map_to_keyboard",
    "action_plugins.map_to_keyboard.model",
    "action_plugins.map_to_logical_device",
    "action_plugins.map_to_logical_device.model",
    "action_plugins.map_to_mouse",
    "action_plugins.map_to_mouse.model",
    "action_plugins.map_to_vjoy",
    "action_plugins.map_to_vjoy.model",
    "action_plugins.map_to_xbox",
    "action_plugins.map_to_xbox.model",
    "action_plugins.merge_axis",
    "action_plugins.merge_axis.model",
    "action_plugins.pause_resume",
    "action_plugins.pause_resume.model",
    "action_plugins.play_sound",
    "action_plugins.play_sound.model",
    "action_plugins.reference",
    "action_plugins.reference.model",
    "action_plugins.response_curve",
    "action_plugins.response_curve.model",
    "action_plugins.root",
    "action_plugins.root.model",
    "action_plugins.run_command",
    "action_plugins.run_command.model",
    "action_plugins.send_osc",
    "action_plugins.send_osc.model",
    "action_plugins.smart_toggle",
    "action_plugins.smart_toggle.model",
    "action_plugins.split_axis",
    "action_plugins.split_axis.model",
    "action_plugins.tempo",
    "action_plugins.tempo.model",
    "action_plugins.text_to_speech",
    "action_plugins.text_to_speech.model",
    "gremlin.ui",
    "gremlin.ui.action_model",
    "gremlin.ui.action_models",
    "gremlin.ui.axis_pair_view",
    "gremlin.ui.backend",
    "gremlin.ui.device",
    "gremlin.ui.option",
    "gremlin.ui.profile",
    "gremlin.ui.script",
    "gremlin.ui.tools",
    "gremlin.ui.type_aliases",
    "gremlin.ui.util",
    "miniaudio",
    "_cffi_backend",
    "pythonosc",
    "pythonosc.osc_server",
    "pythonosc.udp_client",
    "pythonosc.dispatcher",
]

exclude_imports = [
    "pythonwin",
    "pywin",
    "pywin.debugger",
    "pywin.debugger.dbgcon",
    "pywin.dialogs",
]

# Gremlin Input Tester: a second, read-only exe in the same folder, so HidHide
# can list it like a game (D-02-INPUT-TESTER). It shares _internal with the
# main program; only its own small PYZ is extra.
# GREMLIN_TESTER_ONLY=1 (tools/build_input_tester.py) builds just the tester
# into dist/Gremlin Input Tester for running from source.
tester_only = os.environ.get("GREMLIN_TESTER_ONLY") == "1"
tester_name = "Gremlin Input Tester"
tester_datas = [
    # Its window is qml/tester/InputTester.qml; it uses Style.qml and the
    # icon font from gfx, so the whole qml and gfx folders go with it.
    ("qml", "qml"),
    ("gfx", "gfx"),
    # It ships dill.dll, so its licence notices go with it.
    ("licenses", "licenses"),
]
tester_binaries = [
    ("dill/dill.dll", "."),
    ("dill/dill.dll", "dill"),
]
tester_hidden_imports = [
    "dill",
    "gremlin.device_paths",
    "gremlin.input_tester",
    "gremlin.input_tester.compare",
    "gremlin.input_tester.devices",
    "gremlin.input_tester.model",
    "gremlin.input_tester.result",
    "gremlin.input_tester.steam",
    "PySide6.QtQml",
    "PySide6.QtQuick",
]
# Not excluded here: gremlin.config etc. are kept out by the tester's own
# import guard test, so a frozen build never differs from running from source.
tester_excludes = list(exclude_imports)

to_exclude = [
    "opengl32sw.dll",
    "Qt6DataVisualization.dll",
    "Qt6DataVisualizationQml.dll",
    "Qt6Graphs.dll",
    "Qt6Location.dll",
    "Qt6Pdf.dll",
    "Qt6PdfQuick.dll",
    "Qt6Positioning.dll",
    "Qt6PositioningQuick.dll",
    "Qt6Quick3D.dll",
    "Qt6Quick3DAssetImport.dll",
    "Qt6Quick3DAssetUtils.dll",
    "Qt6Quick3DEffects.dll",
    "Qt6Quick3DHelpers.dll",
    "Qt6Quick3DHelpersImpl.dll",
    "Qt6Quick3DParticleEffects.dll",
    "Qt6Quick3DParticles.dll",
    "Qt6Quick3DRuntimeRender.dll",
    "Qt6Quick3DSpatialAudio.dll",
    "Qt6Quick3DUtils.dll",
    "Qt6Quick3DXr.dll",
    "Qt6QuickControls2FluentWinUI3StyleImpl.dll",
    "Qt6QuickControls2Fusion.dll",
    "Qt6QuickControls2FusionStyleImpl.dll",
    "Qt6QuickControls2Imagine.dll",
    "Qt6QuickControls2ImagineStyleImpl.dll",
    "Qt6QuickControls2Material.dll",
    "Qt6QuickControls2MaterialStyleImpl.dll",
    "Qt6QuickControls2WindowsStyleImpl.dll",
    "Qt6QuickTimeline.dll",
    "Qt6QuickTimelineBlendTrees.dll",
    "Qt6QuickVectorImage.dll",
    "Qt6QuickVectorImageGenerator.dll",
    "Qt6RemoteObjects.dll",
    "Qt6RemoteObjectsQml.dll",
    "Qt6Scxml.dll",
    "Qt6ScxmlQml.dll",
    "Qt6Sensors.dll",
    "Qt6SensorsQuick.dll",
    "Qt6ShaderTools.dll",
    "Qt6SpatialAudio.dll",
    "Qt6Sql.dll",
    "Qt6WebChannel.dll",
    "Qt6WebChannelQuick.dll",
    "Qt6WebEngineCore.dll",
    "Qt6WebEngineQuick.dll",
    "Qt6WebEngineQuickDelegatesQml.dll",
    "Qt6WebSockets.dll",
    "Qt6WebView.dll",
    "Qt6WebViewQuick.dll",
    "Qt63DAnimation.dll",
    "Qt63DCore.dll",
    "Qt63DExtras.dll",
    "Qt63DInput.dll",
    "Qt63DLogic.dll",
    "Qt63DQuick.dll",
    "Qt63DQuickAnimation.dll",
    "Qt63DQuickExtras.dll",
    "Qt63DQuickInput.dll",
    "Qt63DQuickLogic.dll",
    "Qt63DQuickRender.dll",
    "Qt63DQuickScene2D.dll",
    "Qt63DQuickScene3D.dll",
    "Qt63DRender.dll",
    "VCRUNTIME140.dll",
    "VCRUNTIME140_1.dll",
    "MSVCP140.dll",
    "MSVCP140_1.dll",
    "MSVCP140_2.dll",
    "MSVCP140_atomic_wait.dll",
    "MSVCP140_codecvt_ids.dll",
    "CONCRT140.dll",
]
directory_excludes = [
    "Pythonwin",
    "PySide6\\translations",
    # QML modules whose Qt libraries are excluded above, so they could not
    # load anyway. test_spec_excludes_unused.py checks nothing imports them.
    "PySide6\\qml\\Qt3D",
    "PySide6\\qml\\QtDataVisualization",
    "PySide6\\qml\\QtGraphs",
    "PySide6\\qml\\QtLocation",
    "PySide6\\qml\\QtPositioning",
    "PySide6\\qml\\QtQuick3D",
    "PySide6\\qml\\QtQuick\\Controls\\FluentWinUI3",
    "PySide6\\qml\\QtQuick\\Controls\\Fusion",
    "PySide6\\qml\\QtQuick\\Controls\\Imagine",
    "PySide6\\qml\\QtQuick\\Controls\\Material",
    "PySide6\\qml\\QtQuick\\Controls\\Windows",
    "PySide6\\qml\\QtQuick\\LocalStorage",
    "PySide6\\qml\\QtQuick\\Pdf",
    "PySide6\\qml\\QtQuick\\Scene2D",
    "PySide6\\qml\\QtQuick\\Scene3D",
    "PySide6\\qml\\QtQuick\\Timeline",
    "PySide6\\qml\\QtQuick\\VectorImage",
    "PySide6\\qml\\QtRemoteObjects",
    "PySide6\\qml\\QtScxml",
    "PySide6\\qml\\QtSensors",
    "PySide6\\qml\\QtWebChannel",
    "PySide6\\qml\\QtWebEngine",
    "PySide6\\qml\\QtWebSockets",
    "PySide6\\qml\\QtWebView",
]



def trim(analysis):
    """Drops the Qt parts and runtimes the program doesn't use."""
    analysis.binaries = [
        (dest, source, kind)
        for (dest, source, kind) in analysis.binaries
        if not any(dest.lower().startswith(d.lower()) for d in directory_excludes)
        and os.path.split(dest)[1] not in to_exclude
    ]
    analysis.datas = [
        (dest, source, kind)
        for (dest, source, kind) in analysis.datas
        if not any(dest.lower().startswith(d.lower()) for d in directory_excludes)
    ]


t = Analysis(
    ["input_tester.py"],
    pathex=[],
    binaries=tester_binaries,
    datas=tester_datas,
    hiddenimports=tester_hidden_imports,
    excludes=tester_excludes,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=["packaging/pyi_rth_native_dlls.py"],
    noarchive=False,
    optimize=0,
)
trim(t)
tester_exe = EXE(
    PYZ(t.pure),
    t.scripts,
    [],
    name=tester_name,
    debug=False,
    bootloader_ignore_signals=False,
    exclude_binaries=True,
    strip=False,
    upx=False,
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon="gfx\\icon.ico",
)

# Gremlin Device Helper: a third exe in the same folder, the only part with
# administrator rights (S25). It disables and enables the devices the
# Screen Saver Mode journal lists. Standard library only, no Qt; it shares
# _internal with the main program and has its own small PYZ. The tester-only
# build (GREMLIN_TESTER_ONLY=1) leaves it out.
helper_name = "Gremlin Device Helper"
helper_hidden_imports = [
    "gremlin.device_helper_protocol",
    "gremlin.pipe_wire",
]
helper_excludes = list(exclude_imports) + ["PySide6", "tkinter"]

# gremlin-ctl: a fourth exe in the same folder, a console command line for
# the control pipe (claude/plans/control-api-contract.md). Standard library
# only, no Qt and nothing from gremlin but the pipe module
# (gremlin/pipe_wire.py, standard library only); it shares _internal and has
# its own small PYZ. The tester-only build leaves it out.
ctl_name = "gremlin-ctl"
ctl_excludes = list(exclude_imports) + ["PySide6", "tkinter"]

if tester_only:
    COLLECT(
        tester_exe,
        t.binaries,
        t.datas,
        strip=False,
        upx=False,
        name=tester_name,
    )
else:
    a = Analysis(
        ["joystick_gremlin.py"],
        pathex=[],
        binaries=binaries,
        datas=datas,
        hiddenimports=hidden_imports,
        excludes=exclude_imports,
        hookspath=[],
        hooksconfig={},
        runtime_hooks=["packaging/pyi_rth_native_dlls.py"],
        noarchive=False,
        optimize=0,
    )
    trim(a)

    exe = EXE(
        PYZ(a.pure),
        a.scripts,
        [],
        name="gremlin_platforms",
        debug=False,
        bootloader_ignore_signals=False,
        exclude_binaries=True,
        strip=False,
        upx=False,
        upx_exclude=["dill.dll", "vJoyInterface.dll"],
        runtime_tmpdir=None,
        console=False,
        disable_windowed_traceback=False,
        argv_emulation=False,
        target_arch=None,
        codesign_identity=None,
        entitlements_file=None,
        icon="gfx\\icon.ico",
    )
    h = Analysis(
        ["gremlin_device_helper.py"],
        pathex=[],
        binaries=[],
        datas=[],
        hiddenimports=helper_hidden_imports,
        excludes=helper_excludes,
        hookspath=[],
        hooksconfig={},
        runtime_hooks=[],
        noarchive=False,
        optimize=0,
    )
    trim(h)
    helper_exe = EXE(
        PYZ(h.pure),
        h.scripts,
        [],
        name=helper_name,
        debug=False,
        bootloader_ignore_signals=False,
        exclude_binaries=True,
        strip=False,
        upx=False,
        runtime_tmpdir=None,
        console=False,
        disable_windowed_traceback=False,
        argv_emulation=False,
        target_arch=None,
        codesign_identity=None,
        entitlements_file=None,
        icon="gfx\\icon.ico",
        # Windows asks for administrator rights each time it starts.
        uac_admin=True,
    )
    c = Analysis(
        ["gremlin_ctl/__main__.py"],
        # The repository root, so "gremlin_ctl" imports as a package.
        pathex=[SPECPATH],
        binaries=[],
        datas=[],
        hiddenimports=[
            "gremlin_ctl",
            "gremlin_ctl.cli",
            "gremlin_ctl.client",
            "gremlin.pipe_wire",
        ],
        excludes=ctl_excludes,
        hookspath=[],
        hooksconfig={},
        runtime_hooks=[],
        noarchive=False,
        optimize=0,
    )
    trim(c)
    ctl_exe = EXE(
        PYZ(c.pure),
        c.scripts,
        [],
        name=ctl_name,
        debug=False,
        bootloader_ignore_signals=False,
        exclude_binaries=True,
        strip=False,
        upx=False,
        runtime_tmpdir=None,
        # A command line: it prints to the console it was started from.
        console=True,
        disable_windowed_traceback=False,
        argv_emulation=False,
        target_arch=None,
        codesign_identity=None,
        entitlements_file=None,
        icon="gfx\\icon.ico",
    )

    # One folder, all four exes: COLLECT keeps one copy of each shared file.
    COLLECT(
        exe,
        a.binaries,
        a.datas,
        tester_exe,
        t.binaries,
        t.datas,
        helper_exe,
        h.binaries,
        h.datas,
        ctl_exe,
        c.binaries,
        c.datas,
        strip=False,
        upx=False,
        upx_exclude=["dill.dll", "vJoyInterface.dll"],
        name="gremlin_platforms",
    )
