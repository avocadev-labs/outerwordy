"""Render Outerwordy's alert sounds to WAV: one folder per voice, one short phrase per alert.

Run `python3 synth.py .` from this folder after changing it. The output is deterministic, so
unchanged sounds come out byte for byte the same. Settings lets each alert pick its voice; the
phrase stays the alert's own, so an alert is recognisable in any voice.
"""
import math, struct, sys, wave, os
SR = 44100
# semitones from A3, step between notes (s), note length (s), level
PHRASE = {
    "ready": ([0, 4, 7, 12, 16], .055, .13, .9),
    "question": ([7, 14], .12, .16, .8),
    "long": ([19], 0, .08, .3),
}
# Permission plays the "ready" phrase backwards: the same bell swelling in instead of ringing
# out, so it is recognisably related yet impossible to mistake for "done".
REVERSED = {"permission": "ready"}
def env(i, n, vel):
    t = i / SR
    a = min(1.0, t / .004)
    return vel * a * math.exp(-t * 9.2 / (n / SR))
def lowpass(sig, cut, q):
    low = band = 0.0; out = []
    for i, x in enumerate(sig):
        f = 2 * math.sin(math.pi * min(cut(i), 7000) / SR)
        low += f * band; high = x - low - band / q; band += f * high
        out.append(low)
    return out
def saw(ph): return 2 * (ph % 1) - 1
def tri(ph): return 4 * abs((ph % 1) - .5) - 1
def sin(f, i): return math.sin(2 * math.pi * f * i / SR)
def fm(f, dur, vel):
    n = int(dur * 2.2 * SR); m = int(dur * 1.6 * SR); out = []
    for i in range(n):
        idx = 5 * math.exp(-i * 3.9 / m)
        out.append(math.sin(2 * math.pi * f * 2 * i / SR + idx * math.sin(2 * math.pi * f * 3.5 * i / SR)) * env(i, n, vel * .8))
    return out
def chip(f, dur, vel):
    n = int(dur * .8 * SR); out = []; ph = 0.0
    for i in range(n):
        ph += (f * 2 if i < .018 * SR else f) / SR
        out.append((1 if ph % 1 < .5 else -1) * env(i, n, vel * .35))
    return out
def pluck(f, dur, vel):
    n = int(dur * 1.8 * SR); d = 2 ** (7 / 1200)
    raw = [.5 * tri(f / d * i / SR) + .5 * saw(f * d * i / SR) for i in range(n)]
    k = math.log(1 / 6) / (dur * 1.5 * SR)
    y = lowpass(raw, lambda i: f * 6 * math.exp(k * min(i, dur * 1.5 * SR)), 3)
    return [y[i] * env(i, n, vel * .7) for i in range(n)]
def marimba(f, dur, vel):
    n = int(dur * 2 * SR)
    return [(sin(f * 2, i) + .35 * sin(f * 8, i) * math.exp(-i / SR * 40)) * env(i, n, vel * .75) for i in range(n)]
def glass(f, dur, vel):
    n = int(dur * 4 * SR)
    return [(sin(f * 4, i) + .5 * sin(f * 4 * 2.76, i) * math.exp(-i / SR * 6) + .2 * sin(f * 4 * 5.4, i) * math.exp(-i / SR * 12)) * env(i, n, vel * .5) for i in range(n)]
def soft(f, dur, vel):
    n = int(dur * 2.6 * SR)
    return [sin(f * 2, i) * min(1.0, i / SR / .02) * math.exp(-(i / SR) * 3.5 / (n / SR)) * vel * .7 for i in range(n)]
VOICE = {"fm": fm, "pluck": pluck, "chip": chip, "marimba": marimba, "glass": glass, "soft": soft}
TAIL = {"glass": .4}  # seconds of extra room for a voice that rings longer
def reverse(data):
    data = data[::-1]
    start = next(i for i, x in enumerate(data) if abs(x) > .002)
    data = data[start:]
    fade = int(.01 * SR)
    for i in range(fade): data[len(data) - 1 - i] *= i / fade
    return data
def render(voice, name):
    notes, step, dur, vel = PHRASE[name]
    total = int((step * len(notes) + dur * 2.3 + .55 + TAIL.get(voice, 0)) * SR); buf = [0.0] * total
    for j, st in enumerate(notes):
        note = VOICE[voice](220 * 2 ** (st / 12), dur, vel); o = int(j * step * SR)
        for i, v in enumerate(note):
            if o + i < total: buf[o + i] += v
    d = int(.11 * SR); wet = [0.0] * total
    for i in range(d, total): wet[i] = buf[i - d] + .25 * wet[i - d]
    mix = [buf[i] + .28 * wet[i] for i in range(total)]
    peak = max(abs(x) for x in mix) or 1; gain = .8 * min(1, vel / .9 + .1) / peak
    fade = int(.03 * SR)
    for i in range(fade): mix[total - 1 - i] *= i / fade
    return [x * gain for x in mix]
out = sys.argv[1]
for voice in VOICE:
    os.makedirs(os.path.join(out, voice), exist_ok=True)
    for name in [*PHRASE, *REVERSED]:
        data = reverse(render(voice, REVERSED[name])) if name in REVERSED else render(voice, name)
        with wave.open(os.path.join(out, voice, name + ".wav"), "wb") as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
            w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, x)) * 32767)) for x in data))
print("ok")
