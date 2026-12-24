// SPDX-License-Identifier: GPL-3.0-only

//! The help texts, as argparse prints them at 80 columns.
//! `tests/help_vs_python.rs` compares them with output saved from the old CLI.

pub const TOP_HELP: &str = r#"usage: gremlin-ctl [-h] [--json] [--timeout TIMEOUT] COMMAND ...

Reads and controls a running Gremlin-Platforms. This needs Options › General ›
Control › Allow control from other programs turned on.

positional arguments:
  COMMAND
    state            shows the program version, profile, mode, tracing, Health
                     and Screen Saver Mode
    devices          lists your devices, plugged in or not
    run              starts or stops the profile
    profile          loads or saves the profile
    commands         lists the menu command ids and names
    run-command      runs a menu command by its id
    actions          lists the actions of a window
    action           runs one action of a window, with no click
    option           reads or changes an Options setting
    options          lists the Options settings
    trace            turns tracing on or off, or shows it
    log              shows the last lines of the system or trace log
    windows          lists the program's windows
    window           opens, closes, reads or screenshots a window, or acts in it
    program          quits or restarts the program; shows its version or paths
    plugins          lists the plugins
    wait             waits until the program is idle or something is true
    batch            runs a list of calls from a JSON file as one batch
    support          saves the Save Diagnostics zip for a support request
    ping             tells a busy program from a dead one
    call             makes any call by name, with args as a JSON object
    help             shows this help, which lists the commands and what they do

options:
  -h, --help         show this help message and exit
  --json             print raw JSON
  --timeout TIMEOUT  seconds to wait for an answer (default 40)

Exit codes: 0 means done, 1 the call failed or the program stopped answering,
2 the command was typed wrong, 3 the versions don't match, 4 the program isn't
running or control is off.
"#;

pub const HELP_STATE: &str = r#"usage: gremlin-ctl state [-h]

shows the program version, profile, mode, tracing, Health and Screen Saver Mode

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_DEVICES: &str = r#"usage: gremlin-ctl devices [-h]

lists your devices, plugged in or not

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_RUN: &str = r#"usage: gremlin-ctl run [-h] {start,stop}

starts or stops the profile

positional arguments:
  {start,stop}

options:
  -h, --help    show this help message and exit
"#;

pub const HELP_PROFILE: &str = r#"usage: gremlin-ctl profile [-h] [--without-unfinished] [--confirm]
                           {load,save,export} [file]

loads, saves or exports the profile

positional arguments:
  {load,save,export}
  file                  profile file (load) or the copy's full path (export)

options:
  -h, --help            show this help message and exit
  --without-unfinished  save or export without the unfinished boxes (the answer
                        names them); otherwise they make the call busy
  --confirm             save or export although the file had characters that
                        couldn't be read; otherwise the call is refused
"#;

pub const HELP_COMMANDS: &str = r#"usage: gremlin-ctl commands [-h]

lists the menu command ids and names

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_RUN_COMMAND: &str = r#"usage: gremlin-ctl run-command [-h] id

runs a menu command by its id

positional arguments:
  id          a command id from 'gremlin-ctl commands'

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_ACTIONS: &str = r#"usage: gremlin-ctl actions [-h] window [page]

lists the actions of a window

positional arguments:
  window      the window's shown title
  page        show this page first, then list it

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_ACTION: &str = r#"usage: gremlin-ctl action [-h] [--confirm] window id [args]

runs one action of a window, with no click

positional arguments:
  window      the window's shown title
  id          an action id from 'gremlin-ctl actions WINDOW'
  args        the action's arguments, as a JSON object

options:
  -h, --help  show this help message and exit
  --confirm   answer Yes to the question a destructive action asks
"#;

pub const HELP_OPTION: &str = r#"usage: gremlin-ctl option [-h] {get,set} key [value]

reads or changes an Options setting

positional arguments:
  {get,set}
  key         section/group/name
  value       new value for set, as JSON or text

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_OPTIONS: &str = r#"usage: gremlin-ctl options [-h] [{list}]

lists the Options settings

positional arguments:
  {list}

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_TRACE: &str = r#"usage: gremlin-ctl trace [-h] {on,off,status,read} [category]

turns tracing on or off, shows it, or reads its lines

positional arguments:
  {on,off,status,read}
  category              category (on, off) or line number (read)

options:
  -h, --help            show this help message and exit
"#;

