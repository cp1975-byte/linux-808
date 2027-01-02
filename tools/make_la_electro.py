"""Writes LINUX-8080's own "LA Electro" bank (src/own_banks/la_electro.json).

Patterns and kits written from scratch for LINUX-8080 in the style of 1980s Los Angeles electro-funk
(fast 808 grooves, syncopated kicks, claps on the backbeat, running 16th hats, cowbell hooks, tom
rolls). Nothing here is taken from another product's banks. "Nile Electro" 1-4 are the exception to "from scratch":
their rhythms and tempo follow a 1984 electro record, worked out by measurement; no audio of it is used.

Step letters: . off, x on, w weak, f flam, 2/3/4 sub-step hits.
Row order: BD SD LT MT HT RS CP CB CY OH CH ACC.
"""
import json
import sys

ROWS = ["BD", "SD", "LT", "MT", "HT", "RS", "CP", "CB", "CY", "OH", "CH", "AC"]
EMPTY = "." * 16


def var(rows, last=16):
    for k, v in rows.items():
        assert k in ROWS, k
        assert len(v) == 16, (k, v)
    return {"last": last, "tracks": [rows.get(r, EMPTY) for r in ROWS]}


HATS = "xxxxxxxxxxxxxxxx"
HATS_W = "xwxwxwxwxwxwxwxw"
HATS_OFF = "xx.xxx.xxx.xxx.x"
OPEN_OFF = "..x...x...x...x."


def pattern(name, tempo, shuffle, accent, a, b, c, d):
    return {"name": name, "scale": "Sixteenth", "tempo": tempo, "shuffle": shuffle, "accent": accent,
            "vars": [var(a), var(b), var(c), var(d)]}


P = []

P.append(pattern("Freeway Funk", 126.0, 0.06, 0.55,
    {"BD": "x.....x...x.....", "CP": "....x.......x...", "SD": "....x.......x...", "CH": HATS_OFF, "OH": OPEN_OFF, "CB": "...x......x.....", "AC": "x...x...x...x..."},
    {"BD": "x.....x...x..x..", "CP": "....x.......x..x", "SD": "....x.......x...", "CH": HATS_OFF, "OH": OPEN_OFF, "CB": "...x......x...x.", "AC": "x...x...x...x..."},
    {"BD": "x.....x...x.....", "SD": "....x.......xxxx", "CP": "....x...........", "HT": "........xx......", "MT": "..........xx....", "LT": "............x.x.", "CH": "xxxxxxxx........", "AC": "x...x.......x.x."},
    {"BD": "x...............", "CP": "....x.......x...", "CH": HATS_W, "CB": "...x......x.....", "AC": "....x.......x..."}))

P.append(pattern("Boulevard Bass", 122.0, 0.10, 0.6,
    {"BD": "x..x..x...x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": "x.xxx.xxx.xxx.xx", "OH": "..x.......x.....", "RS": ".......x......x.", "AC": "x...x.......x..."},
    {"BD": "x..x..x...x..x..", "SD": "....x.......x...", "CP": "....x.......x.x.", "CH": "x.xxx.xxx.xxx.xx", "OH": "..x.......x.....", "RS": ".......x...x..x.", "AC": "x...x.......x..."},
    {"BD": "x..x..x...x.....", "SD": "....x...x.x.xxxx", "CP": "....x...........", "CH": "x.xxx.xxx.......", "CY": "x...............", "AC": "x...x...x.x.x.x."},
    {"BD": "x..x..x...x.....", "CH": "x.xxx.xxx.xxx.xx", "RS": ".......x......x.", "AC": "x..............."}))

