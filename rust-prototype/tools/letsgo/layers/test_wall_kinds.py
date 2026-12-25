"""wall_kinds.border: FireRed's border block of a place, four letters by kind."""
import wall_kinds


def attributes(water):
    """A tileset's attribute words by metatile: terrain 2 (bits 9-13) on the metatiles in `water`."""
    return {'primary/general': [(2 << 9) if m in water else 0 for m in range(640)], 'secondary/x': [0] * 384}


def test_a_place_s_border_block_is_named_by_kind():
    place = dict(border=[28, 29, 20, 21], tilesets=['primary/general', 'secondary/x'], tree_metatiles=[20, 21, 28, 29], stone_metatiles=[113], cells=[1])
    assert wall_kinds.border(place, attributes(())) == 'tttt'
    assert wall_kinds.border(dict(place, border=[473] * 4), attributes((473,))) == '~~~~'
    assert wall_kinds.border(dict(place, border=[113] * 4), attributes(())) == 'rrrr'      # in the stone list, used nowhere in the map
    assert wall_kinds.border(dict(place, border=[28, 7, 473, 113]), attributes((473,))) == 't.~r'
    assert wall_kinds.border(dict(place, border=[]), attributes(())) is None


def rock_place(rows, ids):
    """A made-up map: `rows` of '.' walked and 'X' shut, `ids` {(x, z): metatile} on the shut cells (others 1), every id rock."""
    width = len(rows[0])
    cells = [0 if c == '.' else (1 << 10) | ids.get((x, z), 1) for z, row in enumerate(rows) for x, c in enumerate(row)]
    return dict(tiles=rows, cells=cells, behaviors=[0] * (width * len(rows)), tilesets=['primary/general'], stone_metatiles=[113, 115, 116])


def test_a_rock_tile_never_beside_a_walk_is_the_top():
    rows = ['.' * 30, 'X' * 30, 'X' * 30, 'X' * 30]
    ids = {(x, 1): 115 for x in range(30)}      # the edge: every cell beside the walk
    ids.update({(x, z): 113 for x in range(30) for z in (2, 3)})
    ids.update({(x, 3): 116 for x in range(5)})      # a rare tile: too few cells to tell
    assert wall_kinds.tops([rock_place(rows, ids)]) == {('primary/general', 113)}


def test_an_added_place_says_its_tops():
    place = rock_place(['.X', 'XX'], {(1, 1): 113})
    assert wall_kinds.top_rows(place, ['.#', '##'], {('primary/general', 113)}) == ['  ', ' T']


def test_open_sky_is_no_rock():
    # FireRed draws the sky itself round a summit (a blocked cell of one flat blue): nothing stands there, whatever walls the place's kind gives.
    place = {'tilesets': ['primary/general', 'secondary/navel_rock'], 'cells': [0x2B7 | 0x400, 0x30E | 0x400, 0x2B7 | 0x400, 0x307]}
    zone = {'cells': ['##', '#.'], 'walls': ['rr', 'r '], 'floor': ['  ', ' f']}
    out = wall_kinds.skied(place, zone)
    assert out['cells'] == [' #', ' .'] and out['walls'] == [' r', '  ']
    # the same number under another tileset is another tile
    other = dict(place, tilesets=['primary/general', 'secondary/mt_ember'])
    assert wall_kinds.skied(other, zone) == zone
    # a zone with no walls of its own (a room) loses the cells alone
    assert wall_kinds.skied(place, {'cells': ['##', '#.']}) == {'cells': [' #', ' .']}


def test_a_place_under_the_open_sky_is_lit_by_it():
    import import_letsgo_world
    light = {'directed': [{'toward': [0, -1, 0]}], 'shadow': {'toward': [0, -1, 0]}}
    sets = {name: light for name in ('default', 'dungeon', 'room')}
    place = {'tilesets': ['primary/general', 'secondary/navel_rock'], 'cells': [0x2B7 | 0x400, 0x307]}
    zone = {'cells': ['#.'], 'light': 'dungeon', 'light_level': 0.3}
    out = import_letsgo_world.under_sky(place, zone, sets)
    assert (out['cells'], out['light'], out['light_level']) == ([' .'], 'default', 1.0)
    # no sky about it: the cave keeps its light
    assert import_letsgo_world.under_sky(dict(place, cells=[0x30E | 0x400, 0x307]), zone, sets) is zone
