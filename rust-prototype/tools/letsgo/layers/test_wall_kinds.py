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


SKY_BORDER = [0x2B7 | 0x400] * 4
ROCK_BORDER = [0x30E | 0x400] * 4


def made_up(tileset, border, indoor=False, map_type='MAP_TYPE_UNDERGROUND', **more):
    return dict({'tilesets': ['primary/general', 'secondary/' + tileset], 'border': border, 'indoor': indoor, 'map_type': map_type,
                 'behaviors': [0]}, **more)


def test_a_place_is_under_the_open_sky_by_firereds_border_or_by_its_kind_out_of_doors():
    import open_sky
    assert open_sky.of(made_up('navel_rock', SKY_BORDER))
    assert open_sky.of(made_up('condominiums', [0x328] * 4, indoor=True, map_type='MAP_TYPE_INDOOR'))
    assert open_sky.of(made_up('department_store', [0x357] * 4, indoor=True, map_type='MAP_TYPE_INDOOR'))
    assert open_sky.of(made_up('trainer_tower', [0x32F] * 4, indoor=True, map_type='MAP_TYPE_INDOOR'))
    assert not open_sky.of(made_up('navel_rock', [0x2B7] * 3 + [0x30E]))
    assert not open_sky.of(made_up('mt_ember', SKY_BORDER))
    assert not open_sky.of(made_up('building', [0, 0, 0, 0], indoor=True, map_type='MAP_TYPE_INDOOR'))
    assert open_sky.of(made_up('sevii_islands_123', ROCK_BORDER))      # Mt. Ember's summit: under the ground on an outdoor tileset
    assert open_sky.of(made_up('pallet_town', ROCK_BORDER, map_type='MAP_TYPE_TOWN'))


def test_open_sky_is_no_rock():
    # FireRed draws the sky itself round a summit (a blocked cell of one flat blue): nothing stands there, whatever walls the place's kind gives.
    place = dict(made_up('navel_rock', SKY_BORDER), cells=[0x2B7 | 0x400, 0x30E | 0x400, 0x2B7 | 0x400, 0x307])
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
    lit = lambda place, kind: (lambda z: (z['sky'], z['light'], z['light_level']))(import_letsgo_world.under(place, {'kind': kind}, sets))
    assert lit(made_up('navel_rock', SKY_BORDER), 'cave') == (True, 'default', 1.0)
    assert lit(made_up('trainer_tower', [0x32F] * 4, indoor=True, map_type='MAP_TYPE_INDOOR'), 'room') == (True, 'default', 1.0)
    assert lit(made_up('mt_ember', ROCK_BORDER), 'cave') == (False, 'dungeon', 0.3)
    # a harbour stands on the sea, under its sky, and keeps the light it has
    dock = made_up('island_harbor', [0] * 4, indoor=True, map_type='MAP_TYPE_INDOOR', behaviors=[0x15])
    assert lit(dock, 'room') == (True, 'room', 1.0)


def test_a_boulder_is_the_tile_fire_red_draws_as_one_and_never_a_cliff_s_corner():
    """Kindle Road (BUG-5e1a7bbb): a small boulder, a tall one two wide, and beside them a ledge's corner of the same rock."""
    place = {'tilesets': ['primary/general', 'secondary/sevii_islands_123'],
             'cells': [0x98, 0x9a, 0, 0xaf,
                       0xa0, 0xa2, 0, 0x344,
                       0xa8, 0xaa, 0, 0,
                       0x71, 0xaa, 0, 0xa8]}
    cells = ['##.#', '##.#', '##..', '##.#']
    walls, boulders = wall_kinds.bouldered(place, cells, ['rr r', 'rr r', 'rr  ', 'rr r'])
    assert boulders == [[0, 0, 2, 3], [3, 0, 1, 1], [3, 1, 1, 1]]
    assert walls == ['ww w', 'ww w', 'ww  ', 'rr r']


def test_tanoby_s_temple_tiles_are_rock():
    """BUG-5e1a7bc5: eight tiles of the temple's roof and front were in no list, and its mound had a hole in its middle."""
    for mid in (0x2c8, 0x2c9, 0x2ca, 0x2d0, 0x2d1, 0x2d2, 0x2d8, 0x2da):
        assert wall_kinds.LOOKED_AT['secondary/sevii_islands_67', mid] == 'r', hex(mid)



def test_a_tile_that_draws_the_flat_top_is_a_top_however_few_its_cells_are():
    """FireRed's plain top is drawn by more tiles than the count of tops() marks: one used in few cells, or a few of them beside a walk,
    lay as ground inside a mass of rock."""
    place = dict(rock_place(['...', 'XXX', 'XXX'], {(0, 1): 0xba, (1, 1): 0xba, (1, 2): 0x73}), stone_metatiles=[0x73, 0xba])
    assert wall_kinds.tops([place]) == {('primary/general', 0xba)}
    assert wall_kinds.top_rows(place, ['...', '###', '###'], wall_kinds.tops([place]))[1] == 'TT '


def test_a_blocked_cell_drawn_with_a_path_s_tile_is_sand_whatever_tile_it_is():
    """Kindle Road's way past the flight: metatile 0d9, sand no list and no look had named, was '?' and laid as lawn (BUG-5e1a7bc4)."""
    place = dict(cells=[0x0D9 | 1 << 10, 0x001 | 1 << 10, 0x0D9], tilesets=['primary/general'], behaviors=[0, 0, 0])
    assert wall_kinds.of(place, ['##.']) == ['g? ']


