# LINUX-808 mechanics sheet

## Sound engine since 0.9.1

What changed in `src/synth.rs` compared with LINUX-808 0.7.0. Where this section and the tables below
disagree, this section is right.

Reference: Michael Fischer's TR-808 sample set (1994, one real machine, each knob at 0 / 2.5 / 5 / 7.5 / 10).
The recordings were only measured. None of them is in this repository, and no sound is a sample.
One machine is one set of component tolerances, so another TR-808 will differ a little.

| Sound | Before | Now | Recording |
|---|---|---|---|
| Bass drum pitch | fixed 56 Hz | falls 62 → 50 Hz (first five cycles average 57) | 63 → 50 Hz |
| Bass drum, DECAY 0 / 2.5 / 5 / 10, time to −20 dB | 47 / 118 / 296 / 779 ms | 39 / 117 / 351 / 967 ms | 38 / 116 / 474 / 1122 ms |
| Bass drum, second hit while ringing | started again from zero | adds to the ring, no click | – |
| Cowbell spectral centre | 2001 Hz | 792 Hz | 878 Hz |
| Cymbal spectral centre (knobs at 5) | 4308 Hz | 7487 Hz | 7844 Hz |
| Closed hat spectral centre | 7563 Hz | 10402 Hz | 10873 Hz |
| Snare heads | 238 and 476 Hz, both about 26 ms | 172 Hz (28.4 ms) and 339.6 Hz (9 ms) | the same |
| Snare, snappy tail to −40 dB (knobs at 5) | 322 ms | about 120 ms | 131 ms |
| Open hat (DECAY 5), −20 / −40 dB | 435 / 897 ms | 351 / 382 ms | 334 / 360 ms |
| Clap | slaps 10 ms apart, short tail | 11.5 ms apart, longer tail | 11.5 ms |
| Aliasing of a 997 Hz square at 48 kHz | −17.7 dB | −52.3 dB | – |

- Metal oscillators: 210.2, 284.0, 345.4 and 486.2 Hz, read from the recordings; 540 and 800 Hz from the
  service manual. They no longer start at the same point on every hit.
- The squares are band-limited (32-point windowed-sinc steps), about 0.3 ms late.
- Snare: the service manual gives 238 and 476 Hz, but this machine rings at 172 and 339.6 Hz. Both
  heads were fitted on the recordings for each TONE position, and SNAPPY follows the measured knob curve.
- Low-CPU mode keeps the cymbal and hats at the full sample rate.

Still different: the cymbal with TONE at 10 dies away faster than the recording (138 against 214 ms
at DECAY 0), and the soft clippers (GAIN above the centre, limiter) are not oversampled.


### Since 0.10.0

