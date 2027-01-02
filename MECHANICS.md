# LINUX-8080 mechanics sheet

## Sound engine since 0.9.1

What changed in `src/synth.rs` compared with LINUX-8080 0.7.0. Where this section and the tables below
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
| Cymbal spectral centre (knobs at 5; before 0.11.1) | 4308 Hz | 7487 Hz | 7844 Hz |
| Closed hat spectral centre | 7563 Hz | 10402 Hz | 10873 Hz |
| Snare heads | 238 and 476 Hz, both about 26 ms | 172 Hz (28.4 ms) and 339.6 Hz (9 ms) | the same |
| Snare, snappy tail to −40 dB (knobs at 5) | 322 ms | about 120 ms | 131 ms |
| Open hat (DECAY 5), −20 / −40 dB | 435 / 897 ms | 351 / 382 ms | 334 / 360 ms |
| Clap | slaps 10 ms apart, short tail | 11.5 ms apart, longer tail | 11.5 ms |
| Aliasing of a 997 Hz square at 48 kHz | −17.7 dB | −52.3 dB | – |

- Metal oscillators (changed in 0.13.0): 429.1, 564.1, 756.8 and 1035.9 Hz, plus 550.4 and 824.9 Hz for the cowbell
  (the service manual trims those two to 540 and 800 Hz). Earlier versions had the first four at 210.2, 284.0, 345.4 and
  486.2 Hz, about an octave too low: only their even harmonics are on the recordings. They no longer start at the same
  point on every hit.
- The squares are band-limited (32-point windowed-sinc steps), about 0.3 ms late.
- Snare: the service manual gives 238 and 476 Hz, but this machine rings at 172 and 339.6 Hz. Both
  heads were fitted on the recordings for each TONE position, and SNAPPY follows the measured knob curve.
- Low-CPU mode keeps the cymbal and hats at the full sample rate.

The cymbal was fitted again in 0.11.1, against 25 recordings of another real machine (five TONE by five DECAY
positions, accented, individual output, 96 kHz). Knobs at 5: spectral centre 8044 Hz against 7991 Hz, time until
only −20 dB of its energy is left 1151 against 1169 ms. In circuit mode: 7680 Hz and 1357 ms.

## Fitted again in 0.12.0

The other voices were fitted against the same set: one real machine, accented hits, individual outputs, 96 kHz. The
bass drum was fitted to the waveforms themselves (25 recordings, average correlation about 0.98); the others to the
energy in 7 to 14 frequency bands over time. The table gives the average difference between the spectra (rms over
the bands within 30 dB of the total, knobs at 5 unless given).

| Voice | 0.11.1 | 0.12.0 | Circuit, 0.11.1 | Circuit, 0.12.0 |
|---|---|---|---|---|
| Bass drum | 2.2 dB | 0.7 dB | 1.6 dB | 1.6 dB |
| Snare | 2.1 dB | 1.0 dB | 5.7 dB | 1.6 dB |
| Open hat | 3.0 dB | 1.2 dB | 2.5 dB | 2.0 dB |
| Closed hat | 3.3 dB | 1.3 dB | 2.8 dB | 0.6 dB |
| Cowbell | 4.8 dB | 1.4 dB | 4.2 dB | 1.1 dB |
| Clap | 2.7 dB | 1.7 dB | 4.3 dB | 2.2 dB |
| Claves | 5.1 dB | 2.1 dB | 1.4 dB | 1.4 dB |
| Maracas | 3.8 dB | 0.8 dB | 3.2 dB | 3.3 dB |
| Rim shot | 2.0 dB | 2.0 dB | 5.8 dB | 1.8 dB |

The bass drum's time to −20 dB is now 42 / 256 / 527 ms at DECAY 0 / 5 / 10 (recordings: 40 / 286 / 572 ms). The
machine measured earlier rang for 1122 ms at DECAY 10, so this differs a lot from one machine to another. The first
table above describes the versions before 0.12.0.

## Fitted again in 0.13.0

The band averages used for 0.12.0 hid real errors, so this version was compared more finely: 36 quarter-octave bands by
19 stretches of time, at 48 kHz through the whole engine, for all 116 knob positions recorded. The figure is the weighted
rms difference in dB, over what lies within 45 dB of the loudest point. Two hits of the same real machine differ by about
1.6 (closed hat), 2.8 (cowbell) and 3.6 (clap).

