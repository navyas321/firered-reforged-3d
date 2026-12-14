"""SF-5c: a prop's own fill (a planter's soil) is the prop's, never the ground. Vermilion City's planter in front of its house (town006_00
`plant006_00`: a box of `plant01_area02` round a sheet of `soil05_com_soil01_com`, a material the kinds table calls ground) stood on FireRed's
walkable cell (13, 18), the doorstep of the POKEMON FAN CLUB (BUG-b331d1d2). SF-5 took the box away and left the soil; the height map read its
top, a third of a tile over the paving, as the ground there; R2 (the ground meets the placed Fan Club) set it down, the samples it set down and
one round them were taken from Let's Go's ground and left to the game, and on the Fan Club's front row (13 and 14, 17) the game drew its kit
grass: a flat green patch at the doorstep. Hand-made models (no game file is read), but for the last test (FIRERED_LETSGO_ROMFS, else skipped)."""
import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules as a  # noqa: E402
import terrain  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
ROOT = (0.0, 0.0, 0.01)          # model units are hundredths of a tile
SOIL, BOX, PAVING = 'soil05_com_soil01_com', 'plant01_area02', 'tile03_01_area09'

# bones: town / town_obj / plant006_00 / {soil, box}; town / town_obj / fountain / {floor, rim}; town / town_terrain / field
BONES = [('town', -1), ('town_obj', 0), ('plant006_00', 1), ('soil', 2), ('box', 2), ('town_terrain', 0), ('field', 5),
         ('fountain', 1), ('floor', 7), ('rim', 7)]


def box(x0, x1, y0, y1, z0, z1):
    """The triangles (model units) of a box's four sides and its top."""
    c = [(x, y, z) for y in (y0, y1) for z in (z0, z1) for x in (x0, x1)]       # 0..3 bottom, 4..7 top
    faces = [(0, 1, 5), (0, 5, 4), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 3, 7), (1, 7, 5), (4, 5, 7), (4, 7, 6)]
    return [tuple(c[k] for k in f) for f in faces]


def sheet(x0, x1, z0, z1, y):
    return [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]


def model(groups):
    """A model as area_rules.model_parts and terrain.heightmap read it: groups of (bone, material, triangles in model units); each group a
    mesh of its own, whose vertices `decode` gives (a corner shared by triangles of one group is one vertex, so a box is one part)."""
    mats = sorted({mt for _, mt, _ in groups})
    meshes, gs = [], []
    for k, (bone, mt, tris) in enumerate(groups):
        pos, faces = [], []
        for t in tris:
            for v in t:
                if v not in pos:
                    pos.append(v)
                faces.append(pos.index(v))
        meshes.append(dict(pos=pos, polys=[dict(material=mats.index(mt), faces=faces)]))
        gs.append(dict(mesh=k, bone=[b for b, _ in BONES].index(bone)))
    return dict(groups=gs, meshes=meshes, materials=[dict(name=n, shader='') for n in mats], bones=[dict(name=n, parent=p) for n, p in BONES])


def decode(mesh):
    return len(mesh['pos']), {0: mesh['pos']}


@pytest.fixture(autouse=True)
def hand_made_meshes(monkeypatch):
    monkeypatch.setattr(terrain, 'decode_vertices', decode)


def planter(soil_y=33, soil_bone='soil'):
    """Vermilion's planter in small: a box of sides up to 0.26 and a rim up to 0.40 (x 12.86..13.65, z 17.49..18.01) with its soil at
    `soil_y` (0.33) inside, on a paving at 0 over x 10..16, z 16..20."""
    return model([('field', PAVING, sheet(1000, 1600, 1600, 2000, 0)),
                  ('box', BOX, box(1286, 1365, 0, 26, 1749, 1801)),
                  ('box', BOX, sheet(1286, 1365, 1749, 1801, 40) + box(1286, 1365, 26, 40, 1749, 1801)[:8]),
                  (soil_bone, SOIL, sheet(1299, 1352, 1762, 1788, soil_y))])


def parts_of(m):
    return a.model_parts(m, ROOT, False, decode)


def test_a_planters_soil_is_its_fill_and_stands_and_goes_with_it():
    parts = parts_of(planter())
    soil = [p for p in parts if p['tris'][0][0] == SOIL]
    assert len(soil) == 1 and soil[0]['kind'] == 'prop' and soil[0].get('fill')
    assert a.object_of(soil[0]['path']) == 'plant006_00' and a.object_of('town/town_terrain/field') is None
    ts = a.things([p for p in parts if p['kind'] == 'prop'])
    assert len(ts) == 1 and soil[0] in ts[0]['parts'], 'one thing: the box with its soil (S-30), which SF-5 takes away whole'
    paving = [p for p in parts if p['tris'][0][0] == PAVING]
    assert paving[0]['kind'] == 'ground' and not paving[0].get('fill')