Page numbers refer to the [TR-808 service notes](https://manuals.fdiskc.com/flat/Roland%20TR-808%20Service%20Manual.pdf)
(Roland, 1981), linked and not copied here.

**Toms and congas.** One damped resonator each, fitted on the recordings at five TUNE positions. The pitch
starts a little higher when the ring is loud (diodes across the network, service manual p.6).

| | Pitch, TUNE 0 to 10 | Ring (time constant) |
|---|---|---|
| Low / mid / high tom | 81–99, 125–154, 170–212 Hz | 86, 56, 41 ms |
| Low / mid / high conga | 185–225, 259–319, 375–466 Hz | 77, 39, 34 ms |

**Rim shot.** Two resonators (492 and 1709 Hz) hit the swing-type VCA so hard that it switches between two
levels; it starts 0.6 ms after the trigger and stops after about 10 ms. **Claves.** 2422 Hz, cut after about
32 ms. **Maracas.** The noise swells for about 22 ms and stops at once.

**Shared oscillators.** Cymbal, hats and cowbell listen to one set of six oscillators that never stops. The
cowbell uses a pair of its own only when its TUNE (not on the machine) is moved.

**Accent.** It raises the trigger pulse: about 4 V without accent, 4 to 14 V along the knob (p.4). Accented hits
click more, bend further and saturate more. Loudness follows the manual's table; how much of the accent goes
into the circuit and how much is plain level is estimated. The manual (p.5) links the bass drum's fast first
half cycle to the accent; here it is on every hit, as in the recordings, whose accent setting is not known.

**Age** (OPTION, off by default). Fixed errors per machine (pitch up to 3 %, oscillators up to 4 %, small DECAY
and TONE offsets), slow drift, more spread per hit, and a supply that dips on loud hits. Not measured.

## Accent trigger

The machine's trigger sockets were meant for other gear. On "Egypt, Egypt" one of them went into the mixing
desk by accident and stayed on the record. OPTION → Accent Trigger… gives that here:

- a pulse on every lit step of the TOTAL ACCENT row, also where no instrument plays, off by default;
- LEVEL of its own, so it works with the ACCENT knob at zero;
- TONE from the bare pulse (the default) to a "zap". The pulse is two clicks of opposite sign, 15.3 ms apart, with
  the length and shape measured on that record, where it is heard alone; the service notes say about 20 ms;
- its own stereo output, Sub 12, in the multi-out layout;
- a MIDI note (60 by default, 15 ms) for other instruments, plug-in only.

SOLO on an instrument silences it. The shape is a formula fitted to the measurement, not a sample, and includes
the effect of that studio's desk. The zap is not measured. On the record the pulse falls on steps 1, 3 and 4 of every
beat, which fills in the fast notes between the hi-hats. The MIDI file export leaves the trigger out; the audio
export includes it.

## Evidence used

- **Installer stub** `Setup TR-808 v1.0.6.exe`: Inno Setup 5.5.7. Entry `0x4117dc` only
  checks the setup-data marker (ev_2939f840…).
- **Installed plug-in** (reference/TR-808): `TR-808.vst3` (Win64 PE, MSVC), the
  owner's manual, and the panel scripts and bitmaps.
  - `Script/ScriptView.xml`: main window 1600×940, compact 1600×596, with edit
    1600×1170. The layout of `panelBaseExpand.png` and `panelPatternEdit.png` was
    rebuilt by drawing it (no original artwork, logo or brand name is used).
  - Colours sampled from the bitmaps: step keys red (240,85,69), orange
    (249,138,58), yellow (229,204,79), white (232,222,196); level knobs (239,84,53);
    body (45,46,46); grey boxes (171,175,175).
  - Manual: knob layout per instrument, the PANEL view (GAIN/PAN/TUNE), A–H
    variations with Shift-chaining, per-instrument LAST STEP, WEAK, FLAM
    (TYPE1 = 0 ms, TYPE2–9 = 20–48 ms in 4 ms steps), SUB STEP (duplets,
    triplets, quadruplets), per-instrument SHUFFLE multiplied by the main SHUFFLE,
    mute/solo (solo wins), Position Lock to DAW, the MIDI note map and the CC map.
  - `FUN_180495a00` (Ghidra, 4524 lines) registers the sound engine's
    control points by name (strings 0x180a9b258–0x180a9b6e8). That gives the
    structure of each voice:
    - BD: `BD DECAY`, `BD Q2`, `BD QMod`, `BD QModFall`, `BD FcModFall`, `BD Tune Control`,
      `TONE`, plus output filter `OutFc/OutQc/OutGc` → a resonator whose DECAY sets the Q,
      with a Q modulation and a falling frequency modulation at the attack, and a
      low-pass TONE filter on the output.
    - SD: `Sd Body0/Body1 Fc/Q MOD`, `SD Body0Lev/Body1Lev`, `SD Snppy`,
      `Sd Snappy Fall0/1/2 MOD` → two body resonators and a noise "snappy" path
      with a three-stage falling envelope.
    - Toms/congas: `Decay`, `Attack`, `Cutoff Tune`, `Resonance Tune`, `Noise Level`, `Env2 Rise`.
    - RS: `Rs BPF02`, `Rs BPF04` (two band-pass resonators), `Rs ENV Fall Mod`.
    - Claves: `Cv BPF02`, `CL ENV Fall Mod`. Maracas: `Ma HPF02`, `Ma ENV Fall MOD`.
    - CP: `Cp BPF01` band-pass and `Cp LPF06` low-pass.
    - CB: `Cb Osc1/Osc2 freq mod`, `Cb Decay Cntrol`, `Cb Hpf2 Fc/Q`.
    - CY: `Hpf6`, `Hpf9`, `Lpf3`, `Cy ENV3 Fall0`. OH/CH: `BPF1 Fc/Q`, `LevAdj for Tune`.
    - Bridged-T block names: `BtRx`, `BtFc`, `BtQc`, `BtGc`.
  - The tone table in `.data` (0x180d0ca4c…) only maps tone names to engine types
    (1 BD, 2 SD, 3 tom, 4 RS, 5 CP, 6 hats, 7 cymbal, 8 conga, 9 claves, 10 maracas,
    11 cowbell). It holds no circuit values.
  - The circuit values themselves are not plain constants in the code. They're
    built inside very large functions that Ghidra can't decompile (for example
    `sub_1800ae1e0`, 14k lines). So every **number** below is still *estimated*.
    The *structure* follows the names above.

