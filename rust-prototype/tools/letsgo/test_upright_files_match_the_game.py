"""PICTURES-FROM-THE-BOTTOM-1221: the game turns the picture of every Let's Go field model it did not find written upright (letsgo_material.rs
`picture_turn`). It finds them by three things: name endings, and the `source` of kit.json / rooms.json rows and the `letsgo_pack` of slice-models.json rows.
These tests pin that list to the importer, so a writer that lays V from the top for a file the game would turn fails here, not in a picture.
usage: python -m pytest test_upright_files_match_the_game.py
"""
import ast
import glob
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.join(HERE, '..', '..', 'src', 'letsgo_material.rs')
# A writer that turns V (or lays it from the top) and the callees that do it.
TURNING = ('whole_model', 'write_skirt')


def _rust():
    return open(RUST, encoding='utf-8').read()


def _endings():
    m = re.search(r'UPRIGHT_ENDINGS: \[&str; \d+\] = \[([^\]]*)\]', _rust())
    assert m, 'letsgo_material.rs lost UPRIGHT_ENDINGS'
    return re.findall(r'"([^"]+)"', m.group(1))


def _callers():
    """{file: [callee, ...]}: every importer file (not a test) that calls whole_model or write_skirt."""
    out = {}
    for path in sorted(glob.glob(os.path.join(HERE, '*.py'))):
        name = os.path.basename(path)
        if name.startswith('test_'):
            continue
        tree = ast.parse(open(path, encoding='utf-8').read())
        for node in ast.walk(tree):
            if isinstance(node, ast.Call):
                f = node.func
                callee = f.attr if isinstance(f, ast.Attribute) else getattr(f, 'id', None)
                if callee in TURNING:
                    out.setdefault(name, []).append(callee)
    return out


def test_the_game_names_three_endings_and_three_lists():
    assert sorted(_endings()) == ['_border.glb', '_doors.glb', '_skirt.glb']
    rust = _rust()
    for key in ('letsgo/kit/kit.json', 'letsgo/rooms/rooms.json', 'models/slice-models.json', 'buildmodel/', 'buildmodel.gfpak'):
        assert key in rust, key


def test_every_writer_that_turns_is_one_the_game_leaves():
    callers = _callers()
    assert callers, 'no caller of whole_model or write_skirt found: the scan is broken'
    endings = _endings()
    for name, callees in callers.items():
        src = open(os.path.join(HERE, name), encoding='utf-8').read()
        names_ending = any(e in src for e in endings) or (name == 'riser_skirt.py' and "_skirt.glb" in src)
        # a kit row (kit.json, source buildmodel/...) or a THINGS model (letsgo_pack buildmodel.gfpak)
        names_list = 'buildmodel/' in src or 'buildmodel.gfpak' in src
        if 'write_skirt' in callees:
            assert names_ending, f'{name} writes a skirt-like file the game does not know: add its name ending to UPRIGHT_ENDINGS'
        if 'whole_model' in callees:
            assert names_ending or names_list, f'{name} turns a whole model into a file the game would turn again'


def test_an_ending_no_writer_lays_any_more_stays_in_the_games_list():
    """held-stack-2: riser_skirt.apply faces every border (no `<map>_border.glb` is written now), but a player's install of 1.3.0 has such files until its update makes
    the maps again: the game keeps turning them. An ending with no writer is allowed; only a writer with no ending is a fault."""
    assert '_border.glb' in _endings()
    writers = ' '.join(open(os.path.join(HERE, n), encoding='utf-8').read() for n in _callers())
    assert '_border.glb' not in writers.replace("'_border.glb' in ", '')


def test_write_piece_turns_only_a_kit_pack_piece():
    src = open(os.path.join(HERE, 'import_letsgo_rooms.py'), encoding='utf-8').read()
    assert 'v_from_bottom=mdl.folder == KIT' in src.replace('\r\n', '\n')
    assert src.count('v_from_bottom=') == src.count('v_from_bottom=mdl.folder == KIT') + len(re.findall(r'def piece_from_tris[^\n]*v_from_bottom=', src)), 'a second turning caller'


def test_gf2glb_convert_is_never_asked_to_flip():
    for path in glob.glob(os.path.join(HERE, '*.py')):
        name = os.path.basename(path)
        if name.startswith('test_') or name == 'gf2glb.py':
            continue
        tree = ast.parse(open(path, encoding='utf-8').read())
        for node in ast.walk(tree):
            if isinstance(node, ast.Call):
                for kw in node.keywords:
                    if kw.arg == 'flipv':
                        assert isinstance(kw.value, ast.Constant) and kw.value.value is False, f'{name}:{node.lineno} flips V in gf2glb.convert'
