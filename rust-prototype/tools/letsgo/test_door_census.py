"""BUG-b7ca2646: the door census. Every door FireRed animates (door_panels.door_sound: a warp cell that is MB_WARP_DOOR with a metatile of its
door table) at an entry whose building is drawn has its Let's Go door: a record in its map's fit.door_panels.doors with that cell, which the
game opens as the player walks through. 0.20.5's import left 15 of the 116 without one (Celadon's Dept. Store's two doors, two houses and the
hotel, Saffron's Gym and fan club, Route 8's hut, the Safari Zone's Center, Cinnabar's Gym, a Three Island house, the Safari Zone office, the
Pewter Museum, Route 12's fishing house, Route 22's north gate): their buildings are drawn, they stayed open doorways.

The first tests run anywhere, on made-up maps. test_every_drawn_door_firered_animates_has_its_door reads your own import (FIRERED_LETSGO_ASSETS:
the folder that holds letsgo/scenery.json, and the game data's world.json) and is skipped without it.
usage: python test_door_census.py   (or pytest)
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
import door_panels as dp  # noqa: E402

ASSETS = os.environ.get('FIRERED_LETSGO_ASSETS')


def drawn_tiles(fit):
    """The entries a map draws a building at: a made map's `buildings` (each entry's tile, a gate's the middle of its two cells), a released
    map's (Pallet Town's, Route 1's) `doors`, the fit's moves of its buildings onto their entries."""
    if 'buildings' in fit:
        return [tuple(b['tile']) for b in fit['buildings']]
    return [tuple(d['tile']) for d in fit.get('doors', [])]


def census(manifest, maps):
    """[(map, cell, what)]: each warp cell FireRed animates, on an entry with a building drawn, that has no door record in its map's manifest
    entry. `manifest`: scenery.json; `maps`: {map id: its world data}."""
    missing = []
    for mid, entry in sorted(manifest.items()):
        fit = entry.get('fit') or {}
        tiles = drawn_tiles(fit)
        have = {tuple(c) for r in (fit.get('door_panels') or {}).get('doors', []) for c in r['cells']}
        fm = maps[mid]
        for wp in fm.get('warps', []):
            cell = tuple(wp['at'])
            if dp.door_sound(fm, cell) is None or cell in have:
                continue
            if any(abs(t[0] - cell[0]) <= 0.5 and abs(t[1] - cell[1]) <= 0.5 for t in tiles):
                missing.append((mid, list(cell), 'no door record (into %s)' % wp['map']))
    return missing


def made_map(normal=(), sliding=(), open_=(), w=20, h=20):
    """A made map's world data: a warp on each cell given; MB_WARP_DOOR with the general door metatile (normal), the sliding door's (sliding),
    or a cave door (open_: FireRed draws it open)."""
    cells, behaviors, warps = [1] * (w * h), [0] * (w * h), []
    for kind, metatile, behaviour in (('normal', 61, dp.MB_WARP_DOOR), ('sliding', 98, dp.MB_WARP_DOOR), ('open', 61, 0x60)):
        for x, z in dict(normal=normal, sliding=sliding, open=open_)[kind]:
            cells[z * w + x], behaviors[z * w + x] = metatile, behaviour
            warps.append(dict(at=[x, z], map='room_%d_%d' % (x, z)))
    return dict(id='town', tiles=['.' * w] * h, cells=cells, behaviors=behaviors, warps=warps,
                door_metatiles=dict(normal=[61], sliding=[98]))


def test_a_drawn_building_at_a_door_firered_animates_with_no_record_is_named():
    fm = made_map(normal=[(3, 4), (7, 4)], sliding=[(8, 5)], open_=[(12, 4)])
    record = dict(cells=[[3, 4]], facing=[0, 1], sliding=False, node=1, root=0, box=dict(lo=[0, 0, 0], hi=[1, 1, 1]))
    fit = dict(buildings=[dict(tile=[3.0, 4.0]), dict(tile=[7.0, 4.0]), dict(tile=[8.5, 5.0]), dict(tile=[12.0, 4.0])],
               door_panels=dict(doors=[record]))
    assert census({'town': dict(fit=fit)}, {'town': fm}) == [
        ('town', [7, 4], 'no door record (into room_7_4)'),
        ('town', [8, 5], 'no door record (into room_8_5)')], "a gate's tile is the middle of its cells; a cave door FireRed draws open needs none"
    # an entry with no building drawn (fit.no_building) is no door left out by this rule
    fit['buildings'] = fit['buildings'][:1]
    assert census({'town': dict(fit=fit)}, {'town': fm}) == []
    # a map with no door scene keeps no report: each drawn door it animates is named
    assert census({'town': dict(fit=dict(buildings=[dict(tile=[3.0, 4.0])]))}, {'town': fm}) == [('town', [3, 4], 'no door record (into room_3_4)')]


def test_a_released_maps_buildings_are_its_fits_moves():
    fm = made_map(normal=[(16, 13)])
    fit = dict(doors=[dict(tile=[16, 13], opening='down', move=[-0.93, 0.474])])
    assert census({'pallet': dict(fit=fit)}, {'pallet': fm}) == [('pallet', [16, 13], 'no door record (into room_16_13)')]
    fit['door_panels'] = dict(doors=[dict(cells=[[16, 13]])])
    assert census({'pallet': dict(fit=fit)}, {'pallet': fm}) == []


def test_every_drawn_door_firered_animates_has_its_door():
    if not ASSETS:
        try:
            import pytest
            pytest.skip('FIRERED_LETSGO_ASSETS is not set')
        except ImportError:
            return
    import game_data
    proto = os.path.dirname(os.path.dirname(HERE))
    with open(game_data.data_file('world.json', proto), encoding='utf-8') as f:
        maps = {m['id']: m for m in json.load(f)['maps']}
    manifest = json.load(open(os.path.join(ASSETS, 'letsgo', 'scenery.json'), encoding='utf-8'))
    doors = sum(1 for mid in manifest for wp in maps[mid].get('warps', []) if dp.door_sound(maps[mid], tuple(wp['at'])))
    missing = census(manifest, maps)
    print('%d maps, %d doors FireRed animates, %d drawn without their door' % (len(manifest), doors, len(missing)))
    assert missing == [], missing



# The doorways of the Let's Go models FireRed's doors are drawn by that #1118's rule left without their door (model, frame node, its kind, the
# door Let's Go sets in it). The other six of the twelve are drawn by buildings fitted along one axis (the census above reads them from an import).
LEFT_OUT = [
    ('town009_00', 'town009_00_doorway', 'gym', 'combldg_gym_door01'),            # Cinnabar's Gym (20, 4)
    ('town008_00', 'town008_00_doorway', 'shop', 'combldg_shop_door01'),          # Fuchsia (28, 16): the Safari Zone office
    ('road022_00', 'area02_road022_build01_door_frame', 'house', 'road022_door01'),   # Route 22's north gate (8, 5)
    ('town003_00', 'doorway_01_museum', 'museum', 'town003_door02'),              # the Pewter Museum (25, 4)
    ('road012_3_00', 'doorway005_03', 'house', 'town008_door01'),                 # Route 12's fishing house (12, 86): road012's zone
]


def test_the_real_doorways_left_without_their_door_have_it():
    """With your own Let's Go files (FIRERED_LETSGO_ROMFS): each doorway of LEFT_OUT holds its door, read as the import reads them (the model's
    frames, its zone's doors, each door model's middle and depth)."""
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        try:
            import pytest
            pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        except ImportError:
            return
    import tempfile
    import import_letsgo_field as field
    rows = {r['model']: r for r in json.load(open(os.path.join(HERE, 'letsgo_roots.json'), encoding='utf-8'))['models']}
    with tempfile.TemporaryDirectory() as work:
        models = field.Models(romfs, work)
        dp.export_textures(romfs, os.path.join(work, 'tex', 'doors'))
        for name, node, kind, want in LEFT_OUT:
            r = rows[name]
            root = (r['root'][0], r['root'][1], field.SCALE)
            frames = models.doors_of(r['area'], name, root)['doors']
            insts = models.door_instances_of_model(name)
            dms = {n: models.door_model('census', n) for n in sorted({i['model'] for i in insts})}
            pairs, _, _ = dp.pair([dp.frame_raw(d, root) for d in frames], insts, {n: m['centre_x'] for n, m in dms.items()},
                                  {n: (m['bounds'][0][2], m['bounds'][1][2]) for n, m in dms.items()})
            (fi,) = [i for i, d in enumerate(frames) if d['node'] == node and d['kind'] == kind]
            got = [insts[ii]['model'] for f, ii in pairs if f == fi]
            assert got == [want], (name, node, got)

if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)
