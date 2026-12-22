"""BUG-16feee5f (Indigo Plateau (11,15..18), Pewter (17,6..7)): the model's flights stood as risers with open slots: its treads are paving, so the cut took
them as ground. A cell where the model draws a flight is the model's to draw, whatever the material is called."""
import struct

import terrain

ROOT = (0.0, 0.0, 1.0)


def model(tris):
    """[(material, three points)] in tiles."""
    names = sorted({m for m, _ in tris})
    pts = [p for _, t in tris for p in t]
    polys = [dict(material=names.index(m), faces=[3 * k, 3 * k + 1, 3 * k + 2]) for k, (m, _) in enumerate(tris)]
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=b''.join(struct.pack('<3f', *p) for p in pts), polys=polys)
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=[dict(name=n) for n in names], bones=[dict(name='x', parent=-1)])


def tread(m, x, z0, z1, y):
    return [(m, ((x - 0.4, y, z0), (x - 0.4, y, z1), (x + 0.4, y, z0))), (m, ((x + 0.4, y, z0), (x - 0.4, y, z1), (x + 0.4, y, z1)))]


def riser(m, x, z, y0, y1):
    return [(m, ((x - 0.4, y0, z), (x + 0.4, y0, z), (x - 0.4, y1, z))), (m, ((x + 0.4, y0, z), (x + 0.4, y1, z), (x - 0.4, y1, z)))]


def flight(m, x, z, steps, rise=0.2):
    out = []
    for k in range(steps):
        out += tread(m, x, z - 0.4 + 0.8 * k / steps, z - 0.4 + 0.8 * (k + 1) / steps, 1.0 - rise * k)
        if k:
            out += riser(m, x, z - 0.4 + 0.8 * k / steps, 1.0 - rise * k, 1.0 - rise * (k - 1))
    return out


def test_a_flight_of_any_paving_is_the_models_and_a_kerb_or_a_roof_is_not():
    m = model(flight('stone01_area01', 1, 1, 4) + flight('tile01_03_area03', 3, 1, 3)
              + tread('stone01_area01', 5, 0.6, 1.0, 0.2) + tread('stone01_area01', 5, 1.0, 1.4, 0.0) + riser('stone01_area01', 5, 1.0, 0.0, 0.2)
              + flight('roof02_01_area03', 7, 1, 4) + flight('grass01_com', 9, 1, 4))
    assert terrain.stair_cells(m, ROOT, 12, 3) == {(1, 1), (3, 1)}
