"""statues-body (census p2-02): the Champion room's two statues stood as loose feet, arms and horns on a pedestal, the bodies missing.
Cause: `statue_set` holds two statues of 52 loose lumps each, so the part counted as a heap of rocks (MANY_LUMPS) and the Pewter rock
rule cut a lump group to one cell's outline (the body's lumps left out). A part of identical whole figures is no heap: each figure is a candidate.
The first tests need no game file; the last makes the room from your own Let's Go files (FIRERED_LETSGO_ROMFS).
usage: python -m pytest test_statue_figures.py
"""
import json
import os
import struct
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
needs_files = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")


class FakeModel(rooms.Model):
    """A model with one part (bone 0) whose floor outlines are given: [(triangle count, (width, height, depth))]."""

    def __init__(self, outlines, lumps=60):
        self.splits, self.objects = {}, {}
        self.m = {"bones": [{"name": "part", "parent": -1}]}
        self.lump_cache = {0: [([0, 1, 0, 1], [object()]) for _ in range(lumps)]}
        self._outlines = outlines

    def outlines(self, bone):
        ids = []
        for k, (n, _) in enumerate(self._outlines):
            self.objects[1 + k] = (bone, [object()] * n, "outline%d" % k)
            ids.append(1 + k)
        return ids

    def extent(self, bones):
        i = bones[0] - 1
        w, h, d = self._outlines[i][1]
        return ((0, w), (0, h), (0, d))


def test_two_identical_figures_are_each_a_candidate():
    m = FakeModel([(1140, (106, 273, 141)), (1140, (106, 273, 141))])
    ids = m.figure_copies(0)
    assert ids == [1, 2], ids
    m.objects[10] = (0, [object()] * 792, "lumps0")      # the groups the heap rule made: 792 and 592 triangles of a 1140-triangle figure
    m.objects[11] = (0, [object()] * 592, "lumps1")
    assert m.groups_cut_the_figures([10, 11], ids)       # so the figures themselves are taken, not a lump group cut to the cell


def test_a_group_that_is_a_whole_figure_stays_a_group():
    m = FakeModel([(132, (90, 100, 90)), (132, (90, 100, 90))])   # a pair of plants: one lump group is one whole plant
    ids = m.figure_copies(0)
    m.objects[10] = (0, [object()] * 132, "lumps1")
    assert not m.groups_cut_the_figures([10], ids)


def test_objects_that_differ_are_a_heap_not_figures():
    assert FakeModel([(1140, (106, 273, 141)), (900, (106, 273, 141))]).figure_copies(0) == []
    assert FakeModel([(1140, (106, 273, 141)), (1140, (60, 273, 141))]).figure_copies(0) == []
    assert FakeModel([(1140, (106, 273, 141))]).figure_copies(0) == []


def test_a_pinned_room_still_finds_its_lump_group_names():
    m = FakeModel([(1140, (106, 273, 141)), (1140, (106, 273, 141))])
    assert m.figure_copies(0)
    import inspect
    assert inspect.signature(rooms.Model.lump_groups).parameters['figures'].default is True
    src = open(os.path.join(HERE, 'import_letsgo_rooms.py'), encoding='utf-8').read()
    assert 'close=(how == "closed"), figures=False)' in src   # a released room's pin names lump groups ('statue_set#lumps0')


@needs_files
def test_the_champion_rooms_statue_is_the_whole_figure(tmp_path):
    row = next(r for r in json.load(open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8'))['rooms'] if r['map'] == 'IndigoPlateau_PokemonCenter_1F')
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms'][row['map']]['pieces']['statue']
    assert piece['source'].endswith('statue_set#outline0'), piece['source']
    b = open(os.path.join(str(tmp_path / 'out'), piece['path'][len('letsgo/'):]), 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + n])
    tris = sum(j['accessors'][p['indices']]['count'] // 3 for me in j['meshes'] for p in me['primitives'])
    assert tris == 1140, tris   # the figure's 996 triangles and its pedestal's 144 (it was 588)


@needs_files
def test_a_gym_with_no_figure_of_its_own_takes_the_league_statue():
    """The Saffron Gym's statue_set stands on the room's stage and the Cinnabar Gym has none: the gym statue is the League's figure on its pedestal, not a bare pedestal."""
    import tempfile
    rows = [r for r in json.load(open(os.path.join(PROTO, 'rooms.json')))['rooms'] if r['map'] in ('SaffronCity_Gym', 'CinnabarIsland_Gym', 'SaffronCity_Dojo')]
    tmp = tempfile.mkdtemp()
    run = rooms.RoomRun(ROMFS, tmp + '/out', PROTO, tmp + '/work')
    made = rooms.make_rooms(run, rows, log=lambda *a: None)['rooms']
    for m in ('SaffronCity_Gym', 'CinnabarIsland_Gym'):
        p = made[m]['pieces']['gym statue']
        assert p['source'].startswith('t010champ/t010champ01_00:statue_set#outline'), (m, p['source'])
        assert p['size'][1] > 2.0, (m, p['size'])
    assert made['SaffronCity_Dojo']['pieces']['statue']['source'].endswith('bm_statue01_2')     # the Dojo's own plaque pedestals stay


@needs_files
def test_the_rooms_where_firered_draws_a_creature_on_the_pedestal_get_the_figure():
    """statue-figures-rest: FireRed's Mansion (four floors), Trainer Tower lobby, Route 22 gate and Viridian Gym draw a creature on the plinth (the tileset's
    upper half on the cell above); a released room's pin gives way. Silph Co. 11F (a sphere) and the Dojo (plaques) keep what they have."""
    import tempfile
    want = ('PokemonMansion_1F', 'PokemonMansion_2F', 'PokemonMansion_3F', 'PokemonMansion_B1F', 'TrainerTower_Lobby', 'Route22_NorthEntrance', 'ViridianCity_Gym', 'SilphCo_11F')
    rows = [r for r in json.load(open(os.path.join(PROTO, 'rooms.json')))['rooms'] if r['map'] in want]
    tmp = tempfile.mkdtemp()
    run = rooms.RoomRun(ROMFS, tmp + '/out', PROTO, tmp + '/work')
    made = rooms.make_rooms(run, rows, log=lambda *a: None)['rooms']
    for m in want[:-1]:
        kind = 'gym statue' if m == 'ViridianCity_Gym' else 'statue'
        p = made[m]['pieces'][kind]
        assert p['source'].startswith('t010champ/t010champ01_00:statue_set#outline'), (m, p['source'])
        assert p['size'][1] > 2.0, (m, p['size'])
    assert made['SilphCo_11F']['pieces']['statue']['source'].endswith('bm_statue01_2'), 'its sphere is not a creature'

