"""Let's Go's arenas: the table that says which arena each ground kind fights in, on made-up files."""
import json
import os
import struct

import arenas


class Table(dict):
    pass


class Ints(list):
    pass


def build(root):
    """The bytes of a made-up flat table: Table (field -> value), a list of Tables, Ints, str, int (4 bytes)."""
    out, owed = bytearray(4), [(0, root)]
    while owed:
        at, value = owed.pop(0)
        while len(out) % 4:
            out.append(0)
        if isinstance(value, Table):
            fields = 1 + max(value, default=-1)
            vt = len(out)
            out += struct.pack('<HH', 4 + 2 * fields, 4 + 4 * len(value))
            out += b''.join(struct.pack('<H', 4 + 4 * sorted(value).index(k) if k in value else 0) for k in range(fields))
            while len(out) % 4:
                out.append(0)
            here = len(out)
            out += struct.pack('<i', here - vt)
            for k in sorted(value):
                if isinstance(value[k], int):
                    out += struct.pack('<I', value[k])
                else:
                    owed.append((len(out), value[k]))
                    out += bytes(4)
        else:
            here = len(out)
            if isinstance(value, str):
                out += struct.pack('<I', len(value)) + value.encode() + b'\0'
            elif isinstance(value, Ints):
                out += struct.pack('<I', len(value)) + b''.join(struct.pack('<I', i) for i in value)
            else:
                out += struct.pack('<I', len(value))
                for item in value:
                    owed.append((len(out), item))
                    out += bytes(4)
        struct.pack_into('<I', out, at, here - at)
    return bytes(out)


def background(rows):
    """A background table of `rows` [(code, arena)]: a tree of nodes over a list of typed values."""
    nodes, values = [Table({1: Ints([1])}), Table({1: Ints()})], []

    def leaf(kind, value):
        values.append(Table({0: kind, 1: Table({0: value})}))
        nodes.append(Table({2: len(values) - 1}))
        return len(nodes) - 1
    for code, name in rows:
        kids = Ints([leaf(4, code), leaf(1, 0), leaf(3, 'data:/bin/archive/background/%s.gfpak' % name)])
        nodes.append(Table({1: kids}))
        nodes[1][1].append(len(nodes) - 1)
    return build(Table({0: nodes, 1: values}))


def ground(rows):
    """A ground attribute table of `rows` [(kind name, arena code)]."""
    return build(Table({0: [Table({0: Table({0: 7, 3: kind, 4: code})}) for kind, code in rows]}))


def test_each_ground_kind_names_its_arena_and_the_first_row_of_a_name_stands():
    names = arenas.arena_names(background([(11, 'btl_N_cave'), (22, 'btl_N_grass'), (33, 'btl_N_pondI')]))
    assert names == {11: 'btl_N_cave', 22: 'btl_N_grass', 33: 'btl_N_pondI'}
    table = arenas.ground_table(ground([('col_cave', 11), ('dirt', 22), ('col_pool', 22), ('col_pool', 33), ('col_odd', 99)]), names)
    # a second row of a name has no name of its own in the files: the pool's second is the ice pool's (Seafoam's, col_poolice)
    assert table == {'cave': 'btl_N_cave', 'pool': 'btl_N_grass', 'poolice': 'btl_N_pondI'}


TABLE = {k: 'btl_N_' + k for k in ('grass', 'sand', 'sea', 'pool', 'cave', 'woodenfloor', 'floortile', 'woods', 'rocket', 'ruins', 'ice', 'colosseum')}


def zone(tmp_path, name, **held):
    os.makedirs(os.path.join(str(tmp_path), 'zones'), exist_ok=True)
    with open(os.path.join(str(tmp_path), 'zones', name + '.json'), 'w', encoding='utf-8') as f:
        json.dump(held, f)


def read(tmp_path, name):
    with open(os.path.join(str(tmp_path), 'zones', name + '.json'), encoding='utf-8') as f:
        return json.load(f)


