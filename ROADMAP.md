# Roadmap

Plans, not promises. Items that need reverse engineering are marked **RE**.

## 0.1.1: release basics

- [x] CI build, tagged releases with prebuilt binaries
- [x] `eposctl report` and a device-report issue template, to collect data for other models
- [x] MOVIE preset curve

## 0.2: everyday features

- [x] Live microphone level meter and spectrum on the Mic page (APO meters at `0x440`,
      with the mic monitor flags switched on while the page is open)
- [ ] Noise-gate threshold drawn on the meter (needs the gate's percent-to-dB mapping)
- [x] Low-battery notification at 20 / 10 / 5 %, once per level, reset when charged
- [x] Surround toggle in the tray menu
- [x] EQ undo and A/B compare

## 0.3: automation

- [x] Per-application presets: switch preset when a given program comes to the foreground,
      with a default preset. Manual changes are kept until the foreground program changes.
- [x] Global hotkeys (next/previous preset, surround on/off)
- [x] Export and import presets as JSON

## 0.4: things the official suite never had

- [x] Switch the Windows default playback/recording devices when the headset is turned off
      and back on (the dongle stays plugged in, so Windows does not notice on its own)
- [x] Battery runtime estimate from the measured drain rate
- [x] Game/voice balance over the per-program volumes in the Windows mixer (software ChatMix),
      with hotkeys

## 0.5: games

- [x] Footstep presets for VALORANT, Delta Force, Call of Duty and PUBG
      (from community sources, tuned for the H3 series; not yet tried in game)
- [x] Import of Equalizer APO / AutoEQ files

## 0.5

- [x] Microphone mute by hotkey, smart button and tray menu, with an on-screen hint and a tone
- [x] Per-program rules that also carry the microphone, sidetone and balance settings
- [x] Lower the game while voice chat is talking
- [x] Name and battery on screen when the headset connects; pause media when it is switched off
- [x] A preset for noise cancelling on and one for off
- [x] Play / pause on the smart button
- [x] A warning when surround is on but Windows sends the headset something other than 7.1
- [x] The official app's Warm and Clear voice presets for the microphone EQ

## Research track (runs alongside the above)

- [x] Microphone noise reduction in the headset (`0A/11`, 0-2; values from the official UI),
      in the CLI (`eposctl noise-reduction`) and on the Mic page
- [x] Auto power-off on the H3PRO (`01/20` reads it, `01/1F` sets it; other models use `08/EF`),
      in the CLI (`eposctl auto-off`) and on the Device page. Reading was tried on an H3PRO; setting was not.
- [x] `eposctl raw` (and `raw --probe`): send read-only HID requests to decode the unknown getters
      (`0A/12`, `0A/17`, `01/14`, `06/14`). Setters (`0A/11`, `0A/16`, `06/32`)
      are tried one at a time with read-back, because they may persist on the headset.
      Likely candidates: prompt volume, mute tone, ANC control.
- [x] Centre frequencies of the 9 EQ bands (62.5 Hz to 16 kHz, octaves; from `EAPO.dll`),
      and AutoEQ / Equalizer APO import
- [x] How the bands interact (the APO's 9x9 interaction matrix, from `EAPO.dll`), so imported
      curves are least-squares fitted instead of sampled at the centres
- [x] Parametric EQs with more bands than nine: exact via Equalizer APO (`eposctl eqapo`)
- [ ] Parametric EQ editor in the GUI (any number of bands; 9-band fit or Equalizer APO)
- [x] Offsets of the remaining APO fields (`hrtf_preset`, noise reduction, HPF, speech
      compressor; from the settings serialiser in `EAPO.dll`)
- [x] Measure them on the H3PRO: the gate and the mic EQ need their enable flags
      (fixed); noise reduction and HPF do nothing measurable; the compressor (preset 2)
      makes speech much quieter
- [ ] `hrtf_preset` values and the other compressor presets

## Living next to the official software

- [x] Switch the Gaming Suite's service and app off (and back on) from Settings or
      `eposctl suite`, keeping the driver: the APO creates its shared memory itself

## Distribution

- [x] Installer (Inno Setup, per user, no admin): Start menu, optional start with Windows,
      uninstaller; offers Equalizer APO (pinned version and SHA-256) when the EPOS driver is missing
- [x] Continuous delivery: bumping the version in Cargo.toml on main releases the installer; also a manual "Run workflow" button and v* tags
- [x] Update notice in the app (once a day, can be turned off); it never installs by itself
- [ ] Code signing (removes the SmartScreen warning; needs a certificate)

## Later

- [x] GSP 370: battery and sidetone over the dongle's serial port (experimental, untested)
- [ ] Confirm the GSP 370 with an owner; more EPOS models, driven by device reports

## Not planned

- Own audio processing (AI noise suppression, parametric EQ, a custom APO or virtual
  device). Pair eposctl with Equalizer APO or NVIDIA Broadcast instead.