## Voices — numbers from the service manual

Source: `reference/Roland TR-808 Service Manual.pdf` (scanned). Page 14 "Checking
voices" gives the amplitude (normal / full accent, Vpp), frequency (tuning low/mid/high)
and decay time (time until the wave falls to 1/10 Vpp, so τ = T / ln 10). Pages 5–6 give
the circuit description. Where the plug-in adds a knob that the hardware doesn't have
(for example TUNE on the bass drum), the hardware value sits at the knob's centre.

| Voice | Vpp normal / accent | Frequency (Hz) | Decay T (ms) | Circuit (p.5–6) → model |
|---|---|---|---|---|
| BD | 3.5 / 10 | 56 | 50 / 300 / 800 (DECAY) | bridged-T; right after the trigger the time constant is halved → half a cycle at 2×f, then a re-trigger and decaying 56 Hz; TONE = output low-pass |
| SD | 3 / 10 | 238 (L) + 476 (H) | 60 | two bridged-T; TONE (VR8) = their ratio; SNAPPY (VR9) = noise envelope amount |
| LT / MT / HT | 3.5 / 12, 3 / 11, 3.5 / 12 | 80-90-100, 120-135-160, 165-185-220 | 200, 130, 100 | bridged-T with diodes: higher pitch while loud, falls as it decays; pink noise with a slightly longer decay mixed in |
| LC / MC / HC | 3.5 / 12, 3 / 10, 3.5 / 12 | 165-185-220, 250-280-310, 370-400-455 | 180, 100, 80 | same circuit, no noise |
| RS | 3 / 10 | 1667 + 455 | 10 | two networks into the swing-type VCA (R107/C24) → many high harmonics |
| CL | 2.5 / 8 | 2500 | 25 | high-Q bridged-T |
| CP | 6 / (2 printed, 12 used) | — | 100 | noise → band-pass IC21 → two VCAs: sawtooth (IC22, three slaps in a 30 ms pulse, exponential) + reverb (Q70) |
| MA | 3 / 5 | — | 25 – 35 | gated noise → high-pass Q68 |
| CB | 3.5 / 12 | 800 + 540 | 50 | two Schmitt-trigger squares → VCAs → filter IC2; envelope with an abrupt drop after the attack (R82/C34 ∥ C9) |
| CY | 3.5 / 7 | — | 350 / 800 / 1200 | six squares → IC3 low/high range; high range split: Q16 highest/short, Q17 lower/controllable; TONE (VR4) = level ratio |
| OH | 3.5 / 7 | — | 90 / 450 / 600 | high range → gate Q27 → filter Q26; CH ends the OH decay (Q23 via R173) |
| CH | 3 / 6 | — | 50 | same source → gate Q30 → filter Q31 |