def test_a_let_s_go_zone_names_the_arena_of_each_of_its_floors_and_of_its_water(tmp_path):
    zone(tmp_path, 'road', kind='route', source={'pack': 'a/b'}, floor_kinds={'a': 'sand', 'b': 'grass'}, floor=['abb'], cells=['..~'])
    zone(tmp_path, 'hole', kind='cave', source={'pack': 'a/c'}, floor_kinds={'a': 'odd'}, floor=['a'], cells=['.'])
    zone(tmp_path, 'foam', kind='cave', source={'pack': 'a/d'}, floor_kinds={'a': 'cave'}, floor=['a'], cells=['.'], water_kind='poolice')
    arenas.name_zones(str(tmp_path), dict(TABLE, poolice='btl_N_pondI'))
    assert read(tmp_path, 'foam')['arenas']['~'] == 'btl_N_pondI'
    road = read(tmp_path, 'road')
    assert road['arenas'] == {'sand': 'btl_N_sand', 'grass': 'btl_N_grass', '~': 'btl_N_sea'} and road['arena'] == 'btl_N_sand'
    hole = read(tmp_path, 'hole')      # a floor the table does not name: the zone's kind says
    assert hole['arena'] == 'btl_N_cave' and hole['arenas'] == {'~': 'btl_N_pool'}


def test_an_added_place_fights_where_let_s_go_would_put_its_kind_of_firered_place(tmp_path):
    for name, kind in (('one_island', 'town'), ('mt_ember_summit', 'cave'), ('four_island_icefall_cave_back', 'cave'),
                       ('five_island_rocket_warehouse', 'room'), ('seven_island_tanoby_ruins', 'room'), ('trainer_tower_1f', 'room'),
                       ('two_island_house', 'room'), ('three_island_berry_forest', 'wood')):
        zone(tmp_path, name, kind=kind, floor_kinds={'f': 'a_piece'}, floor=['f'], cells=['.'])
    arenas.name_zones(str(tmp_path), TABLE)
    got = {os.path.splitext(n)[0]: read(tmp_path, os.path.splitext(n)[0]) for n in os.listdir(str(tmp_path / 'zones'))}
    assert {n: z['arena'].replace('btl_N_', '') for n, z in got.items()} == {
        'one_island': 'grass', 'mt_ember_summit': 'cave', 'four_island_icefall_cave_back': 'ice', 'five_island_rocket_warehouse': 'rocket',
        'seven_island_tanoby_ruins': 'ruins', 'trainer_tower_1f': 'colosseum', 'two_island_house': 'woodenfloor',
        'three_island_berry_forest': 'woods'}
    assert got['one_island']['arenas'] == {'a_piece': 'btl_N_grass', '~': 'btl_N_sea'}


def test_every_arena_the_ground_names_is_made_and_one_that_cannot_be_does_not_stop_the_rest(tmp_path, monkeypatch):
    import import_letsgo_battle as battle
    monkeypatch.setattr(arenas, 'read', lambda romfs: {'cave': 'btl_N_cave', 'deck': 'btl_N_deck', 'grass': 'btl_N_grass'})

    def convert(romfs, name, dst):
        if name == 'btl_N_deck':
            raise ValueError('no model')
        open(dst, 'wb').close()
        return {}
    monkeypatch.setattr(battle, 'convert_stage', convert)
    battle.main('romfs', str(tmp_path))
    with open(tmp_path / 'battle' / 'battle.json', encoding='utf-8') as f:
        made = json.load(f)
    assert sorted(made) == sorted(set(battle.STAGES) | {'btl_N_cave'})
    assert made['btl_N_cave']['maps'] == [] and made['btl_N_grass']['maps'] == battle.STAGES['btl_N_grass']


