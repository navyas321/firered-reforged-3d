"""Let's Go's placed helpers: the Chansey beside a Center's nurse is read from the placement, stands on a shut cell and is made as a piece."""
import json
import struct

from world import make_zone, spots
import made_helpers


def person(x, z, who=None, yaw=0.0):
    return {'at': (x, 0.0, z), 'yaw': yaw, 'scale': (1, 1, 1), 'strings': [], 'size': None, 'turn': 0.0, 'mark': None, 'who': who}


def test_a_center_s_chansey_is_a_helper_and_the_people_keep_their_ids():
    lists = {1: [person(250, 150), person(350, 150, spots.CHANSEY, 90.0), person(150, 250)], 24: [person(250, 350)]}
    made = [s for s in spots.spots('pc', lists, (0.0, 0.0), 5, 5) if s['kind'] != 'heal']
    assert [(s['id'], s['kind'], s['cell']) for s in made] == [('pc:person:0', 'person', [2, 1]), ('pc:helper:1', 'helper', [3, 1]),
                                                             ('pc:person:2', 'person', [1, 2])]
    assert made[1]['at'] == [3.5, 0.0, 1.5] and made[1]['model'] == 'pm0113_00' and made[1]['turn'] == 90.0 and 'facing' not in made[1]


def test_away_from_a_center_the_row_stays_a_person():
    made = spots.spots('zoo', {1: [person(250, 150, spots.CHANSEY)]}, (0.0, 0.0), 5, 5)
    assert [s['kind'] for s in made] == ['person']


def test_a_helper_s_cell_is_shut():
    cells = ['...', '.#.', '...']
    assert spots.shut_under(cells, [{'kind': 'helper', 'cell': [2, 0]}, {'kind': 'person', 'cell': [0, 0]}]) == ['..#', '.#.', '...']


def skinned_glb():
    """One point (100, 0, 0) on one joint of scale 0.01 whose wait begins a unit up, a picture inside the file."""
    binary = struct.pack('<3f', 100, 0, 0) + struct.pack('<4B', 0, 0, 0, 0) + struct.pack('<4f', 1, 0, 0, 0) \
        + struct.pack('<16f', 100, 0, 0, 0, 0, 100, 0, 0, 0, 0, 100, 0, 0, 0, 0, 1) + struct.pack('<6f', 0, 1, 0, 0, 2, 0)
    views, at = [], 0
    for length in (12, 4, 16, 64, 24):
        views.append({'buffer': 0, 'byteOffset': at, 'byteLength': length})
        at += length
    accessors = [{'bufferView': i, 'componentType': c, 'count': n, 'type': t} for i, (c, n, t) in
                 enumerate([(5126, 1, 'VEC3'), (5121, 1, 'VEC4'), (5126, 1, 'VEC4'), (5126, 1, 'MAT4'), (5126, 2, 'VEC3')])]
    j = json.dumps({'asset': {'version': '2.0'}, 'scenes': [{'nodes': [0, 1]}], 'nodes': [{'mesh': 0, 'skin': 0}, {'scale': [0.01] * 3}],
                    'meshes': [{'primitives': [{'attributes': {'POSITION': 0, 'JOINTS_0': 1, 'WEIGHTS_0': 2}}]}],
                    'skins': [{'joints': [1], 'inverseBindMatrices': 3}],
                    'animations': [{'name': 'Idle', 'samplers': [{'input': 0, 'output': 4}],
                                    'channels': [{'sampler': 0, 'target': {'node': 1, 'path': 'translation'}}]}],
                    'images': [{'bufferView': 0, 'mimeType': 'image/png'}], 'bufferViews': views, 'accessors': accessors,
                    'buffers': [{'byteLength': len(binary)}]}).encode()
    j += b' ' * (-len(j) % 4)
    return b'glTF' + struct.pack('<II', 2, 28 + len(j) + len(binary)) + struct.pack('<I', len(j)) + b'JSON' + j \
        + struct.pack('<I', len(binary)) + b'BIN\x00' + binary


def read(data):
    n = struct.unpack_from('<I', data, 12)[0]
    return json.loads(data[20:20 + n]), data[28 + n:]


