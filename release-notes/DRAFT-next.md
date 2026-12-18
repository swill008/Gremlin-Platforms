DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

### ✨ New Features

- **Edit a device that isn't plugged in.** You can now open its card, Device Bindings, Module Setup, Sensitivity and Device Mapping Editor, and save changes. They take effect when the stick is reconnected. A line at the top of each window tells you the device isn't connected. Things that need the stick itself, such as Run, Calibration and recording a press, stay off.
- **Share a device with someone else, start to finish.** Export Device now writes one file with the setup, its pictures and its sounds. Nothing in it names you: your user name becomes `<user>` in every path, and pictures lose the details cameras hide in them. When someone imports the file, the program picks their stick when it can. It lists the programs, keys, network addresses and sounds the file brings, and they can link each program they trust. A stick plugged in later is asked about once, with **Apply the imported setup?** The Device Library's Copy and Restore warn and ask the same way, and Undo takes back everything a Copy made.
- **Sounds travel with the stick.** Play Sound copies the sound you pick into the stick's own folder, so it goes along when you export the stick.
- **Programs and profiles wait to be linked.** A Run Command or Load Profile from a device file does nothing until you choose **Link…** and pick the file on your PC. Health has a new **Not linked** check that lists them, and it isn't counted as a problem.

### 🐛 Fixes

- **Sensitivity… now works on the card of an unplugged stick.** It used to open with no axes and an error at the bottom. It now lists the stick's axes.
- **Buttons work after you import a device file.** Importing a file onto a stick with the same name used to make a second stick, and the buttons did nothing. The program now picks the matching stick, or asks when you plug it in later.
- **Restore brings the bindings back too.** Restoring a setup that came in a device file used to leave its bindings out. They now go into the open profile, and the question says so.
- **Copy waits while a profile runs.** Copy, Restore, Swap and Change vJoy Output are refused until you stop the profile, so a running profile can't be changed halfway.
- **A new Logical Device input works right away.** Before, an input you added or imported did nothing until you restarted the program, and Health said it wasn't found.