def test_the_world_stage_writes_the_arenas_into_every_zone_it_read_and_added(tmp_path, monkeypatch):
    import import_letsgo_world as stage
    out = tmp_path / 'assets' / 'letsgo'
    out.mkdir(parents=True)
    (tmp_path / 'data').mkdir()
    for name in ('world.json', 'field.json'):
        (tmp_path / 'data' / name).write_text('{}')
    monkeypatch.setattr(arenas, 'read', lambda romfs: TABLE)

    def added(world, data, say):
        zone(world, 'one_island', kind='town', floor_kinds={'f': 'a_piece'}, floor=['f'], cells=['.'])
    steps = (lambda *a: None, lambda world, data: 'laid', added, lambda *a: None, lambda *a, **k: [])
    stage.make('romfs', str(out), say=lambda line: None, steps=steps)
    assert read(out / 'world', 'one_island')['arena'] == 'btl_N_grass'


def test_a_safe_floor_fights_where_its_own_kind_does_and_sea_water_in_a_room_is_the_sea(tmp_path):
    import world.read as reader
    zone(tmp_path, 'gym', kind='room', source={'room': 'a/b'}, floor_kinds={'a': 'cave_safe', 'b': 'woodenfloor'}, floor=['abb'], cells=['...'],
         water_kind=reader.water_of([('col_sea', None), ('col_wall', None)]))
    arenas.name_zones(str(tmp_path), TABLE)
    got = read(tmp_path, 'gym')['arenas']
    assert got['cave_safe'] == 'btl_N_cave' and got['~'] == 'btl_N_sea'
    assert reader.water_of([('col_sea', None), ('col_poolice', None)]) == 'poolice' and reader.water_of([('col_grass', None)]) is None


def test_a_cave_under_the_open_sky_is_fought_in_the_cave_arena(tmp_path):
    # (D-2338: the table's col_ground, btl_N_mountain, is a meadow with firs, and Let's Go fights its own MOLTRES in the cave)
    zone(tmp_path, 'navel_rock_summit', kind='cave', sky=True, floor_kinds={'f': 'a_piece'}, floor=['f'], cells=['.'])
    zone(tmp_path, 'navel_rock_1f', kind='cave', sky=False, floor_kinds={'f': 'a_piece'}, floor=['f'], cells=['.'])
    arenas.name_zones(str(tmp_path), dict(TABLE, ground='btl_N_mountain'))
    assert read(tmp_path, 'navel_rock_summit')['arena'] == 'btl_N_cave' and read(tmp_path, 'navel_rock_1f')['arena'] == 'btl_N_cave'


def test_the_grass_arena_stands_in_the_ring_that_holds_the_firs_and_rocky_hills(tmp_path, monkeypatch):
    """Let's Go's picture of Route 22's battle: firs and rocky hills behind the grass arena. The ring of the arena's own name has neither."""
    import json
    import import_letsgo_battle as battle
    (tmp_path / 'bin' / 'archive' / 'background').mkdir(parents=True)
    for ring in ('btl_F_grass', 'btl_F_mountain', 'btl_F_cave'):
        (tmp_path / 'bin' / 'archive' / 'background' / (ring + '.gfpak')).write_bytes(b'x')

    def made(romfs, name, dst):
        with open(dst, 'wb') as f:
            f.write(name.encode())
        return {}

    monkeypatch.setattr(battle, 'convert_stage', made)
    monkeypatch.setattr(battle.arenas, 'read', lambda romfs: {'grass': 'btl_N_grass', 'cave': 'btl_N_cave', 'mountain': 'btl_N_mountain'})
    monkeypatch.setattr(battle.battle_waiting, 'write', lambda *a: None)
    out = tmp_path / 'out'
    battle.main(str(tmp_path), str(out))
    manifest = json.loads((out / 'battle' / 'battle.json').read_text())
    assert manifest['btl_N_grass']['far'] == 'letsgo/battle/btl_F_mountain.glb'
    assert manifest['btl_N_cave']['far'] == 'letsgo/battle/btl_F_cave.glb', 'another arena keeps the ring of its name'
    assert (out / 'battle' / 'btl_F_mountain.glb').read_bytes() == b'btl_F_mountain'