Still estimated (not in the manual's table): the filter corner frequencies (BD tone 200–5000 Hz,
SD noise HPF 1.8 kHz, CP band-pass 1 kHz, CB filter 2.64 kHz, cymbal and hat bands 3.44/7.1 kHz),
the snappy three-stage envelope, the clap sawtooth shape details, the tom pitch glide (8 %),
the six metal oscillator frequencies (205.3, 304.4, 369.6, 522.7, 540, 800 Hz; 540/800 match the CB row),
and the CP accent level.

Checked by the `matches_service_manual` and `raw_peaks` tests: every voice's peak equals its
Vpp row, and the decay times and frequencies land within 10 % and 3 % of the table.

- Accent: at full ACCENT a voice reaches its "accent" Vpp; in between it scales linearly.
- Weak beat: level × 0.5 (estimated). Flam: grace hit × 0.6, then the main hit.
- LEVEL law: squared. Volume: volume² × 1.6, then a soft limiter. 1 V = 0.25 of digital full scale.

## Sequencer

- 16 patterns × 8 variations (A–H) × 12 rows (TOTAL ACCENT + 11 instruments) × 16 steps.
- LAST STEP per row and variation. Every row loops on its own (polymeter).
- Variation chain: Shift-click several of A–H and they play in turn.
- Pattern and variation changes take effect at the next measure (4 beats of the
  scale). MIDI notes 24–31 switch right away.
- Scales: 1/16 (4 steps/beat), 1/8T (3), 1/32 (8), 1/16T (6).
- Swing: odd steps are delayed by SHUFFLE × instrument shuffle × 1/3 step (estimated maximum).
- Position Lock to DAW: the plug-in plays and stops with the DAW, and the step comes
  from the DAW's beat position, so patterns line up with the bars.
- MIDI notes: 24–31 A–H, 32 start, 33 stop, 35/36 BD, 37/75 RS, 38/40 SD, 39/70 CP,
  41/43/64 LT, 42/44 CH, 45/47/63 MT, 46 OH, 48/50/62 HT, 49 CY, 51/56 CB.
- MIDI CC: 7 volume, 9 shuffle, 20/21/23/24 BD tune/tone/decay/level,
  25/26/29 SD tone/snappy/level, 46/48 LT, 49/51 MT, 52/54 HT, 57 RS, 60 CP,
  63 CH, 71 accent, 81/82 OH, 83/84/85 CY, 86/88 CB.

- AB mode (per pattern; from the hardware TR-808, which the plug-in lacks): variations pair up
  as A+B, C+D, E+F, G+H and play as one 32-step sequence. Choosing either half plays the pair.
  The A half always runs 16 steps; LAST STEP is set in the B half (17–32). The edit window
  shows the pair as one 32-step grid.

## Option menu (manual p.12) and panel

- PANEL view shows GAIN / PAN / TUNE only; the alternate-sound switches are hidden there
  (they used to cover the TUNE knobs and catch the mouse). PANEL is also in the edit window.
- Layout Original / Compact: Compact leaves out the name band at the top (118 units) and the
  margin under the pads (48 units); knobs and buttons keep their size.
- Initialize / Clear MIDI Control Mapping; MIDI Learn on any knob (right-click → Learn MIDI CC /
  Forget MIDI CC, manual p.11). One CC per knob; a learned CC drives only that knob.
- Position Lock to DAW (see above).
- Drag & Drop Pattern as MIDI / Audio: a plug-in window on Linux cannot hand a drag to the DAW, so
  right-click A–H exports the variation (or the AB pair) to ~/LINUX-808/Export as a MIDI file
  (format 0, 96 ppq, channel 10, notes as in the table above, velocity 100 / accent 127 /
  weak 50) or as a 24-bit 44.1 kHz WAV loop (rendered twice, the second pass kept so tails wrap).
- Optimize for Lower CPU Usage: the voices run at half the sample rate (linear interpolation);
  noise is scaled by √½ so it stays as loud. Measured loudness vs normal: 0.92–1.02 for all
  voices except the hi-hats (0.75; their top octave is lost).