| Voice | 0.12.0 | 0.13.0 | Circuit, 0.12.0 | Circuit, 0.13.0 |
|---|---|---|---|---|
| Bass drum | 1.6 | 1.6 | 2.7 | 2.6 |
| Snare | 3.4 | 2.4 | 3.9 | 2.7 |
| Low / mid / high tom | 2.0 / 2.7 / 3.9 | 1.7 / 1.6 / 1.2 | 4.1 / 5.2 / 5.1 | 1.6 / 2.3 / 2.8 |
| Low / mid / high conga | 2.6 / 4.7 / 7.3 | 0.4 / 0.6 / 0.8 | 5.1 / 3.5 / 4.8 | 2.9 / 1.9 / 1.9 |
| Rim shot | 4.3 | 2.3 | 11.1 | 2.3 |
| Claves | 11.3 | 0.7 | 2.2 | 2.0 |
| Clap | 4.1 | 3.9 | 4.2 | 4.2 |
| Maracas | 2.6 | 2.4 | 4.1 | 2.9 |
| Cowbell | 6.4 | 3.9 | 4.8 | 3.6 |
| Cymbal | 4.1 | 3.5 | 3.7 | 3.3 |
| Open hat | 3.5 | 2.8 | 3.6 | 3.3 |
| Closed hat | 2.7 | 2.8 | 2.5 | 2.3 |

- Oscillators: the comb of harmonics was read from 25 cymbal recordings and checked on another machine's recordings and
  on Roland's plug-in. All three have one near 421–429 Hz, 564–630, 684–757 and 973–1038. Both odd and even harmonics
  are there, so the waves are not even squares: they are high for 31 to 46 % of the cycle.
- Toms (p.9): the diodes D80/D81 go to the far end of the TUNING pot, not to its wiper, so they always see the full 500 Ω.
- Rim shot (p.9): Q63 with C121, C122, R322 and R325 is a resonant high-pass (589 Hz, Q 2.9) loading Q62's collector;
  Q61 with Q74 is the mute. The normal engine now runs this circuit too.
- Snare (p.9): Q48 is a swing-type VCA and Q49 a resonant high-pass (2.75 kHz).
- Accent (p.4): the voicing board's trigger spans 7–14 V, not 4–14 V, for cowbell, cymbal and hi-hats.

### Circuit Simulation in 0.15.0

Same figure as above, accented / unaccented hit (the recordings are all accented):

| Voice | 0.14.1 | 0.15.0 |
|---|---|---|
| Clap | 4.1 / 4.1 | 3.8 / 4.9 |
| Snare | 3.1 / 4.8 | 3.0 / 4.1 |
| Low / mid / high tom | 2.7 / 3.0 / 3.8 | 2.1 / 2.6 / 3.3 |

- An unaccented clap now has less reverb, because C139 and C143 charge to the trigger's height. The recordings can't
  confirm by how much.
- Snare: with SNAPPY at 0, R199 leaves too little for Q47 and D54 to pass, so there is no noise, as on the recordings.

## Main mix, 0.14.0

- The jack board mixes through R5 22 k (BD), 33 k (SD, toms, RS/CL, CP/MA), 47 k (CB, CY, CH) and 56 k (OH), so the metal
  arrives 6.6 to 8.1 dB below the bass drum (p.13). Until 0.13.0 all voices were added evenly.
- MIX_DB starts from that and is set so that the loudest 50 ms of each voice, against the bass drum, match Roland's plug-in
  at equal LEVEL. Snare, toms and rim shot end up louder than the resistors alone would give.
- In Roland's plug-in a full snare (+0.566, −0.566) and the clap (0.566) stop at the same peak, 2.6 dB above the bass
  drum's (0.419): CEILING.
- Check, the same two bars on both (share of the energy per band, dB):

| | 30–120 Hz | 120–300 | 300–800 | 800–2.5 k | 2.5–6 k | 6–18 k |
|---|---|---|---|---|---|---|
| Roland's plug-in | −1.0 | −9.4 | −17.1 | −14.7 | −18.6 | −17.4 |
| 0.13.0 | −1.4 | −13.8 | −18.4 | −10.8 | −16.1 | −9.4 |
| 0.14.0 | −0.8 | −10.7 | −17.9 | −14.8 | −18.3 | −16.1 |

Still different: the soft clippers (GAIN above the centre, limiter) are not oversampled.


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
and TONE offsets), slow drift, more spread per hit, and dried-out supply capacitors (see below). Not measured.

