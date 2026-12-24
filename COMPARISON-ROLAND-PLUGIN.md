# LINUX-8080 0.10.3 compared with Roland's TR-808 plug-in

Measured on 2026-12-24. Roland's TR-808 VST3 (Roland Cloud) ran under Wine + yabridge in REAPER and
rendered one hit of each instrument at MIDI velocity 100, 48 kHz, with its default kit (the same
values as "808 Basic Kit 1": LEVEL 204, knobs at 128, the same pans). MIDI note 33 at the start stops
the plug-in's own pattern; without it, its sequencer plays along with REAPER's transport. LINUX-8080
rendered the same notes with `linux808 --render-hits <wav>`.

LINUX-8080 0.10.3 is tuned to recordings of a real TR-808, so the differences below are differences
from Roland's software, not necessarily from the machine.

## One hit of each instrument

Level is the RMS of the first 100 ms, relative to each one's own bass drum, so the two volume
settings don't matter. Pitch is the strongest spectral peak (5.9 Hz resolution). Brightness is the
spectral centroid. Fall is the time from the loudest moment to −20 / −40 dB.

| | level vs BD (Roland / LINUX) | pitch Hz | brightness Hz | fall −20 dB, ms | fall −40 dB, ms |
|---|---|---|---|---|---|
| BD | 0 / 0 | 47 / 53 | 894 / 56 | 270 / 325 | 595 / 685 |
| SD | −7.0 / −11.4 | 170 / 170 | 4985 / 5231 | 60 / 65 | 130 / 120 |
| LT | +0.5 / −3.4 | 94 / 88 | 143 / 265 | 195 / 205 | 385 / 395 |
| MT | −0.6 / −5.5 | 135 / 135 | 209 / 306 | 125 / 130 | 250 / 270 |
| HT | −0.6 / −5.1 | 188 / 188 | 281 / 353 | 105 / 100 | 200 / 200 |
| RS | −12.9 / −18.9 | 457 / 492 | 1102 / 597 | 10 / 10 | 20 / 15 |
| CP | −7.9 / −3.8 | 1195 / 1090 | 3530 / 3383 | 65 / 45 | 280 / 200 |
| CB | −13.9 / −8.1 | 814 / 803 | 1917 / 1167 | 110 / 90 | 490 / 305 |
| CY | −15.5 / −8.2 | 7266 / 7201 | 6893 / 6954 | 390 / 555 | 1775 / long |
| OH | −15.4 / −6.1 | 7266 / 7201 | 7929 / 7445 | 365 / 370 | 390 / 385 |
| CH | −23.9 / −15.4 | 7266 / 8801 | 8424 / 8421 | 40 / 45 | 90 / 80 |

In short:
- **Same pitch:** SD, toms, CB, cymbals.
- **Same decay:** SD, toms, OH, CH.
- **Bass drum:** LINUX-8080's is about 2 semitones higher (53 vs 47 Hz), a little longer, and a
  purer sine. Roland's has more upper content from its attack click.
- **Balance:** compared with the bass drum, LINUX-8080 has the snare, toms and rim shot 4–6 dB
  quieter. It has the clap, cowbell, cymbal and hi-hats 4–9 dB louder.
- **Clap and cowbell:** shorter tails in LINUX-8080. **Cymbal:** longer tail in LINUX-8080.

## GAIN (PANEL view)

GAIN is a plug-in control; the hardware has none. Peak level relative to GAIN 0 was the same for
BD, SD and CH below the centre.

| GAIN | −112 | −96 | −64 | −32 | −16 | +16 | +32 | +64 | +96 | +127 |
|---|---|---|---|---|---|---|---|---|---|---|
| Roland | ≈ −70 dB | −60 | −40 | −20 | −10 | +5 | +10 | +19* | +23* | +26* |
| LINUX-8080 0.10.3 (from its formula, not measured) | −18 dB | −12 | −6 | −2.5 | −1.2 | +2.3 | +4.5 | +9* | +13.5* | +18* |

\* Saturated. In Roland's, BD becomes almost square from +64 (crest factor 1.0–1.3), and SD's crest
factor falls from 16 to 4.6 at +127. Its CH row (the least squashed) is shown above. Roland's curve
is about 0.625 dB per step below the centre and about 0.3 dB per step above it, into a hard
saturator.

**Since 0.10.4 LINUX-8080 uses Roland's measured GAIN curve:** 0.625 dB per step below the centre and
0.3 dB per step of drive above it (checked by the test `gain_matches_the_measured_curve`).