def test_the_height_map_reads_the_paving_under_the_planter_not_its_soil():
    res, grid, _ = terrain.heightmap(planter(), ROOT, 20, 20, holes=True)
    at = lambda x, z: grid[int((z + 0.5) * res)][int((x + 0.5) * res)]
    assert at(13.25, 17.75) == 0.0, "the paving under the planter, as round it"
    # the same soil that is no fill (hanging from the terrain) is ground, and the height map reads its top: the fault's 0.33
    res, grid, _ = terrain.heightmap(planter(soil_bone='field'), ROOT, 20, 20, holes=True)
    assert at(13.25, 17.75) == 0.33
    assert terrain.prop_fill_vertices(planter(), ROOT) and terrain.prop_fill_vertices(planter(), ROOT, cave=True) == {}


def test_the_grounds_footprint_has_no_fill():
    inside = lambda x, z: 12.9 < x < 13.6 and 17.5 < z < 18.0
    fp = terrain.ground_footprint(planter(), ROOT, 20, 20, 4, lambda x, z: inside(x, z))
    assert not any(any(r) for r in fp), 'only the paving: its triangles have their middle outside the planter'
    fp = terrain.ground_footprint(planter(soil_bone='field'), ROOT, 20, 20, 4, lambda x, z: inside(x, z))
    assert any(any(r) for r in fp)


def test_a_floor_at_the_bottom_of_a_prop_or_ground_outside_its_box_is_no_fill():
    # a fountain's floor at the bottom of its rim is the floor under it, not a fill; soil reaching out of the box is not in it
    fountain = model([('rim', BOX, box(500, 900, 0, 50, 500, 900)), ('floor', SOIL, sheet(550, 850, 550, 850, 0))])
    assert not any(p.get('fill') for p in parts_of(fountain))
    wide = model([('box', BOX, box(1286, 1365, 0, 40, 1749, 1801)), ('soil', SOIL, sheet(1250, 1352, 1762, 1788, 33))])
    assert not any(p.get('fill') for p in parts_of(wide))
    low = model([('box', BOX, box(1286, 1365, 0, 40, 1749, 1801)), ('soil', SOIL, sheet(1299, 1352, 1762, 1788, 20))])
    assert not any(p.get('fill') for p in parts_of(low)), 'a fifth of a tile over the bottom: under FILL_ABOVE'
    assert any(p.get('fill') for p in parts_of(planter()))
    other = model([('box', BOX, box(1286, 1365, 0, 40, 1749, 1801)), ('floor', SOIL, sheet(1299, 1352, 1762, 1788, 33))])
    assert not any(p.get('fill') for p in parts_of(other)), "another object's ground (the fountain's) is not this box's fill"
    assert all(p['kind'] != 'prop' or p['tris'][0][0] == BOX for p in a.model_parts(planter(), ROOT, True, decode)), 'a cave keeps its parts as they are'


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_vermilions_planter_at_the_fan_club_door_goes_whole_and_leaves_the_paving(monkeypatch):
    monkeypatch.undo()
    import import_letsgo_field as imp
    work = tempfile.mkdtemp()
    models = imp.Models(ROMFS, work)
    fm = imp.world()['vermilion']
    row = imp.plan()['vermilion'][0]
    root = (row['root'][0], row['root'][1], imp.SCALE)
    rec = models.get(row['area'], row['model'], root)
    parts = models.aparts(rec)
    at_door = [p for p in parts if a.object_of(p['path']) == 'plant006_00' and p['bbox'][0] < 13.3 < p['bbox'][1] and p['bbox'][2] < 17.75 < p['bbox'][3]]
    soil = [p for p in at_door if p.get('fill')]
    assert soil and all(p['kind'] == 'prop' for p in at_door), [(p['key'], p['kind']) for p in at_door]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    res, grid, _ = terrain.heightmap(rec['m'], root, w, h, holes=True)
    sample = lambda x, z: grid[int((z + 0.5) * res)][int((x + 0.5) * res)]
    under = [sample(x, z) for x in (13.05, 13.3, 13.5) for z in (17.65, 17.85)]
    round_ = [sample(x, 18.4) for x in (12.6, 13.0, 13.5, 14.0)]
    assert max(under) - max(round_) < 0.05, ('the paving under the planter, not the soil a third of a tile over it', under, round_)
    own = lambda x, z: terrain.sample(res, grid, x, z)
    taken, _, _ = a.cull(parts, fm, own, log=lambda *_: None)
    assert {p['key'] for p in at_door} <= taken, 'SF-5 takes the planter away with its soil (it stands on the walkable cell (13, 18))'