**Shared supply.** All voices run off one ±15 V supply (p.13): a transformer, a bridge rectifier, the
1000 µF capacitors C12/C13 and a TA7179P regulator. That is how the voices act on each other beyond the
shared oscillators, the accent and the hi-hat choke: every sound draws current from it, mostly through its
output (1 kΩ, p.1) into whatever is plugged in. The regulator's figures (p.2: 5 mV over 0–50 mA, 75 dB ripple
rejection) mean that on a working machine the rail moves only by microvolts, which you can't hear. The service
notes (p.14, DC SUPPLY) describe the two ways it goes wrong: low-impedance loads on many jacks pull the supply
down when loud voices play together, and extra ripple on the line makes the TEMPO clock unstable. Both are
here. With Age the capacitors lose capacity and the ripple at twice the mains rate (50 Hz mains) grows; once its
troughs reach the regulator's 18 V minimum input, the rail follows them, the sound picks up a buzz and the tempo
wobbles. With ordinary line inputs even a fully aged machine stays just above that point. The idle draw, the
input load, how far the capacitors age and how strongly the clock follows the rail are estimated. Crosstalk
between voices through shared wiring is not simulated, because its size isn't known.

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
  right-click A–H exports the variation (or the AB pair) to ~/LINUX-8080/Export as a MIDI file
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
  (~/LINUX-8080/Banks/*.l808bank) holds all 16 patterns and 16 kits.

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
  LINUX-8080's own patterns and kits follow. Older saved songs get the presets added in free slots.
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

- Measured on Roland's plug-in (Wine + yabridge + REAPER, COMPARISON-ROLAND-PLUGIN.md). Below the
  centre each step cuts 0.625 dB, the same for every instrument: −10 dB at −16, −40 dB at −64, silent
  at −128. Above it each step adds about 0.3 dB of drive into a hard saturator; BD is nearly square
  from +64. LINUX-8080 follows this curve (gain_cut / gain_drive). Since 0.14.0
  the saturator is always in the path, with one CEILING in the main mix for all voices (toms and congas get 4 dB more).
- The "Drive" preset kits (GAIN raised to 158–247, LEVEL about halved) fit this.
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
- LINUX-8080 has the same panel (OPTION → Sub Output…), buttons in output order Sub 1–11
  (BD SD LT MT HT RS CP CH OH CY CB); outputs 1-2 = mix, Sub n = outputs 2n+1 / 2n+2.

## Audit against the original's panels (ScriptView.xml / ScriptViewCommon.xml)

Every panel and control of the original was listed and checked against LINUX-8080.
- Added after the audit:
  - BANK ◀ ▶ (ManagePatchBank dec/inc).
  - BANK Import… / Export… (ManagePatchBank import/export). Import reads LINUX-8080 banks and the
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
  (client "LINUX-8080", port "MIDI In"; all devices, none, or one device). Checked by sending a
  note-on 36 and CC 7 with aplaymidi: both arrived and were decoded.
- Not reproduced: activation/login panels (Roland account).

## TEMPO control

- ◀ ▶ next to the TEMPO display (±1 BPM, Shift ±0.1), TAP (average of the last 2–5 taps,
  restarting after a 2 s pause), double-click the display to type, drag or scroll as before.
- In the plug-in the DAW's tempo is used while "Position Lock to DAW" is on. With it off, LINUX-8080
  plays at its own TEMPO (before this change it always took the DAW's tempo).

## LINUX-8080's own banks

- "LA Electro": 16 patterns (A groove, B variation, C fill, D break) and 8 kits, written from
  scratch for LINUX-8080 in the style of 1980s Los Angeles electro-funk (tools/make_la_electro.py).
  Patterns 17 to 19, "Nile Electro" 1 to 3, with a ninth kit, follow the rhythms and tempo of a 1984 electro record,
  worked out bar by bar by measurement. They play in AB mode. The first two switch the accent trigger on; picking
  another pattern brings the earlier trigger settings back. Hats right after the snare are hidden on the record, so
  steps 6 and 14 are a guess. The weak kicks in the third pattern stand for an echo on the record.
  Nothing in it comes from the original's banks. It ships in every build, including the public
  packages, under BANK → Load… → "LINUX-8080's own banks" (and BANK ◀ ▶).

## Circuit simulation (Option menu → Sound Engine)

`src/circuit.rs` solves a voice's circuit instead of reproducing its measured sound. The parts are from
the service manual p.9. It uses nodal analysis, trapezoidal capacitors and a Newton step for the
transistor, and runs at 4 × 48 kHz inside. Every voice has a circuit model: the bass drum is in
`circuit.rs`, the others in `circuit/voices.rs`.

Bass drum, part by part:

- **Trigger.** Q39/Q40 pass the accent bus: 4 V without accent, up to 14 V at full ACCENT (p.4), for 1 ms.
- **Pulse shaper.** C40 15 nF ∥ R163 100 k, then R162 4.7 k to ground. D53 clamps the negative edge. The
  result is a 67 µs spike into IC12 pin 3.
- **Bridged-T.** C41 = C42 = 15 nF from pin 2 to the output, with R167 1 M across them. From their middle,
  R166 6.8 k + R165 47 k go to ground, and Q43 sits across R165. The resonance is
  f = √(G/R167) / (2π C), where G is the conductance from the middle to ground. That gives 49.4 Hz with
  Q43 off, and about 130 Hz while Q43 is on.
- **Retrigger.** During the pulse, Q41 empties C38 0.1 µF. Q42 stays off until R156 1 M refills C38, about
  3.5 ms later, so Q43 is on (high pitch) for the first ~4.5 ms. Q42's falling edge goes through C39 33 nF,
  D52 and R161 1 M into the T. With Q43 off, its base–collector junction conducts on large negative swings
  (inverse gain 2, estimated). This is the small downward pitch glide.
- **DECAY.** IC12 pins 5–7 is an inverting buffer, gain −(R169 ∥ VR6)/R164 (VR6 500 k B). It feeds the T
  through R170 470 k. The damping is (2 − g·R167/R170) / (2·C·R167): 15 ms at DECAY 0 and about 380 ms at
  10. Recordings give 12–430 ms.
- **TONE.** R171 220 Ω + VR5 (10 k ∥ R172 10 k) into C45 0.1 µF: a low-pass from about 300 Hz to 7 kHz.
  The pot taper is estimated (reverse log).
- **Output.** C47 0.47 µF into LEVEL VR4. VR4's value is not printed, so 50 k is assumed. The op-amp clips
  at ±13.5 V.

Measured (`bass_drum_circuit_rings_like_the_machine`, `--render-hits --circuit`):

| | Circuit | Tuned to recordings |
|---|---|---|
| Peak, default kit | −14.4 dBFS | −14.4 dBFS |
| Pitch 10–60 ms | 53.3 Hz | 56.5 Hz |
| Pitch 200–500 ms | 49.4 Hz | 50.0 Hz |
| Decay (1/e), DECAY 5 | 130 ms | 170 ms |
| Accent peak / normal | 3.4× | 2.9× (manual 10 / 3.5 Vpp) |

### The other voices (`circuit/voices.rs`)

The service manual's "portion changed" note on p.9 gives later snare values: C58 56 nF, C61 15 nF,
R191 10 k and R200 0. With them, the formulas in Fig. 11 give 173 Hz / 30 ms and 336 Hz / 9.4 ms.
The recordings measured 172 Hz / 28.4 ms and 339.6 Hz / 9.0 ms.

| Voice | Parts used | Not traced (measured or estimated) |
|---|---|---|
| Snare | C57 ∥ R189, R190 shaper; IC14 networks; VR8 TONE pot with its load; VR9/R199 → Q47 → C51, R184, C52, R185 → Q48 snappy VCA; C66/R201/C67/R202 high-pass; C69/R205 | noise level at Q48, and two poles that soften its top |
| Toms / congas | C73/R226/R225 (+R224 conga) shapers with D56; C76, C78, C77 (and the MT/HT equivalents) switched by SW8–10; R231 + 1S188FM diodes + 500 Ω TUNING; the 820 k feedback buffer; C72/R219/R218 noise envelope; C74/R222/C75 noise filter; C81 coupling | pink-noise level and its filter; the diodes' Is / n |
| Rim shot / claves | IC21 (4.7 nF, 1 M, 5.6 k) and IC20 (2.2 nF, 820 k, 1 k, +C118) networks with their shapers; R318/R320/R317 mix into Q62 (swing VCA, C120, R321); C125 → R326 | gate lengths (10.3 ms, 31 ms); weight of the R313 claves feedback (0.78) |
| Clap / maracas | IC21 MFB band-pass with R332 27 k ∥ C127 1.8 nF at its input; C136; BA662 OTA with R372/R382 and R383, its control current from the pair Q71/Q72 (C144's sawtooth against C143 and the C.P. OFFSET trimmer); C150/R378; the reverb: C139, R348, C138, R349 into Q70, with R342/R346, R363/C146 and C152/R376; maracas Q68 high-pass (1 nF ×2, 3.3 k, 68 k → 10.6 kHz) and the C135/R345 → Q67 → C134/R341 envelope | C127 to C129, the sawtooth's decay, Q70's gain and the balance between the two paths; the time between slaps is measured |
| Cowbell | two HD14584 Schmitt oscillators (C6 22 nF, C5 18 nF, trimmed to 1.85 / 1.25 ms); R62/R63 dividers into C32/C33 and Q15/Q14 swing VCAs (R30/R32 470 k); IC2 centre from R24, R25, C28, C29 (862 Hz); C75 into VR5 | IC2's centre (1.26 times the drawn one) and Q, what passes beside it, the envelope shape |
| Cymbal | IC3 low (3.45 kHz) and high (7.10 kHz) bridged-T bands; Q16/Q17/Q18 swing VCAs; C38/R94 strike, C41 with VR2 + R93 ring; IC5 Sallen-Key high-passes (gain 2.77 and 2); VR4 TONE; Q25 path | the 2.4 M load on C41, the strike's length, the low band's high-pass and how TONE joins the filters (all fitted to recordings) |
| Hi-hats | IC3 high band; Q27/Q30 swing VCAs (C67/C71, 2 M bias, R144/R142, 1.5 nF); C62 with VR3 + R134 ∥ R139 (OH); Sallen-Key high-passes (1.5 nF / 1 nF, 2.7 k, 68 k → 7.8 / 11.7 kHz); C80/R160 and C74/R162 | CH discharge path (R141 + R142) |

All voices share these estimates: the six metal oscillators keep their measured frequencies, the swing
VCAs' transistor (β 150, base 1 kΩ) and the output mixers (470 k ∥ LEVEL pot ∥ their capacitor).

Measured (`circuit_peaks`, default knobs; circuit / tuned to the recordings):

| | Pitch (Hz) | Length to 1/10 (ms) |
|---|---|---|
| BD | 50 / 51 | 300 / 350 |
| SD (SNAPPY 0) | 169 / 171 | 60 / 61 |
| LT MT HT | 87 / 89, 135 / 136, 182 / 188 | 206 / 196, 133 / 132, 109 / 101 |
| LC MC HC | 193 / 201, 277 / 282, 406 / 413 | 212 / 179, 102 / 91, 103 / 79 |
| RS / CL | 1846 / 1735, 2532 / 2423 | 11 / 10, 23 / 23 |
| CP / MA | — | 79 / 81, 26 / 25 |
| CB | 806 / 797 | 115 / 84 |
| CY | — | 868 / 722 (manual: 800) |
| OH / CH | — | 334 / 361, 43 / 45 (manual: 50) |

### Noise generator (reference scans TR808_1–6, sheet 4)

The second set of scans (`reference/TR808_*.TIF`) shows the same schematic sheets as the service manual. Sheet 4
also shows the noise generator, which the manual scan was too faint to read.

- **W.N.** The junction noise of Q35 (2SC828), amplified by IC24 a (R128 1 M, C31 1 µF, R131 300 k, R130 1 M,
  R129 330 k, TM4 22 k B). It is trimmed to **130 mV r.m.s.** From the 6th lot, C202 22 pF across R130 cuts
  the top above 7.2 kHz. That later version is used, as with the snare's "portion changed" parts.
- **P.N.** IC24 b, a unity Sallen-Key low-pass with R133 = R132 22 k, C32 39 nF and C33 18 nF: **273 Hz,
  Q 0.74**. It is not −3 dB/octave pink noise.
- **Gains still estimated.** The gains of the noise VCAs (Q48 for the snappy, Q52 for the toms) are not on
  the schematic. Each is set so that its noise sits against its drum as on the recordings: snappy adds
  0.018 r.m.s. over 80 ms at SNAPPY 5 (recordings 0.018), and the tom tail is about 4 % of the ring.
- **Accent.** The accent circuit (Q30–Q34, VR3 AC LEVEL 10 k B, R113 4.7 k on the TRIG line) agrees with
  the 4–14 V pulse already used.
