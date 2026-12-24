// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: Getting started (incl. general troubleshooting).
// The model page for claude/plans/help-style-guide.md: each topic opens with
// what it's for, then "How to", "What you see" and "Good to know" (empty
// sections left out).

.pragma library

var chapter = { id: "getting-started", title: "Getting started" }

function topics() {
    return [
        {
            id: "getting-started-overview",
            section: "Getting started",
            title: "How Gremlin-Platforms works",
            body: "<p>Gremlin-Platforms sits between your controllers and your games. When you press a button or move a stick, the program passes it on to a virtual joystick or Xbox controller that your game reads. Every input takes the same path:</p>"
                + "<p>Your stick → input module → actions → output module → vJoy or Xbox driver → game</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Input module</b>: each controller has one. It holds the buttons, axes and hats the program can use, and it ignores any input you haven't selected.</li>"
                + "<li><b>Actions</b> live in your profile and say what each input does. They can send it to vJoy or Xbox, press keys, move the mouse, run a macro, change mode, and more.</li>"
                + "<li><b>Output module</b>: each vJoy device has one, and so does the Xbox controller. It's the only part that talks to the driver.</li>"
                + "<li><b>Logical Device</b>: a virtual device inside the program. Actions can send to it, and it has actions of its own.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>vJoy</b> is a virtual joystick that games read like a real stick.</li>"
                + "<li><b>ViGEmBus</b> does the same for an Xbox 360 controller.</li>"
                + "</ul>",
            related: ["getting-started-first-setup", "getting-started-main-window", "logical-device-about", "getting-started-saved-where"]
        },
        {
            id: "getting-started-first-setup",
            section: "Getting started",
            title: "Set up your first profile",
            body: "<p>Follow these steps to get from a plugged-in stick to a running profile that a game can see.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Install <b>vJoy</b>, and <b>ViGEmBus</b> if you want an Xbox controller. Setup offers both, and you can also install them later in <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>.</li>"
                + "<li>On <b>Home</b>, right-click your stick and choose <b>Module › Module Setup…</b>.</li>"
                + "<li>Press each control you'll use, or select it, then choose <b>Save Module</b>.</li>"
                + "<li>Right-click each vJoy device and choose <b>Module › Module Setup…</b> again. Select the outputs you'll use, then choose <b>Save Module</b>.</li>"
                + "<li>Double-click your stick to open <b>Device Bindings</b>.</li>"
                + "<li>Right-click an input and choose <b>Insert</b>, then pick an action such as <b>Map to vJoy</b>.</li>"
                + "<li>To set it up, double-click the row. The <b>Binding Flow Editor</b> opens on that input. Double-click the action's box, change its settings and choose <b>OK</b>.</li>"
                + "<li>Choose <b>File › Save Profile</b> <a href=\"show:menu/File/Save Profile\">Show me ›</a> (<b>Ctrl+S</b>).</li>"
                + "<li>Choose <b>Run</b> <a href=\"show:toolbar/Run\">Show me ›</a> on the toolbar.</li>"
                + "<li>Open the <b>vJoy Viewer</b> <a href=\"open:tools.vjoyViewer\">Open ›</a> to check that your moves arrive.</li>"
                + "<li>If you use Xbox, open the Xbox 360 Controller's <b>Output View</b> <a href=\"open:view.xboxOutput\">Open ›</a> instead.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>You don't need to set up a module for the Xbox controller.</li>"
                + "<li>Module Setup also opens from <b>Tools › Device Setup › Input Module Setup</b> <a href=\"show:menu/Tools/Device Setup/Input Module Setup\">Show me ›</a>. For a vJoy device, use <b>Output Module Setup</b> in the same menu.</li>"
                + "<li><b>Tools › Mapping › Auto Mapping Tool</b> <a href=\"open:tools.autoMappingTool\">Open ›</a> creates the Map to vJoy actions for a whole device at once. See <a href=\"topic:tools-auto-mapping-tool\">Create actions with the Auto Mapping Tool</a>.</li>"
                + "</ul>",
            related: ["getting-started-overview", "getting-started-setup-drivers", "home-devices-input-modules", "device-bindings-actions-add-action", "getting-started-run"]
        },
        {
            id: "getting-started-main-window",
            section: "Getting started",
            title: "The main window",
            body: "<p>The main window is where you do most of your work. It shows one page at a time, such as Home or Device Bindings, under a toolbar and a mode bar.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The title bar shows the program's name and version, then the profile's name, for example \"Gremlin-Platforms R2 X.Y.Z - Flight.xml\".<ul>"
                + "<li>A * before the name means you have unsaved changes.</li>"
                + "<li>A profile you haven't saved yet is called \"Untitled\".</li>"
                + "<li>Other windows show their own name after the program's, for example \"Gremlin-Platforms R2 X.Y.Z - Device Library\".</li>"
                + "</ul></li>"
                + "<li>The toolbar, left to right:<ul>"
                + "<li><b>Home</b> shows your device cards.</li>"
                + "<li><b>Run</b> starts the profile. It reads <b>Stop</b> while the profile runs.</li>"
                + "<li><b>vJoy Viewer</b> opens the viewer, or closes it when it's open.</li>"
                + "<li><b>Input Tester</b> starts the Input Tester, which shows what other programs see through HidHide.</li>"
                + "<li><b>Search</b> finds keys, actions, names and outputs in every profile (see <a href=\"topic:tools-search\">Search your profiles</a>).</li>"
                + "<li><b>Health</b> lists bindings that have a problem. It turns red, with a number, when outputs in the open profile can't be found or a binding has a loop with no Wait box (see <a href=\"topic:tools-health\">Find problems with Health</a>).</li>"
                + "<li><b>Mapping Editor</b> opens a blank Device Mapping Editor.</li>"
                + "<li><b>Flow Editor</b> opens the Binding Flow Editor, where you build bindings as boxes and connections and watch them work (see <a href=\"topic:binding-flow-editor-about\">The Binding Flow Editor</a>).</li>"
                + "<li><b>Device Library</b> shows every device and its configurations.</li>"
                + "<li><b>Logical Device</b> opens the Logical Device's page.</li>"
                + "<li><b>Options</b> holds the program's settings, and under <b>This profile</b> the open profile's settings and scripts.</li>"
                + "</ul></li>"
                + "<li>The mode bar sits under the toolbar on every page. On the left are the <b>Mode</b> box and <b>Manage Modes</b> <a href=\"show:modebar/Manage Modes\">Show me ›</a>. The open page's own controls follow, such as <b>Compact view</b> and <b>Layout</b> on Home.</li>"
                + "<li>The bottom bar shows whether the profile is Running or Stopped, and what your last save wrote.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>In a narrow window the toolbar shows only icons. Point at one to see its name.</li>"
                + "<li>In a narrow window, the page's controls on the mode bar scroll sideways, while Mode and Manage Modes stay where they are.</li>"
                + "<li><b>F1</b> opens Help with the whole book (see <a href=\"topic:getting-started-using-help\">Use Help</a>).</li>"
                + "</ul>",
            related: ["getting-started-run", "modes-mode-box", "getting-started-menus", "home-devices-home"]
        },
        {
            id: "getting-started-install",
            section: "Getting started",
            title: "Install the program",
            body: "<p>Each release on GitHub has two downloads: an installer and a portable copy. Use the installer unless you want to run the program from a folder, because it also sets up the drivers the program needs.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Download Gremlin-Platforms-R2-X.Y.Z-Setup.exe from the release page on GitHub and run it.</li>"
                + "<li>Choose a folder. Setup suggests %LOCALAPPDATA%\\Programs\\Gremlin-Platforms, but any folder you can write to works.</li>"
                + "<li>On the <b>Drivers</b> page, choose the drivers and vJoy devices you want (see <a href=\"topic:getting-started-setup-drivers\">Setup's Drivers page</a>).</li>"
                + "<li>Finish setup. Its last page lists each driver's result.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The program installs for your Windows user only, so it doesn't need administrator rights. Only the drivers do.</li>"
                + "<li>Setup adds a Start menu entry, an optional desktop shortcut, and an uninstaller in the Apps page of Windows Settings.</li>"
                + "<li>The program folder holds gremlin_platforms.exe (the program), Gremlin Input Tester.exe (the <b>Input Tester</b>) and Gremlin Device Helper.exe. The helper is a small program that does the work that needs administrator rights, such as installing drivers. A licenses folder holds the license notices of the parts made by other people.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The portable copy is Gremlin-Platforms-R2-X.Y.Z.zip. Unzip it anywhere outside Program Files and run gremlin_platforms.exe.</li>"
                + "<li>The Input Tester shows what other programs see through HidHide. Open it from the toolbar or from <b>Tools › Viewers › Input Tester…</b>, because it has no Start menu entry.</li>"
                + "<li>An update replaces the programs and the license notices. Uninstalling removes Gremlin-Platforms but leaves vJoy, ViGEmBus, HidHide and the Microsoft Visual C++ Runtime installed. Neither one touches your profiles, modules or settings, which stay in your Gremlin Platforms folder.</li>"
                + "</ul>",
            related: ["getting-started-setup-drivers", "getting-started-check-updates", "getting-started-saved-where", "tools-drivers"]
        },
        {
            id: "getting-started-setup-drivers",
            section: "Getting started",
            title: "Setup's Drivers page",
            body: "<p>After you choose a folder, setup shows a <b>Drivers</b> page. Use it to install or update the drivers the program needs and to set up your vJoy devices.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Check the driver rows. Setup selects missing drivers for you, and you can select an older one to update it.</li>"
                + "<li>Under <b>vJoy devices</b>, choose a <b>Preset</b> or change the device rows. To add a device, choose <b>+ Add device</b> in the list's last row.</li>"
                + "<li>Choose <b>Next</b>. Windows asks for administrator permission once for all the selected drivers.</li>"
                + "<li>When setup ends, read each driver's result. If a driver needs Windows to restart, setup offers to do it.</li>"
                + "<li>Then, in the program, set up each new vJoy device's output module. The program sends only the outputs you select there to vJoy. See <a href=\"topic:home-devices-vjoy-output\">Set up a vJoy output module</a>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The first row is <b>Microsoft Visual C++ Runtime</b>, with its version or <b>not installed</b>. The program needs it, so setup installs it whenever it's missing.</li>"
                + "<li>Select <b>Check and download an updated Visual C++ Runtime</b> to get Microsoft's newest copy. Setup uses it only when it's newer and signed by Microsoft.</li>"
                + "<li><b>vJoy</b>, <b>ViGEmBus</b> and <b>HidHide</b> each have a row, showing the installed version, <b>not installed</b>, or <b>update available</b>: <i>old</i> → <i>new</i>. A driver that's up to date has no box.</li>"
                + "<li>Under <b>vJoy devices</b> you'll see a <b>Preset</b> box and one row per device, ending with <b>+ Add device</b>. Setup has no <b>Devices</b> number box, unlike <b>Tools › Drivers</b>. The presets, rows and buttons are explained in <a href=\"topic:tools-drivers-vjoy-devices\">Set up vJoy devices</a>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>While vJoy is installed, at least one device always stays. Your current vJoy devices stay as they are unless you edit them, and removing a row deletes that device.</li>"
                + "<li>While the devices change, running games lose them until the game restarts. Close your games first.</li>"
                + "<li>Updating vJoy can lose devices made with older vJoy tools. Setup notes them first and offers to repair any it lost. See <a href=\"topic:tools-drivers-vjoy-update\">Keep your vJoy devices through a vJoy update</a>.</li>"
                + "<li>Updating HidHide needs two restarts of Windows. Setup removes the old version and asks for the first restart. The program installs the new version at its next start and asks for the second.</li>"
                + "<li>Your devices aren't hidden between the two HidHide restarts.</li>"
                + "<li>Setup checks every driver before running it. For vJoy and HidHide, it also looks for a newer version on that driver's own GitHub page.</li>"
                + "<li>The Visual C++ Runtime has its own administrator prompt, before the drivers' one. Only setup installs or updates it.</li>"
                + "<li>If a driver step fails, the program itself still installs.</li>"
                + "<li><b>Tools › Drivers</b> has the same driver and device rows (see <a href=\"topic:tools-drivers\">Install and update the drivers (Drivers)</a>).</li>"
                + "</ul>"
                + "<p>You can change all of this later in <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>.</p>",
            related: ["getting-started-install", "tools-drivers", "tools-drivers-vjoy-devices", "tools-drivers-vjoy-update", "home-devices-vjoy-output", "tools-hidhide"]
        },
        {
            id: "getting-started-check-updates",
            section: "Getting started",
            title: "Check for updates",
            body: "<p>You don't have to watch GitHub for new versions: the program can tell you about one and install it for you.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Help › Check for Updates</b> <a href=\"show:menu/Help/Check for Updates\">Show me ›</a>. The program asks GitHub for the latest release and shows what's new in it.</li>"
                + "<li>If you installed the program with setup, choose <b>Update Now</b>. The program downloads and checks the installer, then closes (it asks about unsaved changes first), installs the update and starts the new version.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>You see the New, Changed and Fixed notes. If you skipped versions, each version's notes follow, newest first, under \"What's new in &lt;version&gt;\".</li>"
                + "<li><b>Full release notes on GitHub</b> opens the release page.</li>"
                + "<li><b>Skip This Version</b> stops the program offering that version.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>If the notes can't be loaded, the window shows \"Release notes unavailable.\" Updating still works.</li>"
                + "<li>Closing the window during a download cancels it and deletes the part already downloaded.</li>"
                + "<li>If an update didn't finish, the program says so the next time it starts, with setup's log and <b>Try Again</b>. It also puts your previous version back.</li>"
                + "<li>After an update, a bar under the toolbar shows <b>Updated to &lt;version&gt;</b> once. Its <b>What's New</b> button opens the What's New window with the versions the update brought unfolded (see <a href=\"topic:getting-started-whats-new\">See what changed in each version</a>).</li>"
                + "<li>If you'd rather not see that bar, turn off <b>Show What's New after an update</b> <a href=\"show:option/Show What's New after an update\">Show me ›</a> in <b>Options</b>. It's on by default. The change takes effect the next time the program starts.</li>"
                + "<li><b>Update Now</b> shows no Drivers page and never changes a driver. To change drivers, run setup yourself or use <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>.</li>"
                + "<li>With <b>Check for updates</b> <a href=\"show:option/Check for updates\">Show me ›</a> on in <b>Options</b> (on by default), the program also checks at start-up. It tells you only when there's a newer version.</li>"
                + "<li>A portable copy, or one run from source, only points you to the release page.</li>"
                + "</ul>",
            related: ["getting-started-install", "getting-started-whats-new", "options-profile-options", "tools-drivers"]
        },
        {
            id: "getting-started-whats-new",
            section: "Getting started",
            title: "See what changed in each version",
            body: "<p>Open <b>Help › What's New…</b> <a href=\"show:menu/Help/What's New…\">Show me ›</a> any time to see what changed in each version.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The window lists every version of Gremlin-Platforms with its release date, newest first, ten at a time. Press <b>Show more</b> for older ones, and click a version to open or close its notes.</li>"
                + "<li>The newest version carries the <b>Latest version</b> tag, and the one you're running carries <b>Installed</b>.</li>"
                + "<li>When an update check has found a newer version, its notes appear at the top of the window with a <b>Get Update…</b> button. That button opens the Update window for it.</li>"
                + "<li>The <b>Check for Updates</b> button at the top of the window does the same as <b>Help › Check for Updates</b>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The notes come with the program, so the window works offline.</li>"
                + "</ul>",
            related: ["getting-started-check-updates", "getting-started-install"]
        },
        {
            id: "getting-started-run",
            section: "Getting started",
            title: "Run and stop the profile",
            body: "<p>Run the profile when you want your actions to work. It sends them to vJoy, Xbox and the Logical Device. While the profile is stopped, you can edit it but nothing is sent.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Run</b> <a href=\"show:toolbar/Run\">Show me ›</a> on the toolbar. The button then reads <b>Stop</b> and uses the accent color.</li>"
                + "<li>Move any throttle, pedal or slider that rests away from the middle. The program only learns an axis's position once it moves.</li>"
                + "<li>To stop, choose <b>Stop</b>. It stops straight away and doesn't ask you to confirm.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The <b>Status</b> in the bottom bar reads Running or Stopped. While the profile is paused, a yellow Paused tag appears beside Running. The status adds \"unsaved changes\" when the running profile has some.</li>"
                + "<li>While the profile is starting, the status reads <b>Starting</b>.</li>"
                + "<li>The <b>Mode</b> box on the mode bar picks the mode that runs (see <a href=\"topic:modes-mode-box\">Choose the mode you edit and run</a>).</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>If an action editor has unsaved changes, <b>Run</b> asks what to do first: <b>Save</b>, <b>Discard</b> or <b>Cancel</b>. Run always uses the saved profile.</li>"
                + "<li>Until an axis moves, the program treats it as centered.</li>"
                + "<li>If starting the profile fails partway, the program stops by itself and shows one error. The status then reads Stopped.</li>"
                + "<li>While the profile runs, the action editors are locked (the note reads \"The profile is running.\").</li>"
                + "<li>The profile runs from a copy made when you press <b>Run</b>, so you can't edit the profile while it runs. You can still switch modes, and <b>Stop</b> lets you edit again.</li>"
                + "<li>Your controls keep working even if the window is busy or frozen. Only what the window shows waits.</li>"
                + "<li>Running doesn't hide controllers from games. To hide them, use <b>HidHide</b> <a href=\"open:tools.hidhide\">Open ›</a>.</li>"
                + "<li>While the profile runs, <b>Device change behavior</b> <a href=\"show:option/Device change behavior\">Show me ›</a> in <b>Options</b> decides what happens when you plug in or remove a controller. The choices are Stop, Ignore and Reload.</li>"
                + "<li>When that setting stops the run, a notice names the device, for example \"Profile stopped: Left stick was unplugged.\" or \"was plugged in.\" Ignore and Reload show no notice.</li>"
                + "</ul>",
            related: ["getting-started-what-stop-releases", "modes-mode-box", "tools-hidhide", "getting-started-nothing-reaches-vjoy"]
        },
        {
            id: "getting-started-what-stop-releases",
            section: "Getting started",
            title: "What Stop lets go of",
            body: "<p>When you stop the profile or close the program, everything the profile was doing ends, so no key, button or axis stays stuck.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The program releases keys held by Map to Keyboard, a macro or a script, starting with the last one pressed.</li>"
                + "<li>It releases mouse buttons that are still held, and mouse motion stops.</li>"
                + "<li>Macros end at their next step, and a Pause step ends at once.</li>"
                + "<li>Sounds and speech stop, and nothing waiting to play is played.</li>"
                + "<li>Tempo, Double Tap and Smart Toggle don't act after you stop.</li>"
                + "<li>Each vJoy device is left at rest: every button up, every hat centered, every axis centered.</li>"
                + "<li>The program unplugs each virtual Xbox pad.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul><li>The next time you start the profile it starts clean, and nothing from the last time it ran carries over.</li></ul>",
            related: ["getting-started-run", "device-bindings-actions-macro", "device-bindings-actions-play-sound"]
        },
        {
            id: "getting-started-menus",
            section: "Getting started",
            title: "Menus, keys and the Command Palette",
            body: "<p>Menus, lists and boxes work the same way everywhere, so once you know these keys you can use them on any page.</p>"
                + "<h4>What you see</h4>"
                + "<table>"
                + "<tr><th>Key</th><th>What it does</th></tr>"
                + "<tr><td><b>Up</b>, <b>Down</b></td><td>Moves through a menu or list.</td></tr>"
                + "<tr><td><b>Right</b>, <b>Left</b></td><td>Opens or closes a menu section, or steps through a row of choices.</td></tr>"
                + "<tr><td><b>Enter</b></td><td>Runs the menu item or picks the list entry.</td></tr>"
                + "<tr><td><b>Esc</b></td><td>Closes a menu or leaves a text box (what you typed stays). It also closes Options, Help, About, Check for Updates, Device Information, HidHide and the Device Library.</td></tr>"
                + "<tr><td><b>Ctrl+F</b></td><td>Goes to the search box. In the box, Esc clears it and leaves it.</td></tr>"
                + "<tr><td><b>F2</b></td><td>Renames the item. The whole name is selected. Enter or a click elsewhere saves the new name, and Esc keeps the old one.</td></tr>"
                + "<tr><td><b>Ctrl+K</b></td><td>Opens the <b>Command Palette</b>.</td></tr>"
                + "<tr><td><b>Ctrl+N</b>, <b>Ctrl+O</b></td><td>Starts a new profile or loads one.</td></tr>"
                + "<tr><td><b>Ctrl+S</b>, <b>Ctrl+Shift+S</b></td><td>Saves the profile, or saves it under a new name.</td></tr>"
                + "<tr><td><b>F1</b></td><td>Opens Help.</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Menus show only what you can use right now. For example, <b>View › Home</b> isn't listed while you're on Home.</li>"
                + "<li>Occasionally an item is grayed out. Point at it to see why.</li>"
                + "<li>A right-click menu starts with the name of what you clicked and its most-used commands. Sections (▸) follow, and they open one at a time.</li>"
                + "<li>The section you opened last opens again next time. Some right-click menus show <b>Undo</b> and <b>Redo</b> beside the name.</li>"
                + "<li>Before anything is deleted, removed or cleared, the program asks and names what will go. It also says whether you can restore it from <b>Tools › History</b>.</li>"
                + "<li>In that question, <b>Cancel</b> is the default, so Enter and Esc both cancel. Only a click on the red button, such as <b>Delete Device</b>, goes ahead.</li>"
                + "<li>Search boxes work the same way everywhere. See <a href=\"topic:getting-started-search-boxes\">Filter lists with search boxes and tags</a>.</li>"
                + "<li>The Command Palette (also <b>View › Command Palette…</b> <a href=\"show:menu/View/Command Palette\">Show me ›</a>) lists every menu command you can use right now, with its shortcut. Type part of a name and press <b>Enter</b>.</li>"
                + "<li>A file or folder chooser opens in the folder you last used for that kind of file, even after a restart.</li>"
                + "<li>Windows that listen to your stick, such as Module Setup, ignore <b>Esc</b>, because a stick button can send it. To close one, click away.</li>"
                + "</ul>",
            related: ["getting-started-main-window", "getting-started-search-boxes", "getting-started-using-help", "home-devices-card-menu"]
        },
        {
            id: "getting-started-search-boxes",
            section: "Getting started",
            title: "Filter lists with search boxes and tags",
            body: "<p>Every search box in the program works the same way, so you only learn it once. You'll find them in Help, History, Options, the Search window and the Live Log Reader. They're also in Keyboard Shortcuts, the Logical Device page (and its Assign Hardware list), the control pages, Layers, Chips and the Device Library.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Type in the box to filter the list. The line under the box says \"N found\" or \"Nothing matches\" (in Help, \"N topics match\").</li>"
                + "<li>To clear the box, press <b>Esc</b>, double-click it or select the <b>×</b> at the right. This clears the text and every tag.</li>"
                + "<li>To keep several search words at once, select <b>Tag</b> at the start of the box. Then press <b>Enter</b> to turn what you typed into a tag with its own <b>×</b>.</li>"
                + "<li>To turn a tag back into text, click it.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The <b>Tag</b> checkbox is clear at first, and each window remembers its own. Turning it off turns the tags back into plain text.</li>"
                + "<li>With <b>Tag</b> on, <b>Enter</b> with nothing new typed does what it did before (open, next match).</li>"
                + "<li>A tag matches exactly what it says. Text you're still typing matches as loosely as before.</li>"
                + "<li>Layers and Chips have no <b>Tag</b> checkbox and no tags. Only the <b>×</b> and a double-click clear them.</li>"
                + "<li>Dropdown lists of 10 or more entries have a search box. Type part of a name, then pick with Up, Down and Enter.</li>"
                + "</ul>",
            related: ["getting-started-menus", "getting-started-using-help", "tools-search"]
        },
        {
            id: "getting-started-profiles",
            section: "Getting started",
            title: "Work with profiles",
            body: "<p>A profile is your whole setup: the modes, the actions on every input, the profile settings and the list of scripts. Save it so you can use it again.</p>"
                + "<h4>How to</h4>"
                + "<ul>"
                + "<li>To start a new profile, choose <b>File › New Profile</b> <a href=\"show:menu/File/New Profile\">Show me ›</a> (<b>Ctrl+N</b>). It's called \"Untitled\" and has one mode, \"Default\".</li>"
                + "<li>To open one, choose <b>File › Load Profile…</b> <a href=\"show:menu/File/Load Profile\">Show me ›</a> (<b>Ctrl+O</b>), or pick it from <b>File › Recent</b> (the last 5).</li>"
                + "<li>To save, choose <b>File › Save Profile</b> <a href=\"show:menu/File/Save Profile\">Show me ›</a> (<b>Ctrl+S</b>). The first time you save a new profile, <b>File › Save Profile As…</b> <a href=\"show:menu/File/Save Profile As\">Show me ›</a> (<b>Ctrl+Shift+S</b>) opens.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The chooser opens in the folder you last used for a profile, or the profiles folder the first time.</li>"
                + "<li>If you have unsaved changes, <b>New</b>, <b>Load</b>, <b>Recent</b> and closing the program ask whether to <b>Save</b>, <b>Discard</b> or <b>Cancel</b>.</li>"
                + "<li>An open Appearance panel with changes asks about those first.</li>"
                + "<li>A save that would leave out unfinished actions asks first (see <a href=\"topic:device-bindings-actions-safety-net\">Unfinished actions and recovery copies</a>).</li>"
                + "<li>While you have unsaved changes, the program keeps a recovery copy about every minute. Saving, discarding or closing normally removes it.</li>"
                + "<li>If the program closes unexpectedly, opening the profile again offers your changes back (\"Unsaved Edits Found\"), with <b>Restore</b>, <b>Discard</b> and <b>Not now</b>. A profile you never saved is offered at the next start.</li>"
                + "<li>If a profile won't load because it's damaged or from an unknown version, the program tells you why and keeps the current profile open.</li>"
                + "<li>If a damaged profile can be repaired, it opens with one message saying what was repaired. The file changes only when you save.</li>"
                + "<li>If a Recent file won't open, you can choose <b>Forget It</b> or <b>Keep</b>. <b>Forget It</b> removes it from Recent and the start-up list but doesn't delete the file, and <b>Keep</b> leaves it there.</li>"
                + "<li>With <b>Load profiles automatically</b> <a href=\"show:option/Load profiles automatically\">Show me ›</a> on in <b>Options</b>, the profile you chose for a program runs when that program comes to the front. See <a href=\"topic:options-profile-auto-load\">Load a profile automatically for a game</a>.</li>"
                + "</ul>",
            related: ["getting-started-start-up", "getting-started-saved-where", "options-profile-options", "modes-modes"]
        },
        {
            id: "getting-started-start-up",
            section: "Getting started",
            title: "What opens when the program starts",
            body: "<p>When the program starts, it opens the profile you used last, so you can carry on where you stopped. It can also start by itself when you sign in to Windows.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>A profile given on the command line comes first (see <a href=\"topic:getting-started-command-line\">Start the program from a command line</a>).</li>"
                + "<li>If the last profile won't open, the program opens a new, empty profile and tells you why. You can then choose:<ul>"
                + "<li><b>Forget It</b> removes that profile from the start-up and <b>Recent</b> lists. The file itself stays.</li>"
                + "<li><b>Keep</b> tries it again next time.</li>"
                + "</ul></li>"
                + "<li>If the program closed unexpectedly with unsaved changes, opening the profile offers them back (\"Unsaved Edits Found\"; see <a href=\"topic:device-bindings-actions-safety-net\">Unfinished actions and recovery copies</a>).</li>"
                + "<li>With <b>Start Gremlin-Platforms when Windows starts</b> on in <b>Options</b>, the program starts minimized when you sign in to Windows. It doesn't start the profile.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The tray menu's <b>Start with Windows</b> is the same setting, so the two always agree. It's off at first.</li>"
                + "<li>With <b>Minimize to tray</b> <a href=\"show:option/Minimize to tray\">Show me ›</a> on, the program starts in the tray instead.</li>"
                + "<li>If Windows' own Startup Apps list has the program switched off, both show it cleared with the note <b>Turned off in Windows' Startup Apps</b>. Selecting it then opens that Windows page.</li>"
                + "<li>Some messages appear only once, after the main window is up: the update check, a \"Settings Reset\" notice, and \"vJoy is not installed or not running\".</li>"
                + "<li>If the program can't read an entry in the Logical Device or OSC files, it skips that entry and loads the rest. A note titled <b>Logical Device</b> or <b>OSC</b> names it. The skipped entry stays in the file when you save, so nothing is lost.</li>"
                + "</ul>",
            related: ["getting-started-profiles", "getting-started-command-line", "options-profile-tray", "getting-started-wont-start"]
        },
        {
            id: "getting-started-command-line",
            section: "Getting started",
            title: "Start the program from a command line",
            body: "<p>You can start the program from a shortcut or a script. Tell it which profile to open, whether to run it, and whether to start out of sight. For example:</p>"
                + "<p><code>gremlin_platforms.exe --profile \"My flight.xml\" --enable --start-minimized</code></p>"
                + "<h4>What you see</h4>"
                + "<table>"
                + "<tr><th>Option</th><th>What it does</th></tr>"
                + "<tr><td><code>--profile &lt;file&gt;</code></td><td>Opens that profile.</td></tr>"
                + "<tr><td><code>--enable</code></td><td>Runs the profile once it loads.</td></tr>"
                + "<tr><td><code>--start-minimized</code></td><td>Starts minimized, or in the tray when <b>Minimize to tray</b> <a href=\"show:option/Minimize to tray\">Show me ›</a> is on.</td></tr>"
                + "</table>"
                + "<h4>For finding memory problems</h4>"
                + "<p>These options are for testing. The program doesn't remember them, so the next start is normal.</p>"
                + "<table>"
                + "<tr><th>Option</th><th>What it does</th></tr>"
                + "<tr><td><code>--qml-debug</code>, <code>--qml-debug=profiler</code></td><td>Starts Qt's QML debug server with all its services, or only the ones you name. It listens on this PC only, and the program says so in a warning in the Live Log while it's on.</td></tr>"
                + "<tr><td><code>--qml-debug-ready</code></td><td>Gets the QML debug server ready. You can then turn it on without a restart, by <b>Debug › QML Debug Server</b> or by the call <code>qml.debug.start</code> with <code>now</code> set. It is off until you ask.</td></tr>"
                + "<tr><td><code>--qml-census</code></td><td>Counts QML objects from the start. Without it, counting starts when you select <b>QML objects</b> on the Trace tab.</td></tr>"
                + "<tr><td><code>--trim-after-close</code></td><td>After the memory release that follows a tool window's close, asks Windows to move the program's unused memory out of RAM. This lowers memory in RAM, not private memory. A window you open right after may take a moment longer.</td></tr>"
                + "<tr><td><code>--qt-env NAME=VALUE</code></td><td>Sets one of Qt's graphics settings for this start. The program accepts only a checked list of names and refuses any other.</td></tr>"
                + "<tr><td><code>--release-hidden-graphics</code></td><td>A tool window you close gives its graphics memory back, and builds it again when you open it.</td></tr>"
                + "<tr><td><code>--shared-graphics-device</code></td><td>Every window draws through one shared graphics device. This one is an experiment.</td></tr>"
                + "<tr><td><code>--test-home &lt;folder&gt;</code></td><td>Starts a test copy that keeps everything in that folder, stays offline and draws off-screen. Add <code>--test-screen &lt;name&gt;</code> to show its windows on a screen.</td></tr>"
                + "<tr><td><code>--memory-lines</code></td><td>For the Input Tester only. It writes the process and window memory lines to tester.log at each window it opens and closes. It needs <code>--gremlin-dir</code>.</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A relative path (one with no drive letter) starts from the folder you started the program in.</li>"
                + "<li>If the file doesn't exist, the program says \"Profile not found.\" and opens the last profile instead, or a new one if there isn't a last one.</li>"
                + "<li>Without <code>--profile</code>, the program opens the profile you used last (see <a href=\"topic:getting-started-start-up\">What opens when the program starts</a>).</li>"
                + "<li>In a shortcut, type the options after the program's path in the <b>Target</b> box.</li>"
                + "<li>The Input Tester takes <code>--qml-debug</code>, <code>--qml-census</code> and <code>--test-home</code> too. The program passes them on when it starts the tester. <code>--test-home</code> gives the tester that folder only. It has no test mode.</li>"
                + "<li><b>Debug › QML Debug Server</b> turns the QML debug server on or off from the menu. Selecting it restarts the program with the server on, and asks the same question about unsaved work as a restart does. Clearing it restarts without the server.</li>"
                + "<li>While the server is on, the main window shows a gold line, <b>QML debug server on</b>, at the right end of its status bar.</li>"
                + "</ul>",
            related: ["getting-started-start-up", "getting-started-run", "options-profile-tray", "getting-started-control"]
        },
        {
            id: "getting-started-control",
            section: "Getting started",
            title: "Control the program from other programs",
            body: "<p>Use <b>gremlin-ctl</b> to read and control Gremlin-Platforms from a command prompt or a script while it runs. It's a small command line program, and scripts and other programs on this PC can use it too.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>General</b>.</li>"
                + "<li>Under <b>Control</b>, turn on <b>Allow control from other programs</b> <a href=\"show:option/Allow control from other programs\">Show me ›</a>.</li>"
                + "<li>Open a command prompt in the program's folder, where <code>gremlin-ctl.exe</code> sits next to <code>gremlin_platforms.exe</code>.</li>"
                + "<li>Type a command, such as <code>gremlin-ctl state</code>, and press Enter.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<table>"
                + "<tr><th>Command</th><th>What it does</th></tr>"
                + "<tr><td><code>gremlin-ctl state</code></td><td>Shows the version, the profile, the mode, tracing, the Health count and Screen Saver Mode.</td></tr>"
                + "<tr><td><code>gremlin-ctl devices</code></td><td>Lists the devices and whether each is plugged in.</td></tr>"
                + "<tr><td><code>gremlin-ctl run start</code>, <code>gremlin-ctl run stop</code></td><td>Runs or stops the profile.</td></tr>"
                + "<tr><td><code>gremlin-ctl profile load \"C:\\Profiles\\My flight.xml\"</code>, <code>gremlin-ctl profile save</code></td><td>Opens a profile, or saves the open one. If you give a file name without its folder, the program looks in the folder you typed the command in.</td></tr>"
                + "<tr><td><code>gremlin-ctl commands</code></td><td>Lists the menu commands, each with its id.</td></tr>"
                + "<tr><td><code>gremlin-ctl run-command tools.history</code></td><td>Runs a menu command by its id, here <b>Tools › History</b>.</td></tr>"
                + "<tr><td><code>gremlin-ctl actions History</code></td><td>Lists what a window's buttons and menu items do. Each action shows its id, its settings, and whether it can run now. A closed window opens first.</td></tr>"
                + "<tr><td><code>gremlin-ctl action History history.refresh</code></td><td>Runs one of those actions by its id, with no click. For an action on a list row, add the row as JSON, such as <code>'{\"row\": \"Button 5\"}'</code>.</td></tr>"
                + "<tr><td><code>gremlin-ctl action WINDOW ID --confirm</code></td><td>Answers Yes to the question a deleting action asks. Without <code>--confirm</code>, the program shows the question and the action waits for you.</td></tr>"
                + "<tr><td><code>gremlin-ctl options</code></td><td>Lists the Options settings.</td></tr>"
                + "<tr><td><code>gremlin-ctl option get global/vjoy/keep-alive</code>, <code>gremlin-ctl option set global/vjoy/keep-alive true</code></td><td>Reads or changes one setting.</td></tr>"
                + "<tr><td><code>gremlin-ctl trace on</code>, <code>gremlin-ctl trace off</code>, <code>gremlin-ctl trace status</code></td><td>Turns tracing on or off, or shows it.</td></tr>"
                + "<tr><td><code>gremlin-ctl log system -n 20</code>, <code>gremlin-ctl log trace</code></td><td>Shows the last lines of the system log or the trace.</td></tr>"
                + "<tr><td><code>gremlin-ctl windows</code></td><td>Lists the program's windows by their titles.</td></tr>"
                + "<tr><td><code>gremlin-ctl window open tools.history</code>, <code>gremlin-ctl window close History</code></td><td>Opens a window by its menu command id, or closes it by its title. The program refuses a command that opens no window, such as a page of the main window. Use <code>gremlin-ctl run-command</code> for it.</td></tr>"
                + "<tr><td><code>gremlin-ctl window read History</code></td><td>Lists the text, buttons and fields a window shows.</td></tr>"
                + "<tr><td><code>gremlin-ctl window screenshot History C:\\shots\\history.png</code></td><td>Saves an image of that window only.</td></tr>"
                + "<tr><td><code>gremlin-ctl window press History historyRefresh</code>, <code>gremlin-ctl window type Search searchBox gear</code></td><td>Presses a button, or types into a field, by the name <code>gremlin-ctl window read</code> lists for it, or by its text.</td></tr>"
                + "<tr><td><code>gremlin-ctl window read History details</code></td><td>Also gives each item's place, size, color, focus, selection, tool tip and value, the open menu it's in, and named items such as list rows.</td></tr>"
                + "<tr><td><code>gremlin-ctl window key History \"Ctrl+F Esc\"</code></td><td>Presses keys in that window only, as your keyboard would. Name keys such as <code>Enter</code>, <code>Esc</code>, <code>Tab</code>, <code>F2</code> or <code>a</code>, with <code>Ctrl+</code>, <code>Shift+</code> or <code>Alt+</code> in front. Add an item's name after the keys to give it focus first.</td></tr>"
                + "<tr><td><code>gremlin-ctl window click History historyEntry:3</code>, <code>gremlin-ctl window click History 120,40 right</code></td><td>Clicks an item, or a point you give as X,Y in the window. It clicks inside the program only. Add <code>right</code> or <code>middle</code> for another button, and <code>2</code> for a double click.</td></tr>"
                + "<tr><td><code>gremlin-ctl window drag \"Response Curve\" 40,200 160,80</code></td><td>Drags from one item or point to another.</td></tr>"
                + "<tr><td><code>gremlin-ctl window resize Options 900 700</code></td><td>Resizes a window. Its smallest and largest sizes still apply.</td></tr>"
                + "<tr><td><code>gremlin-ctl window set WINDOW NAME VALUE</code></td><td>Sets a drop-down list (to an entry's text or number), number box, slider or tab, as if you picked it. Give it the name that <code>window read WINDOW details</code> lists for it.</td></tr>"
                + "<tr><td><code>gremlin-ctl program version</code>, <code>gremlin-ctl program paths</code></td><td>Shows the program's version, or where its files are.</td></tr>"
                + "<tr><td><code>gremlin-ctl program exit</code>, <code>gremlin-ctl program restart</code></td><td>Closes the program, or closes it and starts it again. If the open profile or a window has changes that are not saved, the program says so and stays open. Add <code>save</code> to save the profile first, or <code>discard</code> to close without saving.</td></tr>"
                + "<tr><td><code>gremlin-ctl plugins list</code></td><td>Lists the plugins and whether each is turned on.</td></tr>"
                + "<tr><td><code>gremlin-ctl wait idle</code>, <code>gremlin-ctl wait until state run running 20</code></td><td>Waits until the program is idle, or until a field of <code>state</code> has the value you give, for up to the seconds you give.</td></tr>"
                + "<tr><td><code>gremlin-ctl batch calls.json</code></td><td>Runs the calls in a JSON file one after another on one connection. The file is a list of <code>{\"call\": ..., \"args\": ...}</code>, or an object with <code>calls</code> and <code>stop_on_error</code>. A file that can't be read or isn't a list ends with 2, and a call that fails ends with 1.</td></tr>"
                + "<tr><td><code>gremlin-ctl trace read</code>, <code>gremlin-ctl trace read 120</code></td><td>Shows the lines of the Trace tab, or only those after the line number you give.</td></tr>"
                + "<tr><td><code>gremlin-ctl support bundle</code>, <code>gremlin-ctl support bundle my-report.zip</code></td><td>Saves the same diagnostics zip as <b>Save Diagnostics</b>, in the program's <code>diagnostics</code> folder, without the profile. It never writes over a file, and a name Windows doesn't allow is refused.</td></tr>"
                + "<tr><td><code>gremlin-ctl call perf.memory</code></td><td>Reads the program's memory now, with the newest MEMORY lines. Set <code>windows</code>, <code>breakdown</code> or <code>release</code> to <code>true</code> to add each window's lines, the memory split by kind, or a memory release.</td></tr>"
                + "<tr><td><code>gremlin-ctl call facts.keep</code>, <code>gremlin-ctl call facts.compare</code></td><td>Keeps what the program can read now under a name. It holds up to four sets, in memory only. The second command lists the differences between two sets, or between one and now.</td></tr>"
                + "<tr><td><code>gremlin-ctl call qml.objects.now</code></td><td>Counts every QML object that exists now, by type, with no restart. For counts since a mark, use <code>qml.objects</code>.</td></tr>"
                + "<tr><td><code>gremlin-ctl call qml.debug.status</code></td><td>Shows whether the QML debug server is on, what it offers and who asked for it.</td></tr>"
                + "<tr><td><code>gremlin-ctl call doctor.run</code></td><td>Runs the doctor, the program's checklist; each check answers ok, warning or problem, with a detail, a fix and where it was read. Add <code>area</code> to run one group. It only reads.</td></tr>"
                + "<tr><td><code>gremlin-ctl call crash.list</code></td><td>Lists the crash dumps, the lines of crash.log and the panic lines of system.log, newest first. <code>gremlin-ctl state</code> says if the last run ended cleanly.</td></tr>"
                + "<tr><td><code>gremlin-ctl call devices.history</code>, <code>gremlin-ctl call env.changes</code></td><td>List when each device arrived or was removed. They also list what changed in the PC's set-up between two starts. <code>env.events</code> reads a short list of Windows errors.</td></tr>"
                + "<tr><td><code>gremlin-ctl call screens.list</code>, <code>window.move</code>, <code>window.state</code>, <code>tray.set</code>, <code>tray.state</code></td><td>Lists the screens, and moves, minimizes, maximizes or hides the program's own windows, or sends the window to the tray and back. Outside a test copy, the calls that change something need <code>confirm</code>.</td></tr>"
                + "<tr><td><code>gremlin-ctl window open ID</code></td><td>Now also opens any page or editor by its open id. <code>gremlin-ctl commands</code> lists the ids.</td></tr>"
                + "<tr><td><code>gremlin-ctl call threads.list</code>, <code>gremlin-ctl call perf.cpu</code>, <code>gremlin-ctl call program.stacks</code></td><td>Show each thread's processor time, its timers and the input queue. They also show which threads were busiest over the seconds you give, and where every thread is now. <code>program.dump</code> writes a crash dump on request.</td></tr>"
                + "<tr><td><code>gremlin-ctl call perf.frames</code>, <code>gremlin-ctl call binding.explain</code>, <code>gremlin-ctl call bindings.stats</code></td><td>Count how often windows draw. They say why a binding would or wouldn't run for an input, and count how often each binding ran after you start counting.</td></tr>"
                + "<tr><td><code>gremlin-ctl call session.record</code>, <code>gremlin-ctl call session.replay</code></td><td>Records what was pressed and which calls were made, up to 30 minutes, and plays a recording back. The file holds what was pressed and which calls were made. Playing back outside a test copy needs the profile running and <code>confirm</code>.</td></tr>"
                + "<tr><td><code>gremlin-ctl call profile.diff</code>, <code>gremlin-ctl call history.diff</code></td><td>List what differs between two profile files, the open profile, or two History entries.</td></tr>"
                + "<tr><td><code>gremlin-ctl call osc.diagnose</code></td><td>Reads why a game may not hear OSC. It gives the port, what holds it, the PC's addresses, the firewall rule, the allowed senders and the senders seen. It changes nothing.</td></tr>"
                + "<tr><td><code>gremlin-ctl call log.since</code></td><td>Also searches the logs. Give a pattern, and it lists the matching lines from every log, newest first.</td></tr>"
                + "<tr><td><code>gremlin-ctl ping</code>, <code>gremlin-ctl ping 5</code></td><td>Tells a busy program from a stuck one. It shows whether the main window and the input thread answered, waiting up to the seconds you give (0.1 to 10).</td></tr>"
                + "<tr><td><code>gremlin-ctl help get TOPIC</code>, <code>gremlin-ctl help search WORDS</code></td><td>Reads one Help topic, or finds the topics that hold all the words. Plain <code>gremlin-ctl help</code> lists the commands.</td></tr>"
                + "<tr><td><code>gremlin-ctl help</code></td><td>Lists every command.</td></tr>"
                + "<tr><td><code>gremlin-ctl call state</code>, <code>gremlin-ctl call log \"{\\\"lines\\\": 5}\"</code></td><td>Makes any call by its name, with its settings written as JSON. This is for advanced use: a new call works here before it has its own command. In PowerShell 7.3 or later, type <code>gremlin-ctl call log '{\"lines\": 5}'</code>.</td></tr>"
                + "</table>"
                + "<p>Add <code>--json</code> to any command to get the answer as data for a script. When a command fails, <code>--json</code> also gives the error as data, with its code, its text and the number gremlin-ctl ends with.</p>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Allow control from other programs</b> is off until you turn it on. Only you can change it, in Options. gremlin-ctl can't.</li>"
                + "<li>It works on this PC only, never over a network.</li>"
                + "<li>Each command waits up to 10 seconds for an answer, or 30 seconds for a screenshot or a profile load.</li>"
                + "<li>Profile and Options changes made this way show in <b>Tools › History</b>, marked <b>by API</b>, whoever saves the profile afterward.</li>"
                + "<li>Every command is written to the system log.</li>"
                + "<li>An action does what its button does, so a window's buttons and <code>gremlin-ctl action</code> can't drift apart.</li>"
                + "<li><code>gremlin-ctl help</code> and <code>gremlin-ctl --help</code> work while the program isn't running too.</li>"
                + "<li>Windows it opens appear where the program usually opens them, and it works while you use the program too.</li>"
                + "<li>gremlin-ctl ends with a number scripts can check:<ul>"
                + "<li><b>0</b> means the command is done.</li>"
                + "<li><b>1</b> means the command failed, and gremlin-ctl shows the reason. It also means the program stopped answering during the command, so the command may still have run.</li>"
                + "<li><b>2</b> means the command was typed wrong, for example an unknown command or a missing setting. gremlin-ctl shows how to type it.</li>"
                + "<li><b>3</b> means gremlin-ctl and the program are different versions.</li>"
                + "<li><b>4</b> means the program isn't running, or <b>Allow control from other programs</b> is off.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["getting-started-command-line", "options-profile-general", "tools-trace", "tools-history"]
        },
        {
            id: "getting-started-close",
            section: "Getting started",
            title: "Close the program",
            body: "<p>You can close the program with <b>File › Exit</b> <a href=\"show:menu/File/Exit\">Show me ›</a>, the tray's <b>Exit</b> or the X on the main window. All three close it the same way.</p>"
                + "<h4>What you see</h4>"
                + "<ol>"
                + "<li>If a <b>Module Setup</b> or <b>Calibration</b> window has unsaved work, it asks you first.</li>"
                + "<li>Next, any open Appearance panel with changes asks, and then the profile asks you to <b>Save</b>, <b>Discard</b> or <b>Cancel</b>.</li>"
                + "<li>Then the Device Mapping Editor asks about its own changes.</li>"
                + "<li>Finally the profile stops (see <a href=\"topic:getting-started-what-stop-releases\">What Stop lets go of</a>) and the program closes.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Cancel</b> at any step keeps the program open and calls off any restart or update that was waiting.</li>"
                + "<li><b>File › Exit</b> always closes the program.</li>"
                + "<li>With <b>Minimize to tray</b> <a href=\"show:option/Minimize to tray\">Show me ›</a> on, the X hides the window to the tray and the profile keeps running. With it off, the X closes the program.</li>"
                + "<li>While the window is in the tray, the program gives memory back to Windows (see <a href=\"topic:options-profile-tray\">Keep the program running in the tray</a>).</li>"
                + "<li>The program remembers the main window's place and size. It saves them half a second after you stop moving or resizing the window, so they're kept however you close the program.</li>"
                + "</ul>",
            related: ["getting-started-profiles", "options-profile-tray", "getting-started-what-stop-releases"]
        },
        {
            id: "getting-started-saved-where",
            section: "Getting started",
            title: "What is saved where",
            body: "<p>The program saves four things separately, so saving one doesn't save the others, except where noted. Knowing which is which tells you what you still need to save.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Profile</b> (<b>File › Save Profile</b> <a href=\"show:menu/File/Save Profile\">Show me ›</a>) holds your modes, actions, profile settings and scripts. When a save works, you see it only in the status bar, and when it fails, a box tells you why. The same is true for Module Setup, OSC and the Device Library.</li>"
                + "<li>The <b>Logical Device</b> has its own file, which every profile shares. <b>File › Save Profile</b> saves it too when it has changed (see <a href=\"topic:logical-device-saved\">Where the Logical Device is saved</a>).</li>"
                + "<li>Each device has one <b>Module</b> file. It holds which controls the program uses, their names, the background image, the device map, calibration, and a vJoy Output View's Appearance.<ul>"
                + "<li>Module Setup, the Device Mapping Editor, Calibration and the Appearance panels save it.</li>"
                + "<li>Saving an output module also saves the profile, when the profile already has a file.</li>"
                + "</ul></li>"
                + "<li>Program settings hold Options, the Home layout and card sizes, window sizes and HidHide choices.<ul>"
                + "<li>They also hold the Appearance of the list pages (Device Bindings, Logical Device, Keyboard, OSC) and of the Xbox 360 Controller's Output View.</li>"
                + "<li>The program keeps them in your Gremlin Platforms folder (%USERPROFILE%\\Gremlin Platforms), even when you move the data folder.</li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>File › Open Data Folder</b> <a href=\"show:menu/File/Open Data Folder\">Show me ›</a> opens the data folder chosen in Options.</li>"
                + "<li><b>File › Open Program Folder</b> <a href=\"show:menu/File/Open Program Folder\">Show me ›</a> opens the folder the program runs from.</li>"
                + "<li>After every save, the bottom bar names the file the program wrote. Every save is also kept in <b>Tools › History</b> <a href=\"open:tools.history\">Open ›</a>.</li>"
                + "<li>If the program can't read your settings file, it keeps a copy and starts with default settings. It tells you once (\"Settings Reset\"), with the copy's path.</li>"
                + "<li>If it can't read a single setting, that setting goes back to its default.</li>"
                + "</ul>",
            related: ["getting-started-profiles", "home-devices-module-files", "tools-history", "options-profile-options"]
        },
        {
            id: "getting-started-using-help",
            section: "Getting started",
            title: "Use Help",
            body: "<p>Help explains every window and setting, chapter by chapter, and can take you straight to them.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Press <b>F1</b> or choose <b>Help › Help</b> <a href=\"show:menu/Help/Help\">Show me ›</a>. In the main window this opens the whole book.</li>"
                + "<li>Type in <b>Search Help…</b> (<b>Ctrl+F</b>). Help keeps the topics that contain all your words, in any order, and shows a count for each.</li>"
                + "<li>Press <b>Enter</b> or <b>F3</b> for the next match and <b>Shift+F3</b> for the previous one. The search carries on into the next topic.</li>"
                + "<li>To clear the search, press <b>Esc</b> or select the <b>×</b> in the box. Help stays on the topic you were reading.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Under the box, a line says \"N topics match\", or \"No topic mentions '…'\" when none does.</li>"
                + "<li>The open topic marks every match, and \"k of n\" shows where you are.</li>"
                + "<li>Click a chapter heading to fold or unfold it. <b>Expand all</b> and <b>Collapse all</b> work on every chapter.</li>"
                + "<li>Drag the handle beside the list to change its width, up to half the window. Double-click it to go back to the default width.</li>"
                + "<li>\"Open ›\" links open that window or Options page.</li>"
                + "<li>\"Show me ›\" links point at a menu item, a toolbar or mode bar button, or a setting, without choosing it. Help stays open beside it.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>In the Device Mapping Editor or the Device Library, <b>F1</b> opens only that window's chapter. Choose <b>View Full Help</b> to see the whole book.</li>"
                + "<li>When Help shows one chapter, <b>Search all of Help</b> adds matching topics from the other chapters.</li>"
                + "<li>In the whole book, only the open topic's chapter starts unfolded. A search unfolds every chapter with a match until you clear it.</li>"
                + "<li>Help remembers the list's width for next time.</li>"
                + "<li>A grayed-out link can't be used right now. Point at it to see why.</li>"
                + "<li><b>Help › About</b> <a href=\"open:help.about\">Open ›</a> shows the version and the program's GitHub page.</li>"
                + "</ul>",
            related: ["getting-started-menus", "getting-started-search-boxes", "getting-started-main-window"]
        },

        {
            id: "getting-started-nothing-reaches-vjoy",
            section: "Troubleshooting",
            title: "Nothing reaches vJoy",
            body: "<p>Your stick moves, but the vJoy Viewer or the game shows nothing. Check these in order.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Check that vJoy is installed. If a message says \"vJoy is not installed or not running\", choose <b>Open Drivers</b> in it, install vJoy, then restart the program.</li>"
                + "<li>Check that the profile is running. The toolbar button reads <b>Stop</b> <a href=\"show:toolbar/Run\">Show me ›</a>, and the bottom bar reads Running.</li>"
                + "<li>Check that the input is selected in its stick's <b>Module Setup</b>. Inputs that aren't selected are ignored.</li>"
                + "<li>On <b>Device Bindings</b>, look at whether the output reads <b>(not claimed)</b>. If it does, select that output in <b>Output Module Setup</b> <a href=\"open:tools.configureOutput\">Open ›</a>.</li>"
                + "<li>Look at the toolbar's <b>Health</b> button. If it's red, some outputs aren't found. See <a href=\"topic:tools-health\">Find problems with Health</a>.</li>"
                + "<li>Check that the action is in the running mode (the <b>Mode</b> box <a href=\"show:modebar\">Show me ›</a> under the toolbar). Only that mode's actions, and its parents', run.</li>"
                + "<li>If you're still stuck, look in system.log in the logs folder. It notes each blocked output once. <b>Logs folder</b> <a href=\"show:option/Logs folder\">Show me ›</a> in <b>Options</b> tells you where it is.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul><li>If you see \"vJoy N is in use by another program.\", another program is holding that vJoy device. The program tries again every 3 seconds and carries on by itself once the device is free.</li></ul>",
            related: ["getting-started-run", "home-devices-input-modules", "home-devices-vjoy-output", "modes-modes", "tools-health"]
        },
        {
            id: "getting-started-xbox-does-nothing",
            section: "Troubleshooting",
            title: "Xbox does nothing",
            body: "<p>If the game doesn't see the Xbox controller, or it doesn't move, check these in order.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Right-click the Xbox card and choose <b>Xbox Setup…</b>. It should say <b>ViGEmBus driver found</b>. If it doesn't, it tells you what to do.</li>"
                + "<li>Check that the profile is running. The pad appears only while it runs, once a <b>Map to Xbox</b> action first sends something.</li>"
                + "<li>Check that the action is Map to Xbox, with the right pad and <b>Target</b>.</li>"
                + "<li>Check that the pad is turned on in <b>Xbox Setup</b>. A pad that's off shows a red ⚠.</li>"
                + "</ol>",
            related: ["home-devices-xbox-output", "device-bindings-actions-map-to-xbox", "tools-viewers", "getting-started-run"]
        },
        {
            id: "getting-started-key-does-not-fire",
            section: "Troubleshooting",
            title: "A key binding does nothing",
            body: "<p>If a keyboard key has an action but pressing it does nothing, check that the key is selected in the Keyboard's module.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Input Module Setup</b> <a href=\"open:tools.configureInput\">Open ›</a> on the <b>Keyboard</b>.</li>"
                + "<li>Check that the key is selected, then choose <b>Save Module</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul><li>After you save the Keyboard's Module Setup, only the keys you selected there work.</li></ul>",
            related: ["home-devices-input-modules"]
        },
        {
            id: "getting-started-device-missing",
            section: "Troubleshooting",
            title: "A device is missing or seen twice",
            body: "<p>Find the case that matches what you see.</p>"
                + "<ul>"
                + "<li>If a device isn't on Home, right-click empty space on Home and choose <b>Hidden Cards</b>.</li>"
                + "<li>If a game sees both the stick and vJoy, hide the stick with <b>HidHide</b> <a href=\"open:tools.hidhide\">Open ›</a>.</li>"
                + "<li>If your bindings belong to a stick you replaced, open the <b>Device Library</b> <a href=\"open:tools.deviceLibrary\">Open ›</a> and use <b>Copy to Another Stick…</b> from the old stick.</li>"
                + "<li>If both sticks are plugged in, use <b>Swap with Another Stick…</b> to swap their bindings.</li>"
                + "<li>If a vJoy device is gone after a vJoy update, see <a href=\"topic:tools-drivers-vjoy-update\">Keep your vJoy devices through a vJoy update</a>.</li>"
                + "</ul>",
            related: ["home-devices-hidden-cards", "tools-hidhide", "home-devices-backups", "tools-drivers-vjoy-update"]
        },
        {
            id: "getting-started-wont-start",
            section: "Troubleshooting",
            title: "The program doesn't start",
            body: "<p>The message you see tells you what went wrong.</p>"
                + "<ul>"
                + "<li>A failure at start, the controller reader included, shows the box \"Gremlin-Platforms could not start.\" with the reason alone. The details name the kind of error, show the last lines of the error and give the logs folder.</li>"
                + "<li>In that box, press <b>Ctrl+C</b> to copy the message for a problem report.</li>"
                + "<li>If nothing starts at all on a new PC, run setup again, or install the <b>Microsoft Visual C++ Runtime</b> yourself. Microsoft calls it the Visual C++ 2015-2022 Redistributable, x64.</li>"
                + "<li>If it asks about another copy, see <a href=\"topic:getting-started-another-copy\">Another copy is already running</a>.</li>"
                + "</ul>",
            related: ["getting-started-another-copy", "getting-started-error-messages", "getting-started-save-diagnostics"]
        },
        {
            id: "getting-started-another-copy",
            section: "Troubleshooting",
            title: "Another copy is already running",
            body: "<p>Only one copy of the program can own vJoy. If you start a second copy while another is running, the program asks what to do.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Yes</b> closes the other copies and starts this one. You lose any changes you hadn't saved in the other copies.</li>"
                + "<li><b>No</b> starts this copy anyway. vJoy may not respond, and History may miss some entries.</li>"
                + "<li><b>Cancel</b> doesn't start this copy.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The question lists the other copies' process IDs and open windows.</li>"
                + "<li>A copy running with no visible window may have frozen, and <b>Yes</b> closes it too.</li>"
                + "<li>If the other copy can't be closed, the question starts \"The other copy couldn't be closed.\" and asks again.</li>"
                + "</ul>",
            related: ["getting-started-wont-start", "tools-history"]
        },
        {
            id: "getting-started-error-messages",
            section: "Troubleshooting",
            title: "An error message appears",
            body: "<p>Error boxes say what happened. A box grows to fit its text and scrolls when the text is long, and <b>Copy Details</b> copies the details. The notices about a profile that couldn't load or was recovered look the same.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>An error the program didn't expect shows no box. It writes the details to system.log in the logs folder. If the program closes suddenly, crash.log in the same folder records where it stopped.</li>"
                + "<li>Earlier crashes are kept in crash.log. <b>Help › Save Diagnostics…</b> collects system.log, crash.log and the other files for a problem report.</li>"
                + "<li>A run doesn't end cleanly after a crash, a forced close, a power loss or a Windows restart. The next start then writes one warning to system.log with that run's start time and the newest crash dump. It shows no box, and a restart you asked for isn't counted.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>If the program closes suddenly, you don't lose unsaved profile changes. The next time you open the profile, the program offers them back (see <a href=\"topic:device-bindings-actions-safety-net\">Unfinished actions and recovery copies</a>).</li>"
                + "<li>To report a problem, save one zip with <b>Help › Save Diagnostics…</b> <a href=\"show:menu/Help/Save Diagnostics\">Show me ›</a>.</li>"
                + "</ul>",
            related: ["getting-started-save-diagnostics", "tools-live-log"]
        },
        {
            id: "getting-started-save-diagnostics",
            section: "Troubleshooting",
            title: "Save diagnostics for a problem report",
            body: "<p>When you report a problem, send a zip file from <b>Save Diagnostics</b>. It gathers what's needed to look into the problem.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Help › Save Diagnostics…</b> <a href=\"show:menu/Help/Save Diagnostics\">Show me ›</a>, or <b>Save Diagnostics…</b> on the <b>Debug</b> tab of the <b>Live Log Reader</b> <a href=\"open:debug.liveLog\">Open ›</a>.</li>"
                + "<li>The dialog opens on <b>Suggested</b>. Under <b>Files in the zip (N selected)</b>, each part is a row with its files below it, shown with Name, Type, Date and Size. Click a heading to sort the files.</li>"
                + "<li>Select or clear a whole part, or single files.</li>"
                + "<li>A part's checkbox shows a dash when only some of its files are selected.</li>"
                + "<li><b>All</b> selects every file, <b>None</b> clears every file except the report, which is always included, and <b>Suggested</b> goes back to the usual choice. Suggested has a blue edge while the selection matches it.</li>"
                + "<li>The total beside <b>Save…</b> reads \"About X MB\", the packed size of the selected files, so you can see whether it fits an upload limit. It reads \"Nothing selected\" when no file is selected.</li>"
                + "<li>Under <b>Please describe your issue here</b>, type what you were doing, what you expected and what happened. It goes at the top of README.txt.</li>"
                + "<li>The privacy check runs after the list shows. While it works, its box shows \"Checking the files for private details…\" with a progress bar.</li>"
                + "<li>You can change the list or save at once, because the check only warns. If it finds lines that may hold private details, clear the file that holds them, or save anyway.</li>"
                + "<li>The privacy box shows \"X of Y MB checked\". The program keeps the result for each file, so a changed selection only re-checks new files.</li>"
                + "<li>To record a problem as it happens, select <b>Trace for [2] minutes first, then save</b>. Do the steps while it counts down.</li>"
                + "<li>The program traces the sticks selected on the <b>Trace</b> tab, or every stick when none is selected. It also traces the <b>Path</b>, <b>User actions</b> and <b>System</b> rows. When it ends, your own Trace tab selections are put back.</li>"
                + "<li>Choose <b>Save…</b> and pick where to save the zip. When it is saved, <b>Show Zip File</b> opens File Explorer with the zip selected.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<p>The zip holds:</p>"
                + "<ul>"
                + "<li>README.txt, the first file. It lists the files with their sizes, and holds the doctor's checklist, where each check answers <b>ok</b>, <b>warning</b> or <b>problem</b> with what it found. Checks that would show profile, settings or network details give only counts, such as \"profile: 2 problems, not included\", unless you select the matching part</li>"
                + "<li>the program's logs, with trace.log when you have used Tracing, the device history and what the program saw at its last starts</li>"
                + "<li>the main window's state and its last 200 window events</li>"
                + "<li>the program's current state, as tracing records it</li>"
                + "<li>a <b>Running now</b> file: what the program was doing when you saved, such as its state, threads, memory and the doctor's findings. If you clear <b>The open profile</b>, its State section gives no profile name or path</li>"
                + "<li>a Memory section, read when you save: memory use, threads, handles, processor use and the newest MEMORY lines</li>"
                + "<li>your settings</li>"
                + "<li>the device list: names, IDs, kinds, and whether each is connected</li>"
                + "<li>the program and Windows versions</li>"
                + "<li>the <b>Input Tester</b>'s log and results, when you have used it</li>"
                + "<li>every device's module file, the device exports, the History files and a vJoy driver report</li>"
                + "<li>a screenshot of each open window, when you select that part</li>"
                + "<li>a short list of Windows errors from the last 7 days, when you select <b>Windows errors</b>. It covers this program's crashes, a display driver that stopped responding and game devices added, removed or failing. It also covers vJoy, HidHide and ViGEmBus services that failed to start, Windows updates, blue screens and the names and dates of crash dump files</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Suggested</b> selects this run's logs and the newest trace, your settings, the devices, the module files and the device exports with their device images.</li>"
                + "<li>It also selects the History files, the vJoy driver report, the open profile, <b>Windows errors</b> and the window screenshots.</li>"
                + "<li>It leaves out the older copies of logs and traces, unless the last run didn't end cleanly. Then it selects the previous run's copies too. Clear <b>The open profile</b> if you don't want it in the zip.</li>"
                + "<li>Your user name and your computer's name are replaced by &lt;user name&gt; and &lt;computer name&gt;. In the Windows errors, device serial numbers are replaced by &lt;serial&gt;. Your user, data and Device Library folders are replaced by &lt;user folder&gt;, &lt;data folder&gt; and &lt;Device Library folder&gt;.</li>"
                + "<li>The privacy check counts lines that still hold a user name, computer name, email address, network address or text that looks like a serial number. It also counts a full path outside your user, data and Device Library folders, the program's folder, the Windows folder and Program Files. It shows the count of each kind and the first lines, and changes nothing.</li>"
                + "<li>A crash dump (a .dmp file) is never added to the zip, because it can hold file names and profile data.</li>"
                + "<li>The save dialog opens in the folder you last saved diagnostics to, or on the Desktop the first time.</li>"
                + "<li>When it finishes, the program tells you where the zip went. The line also says what the privacy check found, for example \"Privacy check: 3 lines may hold private details.\" If it can't run the check, it says so. If it can't write the file, it names the file and folder and says why.</li>"
                + "</ul>",
            related: ["tools-live-log", "getting-started-error-messages"]
        },

        {
            id: "getting-started-q-first-steps",
            section: "Common questions",
            title: "Where do I start?",
            body: "<p>Start by setting up an input module for your stick and an output module for vJoy (Xbox needs no module). Then add actions and choose <b>Run</b>. See <a href=\"topic:getting-started-first-setup\">Set up your first profile</a>.</p>",
            related: ["getting-started-first-setup"]
        },
        {
            id: "getting-started-q-not-saved",
            section: "Common questions",
            title: "Why is my change gone after I restart?",
            body: "<p>The program keeps your actions, modes and profile settings only when you save the profile with <b>File › Save Profile</b>. If the program closed unexpectedly, open the profile again and choose <b>Restore</b> in \"Unsaved Edits Found\". See <a href=\"topic:getting-started-saved-where\">What is saved where</a>.</p>",
            related: ["getting-started-saved-where"]
        },
        {
            id: "getting-started-q-empty-at-start",
            section: "Common questions",
            title: "Why did an empty profile open at start?",
            body: "<p>The profile you used last didn't open, and the program said why. Choose <b>Keep</b> to try it again next time, or load it with <b>File › Load Profile…</b>. See <a href=\"topic:getting-started-start-up\">What opens when the program starts</a>.</p>",
            related: ["getting-started-start-up"]
        },
        {
            id: "getting-started-q-game-no-input",
            section: "Common questions",
            title: "Why doesn't my game see any input?",
            body: "<p>The profile has to be running, and you need to select the input in its stick's Module Setup. For vJoy, select the output in its Module Setup too. See <a href=\"topic:getting-started-nothing-reaches-vjoy\">Nothing reaches vJoy</a>.</p>",
            related: ["getting-started-nothing-reaches-vjoy", "getting-started-xbox-does-nothing"]
        },
        {
            id: "getting-started-q-one-stick-two",
            section: "Common questions",
            title: "How do I make one stick work as two?",
            body: "<p>Use modes: each mode has its own actions, so one stick can do a different job in each. A Change Mode action switches between them. See <a href=\"topic:getting-started-profiles\">Work with profiles</a> and <a href=\"topic:device-bindings-actions-change-mode\">Change Mode</a>.</p>",
            related: ["getting-started-profiles", "device-bindings-actions-change-mode", "modes-modes"]
        },
        {
            id: "getting-started-q-stick-twice",
            section: "Common questions",
            title: "Why does my stick show twice in a game?",
            body: "<p>The game sees both your stick and vJoy. Hide the stick with <b>HidHide</b> <a href=\"open:tools.hidhide\">Open ›</a>. See <a href=\"topic:getting-started-device-missing\">A device is missing or seen twice</a>.</p>",
            related: ["getting-started-device-missing", "tools-hidhide"]
        },
        {
            id: "getting-started-q-report-problem",
            section: "Common questions",
            title: "How do I report a problem?",
            body: "<p>Save one zip with <b>Help › Save Diagnostics…</b> and send it with your report. See <a href=\"topic:getting-started-save-diagnostics\">Save diagnostics for a problem report</a>.</p>",
            related: ["getting-started-save-diagnostics"]
        }
    ]
}
