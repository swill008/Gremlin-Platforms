# Gremlin-Platforms R2

## Introduction

**Getting Help:** If you have issues running Gremlin or questions on how to
make certain things work, the best place to ask for help is in the
`#joystick-gremlin` channel on the [HOTAS Discord](https://discord.gg/hotas).

**Documents:** every document of the program is listed in `claude/README.md`.

Gremlin-Platforms R2 configures joystick-like devices. It is a native Windows program, built on the ideas and the design of Joystick Gremlin, and it works with any device that appears as a joystick to Windows, including devices from different manufacturers and custom devices. It uses the virtual joysticks provided by vJoy to map physical inputs to virtual inputs and to apply transformations such as response curves. It also provides macros, modes, and Python scripting. Python stays inside the program only to run your own Scripts; the program itself is no longer written in Python.

The main features are:

- Works with arbitrary joystick like devices
- User interface for common and some not so common configuration tasks
- Merging of multiple physical devices into a single virtual device
- Axis response curve and dead zone configuration
- Mapping of joystick inputs to keyboard and mouse inputs
- Powerful and flexible macro system
- Arbitrary number of modes with inheritance and customizable mode switching
- Conditional execution of configured actions
- Python scripting support for unlimited customization
- A Device Library that keeps several configurations of every device, lets you switch between them, and copies them from one stick to another
- Sharing a device with someone else as one file, with its images and sounds and nothing that names you
- Editing a device while it isn't plugged in
- Plugins that add support for another program: the first, Elite Dangerous: Commands, lists the game's 441 commands and maps each one to a control on your stick
- Tools for finding a problem: the Live Log Reader with its Trace tab, a check of your install (the doctor), and Save Diagnostics, which gathers the files you choose into one zip after a privacy check. Merged but not built yet (the tour build of 2026-12-23): a Log Files window (Debug › Log Files…) to look at and clear the program's logs, Options › Logs for how much each log keeps, and a Save Diagnostics file tree with a Suggested choice, a description box, a Running now file and a Show Zip File button

Gremlin-Platforms provides a graphical user interface which allows commonly performed tasks, such as input remapping, axis response curve setups, and macro recording to be performed easily. Functionality that is not accessible via the UI can be added through your own Scripts.

## Getting Started

### Installing

Download the Setup file (`Gremlin-Platforms-R2-<version>-Setup.exe`) from the [Releases page](https://github.com/swill008/Gremlin-Platforms/releases) and run it. The Setup installs the program and offers the drivers it works with: vJoy, ViGEmBus and HidHide. A portable zip is on the same page if you prefer not to install. The files are not code-signed, so Windows SmartScreen may warn you the first time you run them.

For an overview of how to use Gremlin, take a look at the [Manual](https://whitemagic.github.io/JoystickGremlin/). It was written for Joystick Gremlin, so some screens look different here.

## Contributing

If you want to contribute by implementing new features or fixing bugs, you will need to build the program yourself. The coding rules are in `AGENTS.md`, and the steps for making a release are in `RELEASING.md`.

### Building from source

You need Windows 10 or 11 and the following:

- **Rust.** The toolchain is pinned in `native/rust-toolchain.toml`, so a [rustup](https://rustup.rs) install fetches the right version the first time you run cargo in `native/`.
- **Qt 6.11.2 (msvc2022_64).** If you do not have it, `python tools/qt_fetch.py` downloads it for you (to `C:\Qt` by default). Point `QMAKE` at its `qmake.exe` (for example `C:\Qt\6.11.2\msvc2022_64\bin\qmake.exe`) and put its `bin` folder on your `PATH` before any Qt build; `--qt-dir` of the packaging script names the same folder.
- **Visual Studio Build Tools** with the C++ workload (the MSVC linker), and **Python 3.13** for the packaging tools.
- **Inno Setup 6**, only if you want to build the Setup file.

Cargo runs from the `native/` folder (the workspace is there, and its output goes to `native/target` unless you set `CARGO_TARGET_DIR`). The packaging script runs the release build of all four programs for you, deploys Qt, adds the Python, data and drivers, and checks the folder it makes:

```powershell
python tools/package_native.py --out dist/gremlin_platforms --pdb-dir dist/pdb
python tools/fetch_drivers.py
installer\build_installer.ps1
```

The last two lines fetch the driver Setups and build the installer, which takes its version from `version.json`. `RELEASING.md` lists every step of a release in order.

### HidHide when run from source

With HidHide control on and the Allow list in use, the program adds its own executable to HidHide's program list so it still sees hidden devices. When you run a build from the build folder, that executable is `gremlin_app.exe` in the build's `release` folder, so it is that file that appears in HidHide's list. The installed `gremlin_platforms.exe` only lets itself through.
