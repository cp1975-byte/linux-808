# LINUX-8080

A rhythm-composer plug-in (VST3 + CLAP) and stand-alone app for Linux and Windows, modelled on the classic 808 drum machine:
11 analog-style voices, a 16/32-step sequencer with variations A–H, AB mode, flam and sub-steps, shuffle,
accent, accent trigger (as a click or a MIDI note), per-instrument outputs, MIDI learn, MIDI/WAV export and loadable pattern/kit banks —
including "LA Electro", a bank of 1980s-style electro-funk grooves and kits made for LINUX-8080.

LINUX-8080 is independent software. Its sounds are modelled on measurements of TR-808 hardware and on published
service information. It includes no Roland samples or presets.

Not affiliated with, authorised or endorsed by Roland. Roland and TR-808 are trademarks of Roland Corporation, used
here only to describe what the software is modelled on.

![LINUX-8080](docs/screenshot.png)

<details><summary>Edit window</summary>

![LINUX-8080 edit window](docs/screenshot-edit.png)

</details>

## What's new

Click a version to open or close it.

<details open><summary><b>0.18.0</b></summary>

- **"Nile Electro" is now four patterns**, numbers 17 to 20 in the LA Electro bank, worked out bar by bar:

  | Pattern | A+B | C+D, E+F | G+H |
  |---|---|---|---|
  | Nile Electro | opening groove | main groove, 4 bars | break with 8th-note hats |
  | Nile Electro 2 | cowbell, first line | main groove with the second cowbell line, 4 bars | kick and snare alone |
  | Nile Electro 3 | 8th-note kicks | rolling kicks, 4 bars | ending |
  | Nile Electro 4 | verse, no accents | busy kicks, 4 bars | snare alone |

  For the 4-bar ones click C, then Shift-click E.
- **The "Nile Trigger" kit is balanced again** to suit the current sound, and the accent trigger comes in quieter.

To get them, load the bank again: LIST → Load… → LA Electro.

</details>

<details><summary><b>0.16.0</b></summary>

- **Stand-alone app for Windows.** LINUX-8080 now runs without a DAW on Windows too, as it did on Linux. It plays through
  the default sound device, follows it when you change it, and listens to your MIDI devices. The installer puts it in the
  Start menu; in the `.zip` it is `LINUX-8080.exe`.
- The close button of the pop-up windows is easier to see.

</details>

<details><summary><b>0.15.0</b></summary>

- **Hand clap (Circuit Simulation):** the circuit is complete now. Its reverb has its own path through a second
  transistor, as on the schematic, and the three slaps come from the original's sawtooth.
- **Snare (Circuit Simulation):** SNAPPY at 0 is silent of noise, as on the machine, and the drum heads follow its
  waveform more closely.
- **Snare and toms, both modes:** the output no longer squashes their peaks, so the snappy noise keeps its sharp spikes
  and accented toms stay clean. The mix is set again to match.

</details>

<details><summary><b>0.14.1</b></summary>

- **Bass drum:** without an accent it lost most of its body and click and was left with little but deep bass. It now
  keeps the same tone at any level, and sits 1 dB lower in the mix.

</details>

<details><summary><b>0.14.0</b></summary>

- **The mix is balanced like a TR-808's.** Cymbal, hi-hats, cowbell, clap and maracas were 5 to 9 dB too loud against the
  bass drum, and the snare, toms and rim shot too quiet, which made everything sound thin and bright. The hardware mixes
  its voices through different resistors (service manual p.13); the main output now follows that.
- **Softer peaks:** the output of each voice now flattens gently at its loudest, as in Roland's plug-in. Accents keep
  their size.
- **A little stereo:** in new projects, toms, cymbal, hi-hats and cowbell sit slightly left or right. PAN is as before.
- **Good to know:** existing projects will sound different, so check your LEVEL knobs. The separate outputs keep their old
  levels.

</details>

<details><summary><b>0.13.0</b></summary>

- **The metal sounds had the wrong notes in them.** Four of the six oscillators behind the cymbal and hi-hats were
  about an octave too low. Three independent sets of recordings agree on the new values. The cowbell is retuned too.
- **Claves, congas, toms and snare** now follow the recorded waveforms, attack included. The low thump that the claves
  and congas had is gone.
- **Rim shot:** rebuilt from the service manual's schematic, in both sound engines.
- **Circuit Simulation:** the toms' tuning diodes were wired wrongly, so high TUNE settings distorted; now they stay
  round like the real ones. The snare's snappy, maracas, cowbell, cymbal and hi-hats were corrected as well.
- **Good to know:** existing projects will sound different, and the rim shot is quieter at the same LEVEL.

</details>

<details><summary><b>0.12.0</b></summary>

- **Almost every sound is closer to a real TR-808.** They were measured against 24-bit, 96 kHz recordings of a real
  machine. As before, the recordings were only measured: everything is still synthesised.
  - **Bass drum:** new attack and pitch fall, fitted to the waveforms of 25 recordings. It has more body under the click.
  - **Snare:** fuller snappy, with the mid range that was missing.
  - **Cowbell:** rings about twice as long, with the bright edge of the real one.
  - **Hi-hats, claves, maracas, clap and toms:** tone and lengths corrected.
