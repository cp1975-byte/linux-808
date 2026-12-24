# How the TR-808 works

A short explanation of the original machine, written for this project. The figures come from Roland's
[service notes](https://manuals.fdiskc.com/flat/Roland%20TR-808%20Service%20Manual.pdf) (1981), which are linked and not
copied here: the drawings and text are Roland's. Page numbers refer to that document. How LINUX-8080 does each part is in
[MECHANICS.md](MECHANICS.md).

## From step to sound

```mermaid
flowchart LR
  clock[Tempo clock] --> cpu[Processor and pattern memory]
  cpu -->|step pulse| mono[Pulse widened to about 1 ms]
  mono --> accent[Accent sets the pulse height]
  accent -->|common trigger| gates[One gate per instrument]
  cpu -->|which instruments play| gates
  gates --> voices[Analogue sound circuits]
  voices --> outs[Separate outputs]
  voices --> mix[Mixer and master output]
```

The computer only decides when something plays. Every sound is made by an analogue circuit that a short pulse
sets off (p.3–4).

## The trigger and the accent

- The processor's pulse lasts 10 µs, too short for the circuits, so it is stretched to about 1 ms.
- All instruments receive the same pulse. Each has a gate that lets it through only when that instrument has a step.
- The height of the pulse sets how loud the sound is: about 4 V on a normal step, and 4 to 14 V on an accented one,
  along the ACCENT knob. For cowbell, cymbal and hi-hats the range is 7 to 14 V, to keep noise down.
- So the accent is not a volume control after the sound. It hits the circuit harder.
- The sockets for other gear give +15 V for 20 ms: accent, cowbell and hand clap (p.1).

## Two building blocks

- **Bridged-T network.** A filter so close to oscillating that one pulse makes it ring like a struck drum. The higher
  its Q, the longer it rings. Drums, rim shot and claves use it.
- **Swing-type VCA.** A simple amplifier that distorts on purpose. The added harmonics give the rim shot its metallic
  edge.

## The sounds (p.5–6)

| Sound | How it is made |
|---|---|
| Bass drum | One resonator. For the first 4 ms its pitch is doubled, then a second small pulse sets it off again at its own pitch. DECAY changes the feedback. The notes describe the doubling for accented hits. |
| Snare | Two resonators, a low and a high one, balanced by TONE, plus noise with its own envelope (SNAPPY). |
| Toms and congas | One resonator each; a switch changes tom to conga. Two diodes raise the pitch while the sound is loud, so it falls as it fades. The low tom also gets a little pink noise, as a false reverberation. |
| Rim shot and claves | Claves: one resonator with a high Q. Rim shot: two signals through the swing-type VCA. |
| Hand clap | Filtered white noise through two amplifiers: one with a sawtooth envelope that makes several quick claps over about 30 ms, one with a slow fade that sounds like a room. |
| Maracas | White noise through a gate and a filter. |
| Cowbell | Two square-wave oscillators, each with its own gate, then a filter. The level drops sharply after the attack. |
| Cymbal | Six square-wave oscillators, the cowbell's two among them, split into three frequency ranges with their own fades. TONE balances them; DECAY sets one of them. |
| Hi-hats | The high part of the same six oscillators, with a gate and filter for each hat. A closed hat cuts an open one short. |

The six oscillators are shared and never stop, so each hit catches them at a different moment and no two are quite alike.