def test_mt_ember_s_plain_sand_past_its_flight_is_sand():
    """Metatile 385 of the Sevii's second tileset, in no list of paths: eight blocked cells past Mt. Ember's flight were lawn (BUG-5e1a7bc4)."""
    place = dict(cells=[0x385 | 1 << 10], tilesets=['primary/general', 'secondary/sevii_islands_123'], behaviors=[0])
    assert wall_kinds.of(place, ['#']) == ['g']


def test_trees_fence_posts_and_a_stall_s_crate_no_list_named_are_named():
    """FireRed's own tiles on shut cells of made towns and routes that stood as bare lawn: tree crowns (Safari Zone, Green Path, Bond Bridge,
    Birth Island), fence posts (Four Island, Three Isle Port) and a market stall's crate (Two Island)."""
    named = {'t': {'secondary/fuchsia_city': (0x325, 0x31d), 'secondary/sevii_islands_67': (0x300, 0x301, 0x302, 0x303, 0x30b, 0x35c, 0x361),
                   'secondary/sevii_islands_123': (0x330, 0x331, 0x332, 0x333, 0x33b)},
             'f': {'secondary/sevii_islands_45': (0x2bf,), 'secondary/sevii_islands_123': (0x324, 0x32c)},
             'm': {'secondary/sevii_islands_123': (0x2a1,)}}
    for letter, sets in named.items():
        for tileset, mids in sets.items():
            for mid in mids:
                assert wall_kinds.LOOKED_AT.get((tileset, mid)) == letter, (letter, tileset, hex(mid))


def test_icefall_s_round_ice_boulders_are_boulders_and_no_wall():
    """FireRed draws Icefall Cave's boulders with its Seafoam tiles, alone and in rows: none was in STONES, and each was a block of wall."""
    tiles = (0x282, 0x283, 0x33F, 0x342, 0x344, 0x347, 0x34F, 0x352, 0x354, 0x35C, 0x35E, 0x35F, 0x362, 0x363, 0x370, 0x371, 0x372, 0x373, 0x374)
    cells = ['#' * len(tiles), '.' * len(tiles)]
    place = dict(cells=list(tiles) + [0x291] * len(tiles), tilesets=['primary/general', 'secondary/seafoam_islands'])
    letters, found = wall_kinds.bouldered(place, cells, ['r' * len(tiles), ' ' * len(tiles)])
    assert found == [[x, 0, 1, 1] for x in range(len(tiles))]
    assert letters[0] == 'w' * len(tiles)


def test_a_cave_s_rock_piles_of_mt_ember_and_navel_rock_are_boulders():
    """Ruby Path's and Navel Rock's loose rocks stood as a block of wall (R15)."""
    assert {("secondary/mt_ember", m) for m in (0x282, 0x283, 0x29F, 0x2A7)} | {("secondary/navel_rock", 0x317)} <= wall_kinds.STONES


def test_the_nine_tiles_of_birth_island_s_tree_are_tree_and_none_is_a_stone():
    """BUG-5e1a7c48: FireRed's one tree at the tip is nine tiles; a corner was named a boulder."""
    tree = [[0x35B, 0x35C, 0x35D], [0x360, 0x361, 0x362], [0x363, 0x364, 0x365]]
    rows = [[0x12B] * 5] + [[0x12B] + r + [0x12B] for r in tree] + [[0x12B] * 5]
    cells = [''.join('#' if 0 < x < 4 and 0 < z < 4 else '~' for x in range(5)) for z in range(5)]
    place = dict(id='made_tree', tilesets=['primary/general', 'secondary/sevii_islands_67'], tiles=['.....'] * 5,
                 cells=[(0x400 if 0 < x < 4 and 0 < z < 4 else 0x1000) | m for z, row in enumerate(rows) for x, m in enumerate(row)],
                 behaviors=[0] * 25, terrains=[0 if 0 < x < 4 and 0 < z < 4 else 2 for z in range(5) for x in range(5)])
    walls = wall_kinds.of(place, cells)
    assert [walls[z][1:4] for z in (1, 2, 3)] == ['ttt', 'ttt', 'ttt']
    assert wall_kinds.bouldered(place, cells, walls) == (walls, [])


def test_the_ice_rock_with_the_pillar_under_it_is_a_boulder_in_seafoam_s_tiles():
    """BUG-5e1a7c4b, Icefall 1F (5,8): tile 0x29F, a rock with the pillar's white tip below it, was in no list: no boulder stood there."""
    assert ('secondary/seafoam_islands', 0x29F) in wall_kinds.STONES


def test_the_south_wall_tiles_are_marked():
    """BUG-5e1a7bc1: FireRed's south wall, its corners and its cut ends, told by the tile; a top and a walked cell are not."""
    place = rock_place(['.......', 'XXXXXXX'], {(0, 1): 0x35B, (1, 1): 0x35C, (2, 1): 0x335, (3, 1): 0x79, (4, 1): 0x7A, (5, 1): 0x71})
    place['tilesets'] = ['primary/general', 'secondary/sevii_islands_123']
    assert wall_kinds.face_rows(place, ['.......', '#######']) == ['       ', 'UUUUU  ']


def test_fire_red_s_rim_rock_over_water_is_marked():
    """0x10F and its two cut corners, shut; a south wall's tile and an open cell are none (BUG-5e1a7c25, rule R)."""
    place = dict(tilesets=['primary/general', 'secondary/sevii_islands_45'], stone_metatiles=[0x10F, 0x117, 0x11F, 0x079],
                 cells=[0x117 | 0x400, 0x10F | 0x400, 0x11F | 0x400, 0x079 | 0x400, 0x10F])
    assert wall_kinds.rim_rows(place, ['####.']) == ['RRR  ']

