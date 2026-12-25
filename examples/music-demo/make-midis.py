"""Write the music demo's songs: Ode to Joy (Beethoven, public domain) with
piano, bass, strings and drums, and a tour of the reader's instruments.

    python3 make-midis.py [output folder, default: this script's folder]
"""
import struct, sys, os

out = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
PPQ = 480

def vlq(n):
    b = [n & 0x7F]
    n >>= 7
    while n:
        b.insert(0, 0x80 | (n & 0x7F))
        n >>= 7
    return bytes(b)

def track(events):
    """events: list of (tick, bytes). Sorted, delta-encoded, ended."""
    events = sorted(events, key=lambda e: (e[0], e[1][0] & 0xF0 == 0x90))
    data, last = b"", 0
    for t, ev in events:
        data += vlq(t - last) + ev
        last = t
    data += b"\x00\xFF\x2F\x00"
    return b"MTrk" + struct.pack(">I", len(data)) + data

def smf(tracks, tempo=500000):
    head = b"MThd" + struct.pack(">IHHH", 6, 1, len(tracks) + 1, PPQ)
    meta = track([(0, b"\xFF\x51\x03" + tempo.to_bytes(3, "big"))])
    return head + meta + b"".join(track(t) for t in tracks)

def note(ch, t, dur, key, vel=96):
    return [(t, bytes([0x90 | ch, key, vel])), (t + dur, bytes([0x80 | ch, key, 0]))]

# Ode to Joy, in D major; one beat = PPQ.
D, E, F, G, A = 62, 64, 66, 67, 69
melody = [
    (F,1),(F,1),(G,1),(A,1),(A,1),(G,1),(F,1),(E,1),(D,1),(D,1),(E,1),(F,1),(F,1.5),(E,.5),(E,2),
    (F,1),(F,1),(G,1),(A,1),(A,1),(G,1),(F,1),(E,1),(D,1),(D,1),(E,1),(F,1),(E,1.5),(D,.5),(D,2),
]
mel, bass, chords, drums = [], [], [], []
mel.append((0, bytes([0xC0, 0])))           # piano
bass.append((0, bytes([0xC1, 33])))         # fingered bass
chords.append((0, bytes([0xC2, 48])))       # strings
chords.append((0, bytes([0xB2, 7, 70])))    # quieter
t = 0
for k, d in melody:
    mel += note(0, t, int(d * PPQ * 0.9), k, 100)
    t += int(d * PPQ)
total = t
# Chords per bar (4 beats): D A D A / D A D(A) D
prog = ["D", "A", "D", "A", "D", "A", "A", "D"]
roots = {"D": (38, [62, 66, 69]), "A": (33, [61, 64, 69])}
for bar, c in enumerate(prog):
    r, tri = roots[c]
    for beat in range(4):
        bass += note(1, (bar * 4 + beat) * PPQ, int(PPQ * 0.8), r + (12 if beat % 2 else 0), 100)
    for k in tri:
        chords += note(2, bar * 4 * PPQ, 4 * PPQ - 20, k, 70)
for beat in range(total // PPQ):
    tt = beat * PPQ
    drums += note(9, tt, 60, 36 if beat % 2 == 0 else 38, 110)
    drums += note(9, tt, 30, 42, 70)
    drums += note(9, tt + PPQ // 2, 30, 42, 60)
drums += note(9, 0, 60, 49, 100)
open(os.path.join(out, "ode.mid"), "wb").write(smf([mel, bass, chords, drums]))

# Instrument tour: each family's first program plays a short phrase.
tour, dr = [], []
t = 0
phrase = [60, 64, 67, 72, 67, 64, 60]
for fam in range(16):
    ch = fam % 9  # avoid channel 10 (index 9)
    tour.append((t, bytes([0xC0 | ch, fam * 8])))
    for i, k in enumerate(phrase):
        tour += note(ch, t + i * PPQ // 4, PPQ // 4 - 10, k, 100)
    tour += note(ch, t + len(phrase) * PPQ // 4, PPQ * 2, 48, 100)
    tour += note(ch, t + len(phrase) * PPQ // 4, PPQ * 2, 60, 90)
    t += len(phrase) * PPQ // 4 + PPQ * 3
for k in [35, 36, 37, 38, 39, 40, 41, 43, 45, 47, 48, 50, 42, 44, 46, 49, 51, 52, 53, 54, 55, 56, 57, 59, 60]:
    dr += note(9, t, 60, k, 110)
    t += PPQ // 2
open(os.path.join(out, "tour.mid"), "wb").write(smf([tour, dr]))
print("wrote ode.mid and tour.mid in", out)