P.append(pattern("Neon Strut", 118.0, 0.14, 0.5,
    {"BD": "x.......x.x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_W, "OH": "......x.......x.", "CB": "x..x..x...x.x...", "AC": "x...x...x...x..."},
    {"BD": "x.......x.x...x.", "SD": "....x.......x...", "CP": "....x..x....x...", "CH": HATS_W, "OH": "......x.......x.", "CB": "x..x..x...x.x..x", "AC": "x...x...x...x..."},
    {"BD": "x.......x.x.....", "SD": "....x.......x...", "CB": "x..x..x...x.x.x.", "HT": "........x.x.....", "LT": "............x.xx", "CH": HATS_W, "AC": "x.......x...x..."},
    {"CB": "x..x..x...x.x...", "CP": "....x.......x...", "CH": HATS_W, "AC": "x..x..x...x....."}))

P.append(pattern("Low Rider Pop", 112.0, 0.18, 0.65,
    {"BD": "x.........x..x..", "SD": "....x.......x...", "RS": "..x...x..x....x.", "CH": "x.x.x.x.x.x.x.x.", "OH": "...x.......x....", "AC": "x...x.......x..."},
    {"BD": "x.....x...x..x..", "SD": "....x.......x...", "RS": "..x...x..x..x.x.", "CH": "x.x.x.x.x.x.x.x.", "OH": "...x.......x....", "CP": "............x...", "AC": "x...x.......x..."},
    {"BD": "x.........x..x..", "SD": "....x...x...xxxx", "MT": "..........x.....", "LT": "...........xx...", "CH": "x.x.x.x.x.......", "AC": "x...x.......xxxx"},
    {"BD": "x.........x.....", "RS": "..x...x..x....x.", "CH": "x.x.x.x.x.x.x.x.", "AC": "x..............."}))

P.append(pattern("Roller Rink", 130.0, 0.0, 0.55,
    {"BD": "x...x...x...x...", "CP": "....x.......x...", "CH": HATS_OFF, "OH": OPEN_OFF, "CB": "......x.......x.", "AC": "x...x...x...x..."},
    {"BD": "x...x...x...x.x.", "CP": "....x.......x...", "SD": "...............x", "CH": HATS_OFF, "OH": OPEN_OFF, "CB": "......x...x...x.", "AC": "x...x...x...x..."},
    {"BD": "x...x...x...x...", "SD": "........x.x.xxxx", "CP": "....x...........", "HT": "........x.......", "CH": HATS_OFF, "CY": "x...............", "AC": "x...x...x.x.x.x."},
    {"BD": "x...............", "CH": HATS, "OH": OPEN_OFF, "AC": "x..............."}))

P.append(pattern("Mirrorball", 124.0, 0.08, 0.6,
    {"BD": "x..x......x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS, "OH": "......x.......x.", "HT": ".............x..", "AC": "x...x...x...x..."},
    {"BD": "x..x......x..x..", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS, "OH": "......x.......x.", "MT": "...........x....", "HT": ".............x..", "AC": "x...x...x...x..."},
    {"BD": "x..x......x.....", "SD": "....x.......x...", "HT": "x.x.x...........", "MT": "......x.x.x.....", "LT": "............x.x.", "CH": HATS, "AC": "x...x...x...x.x."},
    {"BD": "x..x......x.....", "CP": "....x.......x...", "AC": "x..............."}))

P.append(pattern("Sunset Breaker", 116.0, 0.12, 0.6,
    {"BD": "x......x..x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": "x.xxx.xxx.xxx.xx", "OH": "..x.......x.....", "CB": "..........x.....", "AC": "x...x...x...x..."},
    {"BD": "x......x..x...x.", "SD": "....x.......x...", "CP": "....x.......x...", "CH": "x.xxx.xxx.xxx.xx", "OH": "..x.......x.....", "CB": "..x.......x.....", "AC": "x...x...x...x..."},
    {"BD": "x......x..x.....", "SD": "....x...f...x.x.", "CP": "....x.......x...", "LT": "..............xx", "CH": "x.xxx.xxx.xxx...", "AC": "x...x...x...x.x."},
    {"BD": "x......x........", "CH": "x.xxx.xxx.xxx.xx", "CB": "..........x.....", "AC": "x..............."}))

P.append(pattern("Westside Electro", 128.0, 0.04, 0.55,
    {"BD": "x.....x...x.x...", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_OFF, "OH": OPEN_OFF, "RS": "...x...x...x...x", "AC": "x...x...x...x..."},
    {"BD": "x.....x...x.x..x", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_OFF, "OH": OPEN_OFF, "RS": "...x...x.x.x...x", "AC": "x...x...x...x..."},
    {"BD": "x.....x...x.x...", "SD": "....x...xx.xxx.x", "CH": HATS_OFF, "MT": "........x.......", "LT": "..........x.....", "AC": "x...x...x.x.x..x"},
    {"BD": "x.....x.........", "RS": "...x...x...x...x", "CH": HATS_OFF, "AC": "x..............."}))

P.append(pattern("Crate Digger", 110.0, 0.16, 0.5,
    {"BD": "x.x.......x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": "x.x.x.x.x.x.x.x.", "OH": "..............x.", "CB": "x.......x.......", "AC": "x...x...x...x..."},
    {"BD": "x.x.......x..x..", "SD": "....x.......x...", "CP": "....x.......x...", "CH": "x.x.x.x.x.x.x.x.", "OH": "......x.......x.", "CB": "x.......x...x...", "AC": "x...x...x...x..."},
    {"BD": "x.x.......x.....", "SD": "....x.......3...", "CP": "....x...........", "CH": "x.x.x.x.x.x.x.x.", "HT": "..............x.", "AC": "x...x.......x..."},
    {"BD": "x.x.......x.....", "CB": "x.......x.......", "AC": "x..............."}))

P.append(pattern("Pop Lock", 120.0, 0.10, 0.6,
    {"BD": "x...x.x...x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_W, "OH": "..x.......x.....", "HT": "..........x.....", "AC": "x...x...x...x..."},
    {"BD": "x...x.x...x...x.", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_W, "OH": "..x.......x.....", "HT": "..........x.....", "MT": "...............x", "AC": "x...x...x...x..."},
    {"BD": "x...x.x...x.....", "SD": "....x.......x...", "HT": "........x.x.....", "MT": "...........x.x..", "LT": "..............xx", "CH": HATS_W, "AC": "x...x...x.x.x.x."},
    {"BD": "x...x.x.........", "CH": HATS_W, "OH": "..x.......x.....", "AC": "x..............."}))

P.append(pattern("Hyperdrive", 134.0, 0.0, 0.55,
    {"BD": "x.....x.x.....x.", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS, "OH": "..x...x...x...x.", "AC": "x...x...x...x..."},
    {"BD": "x.....x.x...x.x.", "SD": "....x.......x...", "CP": "....x.......x..x", "CH": HATS, "OH": "..x...x...x...x.", "AC": "x...x...x...x..."},
    {"BD": "x.....x.x.....x.", "SD": "....x...xxxx4444", "CH": HATS, "CY": "x...............", "AC": "x...x...x...xxxx"},
    {"BD": "x...............", "CH": HATS, "AC": "x..............."}))

P.append(pattern("Bass Station", 118.0, 0.08, 0.7,
    {"BD": "x.........x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_OFF, "OH": "......x.........", "CB": ".x......x.......", "AC": "x.........x....."},
    {"BD": "x......x..x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_OFF, "OH": "......x.......x.", "CB": ".x......x....x..", "AC": "x.........x....."},
    {"BD": "x.........x.....", "SD": "....x.......x...", "LT": "........x.x.x.x.", "CH": HATS_OFF, "AC": "x.......x.x.x.x."},
    {"BD": "x.........x.....", "CB": ".x......x.......", "AC": "x..............."}))

P.append(pattern("Night Shift", 114.0, 0.12, 0.55,
    {"BD": "x..x...x..x.....", "SD": "....x.......x...", "RS": "..x.....x.....x.", "CH": "x.xxx.xxx.xxx.xx", "OH": "..x.......x.....", "AC": "x...x...x...x..."},
    {"BD": "x..x...x..x..x..", "SD": "....x.......x...", "RS": "..x.....x..x..x.", "CH": "x.xxx.xxx.xxx.xx", "OH": "..x.......x.....", "CP": "............x...", "AC": "x...x...x...x..."},
    {"BD": "x..x...x..x.....", "SD": "....x.......xx.x", "RS": "..x.....x.......", "MT": "............x...", "CH": "x.xxx.xxx.xxx...", "AC": "x...x...x...x..x"},
    {"RS": "..x.....x.....x.", "CH": "x.xxx.xxx.xxx.xx", "AC": "x..............."}))

P.append(pattern("Moonwalk Beat", 122.0, 0.06, 0.6,
    {"BD": "x.....x...x...x.", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS, "OH": "..x.......x.....", "CB": "...x...x...x...x", "AC": "x...x...x...x..."},
    {"BD": "x.....x...x...x.", "SD": "....x.......x...", "CP": "....x.......x.x.", "CH": HATS, "OH": "..x.......x.....", "CB": "...x...x..xx...x", "AC": "x...x...x...x..."},
    {"BD": "x.....x...x...x.", "SD": "....x.......x...", "CB": "...x...x...x...x", "HT": "x.x.............", "MT": "....x.x.........", "LT": "........x.x.x.x.", "AC": "x.......x...x..."},
    {"CB": "...x...x...x...x", "CH": HATS, "AC": "x..............."}))

P.append(pattern("Mixer Battle", 126.0, 0.05, 0.65,
    {"BD": "x.x...x...x.....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": HATS_OFF, "OH": OPEN_OFF, "AC": "x...x...x...x..."},
    {"BD": "x.x...x...x.x...", "SD": "....x.......x...", "CP": "....x...x...x...", "CH": HATS_OFF, "OH": OPEN_OFF, "AC": "x...x...x...x..."},
    {"BD": "x.x...x...x.....", "SD": "....x.......2222", "CP": "....x...........", "CH": HATS_OFF, "AC": "x...x.......xxxx"},
    {"BD": "x.x...x...x.....", "CH": "x...............", "CY": "x...............", "AC": "x..............."}))

P.append(pattern("Robot Talk", 120.0, 0.0, 0.5,
    {"BD": "x.......x.......", "SD": "....x.......x...", "CP": "....x.......x...", "CH": "x.x.x.x.x.x.x.x.", "CB": "x.x...x.x.x...x.", "RS": ".....x.......x..", "AC": "x...x...x...x..."},
    {"BD": "x.......x..x....", "SD": "....x.......x...", "CP": "....x.......x...", "CH": "x.x.x.x.x.x.x.x.", "CB": "x.x...x.x.x.x.x.", "RS": ".....x.......x..", "AC": "x...x...x...x..."},
    {"BD": "x.......x.......", "SD": "....x...........", "CB": "x.x...x.x.xxxxxx", "CH": "x.x.x.x.x.......", "AC": "x...x...x.x.x.x."},
    {"CB": "x.x...x.x.x...x.", "AC": "x..............."}))


# "Nile Electro" 1-4: every bar of the record was transcribed on its own: kicks by matching their wave, hats, cowbell
# and trigger clicks by their bands, and the bars of each section compared with each other.
# 32 steps per pair (AB mode); Shift-click two pairs to chain them where the record's cycle is four bars.
BACK, TRIG = "....x.......x...", "x.xxx.xxx.xxx.xx"
# the hats on steps 6 and 14 are under the snare; steps 5 and 13 rest in the gapped line
# hats off the accent are 6 to 9 dB down on the record, more than the accent alone gives: weak steps
SIXTEENTHS, GAPPED, EIGHTHS, SOFT = "xwxxxwxxxwxxxwxx", TRIG, "w.w.w.w.w.w.w.w.", "w" * 16
BELL1, BELL2 = "x.x.xx.xx.xxxxx.", "x.x.xxx.x.xx.xx."
MAIN = ("x.....x.........", "x.....x...x..x..")
SONG = ("x.....x...x..x..", "x.....x...x...x.", "x.....x...x..x..", "x.....x...x.....")
BREAK = ("x.....x.x.....xx", "..x..x..x.x..x..")
VERSE = ("x.....x...x.....", "x.....x...x...x.")
BUSY = ("x.....x...x..x..", "x.x....xx.x..x..", "x.....x...x..x..", "x.x....xx.x...x.")
NONE = (EMPTY, EMPTY)
# the last part has an echo two steps behind the kick, half as loud: weak steps
PUMP = ("x.x.w...x.w.x.w.", "..x.w...x.w.x.w.")
ROLL = ("x.x.w...x.w.x.wx", ".wx.x.w..xxwx.wx", ".wx.w...x.w.x.wx", ".wx.x.w..xxwx.w.")
END = (".wx.w...x.w.....", "..x.w...x.w.x.wx")


# kick and snare are as strong as ever where the record's hats lose their accent: accent on just those two
LOUD = None


def nile(name, bars, trig):
    """bars: (kicks, hats, cowbell, accent) for each pair or group of bars."""
    vs = [var({"BD": k, "SD": BACK, "CP": BACK, "CH": hats, "CB": bell, "AC": acc or "".join("x" if "x" in k[i] + BACK[i] else "." for i in range(16))}) for ks, hats, bell, acc in bars for k in ks]
    assert len(vs) == 8
    P.append({"name": name, "scale": "Sixteenth", "tempo": 127.1, "shuffle": 0.0, "accent": 0.3, "ab": True, "trig": trig, "vars": vs})


nile("Nile Electro", [(MAIN, SIXTEENTHS, EMPTY, TRIG), (SONG, GAPPED, EMPTY, TRIG), (BREAK, EIGHTHS, EMPTY, TRIG)], True)
nile("Nile Electro 2", [(MAIN, SIXTEENTHS, BELL1, TRIG), (SONG, GAPPED, BELL2, TRIG), (NONE, EMPTY, EMPTY, LOUD)], True)
# before the second cowbell: the snare alone, and two hats to lead back in
P[-1]["vars"][7]["tracks"][ROWS.index("CH")] = "..............xx"
nile("Nile Electro 3", [(PUMP, SOFT, EMPTY, LOUD), (ROLL, SIXTEENTHS, EMPTY, TRIG), (END, SIXTEENTHS, EMPTY, TRIG)], False)
nile("Nile Electro 4", [(VERSE, SOFT, EMPTY, LOUD), (BUSY, SIXTEENTHS, EMPTY, TRIG), (MAIN, EMPTY, EMPTY, LOUD)], False)


def p(level=0.8, tune=0.5, tone=0.5, decay=0.5, snappy=0.5, gain=0.5, pan=0.5):
    return {"level": level, "tune": tune, "tone": tone, "decay": decay, "snappy": snappy, "gain": gain, "pan": pan}


def kit(name, params, conga=(False, False, False), claves=False, maracas=False, accent=0.5):
    full = {k: p() for k in ["BD", "SD", "LT", "MT", "HT", "RS", "CP", "CB", "CY", "OH", "CH"]}
    for k, v in params.items():
        full[k] = p(**v)
    return {"name": name, "params": list(full.values()), "accent": accent, "conga": list(conga), "claves": claves, "maracas": maracas}


K = [
    kit("Electro Boom", {"BD": dict(level=0.9, tune=0.35, tone=0.4, decay=0.85, gain=0.6), "SD": dict(tone=0.6, snappy=0.65), "CP": dict(level=0.85), "CB": dict(level=0.6, pan=0.42), "OH": dict(decay=0.4, pan=0.6), "CH": dict(level=0.7, pan=0.6)}),
    kit("Snap Clap", {"BD": dict(level=0.85, decay=0.6, tone=0.55), "SD": dict(tone=0.75, snappy=0.85, decay=0.4), "CP": dict(level=0.9, gain=0.58), "CH": dict(level=0.65), "OH": dict(decay=0.3)}),
    kit("Bright Bell", {"BD": dict(level=0.85, decay=0.7), "CB": dict(level=0.8, gain=0.55, pan=0.4), "CH": dict(level=0.7, pan=0.62), "OH": dict(level=0.7, decay=0.45, pan=0.62), "RS": dict(level=0.7, pan=0.38)}),
    kit("Deep Toms", {"BD": dict(level=0.9, tune=0.3, decay=0.9), "LT": dict(tune=0.3, decay=0.8, pan=0.35), "MT": dict(tune=0.45, decay=0.75), "HT": dict(tune=0.6, decay=0.7, pan=0.65), "CH": dict(level=0.65)}),
    kit("Conga Party", {"BD": dict(level=0.85, decay=0.7), "LT": dict(pan=0.35), "HT": dict(pan=0.65), "RS": dict(level=0.75), "CP": dict(level=0.75)}, conga=(True, True, True), claves=True),
    kit("Long Tail", {"BD": dict(level=0.9, tune=0.4, decay=1.0, tone=0.35, gain=0.62), "SD": dict(decay=0.6, snappy=0.7), "CY": dict(decay=0.9, tone=0.6), "OH": dict(decay=0.6)}),
    kit("Tight Pop", {"BD": dict(level=0.85, decay=0.35, tone=0.75), "SD": dict(tone=0.7, snappy=0.6, decay=0.3), "CH": dict(level=0.75, decay=0.3), "OH": dict(decay=0.25), "CB": dict(level=0.65)}),
    kit("Rimshot Funk", {"BD": dict(level=0.88, tune=0.42, decay=0.75), "RS": dict(level=0.85, pan=0.4), "CP": dict(level=0.8), "CH": dict(level=0.7, pan=0.6), "OH": dict(decay=0.35, pan=0.6)}, maracas=True),
    # balanced against the record, band by band
    kit("Nile Trigger", {"BD": dict(level=0.74, decay=0.51, tone=0.63), "SD": dict(level=1.0, tone=0.13, snappy=0.27, decay=0.9), "CP": dict(level=0.54), "CB": dict(level=0.42), "CH": dict(level=0.41)}, accent=0.3),
]

json.dump({"name": "LA Electro", "patterns": P, "kits": K}, open(sys.argv[1], "w"), separators=(",", ":"))
print(len(P), "patterns,", len(K), "kits")