- **Circuit Simulation:** the snare is no longer too bright, the rim shot has its body back, and the clap, cowbell,
  maracas and hi-hats were corrected too.
- **Good to know:** existing projects will sound different. The bass drum with DECAY at 10 is now about as long as on the
  recorded machine, which is roughly half as long as before. For a longer one, use *Circuit Simulation*.

</details>

<details><summary><b>0.11.1</b></summary>

- **A much better cymbal.** It was measured again against 25 recordings of a real TR-808, one for each combination of
  five TONE and five DECAY positions. As before, the recordings were only measured: the sound is still fully
  synthesised.
  - TONE now brings the strike forward, as on the machine, and hardly touches the ring.
  - The low part swells in and rings longest, and the length follows DECAY as on the machine.
  - In *Circuit Simulation* the cymbal was wrong: far too loud at 1–2 kHz, and TONE made it duller instead of
    brighter. Both are fixed.
- Projects that use the cymbal will sound a little different.

</details>

<details><summary><b>0.11.0</b></summary>

- **Now for Windows too.** The VST3 and CLAP plug-ins are available for 64-bit Windows, with the same sounds,
  panel, banks and outputs as on Linux. See [Install on Windows](#install-on-windows). Bank import and export use
  the Windows file chooser. The stand-alone app is still only for Linux.
- On Linux nothing changes in the sound or the controls.

</details>

<details><summary><b>0.10.7</b></summary>

- **Smoother, cleaner look.** Buttons, knobs, pads and switches now have soft shadows and light from above.
  They fade when you point at them and sink a little when pressed. Knob pointers glide to a new kit's settings,
  lamps glow and fade, the displays look like real glass, and the level meter falls back gently. The colours and
  layout are unchanged.
- **Shared power supply.** All sounds now draw from one simulated ±15 V supply, built from the service notes:
  transformer, filter capacitors, regulator, and the 1 kΩ outputs the current flows through. As on the real
  machine, the regulator holds it steady, so in normal use you won't hear it. Ripple on the supply also reaches
  the TEMPO clock, as the service notes describe. *Age* dries out the capacitors, which takes the supply close
  to where it would start to buzz. This replaces the made-up dip that Age had before.

</details>

<details><summary><b>0.10.6</b></summary>

- **New name: LINUX-8080** (it was LINUX-808). The plug-in IDs are unchanged, so projects saved with the old
  name open with this one. Installing the new version replaces the old one: the packages take over from
  `linux808`, and *Install plug-in for my DAW* removes the old copies, so your DAW doesn't list it twice. The
  folder with your banks and exports moves from `~/LINUX-808` to `~/LINUX-8080` the first time the program starts.
- **Clearer pop-up windows.** Option, Memory Select, Help, About, Sub Output and Accent Trigger now open in the
  middle with the panel dimmed behind them. Each has a proper header and close button, and Esc or a click
  outside closes it. Option is grouped into sections (Sound, Outputs, Panel, Patterns to your DAW, In your DAW /
  Stand-alone) with lined-up rows, and Help is a table.

</details>

<details><summary><b>0.10.5</b></summary>

- **Circuit Simulation: the real noise generator.** The second set of schematic scans shows the noise circuit.
  The white noise is trimmed to 130 mV r.m.s. and has its top cut above 7.2 kHz. The toms' noise is a 273 Hz
  two-pole low-pass filter on it. The snare, toms, clap and maracas now use these values in circuit mode.

</details>

<details><summary><b>0.10.4</b></summary>

- **Circuit Simulation.** A new choice in the Option menu, *Sound Engine*. With *Circuit Simulation* on, every
  voice is computed from the service-manual schematic, part by part: trigger pulse shapers, bridged-T networks
  and their op-amps (with the toms' germanium diodes), swing-type VCAs, envelope capacitors, filters and the
  knobs' pots. Accent is the height of the trigger pulse, as on the machine. Measured against the voices tuned
  to the hardware recordings, the pitches and lengths come out close (for example the snare at 169 Hz against
  171 Hz, the toms within 1–3 %, the open hat 334 ms against 361 ms). A few stages could not be traced on the
  scan; there the timing measured on the recordings is used (the clap's sawtooth, the cowbell's envelope, the
  rim shot and claves gates). *Tuned to Hardware* (the default) is unchanged.
- **GAIN works like Roland's plug-in.** It was measured on the original. Turning it down cuts 0.625 dB a step
  (−40 dB at −64, silent at the bottom). Turning it up drives the sound into saturation (0.3 dB a step), so the top
  of the range distorts hard. The sounds at GAIN 0 are unchanged.

</details>

<details><summary><b>0.10.3</b></summary>

- **New pattern, "Nile Electro"** (127 BPM), number 17 in the LA Electro bank, with a kit made for it, "Nile Trigger".
  The accent trigger plays the fast notes between the hi-hats; the pattern switches it on by itself. Variations: A+B
  the groove, C+D with fewer hi-hats, E+F with cowbell. To get it, load the bank again from BANK.

</details>

<details><summary><b>0.10.2</b></summary>

- **Now open source** under the GNU General Public License, version 3 or later. The sound and the controls are the
  same as in 0.10.1.

</details>

<details><summary><b>0.10.1</b></summary>

- **Accent trigger closer to the records.** The click now has the length (15 ms) and shape measured on a 1984
  electro record. For the classic fast hi-hat feel, light steps 1, 3 and 4 of every beat in the TOTAL ACCENT row.

</details>

<details><summary><b>0.10.0</b></summary>

- **Sounds matched to a real TR-808.** Every instrument was measured against recordings of the machine. Still
  fully synthesised: no samples are used or included.
- **Accent as in the machine.** An accented hit drives the circuit harder, so attack, pitch and saturation change,
  not only the volume.
- **Accent trigger** (OPTION → Accent Trigger…): a click on every accented step, as on 1980s electro records. In a
  DAW it can play from its own output (Sub 12) and send a MIDI note to other instruments.
- **Shared oscillators.** Cymbal, hi-hats and cowbell use the same six, which never stop.
- **Age** (OPTION): a worn machine, with slightly wrong tuning and slow drift. Off by default.
- Far less aliasing in the cymbal, hi-hats and cowbell.

Projects made with 0.7.0 or earlier open as before but sound different.

</details>

<details><summary>Earlier versions</summary>

**0.7.0**: the "LA Electro" bank, with 16 patterns and 8 kits.

**0.6.1**: the box for typing the tempo always closes.

**0.6.0**: tempo buttons, TAP and typed BPM; Sub Output panel; bank import and export; MIDI control switches;
MIDI input and sample rate in the stand-alone app; left and right level meter.

**0.5.0**: install packages for Ubuntu, Debian, Mint, Fedora, openSUSE and Arch.

</details>

## Install on Windows

1. Download `LINUX-8080-*-windows-x86_64-setup.exe` from the [latest release](https://github.com/cp1975-byte/linux-808/releases/latest).
2. Run it. It installs the stand-alone app, the VST3 and CLAP plug-ins, and an uninstaller. The installer isn't
   signed, so Windows may say "Windows protected your PC": click *More info*, then *Run anyway*.
3. Open LINUX-8080 from the Start menu, or rescan plug-ins in your DAW.

To install by hand, use the `.zip` instead. `LINUX-8080.exe` is the stand-alone app and runs from any folder. For the plug-in, copy the one
your DAW uses:

- **VST3**: the whole `LINUX-8080.vst3` folder to `C:\Program Files\Common Files\VST3\`
- **CLAP**: the file `LINUX-8080.clap` to `C:\Program Files\Common Files\CLAP\`

Needs 64-bit Windows 10 or 11 and a graphics driver with OpenGL 3.2 or newer. Your banks and exports are kept in the
`LINUX-8080` folder inside your user folder.

## Install on Linux

Download the package for your distribution from the [Releases](../../releases) page and open it
with your software installer (or use the command shown). It puts the VST3 plug-in in `/usr/lib/vst3`,
the CLAP plug-in in `/usr/lib/clap` and the stand-alone app in the menu. Then rescan plug-ins in your DAW.

| Distribution | File | Command |
|---|---|---|
| Ubuntu, Debian, Mint, Pop!_OS | `linux8080_*_amd64.deb` | `sudo apt install ./linux8080_*_amd64.deb` |
| Fedora, openSUSE, RHEL | `linux8080-*.x86_64.rpm` | `sudo dnf install ./linux8080-*.x86_64.rpm` |
| Arch, Manjaro, EndeavourOS | `linux8080-*-x86_64.pkg.tar.zst` | `sudo pacman -U linux8080-*-x86_64.pkg.tar.zst` |
| Any other | `LINUX-8080-*-linux-x86_64.tar.gz` | unpack, then `./install.sh` (just you) or `sudo ./install.sh` (everyone) |

Needs a 64-bit (x86_64) system with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40, or later).

How the original machine makes its sounds: [HOW-THE-808-WORKS.md](HOW-THE-808-WORKS.md).

## Build

Needs Rust (stable). From this folder:

```sh
./bundle.sh
```

The bundles land in `dist/`:

- `LINUX-8080.vst3` → copy to `~/.vst3/`
- `LINUX-8080.clap` → copy to `~/.clap/`
- `linux808` → stand-alone app

`./package.sh` makes the .deb, .rpm, Arch and .tar.gz packages in `dist/packages/`.

`./package-windows.sh` makes the Windows installer and .zip on Linux. It needs MinGW-w64, NSIS and
`rustup target add x86_64-pc-windows-gnu`.

## Notes

- `MECHANICS.md` / `mechanics.json` describe how the engine and sequencer behave and where each value comes from.
- `cargo test --lib` runs the engine and UI checks.

## License

Copyright (C) 2026 cp1975-byte

LINUX-8080 is free software: you can use, study, change and share it under the terms of the
[GNU General Public License](LICENSE), version 3 or (at your option) any later version. It comes with no warranty.
If you distribute it, changed or not, pass on the source code under the same license.

VST is a trademark of Steinberg Media Technologies GmbH.