pub const HELP_LOG: &str = r#"usage: gremlin-ctl log [-h] [-n LINES] [{system,trace}]

shows the last lines of the system or trace log

positional arguments:
  {system,trace}     which log (default system)

options:
  -h, --help         show this help message and exit
  -n, --lines LINES  lines from the end, 1-2000 (default 50)
"#;

pub const HELP_WINDOWS: &str = r#"usage: gremlin-ctl windows [-h]

lists the program's windows

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_WINDOW: &str = r#"usage: gremlin-ctl window [-h]
                          {open,close,read,screenshot,press,type,key,click,drag,resize,set}
                          target [rest ...]

opens, closes, reads or screenshots a window, or acts in it

positional arguments:
  {open,close,read,screenshot,press,type,key,click,drag,resize,set}
  target                command id (open) or window title
  rest                  screenshot: FILE.png; press: BUTTON; type: FIELD TEXT;
                        read: [details]; key: KEYS [ITEM]; click: AT [BUTTON
                        [COUNT]]; drag: FROM TO; resize: WIDTH HEIGHT; set:
                        ITEM VALUE (AT, FROM, TO: an item or X,Y)

options:
  -h, --help            show this help message and exit
"#;

pub const HELP_PROGRAM: &str = r#"usage: gremlin-ctl program [-h] [--without-unfinished]
                           {exit,restart,version,paths} [{save,discard}]

quits or restarts the program; shows its version or paths

positional arguments:
  {exit,restart,version,paths}
  {save,discard}        exit and restart: save or discard unsaved changes

options:
  -h, --help            show this help message and exit
  --without-unfinished  with save: leave the unfinished boxes out of the save
                        (the answer names them); otherwise they make the call
                        busy
"#;

pub const HELP_PLUGINS: &str = r#"usage: gremlin-ctl plugins [-h] {list}

lists the plugins

positional arguments:
  {list}

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_WAIT: &str = r#"usage: gremlin-ctl wait [-h] {until,idle} [rest ...]

waits until the program is idle or something is true

positional arguments:
  {until,idle}
  rest          until: state FIELD VALUE [SECONDS]; idle: [SECONDS]

options:
  -h, --help    show this help message and exit
"#;

pub const HELP_BATCH: &str = r#"usage: gremlin-ctl batch [-h] file

runs a list of calls from a JSON file as one batch

positional arguments:
  file        a JSON list of {"call": name, "args": {...}}

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_SUPPORT: &str = r#"usage: gremlin-ctl support [-h] {bundle} [name]

saves the Save Diagnostics zip for a support request

positional arguments:
  {bundle}
  name        file name ending .zip (default: the Save Diagnostics name)

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_PING: &str = r#"usage: gremlin-ctl ping [-h] [seconds]

tells a busy program from a dead one

positional arguments:
  seconds     how long to wait for each thread, 0.1-10 (default 2)

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_CALL: &str = r#"usage: gremlin-ctl call [-h] name [args]

makes any call by name, with args as a JSON object

positional arguments:
  name        the call's name, e.g. log
  args        a JSON object, e.g. "{\"lines\": 5}"

options:
  -h, --help  show this help message and exit
"#;

pub const HELP_HELP: &str = r#"usage: gremlin-ctl help [-h] [{get,search}] [rest ...]

shows this help, which lists the commands and what they do

positional arguments:
  {get,search}
  rest          get: TOPIC (a topic id or its title); search: WORDS

options:
  -h, --help    show this help message and exit
"#;

/// (command, its help text), in the parser's order.
pub const SUB_HELP: [(&str, &str); 22] = [
    ("state", HELP_STATE),
    ("devices", HELP_DEVICES),
    ("run", HELP_RUN),
    ("profile", HELP_PROFILE),
    ("commands", HELP_COMMANDS),
    ("run-command", HELP_RUN_COMMAND),
    ("actions", HELP_ACTIONS),
    ("action", HELP_ACTION),
    ("option", HELP_OPTION),
    ("options", HELP_OPTIONS),
    ("trace", HELP_TRACE),
    ("log", HELP_LOG),
    ("windows", HELP_WINDOWS),
    ("window", HELP_WINDOW),
    ("program", HELP_PROGRAM),
    ("plugins", HELP_PLUGINS),
    ("wait", HELP_WAIT),
    ("batch", HELP_BATCH),
    ("support", HELP_SUPPORT),
    ("ping", HELP_PING),
    ("call", HELP_CALL),
    ("help", HELP_HELP),
];