- Sub Output: the plug-in offers a multi-out layout (main mix + 11 stereo sub outputs, the
  manual's p.8 table: 1 BD, 2 SD, 3 LT/LC, 4 MT/MC, 5 HT/HC, 6 RS/CL, 7 CP/MA, 8 CH, 9 OH,
  10 CY, 11 CB) and a stereo-only layout. Ticked instruments leave the main mix; if the DAW
  gives no sub outputs they stay in the main mix.
- Per-instrument output, visible on the panel (plug-in): an OUT button on every row of the edit
  window (MIX or SUB n, click to switch), a right-click menu on each instrument's name plate, and
  an orange "SUB n" tag under the plate while the instrument plays from its own output. Checked
  by loading the CLAP like a host: 12 stereo output ports (mix + Sub 1–11).
- GAIN (original: sp.saveKit.INSTn BOOST, 0–255, centre 128, shown −128…127) and PAN
  (0–255, shown L128…0…127R) read out as in the original. Gain law here: linear amplitude,
  0…2× — measured +5.8 dB at 127 and −6.0 dB at −64, the same for every instrument (clap +5.5 dB,
  limiter). The original's curve is not readable from its files and it cannot be run here
  (open question unk_464f5777e1f5fd5e).
- OPTION / HELP / ABOUT are also in the edit window.
- Flip Scroll Direction: the mouse wheel turns knobs and the tempo the other way.
- Banks (manual p.9–10): Memory Select has BANK Save / Load / New / Delete; a bank file
  (~/LINUX-808/Banks/*.l808bank) holds all 16 patterns and 16 kits.

## Not built

- TR-8S Send / Get Pattern and Setup: needs Roland's TR-8S hardware and its private protocol.
- Authentication: Roland's licence check; not wanted here.
- Banks hold 64 patterns and 64 kits (the original holds 128 of each), and the list edits
  memories directly instead of READ / WRITE.

## The original's presets (converted from its preset bank file)

- The bank file is a list of 128 kit records (2657 bytes) then 128 pattern records (48931 bytes),
  each a 16-byte name followed by the values of the original's script structures in order
  (1 byte, or 2 / 4 / 8 nibbles per value); sizes match the script exactly (+16).
- 32 preset patterns ("Preset 001"–"032") and 10 preset kits (808 Basic Kit 1/2, Drive Kit 1–4,
  Long BD, HighTuned, HighTunedCng, LowTunedCng) are built in as memories 1–32 and kits 1–10;
  LINUX-808's own patterns and kits follow. Older saved songs get the presets added in free slots.
- Step value: low byte = level (0x50 normal, 0x32 weak), bits 8–11 = sub step 2/3/4 hits,
  bit 15 = flam; value 1 in bits 8–11 (28 steps, all in a few patterns) is read as flam (estimated).
- ACCENT bit 0 = step 1: 794 hits fall on accents that way against 395 the other way round.
- Rows INST01–11 = BD SD LT MT HT RS CP CH OH CY CB. Scale 0 = 1/16T, 1 = 1/8T, 2 = 1/16,
  3 = 1/32 (the 12-step preset 007 fits one bar only as 1/8T). SHUFFLE 128 = none.
- Kits: LEVEL/TUNE/DECAY/PAN from each instrument (0–255), GAIN from BOOST, BD TONE from
  "BD ATTACK", SD TONE from the SD tune value, SD SNAPPY, CY TONE from the CY tune value;
  sound choice 9/10/11 = congas, 16 = claves, 18 = maracas.
- A preset pattern brings its tempo and swing when picked (as in the original); own patterns keep
  the current tempo.

## GAIN drive

- The "Drive" preset kits raise every GAIN (BOOST 158–247 instead of 128) and lower LEVEL by about
  half, and the person reports the original distorts at maximum GAIN: so GAIN above the centre
  drives each instrument into a soft clipper (up to +18 dB of drive, ceiling 1.5). Measured from
  centre to maximum: +8 to +15 dB and a clearly changed waveform; below the centre GAIN only turns
  the sound down. The exact curve of the original is not known (it cannot be run here).
- PLAY strip in the edit window: A–H and pattern ◀ ▶ choose what plays while editing.

## The original's artist / style banks

- Converted the same way from the bank files added to the reference folder (version 1.1.4 data):
  Pharaoh Love, Desert Prince, A Man Named G, J. Rooftile, Dyna Two, Techno,
  Dark Techno, Modern Hip Hop Beats (renamed so no artist names are used) — 32 patterns each (Techno 33) and 10–33 kits each.
  They are built in and picked from Memory Select → BANK → Load…; the preset bank stays the start.
- The original's AC LEVEL knob is stored in each pattern (control table: "fm.ptn.ptnCmn.ACCENT" →
  "AC LEVEL"), so a pattern from these banks also sets the ACCENT level when picked. Values vary
  per pattern (0–255); 0 means accents add nothing, as in the original.
- Pattern kit references are almost all 1, so patterns don't switch the kit; in the artist banks
  pattern n and kit n share a name (e.g. "The Beat" / "The Beat Kit").

## SUB OUTPUT panel

- The original opens a modal "SUB OUTPUT" panel from OPTION (ScriptView: panelType subOutA, 11
  subOutButton controls, instId 0–10, value vm.vs.subOut = one bit per instrument, saved with the
  project). Each lit button takes that instrument off the main output and onto its own output.
- LINUX-808 has the same panel (OPTION → Sub Output…), buttons in output order Sub 1–11
  (BD SD LT MT HT RS CP CH OH CY CB); outputs 1-2 = mix, Sub n = outputs 2n+1 / 2n+2.

## Audit against the original's panels (ScriptView.xml / ScriptViewCommon.xml)

Every panel and control of the original was listed and checked against LINUX-808.
- Added after the audit:
  - BANK ◀ ▶ (ManagePatchBank dec/inc).
  - BANK Import… / Export… (ManagePatchBank import/export). Import reads LINUX-808 banks and the
    original's .bin bank files. The reader is in bankfile.rs and was checked against all nine
    converted banks: weak step = level < 64, swing = max(0, (raw − 128) / 127), and empty slots
    are named "----------------".
  - SAVE the current pattern or kit into a chosen slot (ManagePatch save,0/1).
  - MIDI CTRL Input / MIDI CTRL Output (setupButton midiIn/midiOut).
  - The SUB OUTPUT panel.
  - Level meter split into L and R bars (barGraphL/R).
- Already present: Layout, DAW sync, drag & drop as MIDI/audio, Help, About, PANEL
  (GAIN/PAN/TUNE), LAST STEP / WEAK / FLAM + spacing / SUB STEP + type, SCALE, mute/solo,
  per-instrument shuffle, TOTAL ACCENT, A–H, the pads, rename, invert wheel.
- Stand-alone Setup, added later: Sample Rate (44.1 / 48 / 88.2 / 96 kHz, as in the original's four
  sampleRate values; the output reopens at the new rate) and MIDI Input through the ALSA sequencer
  (client "LINUX-808", port "MIDI In"; all devices, none, or one device). Checked by sending a
  note-on 36 and CC 7 with aplaymidi: both arrived and were decoded.
- Not reproduced: activation/login panels (Roland account).

## TEMPO control

- ◀ ▶ next to the TEMPO display (±1 BPM, Shift ±0.1), TAP (average of the last 2–5 taps,
  restarting after a 2 s pause), double-click the display to type, drag or scroll as before.
- In the plug-in the DAW's tempo is used while "Position Lock to DAW" is on. With it off, LINUX-808
  plays at its own TEMPO (before this change it always took the DAW's tempo).

## LINUX-808's own banks

- "LA Electro": 16 patterns (A groove, B variation, C fill, D break) and 8 kits, written from
  scratch for LINUX-808 in the style of 1980s Los Angeles electro-funk (tools/make_la_electro.py).
  A 17th pattern, "Nile Electro", with a ninth kit, follows the rhythm and tempo of a 1984 electro record, worked
  out by measurement. It plays in AB mode and switches the accent trigger on; picking another pattern brings the
  earlier trigger settings back.
  Nothing in it comes from the original's banks. It ships in every build, including the public
  packages, under BANK → Load… → "LINUX-808's own banks" (and BANK ◀ ▶).
