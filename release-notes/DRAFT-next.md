DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

**The next release adds Voice Settings, so you can choose how every Text to Speech action sounds, and makes finding a control on the Device Mapping Editor easier.** Voices can run on your PC without the internet, and nothing is downloaded or sent anywhere until you say so.

### ✨ New Features

- **Voice Settings**: this new section in Options, right after Actions, decides how every Text to Speech action sounds. You can choose from four engines: the Windows voices already on your PC (the default), Piper with 16 English voices, Kokoro with 28 English voices, and Microsoft online. Piper and Kokoro run on your PC without the internet, and Kokoro uses more processor time than Piper. Each voice in the list shows its language, its licence and how big its download is.
- **Downloading a Voice**: Piper and Kokoro voices aren't included in the installer. When you pick one, the program shows what it needs to download, where from, how big it is and under which licence, and nothing is downloaded until you click Download. You can Cancel a download part-way, every file is checked before it's used, and Remove deletes a voice you no longer want.
- **Microsoft Online Voices**: this engine sends the text of each phrase to Microsoft over the internet, so it is never chosen for you. The first time you pick it, the program asks you once to confirm this. If you click Cancel, the engine stays as it was.
- **Speed and Volume**: these two settings in Voice Settings now set the overall speed and volume for every Text to Speech action. An action's own Rate and Volume still adjust its phrases up or down from there. A change takes effect from the next phrase, even during a Run. Pitch is still set on each action, and only the Windows voices use it.
- **Test Voice**: this speaks a short sample with your chosen engine, voice, speed and volume, so you can hear it before you use it. It works whether or not a Run is going, and clicking it again stops it.

### 🔧 Improvements

- **Voice Fallback**: if the engine you chose can't speak a phrase (for example, the voice isn't downloaded yet, you're offline, or Microsoft returns an error), a Windows voice speaks it instead, so you never miss a phrase. The note under Test voice tells you why.
- **Press to Find**: in the Device Mapping Editor, when you press a control that has no chip on the map, the pool now scrolls to it and lights it up for about 2 seconds. A new option, Filter the pool to a control that isn't on the map, filters the pool down to that control instead, and it is off by default.
- **Device Map Options**: settings that only matter when another setting is on now sit indented under it, and they are greyed out while it is off. Today that is Find axes and Filter the pool to a control that isn't on the map, both under Press to find.
- **Command Palette**: a single Esc now closes it. Before, the first Esc only left the search box and you had to press it a second time.

### 🔄 Changed

- **Voice Choice**: the voice is no longer chosen in Options › Actions › Text to Speech. That page now has a short note, "Voice settings are in Voice Settings.", and a button that takes you there. Your earlier voice choice isn't carried over, so the program starts on the Windows default voice until you pick another.
