"""The square cut's shortcuts give what the exact long way gives, to the last bit (Route 23 and Viridian Forest: minutes of fractions a map)."""
import random
from fractions import Fraction

import gf2glb


def squares(n=8, side=25):
    out = []
    for i in range(n):
        for j in range(n):
            if random.random() < 0.7:
                out.append((Fraction(i * side), Fraction((i + 1) * side), Fraction(j * side), Fraction((j + 1) * side)))
    return out


def face():
    kind = random.random()
    x, z = random.uniform(-10, 200), random.uniform(-10, 200)
    if kind < 0.3:      # inside one square, its sides on the square's lines
        x, z = random.randrange(8) * 25.0, random.randrange(8) * 25.0
        return [(x, z), (x + 25.0, z), (x, z + random.choice((25.0, 12.5, 0.0)))]
    if kind < 0.6:      # corners on the lines
        return [(random.randrange(9) * 25.0, random.randrange(9) * 25.0) for _ in range(3)]
    size = random.choice((3, 30, 120))
    return [(x, z), (x + random.uniform(-size, size), z + random.uniform(-size, size)), (x + random.uniform(-size, size), z + random.uniform(-size, size))]


def test_the_cut_and_the_split_give_the_long_ways_bytes(monkeypatch):
    random.seed(5)
    cases = [(face(), squares()) for _ in range(600)]
    run = lambda: repr([(gf2glb.cut_outside_squares(f, s), gf2glb.split_by_squares(f, s)) for f, s in cases])
    one = sum(gf2glb.inside_one(f, s) for f, s in cases)
    fast = run()
    monkeypatch.setattr(gf2glb, 'box_apart', lambda *_: False)
    monkeypatch.setattr(gf2glb, 'inside_one', lambda *_: False)
    kept = gf2glb._point
    monkeypatch.setattr(gf2glb, '_point', lambda ws, xz, at: kept(ws, xz, None))
    assert fast == run()
    assert one > 40
