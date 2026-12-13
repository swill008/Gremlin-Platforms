DRAFT, not approved: lines for the New features (version not decided)

### New
- **Voice Settings** is a new section in Options, right after Actions. It decides how every **Text to Speech** action sounds. You can choose from four engines: the **Windows voices** already on your PC (the default), **Piper** with 16 English voices, **Kokoro** with 28 English voices, and **Microsoft online**. Piper and Kokoro run on your PC without the internet; Kokoro sounds the most natural but uses more processor time. Each voice in the list shows its language, its licence and how big its download is
- **Downloading a voice**: Piper and Kokoro voices aren't included in the installer. When you pick one, the program shows what it needs to download, where from, how big it is and under which licence, and nothing is downloaded until you click **Download**. You can **Cancel** a download part-way, every file is checked before it's used, and **Remove** deletes a voice you no longer want
- **Microsoft online** sends the text of each phrase to Microsoft over the internet, so it's never chosen for you. The first time you pick it, the program asks you once to confirm this. If you click **Cancel**, the engine stays as it was
- **Speed** and **Volume** in Voice Settings now set the overall speed and volume for every **Text to Speech** action. An action's own **Rate** and **Volume** still adjust its phrases up or down from there. A change takes effect from the next phrase, even during a Run. **Pitch** is still set on each action, and only the Windows voices use it
- **Test voice** speaks a short sample with your chosen engine, voice, speed and volume, so you can hear it before you use it. It works whether or not a Run is going. Click it again to stop

### Changed
- The voice is no longer chosen in Options › Actions › **Text to Speech**. That page now has a short note, "Voice settings are in Voice Settings.", and a button that takes you there. Your earlier voice choice isn't carried over: every profile starts on the Windows default voice until you pick another
- If the engine you chose can't speak a phrase (for example, the voice isn't downloaded yet, you're offline, or Microsoft returns an error), a Windows voice speaks it instead, so you never miss a phrase. The note under **Test voice** tells you why
- **Press to find** in the Device Mapping Editor: when you press a control that has no chip on the map, the pool now scrolls to it and lights it up for about 2 seconds. A new option, **Filter the pool to a control that isn't on the map**, filters the pool down to that control instead. It's off by default
- In Device Map Options, settings that only matter when another setting is on now sit indented under it, and they're greyed out while it's off. Today that's **Find axes** and **Filter the pool to a control that isn't on the map**, both under **Press to find**

### Also since the 2.0.0 notes
- **Command Palette**: a single Esc now closes it. Before, the first Esc only left the search box and you had to press it a second time