def test_a_skinned_model_is_made_still_as_its_wait_begins():
    j, binary = read(made_helpers.still(skinned_glb()))
    assert struct.unpack_from('<3f', binary, 0) == (100.0, 1.0, 0.0)
    assert 'skins' not in j and 'animations' not in j and j['nodes'][0] == {'mesh': 0} and j['scenes'] == [{'nodes': [0]}]
    assert j['meshes'][0]['primitives'][0]['attributes'] == {'POSITION': 0} and j['accessors'][0]['max'] == [100.0, 1.0, 0.0]


def test_a_helper_s_model_is_the_game_s_own_of_that_pokemon(tmp_path, monkeypatch):
    romfs, world, work = tmp_path / 'romfs', tmp_path / 'world', tmp_path / 'work'
    (romfs / 'bin' / 'archive' / 'pokemon').mkdir(parents=True)
    (romfs / 'bin' / 'archive' / 'pokemon' / 'pm0113_00.gfpak').write_bytes(b'')
    work.mkdir()
    asked = {}

    def convert(pack, out, **how):
        asked.update(how, pack=pack)
        asked["new"] = not __import__("os").path.exists(how["texdir"])      # the real convert exports the pictures only into a folder that is not there yet
        open(out, 'wb').write(skinned_glb())
    monkeypatch.setattr(make_zone.gfpak, 'read', lambda path: [])
    monkeypatch.setattr(make_zone.import_letsgo_pokemon, 'clips_for', lambda pack, files=None: {'Idle': 'wait', 'Walk': 'walk'})
    monkeypatch.setattr(make_zone.char2glb, 'convert', convert)
    pieces = make_zone.Pieces(str(romfs), str(world), str(work))
    uri, pictures, missing = pieces.piece('pm0113_00', opens=True)
    assert uri.startswith('pieces/') and (world / uri).read_bytes() == made_helpers.still(skinned_glb())
    assert pictures == [] and missing == [] and asked['clips'] == {'Idle': 'wait'}
    assert asked['size_rule'] is make_zone.import_letsgo_pokemon.drawn_height
    assert asked['new'], 'a folder made ahead stays empty: six maps stopped on a missing eye picture'


def test_the_world_stage_makes_a_zone_with_a_placed_pokemon_to_its_end(tmp_path, monkeypatch):
    """A Center's Chansey: the maker handed the game's import a picture folder it had made already, the export left it empty, and the map stopped
    on the eye picture (six maps of the whole world)."""
    import os

    import bntx
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'archive' / 'pokemon').mkdir(parents=True)
    (romfs / 'bin' / 'archive' / 'pokemon' / 'pm0113_00.gfpak').write_bytes(b'')
    (world / 'zones').mkdir(parents=True)
    (tmp_path / 'work').mkdir()
    spot = dict(id='z:helper:1', kind='helper', cell=[2, 2], at=[2.5, 0.0, 2.5], model='pm0113_00', turn=0)
    (world / 'zones' / 'z.json').write_text(json.dumps(dict(zone='z', origin=[0, 0], width=6, height=6, source=dict(pack='made/up'), spots=[spot])))
    pictures = tmp_path / 'tex'
    pictures.mkdir()
    empty = dict(textures=[], materials=[], groups=[], bones=[], meshes=[])
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (empty, [], str(pictures)))
    monkeypatch.setattr(make_zone.gfpak, 'read', lambda path: [('eye.bntx', b'BNTX')])
    monkeypatch.setattr(make_zone.import_letsgo_pokemon, 'clips_for', lambda pack, files=None: {'Idle': 'wait'})
    # the reader of one picture file alone is made up; the once-only export into a folder is the real one
    monkeypatch.setattr(bntx, 'export', lambda data, out: (os.makedirs(out, exist_ok=True), open(os.path.join(out, 'eye_col.png'), 'wb').close()))

    def convert(pack, out, texdir=None, files=None, **how):
        bntx.export_once([d for _, d in files], texdir)
        open(os.path.join(texdir, 'eye_col.png'), 'rb').close()      # as the eye's two pictures are laid into one
        open(out, 'wb').write(skinned_glb())
    monkeypatch.setattr(make_zone.char2glb, 'convert', convert)
    said = []
    assert make_zone.make_world(str(romfs), str(world), str(tmp_path / 'work'), log=said.append) == ['z'], said
    rows = json.loads((world / 'models' / 'z.json').read_text())['pieces']
    assert any(p['model'].startswith('pieces/') for p in rows), (rows, said)
