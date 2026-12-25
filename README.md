<div align="center">

<img src="assets/logo.png" width="96" alt="eposctl logo">

# eposctl

**The EPOS Gaming Suite is gone. Your headset still works.**

A small, open-source replacement for the discontinued EPOS Gaming Suite on Windows:
EQ, presets, surround, mic, battery and more, in one small app.

[![Release](https://img.shields.io/github/v/release/hiyufan/eposctl?color=2bd4bd)](https://github.com/hiyufan/eposctl/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/hiyufan/eposctl/total?color=2bd4bd)](https://github.com/hiyufan/eposctl/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4)](#get-started)
[![License](https://img.shields.io/github/license/hiyufan/eposctl)](LICENSE)
[![Stars](https://img.shields.io/github/stars/hiyufan/eposctl?style=social)](https://github.com/hiyufan/eposctl/stargazers)

**English** | [简体中文](README.zh-CN.md)

<a href="https://github.com/hiyufan/eposctl/releases/latest/download/eposctl-setup.exe"><img src="https://img.shields.io/badge/Download-installer-2bd4bd?style=for-the-badge&logo=windows&logoColor=white" height="44" alt="Download the installer"></a>

<sub>Windows 10/11 x64, no admin rights. Tested with the EPOS H3PRO Hybrid.</sub>

<br>

<img src="docs/images/en-sound.png" width="820" alt="eposctl sound page: presets, 9-band EQ, virtual 7.1 surround">

</div>

> [!NOTE]
> Unofficial community project, not affiliated with or endorsed by EPOS or Demant.
> "EPOS" is a trademark of its owner.

## Why

EPOS left the gaming business, the Gaming Suite was discontinued, and its
servers are offline. Your headset's EQ, surround and mic processing run in the
EPOS audio driver on your PC, and that driver still works. eposctl talks to it
directly, so you keep every setting without the old app or its background service.

- **Small and tidy.** A 5 MB installer, no admin rights, and a clean uninstall.
- **The same sound.** The factory presets match the official curves exactly.
- **More than the original**: game presets, presets per program, global hotkeys,
  a software ChatMix, AutoEQ import.
- **Open source** (MIT), written in Rust.

## Features

| | |
|---|---|
| **Sound** | 9-band EQ you drag with the mouse, factory presets (music, esport, movie, flat), virtual 7.1 surround with a check that Windows really sends 7.1, reverb, undo/redo, compare to before |
| **Game presets** | Footstep-oriented tuning for the H3PRO Hybrid in **VALORANT**, **Delta Force**, **Call of Duty** and **PUBG** ([curves and evidence](docs/game-presets.md)) |
| **Microphone** | Noise gate, the headset's own noise reduction (off / medium / strong), sidetone, 9-band mic EQ with the official Warm and Clear presets, live level meter, mute by hotkey |
| **Your presets** | Save, overwrite, import and export as JSON; load an [AutoEQ](https://github.com/jaakkopasanen/AutoEq) or Equalizer APO file |
| **Automation** | Switch preset when a game comes to the front, global hotkeys, move the Windows default sound devices when the headset turns off and back on |
| **ChatMix** | Game / voice balance through the Windows volume mixer (Discord, KOOK, TeamSpeak, QQ, WeChat and more count as voice) |
| **Device** | Battery with a runtime estimate, low-battery alerts, firmware, ANC state |
| **Tray** | Battery ring icon, preset menu, surround toggle, start with Windows |
| **Language** | English and 简体中文 |

<table>
  <tr>
    <td><img src="docs/images/en-dark.png" alt="Sound page in dark mode"></td>
    <td><img src="docs/images/en-settings.png" alt="Settings page"></td>
  </tr>
</table>

## Get started

1. **Download and run** [`eposctl-setup.exe`](https://github.com/hiyufan/eposctl/releases/latest/download/eposctl-setup.exe).
2. **The EPOS audio driver** (`EPOS APO`) does the EQ, surround, reverb and noise
   gate. The Gaming Suite installer put it on your system, so if you ever installed
   the Gaming Suite you have it. The Gaming Suite app can stay closed, but keep it
   installed: uninstalling it also removes the driver. EPOS no longer offers
   it for download, so when the driver is missing the eposctl installer offers to
   download the [official Gaming Suite installer](https://github.com/hiyufan/eposctl/releases/tag/epos-gaming-suite-1.12.2) (signed by EPOS,
   unmodified, mirrored here as its licence allows) and run it. Or it can set up
   [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) (open source)
   for the EQ only. Battery, sidetone and mic noise reduction work either way.
3. **Start eposctl**, with the dongle plugged in and the headset on.

> [!TIP]
> Windows may say "Windows protected your PC" because the installer is not code-signed.
> Click **More info**, then **Run anyway**. Every release is built from this
> source by [GitHub Actions](https://github.com/hiyufan/eposctl/actions/workflows/release.yml)
> and lists the SHA-256 of the installer.

## Supported headsets

| Headset | Status |
|---|---|
| EPOS H3PRO Hybrid (USB dongle `1395:0303`) | Tested, all features work |
| EPOS / Sennheiser GSP 370 (dongle `1395:009A`) | Experimental, untested: battery and sidetone over the dongle's serial port; EQ and surround through the EPOS driver |
| Other EPOS devices with the EPOS driver (GSP 600 series, GSX, H3 / H6PRO…) | Untested. EQ, surround, reverb and noise gate go through the driver, so they should work; headset settings may not. [Send a device report](https://github.com/hiyufan/eposctl/issues/new?template=device-report.yml) |

Have another model? Run `eposctl report --query` and attach the output to a
[device report](https://github.com/hiyufan/eposctl/issues/new?template=device-report.yml).
It only reads from the headset and leaves out the serial number. Reports are
how new models get supported.

## FAQ

<details>
<summary><b>Do I need the EPOS Gaming Suite?</b></summary>

Only its driver. The sound settings are applied by the EPOS audio driver
(`EAPO.dll`), which the Gaming Suite installer puts on your system. The app and
its service are not needed; Settings → "Official EPOS software" (or `eposctl suite off`)
switches them off and keeps the driver. Without the driver, use Equalizer APO for the EQ
(the eposctl installer can set it up); surround and the noise gate need the EPOS
driver.
</details>

<details>
<summary><b>Does it change my headset's firmware?</b></summary>

No. EQ, surround, reverb and the noise gate are processed by the driver on your
PC. The only settings eposctl sends to the headset are the sidetone level, the
microphone noise reduction level and the auto power-off switch, the same commands the
official app used.
</details>

<details>
<summary><b>My settings reset after I replugged the dongle.</b></summary>

The driver can fall back to its defaults. Keep "Restore last sound settings on
start" on and let eposctl start with Windows; it puts your settings back.
</details>

<details>
<summary><b>Where are my settings stored?</b></summary>

In `%APPDATA%\eposctl\config.json`. "Start with Windows" adds
`eposctl-gui.exe --minimized` to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
The uninstaller asks whether to delete the settings and presets too, and keeps them by default.
</details>

<details>
<summary><b>Does eposctl go online?</b></summary>

Only to check for updates: once a day it asks GitHub's releases page, sending nothing
but the program's name and version. It tells you about a new version and never
downloads or installs anything by itself. Turn it off in Settings → "Check for updates".
</details>

## Using it

<details>
<summary><b>Tips for the app</b></summary>

- **EQ**: drag a point, click in a column to move that band there, double-click
  to reset it to 0 dB. Click the curve, then ←/→ picks a band and ↑/↓ changes it
  by 0.5 dB (Shift: 1 dB). Ctrl+Z / Ctrl+Y undo and redo.
- **Compare to before** switches between the current sound and the sound when
  you last picked a preset.
- **Your presets**: point at one and click **⋯** (or right-click it) to overwrite
  or delete it.
- **Presets per program**: add a rule for a program (pick it from the recently
  used list or type `game.exe`) and the preset changes when it comes to the front.
  Other programs get the "other programs" preset, or nothing changes. Changes
  you make by hand stay until you switch to a program with a different preset.
  A rule can also carry the microphone EQ, noise gate, sidetone, noise reduction and
  game / voice balance: adjust them, then click "+ Mic and voice" to record them. To get
  your usual settings back after the game, record them for "Other programs" too.
- **Mute the microphone** on the Mic page, from the tray menu, with a global hotkey
  (Ctrl+Alt+M by default) or with the H3PRO's smart button. It is Windows' own mute
  switch, so it applies to every program, and it stays as it is when eposctl quits.
- **Smart button** (H3PRO, off by default): a short press can play / pause, mute the
  microphone, pick the next preset or switch surround. A double press cannot be used: the
  headset does not report it as such. While a phone is connected over Bluetooth, the
  button also answers its calls.
- **Presets by noise cancelling** (off by default): moving the H3PRO's noise cancelling
  switch changes to a preset of your choice for on and for off. The headset reports the
  switch only when it moves, so nothing changes when it connects.
- **On-screen hint**: hotkeys, the smart button and automatic preset switches show what
  they did at the bottom of the screen. A game in exclusive full screen covers it, so
  muting also plays a short tone. Both can be turned off in Settings → Automation.
- **Global hotkeys** (off by default): mute the microphone, next preset, previous preset, surround
  on/off. Defaults are Ctrl+Alt+PageDown, Ctrl+Alt+PageUp and Ctrl+Alt+Home;
  click one to record another.
- **Switch sound devices with the headset**: the dongle stays plugged in when
  the headset is off, so Windows keeps sending sound to it. With this on,
  turning the headset off moves the default playback and recording devices to
  the ones you pick, and turning it on moves them back.
- **Game / voice balance**: left makes the game louder, right makes voice chat
  louder. Volumes you set by hand stay in proportion, and turning it off puts
  them back. Two hotkeys can nudge it.
- **Headset on and off**: when the headset connects, its name and battery appear at the
  bottom of the screen. When you switch it off while Windows plays sound on it, music
  and videos are paused, in any program that shows up in Windows' media controls. Both
  can be turned off in Settings → Automation.
- **Lower the game when teammates talk**: while a voice chat program (same list as above)
  makes sound, everything else is turned down, by 50 % unless you change it, and comes
  back up afterwards. It only looks at how loud the program is and records nothing. A
  game's built-in voice chat is mixed with the game, so it cannot trigger this.
- **EQ files**: "Import" (in the **⋯** menu of the sound EQ, next to the mic EQ) loads `ParametricEQ.txt`,
  `GraphicEQ.txt` or an AutoEQ CSV. The curve is read at the nine band centres
  (62.5 Hz to 16 kHz, one octave apart) and shifted to fit ±6 dB; the preamp is
  ignored.
- The tray icon's ring shows the battery level. Left-click opens the window.
  Launching the exe again brings the running one to the front.
</details>

<details>
<summary><b>Command line (<code>eposctl.exe</code>)</b></summary>

```text
eposctl list                     # devices exposing an EPOS APO channel
eposctl status [--raw]           # current DSP settings
eposctl preset music             # flat | music | esport | movie
eposctl preset valorant          # valorant | delta-force | cod | pubg
eposctl eq 6 4 1 0 -1 0 1 4 6    # 9 speaker bands in dB (-6..6), low to high
eposctl mic-eq 0 0 0 0 0 0 0 0 0
eposctl mic-preset warm          # flat | warm | clear (microphone)
eposctl eq-import ParametricEQ.txt [--mic] [--dry-run]   # best 9-band fit of any curve
eposctl eqapo ParametricEQ.txt   # exact curve via Equalizer APO, if you installed it
eposctl surround on
eposctl reverb 30                # percent
eposctl gate 40                  # percent
eposctl --device 1395:0303 status

eposctl info                     # name, serial, firmware, battery, sidetone (HID)
eposctl sidetone [0-255]         # show or set sidetone level
eposctl noise-reduction [0-2]    # headset mic noise reduction: off, medium, strong
eposctl auto-off [on|off]        # H3PRO: switch itself off when idle
eposctl monitor [--raw]          # print headset events (read-only)
eposctl report [--query]         # read-only device report for a GitHub issue
eposctl suite [on|off]           # the official Gaming Suite's service and app (off keeps the driver)
eposctl raw --probe              # read-only HID queries, for protocol research

eposctl audio                    # Windows playback/recording devices, * = default; channels of the headset
eposctl audio default speaker    # make a device the default (part of its name)
eposctl audio default mic --input
eposctl audio sessions           # programs playing on the default device, with volume
```

The installer puts `eposctl.exe` in `%LOCALAPPDATA%\Programs\eposctl` (the default folder).
From Git Bash, write paths with forward slashes (`D:/tools/eposctl.exe`).

Sidetone: on the H3PRO used for testing, sidetone was inaudible at every level,
from both the official app and eposctl, although the headset accepts and reports
the value. Reports from other units are welcome.
</details>

## How it works

The EPOS APO (`EAPO.dll`, loaded by `audiodg.exe`) reads its settings from a
named shared-memory block that the official service used to write. eposctl
writes the same block directly. Battery, firmware and sidetone go over HID to
the dongle. [docs/protocol.md](docs/protocol.md) has the layout and the
evidence for each field, and [ROADMAP.md](ROADMAP.md) has what comes next.

Prior art: [eposwitch](https://github.com/Ad-Bean/eposwitch) talks to the
official service over its named pipes. Its notes were a useful reference.

## Building

```sh
cargo build --release
```

With only MinGW (no MSVC build tools), use the GNU toolchain:
`rustup override set stable-x86_64-pc-windows-gnu`.

## Contributing

Bug reports, device reports and pull requests are welcome. If eposctl brought
your headset back to life, **a ⭐ helps other EPOS owners find it.**

## License

[MIT](LICENSE)
