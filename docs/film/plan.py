#!/usr/bin/env python3
"""Plays a year on the farm to the song, and says what to do when: plan.py BEATS CHECKS PLAN
BEATS has the song's beats in seconds. CHECKS becomes the app's own checks, a step for each picture, and PLAN their times."""
import json, sys
beats = [float(b) for b in open(sys.argv[1])]
half = sorted(beats + [(a + b) / 2 for a, b in zip(beats, beats[1:])])
def after(t, n, grid):
    return [b for b in grid if b >= t - 0.02][:n]

PLOT, SEED = 1, 2
plan = []                                   # (time, id, item)
def click(times, what):
    assert len(times) == len(what), (len(times), len(what))
    plan.extend((t, *w) for t, w in zip(times, what))
def columns(first, last):                   # Up and down the columns, as one would walk.
    out = []
    for n, c in enumerate(range(first, last + 1)):
        rows = range(4) if n % 2 == 0 else range(3, -1, -1)
        out += [(PLOT, r * 10 + c) for r in rows]
    return out

spring = columns(1, 4) + [(SEED, 2)] + columns(5, 7) + [(SEED, 3), (3, 0)]
click(after(132.45, len(spring), half), spring)
again = [w for plot in columns(1, 3) for w in (plot, plot)]
click(after(139.9, 1 + len(again), half), [(SEED, 1)] + again)
click(after(146.2, 16, beats), columns(4, 4) + columns(1, 3)[:4] + columns(5, 6))
click(after(152.9, 12, half), columns(2, 3) + columns(7, 7))
click(after(155.8, 12, beats), columns(8, 10))

# The farm's own clock, which the seasons of the song turn.
turns = [(132.45, 0), (139.9, 20.0), (146.2, 40.0), (162.4, 60.0), (167.9, 80.0), (183, 92.0)]
def clock(t):
    for (a, x), (b, y) in zip(turns, turns[1:]):
        if a <= t <= b:
            return x + (y - x) * (t - a) / (b - a)
    return 0
gone, t = 0, turns[0][0]
while t < 183:
    now = round(clock(t) * 1000)
    if now - gone >= 200:
        plan.append((t, 0, now - gone))
        gone = now
    t += 1 / 60
plan.sort()
step = lambda i, n: f"Step::Tick {{ ms: {n} }}" if i == 0 else f"Step::Click {{ id: {i}, item: {n} }}"
with open(sys.argv[2], "w") as f:
    f.write("use rattlekit::Step;\n#[total]\npub fn all() -> Vec<Step> {\n    vec![\n        Step::Tick { ms: 0 },\n")
    f.writelines(f"        {step(i, n)},\n" for _, i, n in plan)
    f.write("    ]\n}\n")
json.dump([[0, 0, 0]] + plan, open(sys.argv[3], "w"))
print(len(plan), "steps")
