# LINUX-808

A Linux rhythm-composer plug-in (VST3 + CLAP) and stand-alone app modelled on the classic 808 drum machine:
11 analog-style voices, a 16/32-step sequencer with variations A–H, AB mode, flam and sub-steps, shuffle,
accent, accent trigger (as a click or a MIDI note), per-instrument outputs, MIDI learn, MIDI/WAV export and loadable pattern/kit banks —
including "LA Electro", a bank of 1980s-style electro-funk grooves and kits made for LINUX-808.

LINUX-808 is an independent recreation inspired by Roland's original TR-808 plug-in.
Not affiliated with or endorsed by Roland. Roland and TR-808 are trademarks of Roland Corporation.

![LINUX-808](docs/screenshot.png)

<details><summary>Edit window</summary>

![LINUX-808 edit window](docs/screenshot-edit.png)

</details>

## Install

Download the package for your distribution from the [Releases](../../releases) page and open it
with your software installer (or use the command shown). It puts the VST3 plug-in in `/usr/lib/vst3`,
the CLAP plug-in in `/usr/lib/clap` and the stand-alone app in the menu. Then rescan plug-ins in your DAW.

| Distribution | File | Command |
|---|---|---|
| Ubuntu, Debian, Mint, Pop!_OS | `linux808_*_amd64.deb` | `sudo apt install ./linux808_*_amd64.deb` |
| Fedora, openSUSE, RHEL | `linux808-*.x86_64.rpm` | `sudo dnf install ./linux808-*.x86_64.rpm` |
| Arch, Manjaro, EndeavourOS | `linux808-*-x86_64.pkg.tar.zst` | `sudo pacman -U linux808-*-x86_64.pkg.tar.zst` |
| Any other | `LINUX-808-*-linux-x86_64.tar.gz` | unpack, then `./install.sh` (just you) or `sudo ./install.sh` (everyone) |

Needs a 64-bit (x86_64) system with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40, or later).

How the original machine makes its sounds: [HOW-THE-808-WORKS.md](HOW-THE-808-WORKS.md).

## On the phone

Open <https://cp1975-byte.github.io/linux-808/app/> in Safari, tap Share, then Add to Home Screen. It is a web
app with the same sounds, works without internet, and shares its rhythms with the plug-in through bank files.

## Build

Needs Rust (stable). From this folder:

```sh
./bundle.sh
```

The bundles land in `dist/`:

- `LINUX-808.vst3` → copy to `~/.vst3/`
- `LINUX-808.clap` → copy to `~/.clap/`
- `linux808` → stand-alone app

`./package.sh` makes the .deb, .rpm, Arch and .tar.gz packages in `dist/packages/`.

## Notes

- `MECHANICS.md` / `mechanics.json` describe how the engine and sequencer behave and where each value comes from.
- `cargo test --lib` runs the engine and UI checks.
