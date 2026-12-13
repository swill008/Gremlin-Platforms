DRAFT, not approved: lines for the New features (version not decided)

### New
- **Voice Settings**: a new section in Options, after Actions, that sets the voice for every **Text to Speech** action. Choose an **Engine**: **Windows voices** (built in, offline, the default), **Piper** (offline, 16 English voices), **Kokoro** (offline, 28 English voices, uses more processor time) or **Microsoft online** (sends each phrase to Microsoft over the internet). Each voice shows its language, licence and size
- **Voice downloads**: a Piper or Kokoro voice is downloaded only when you click **Download**. The row first shows what will be downloaded, from where, how big it is and its licence. One progress bar covers everything the voice needs, **Cancel** stops it and removes what was made, every file is checked, and **Remove** deletes the voice's files
- **Microsoft online** is never the default. The first time you choose it, the program asks once, saying that the text of every phrase is sent to Microsoft. **Cancel** leaves the engine as it was
- **Speed** and **Volume** in Voice Settings are the master for every **Text to Speech** action. Each action's own **Rate** and **Volume** scale them, from the next phrase, also while a Run goes. **Pitch** stays on each action and only Windows voices use it
- **Test voice** speaks a sample phrase with the chosen engine, voice, **Speed** and **Volume**, with or without a Run. Press it again to stop

### Changed
- **Text to Speech** in Options › Actions no longer holds the voice choice: it shows "Voice settings are in Voice Settings." with a button that opens the section. The voice choice starts at the Windows default; your earlier choice is not carried over
- When the chosen engine cannot speak (files not downloaded, offline, a Microsoft error), a Windows voice speaks the phrase instead, and the note under **Test voice** says why
- **Press to find** in the Device Mapping Editor: a control with no chip on the map is lit in the pool for about 2 seconds, and the pool scrolls to it. New option **Filter the pool to a control that isn't on the map** (off by default) filters the pool to that control instead
- In Device Map Options, a setting that only matters while another is on (**Find axes** and **Filter the pool to a control that isn't on the map** under **Press to find**) now sits indented under it and is greyed out while it is off

### Also since the 2.0.0 notes
- **Command Palette**: one Esc closes it (the first Esc used to only leave the search box)
