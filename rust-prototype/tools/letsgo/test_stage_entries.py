"""A stage's entry point run to its end on a made-up folder. A test that calls one of its functions alone leaves the lines
between the calls unread, and a name removed from one of them stops every player's Setup (import_letsgo_kit.main, 2.1.4)."""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(HERE)
sys.path.insert(0, TOOLS)


def script(name):
    spec = importlib.util.spec_from_file_location('entry_' + name, os.path.join(TOOLS, name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def packed(data):
    """`data` as a GBA LZ77 block of plain bytes."""
    return b'\x10' + len(data).to_bytes(3, 'little') + b''.join(b'\x00' + data[i:i + 8] for i in range(0, len(data), 8))


class Rom:
    """A made-up file and the lines of its symbol table: each block put at the next free place."""

    def __init__(self):
        self.bytes, self.lines = bytearray(0x100), []

    def put(self, data, name=None):
        self.bytes += bytes(-len(self.bytes) % 4)
        at = len(self.bytes)
        self.bytes += data
        if name:
            self.lines.append('%08x\tg\t0\t%s' % (at + 0x08000000, name))
        return at


def folder(root, rom, symbols_name):
    (root / 'rom').mkdir(parents=True)
    (root / 'rom' / 'firered_usa.gba').write_bytes(bytes(rom.bytes))
    (root / 'data' / 'symbols').mkdir(parents=True)
    (root / 'data' / 'symbols' / symbols_name).write_text('\n'.join(rom.lines) + '\n')


def listing(top):
    return sorted(os.path.relpath(os.path.join(d, f), top).replace('\\', '/') for d, _, files in os.walk(top) for f in files)


def made_data(root, name):
    """Where a made-up data file of the made-up tree is written (the tree's own are never touched)."""
    return root / 'data' / (name + '.json')


def test_the_item_pictures_stage_runs_to_its_end(tmp_path, monkeypatch):
    ii = script('import_item_icons')
    rom = Rom()
    picture = rom.put(packed(bytes(9 * 32)))
    palette = rom.put(packed(bytes(32)))
    pair = struct.pack('<II', picture + 0x08000000, palette + 0x08000000)
    rom.put(pair * 2, 'sItemIconTable')
    rom.put(bytes(32), 'sKantoTrainerCardBadges_Pal')
    rom.put(packed(bytes(32 * 32)), 'sKantoTrainerCardBadges_Gfx')
    folder(tmp_path, rom, 'made.tsv')
    made_data(tmp_path, 'core').write_text(json.dumps({'items': {'0': {'itemId': 'ITEM_NONE'}, '1': {'itemId': 'ITEM_POTION'}}}))
    monkeypatch.setattr(ii, 'ROOT', tmp_path)
    monkeypatch.setattr(ii.game_data, 'data_file', lambda name, root: str(tmp_path / 'data' / name))
    monkeypatch.setattr(ii, 'REVISIONS', {hashlib.sha1(bytes(rom.bytes)).hexdigest(): 'made.tsv'})
    ii.main()
    assert listing(tmp_path / 'assets') == sorted(['items/icons/icons.json', 'items/icons/potion.png'] + ['items/badges/%d.png' % n for n in range(1, 9)])


MAILS = ('orange', 'harbor', 'glitter', 'mech', 'wood', 'wave', 'bead', 'shadow', 'tropic', 'dream', 'fab', 'retro')


def test_the_battle_pictures_stage_runs_to_its_end(tmp_path, monkeypatch):
    """The stage's own body (its symbols, the mail cards it draws itself, its record file) on a made-up file; the readers of
    the game's tables it calls are tested on their own and stand in here."""
    iba = script('import_battle_art')
    rom = Rom()
    for mail in MAILS:
        rom.put(bytes(32), 'gFile_graphics_mail_%s_palette_pal' % mail)
        rom.put(packed(bytes(64)), 'gFile_graphics_mail_%s_tiles_sheet' % mail)
        rom.put(packed(bytes(1280)), 'gFile_graphics_mail_%s_map_tilemap' % mail)
    for name in ('gGhostFrontPic', 'gGhostPalette', 'gMonFrontPic_Egg', 'gMonPalette_Egg'):
        rom.put(bytes(4), name)
    folder(tmp_path, rom, 'firered.tsv')
    made_data(tmp_path, 'core').write_text(json.dumps({'ids': {}}))
    real = hashlib.sha1
    class Usa:      # (the stage takes the two known files alone: this one is named as the first of them)
        def __init__(self, data):
            self.data = data

        def hexdigest(self):
            return '41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc' if self.data == bytes(rom.bytes) else real(self.data).hexdigest()

    monkeypatch.setattr(iba, 'ROOT', tmp_path)
    monkeypatch.setattr(iba.game_data, 'data_file', lambda name, root: str(tmp_path / 'data' / name))
    monkeypatch.setattr(iba.hashlib, 'sha1', Usa)
    for name in ('species_art_pooled', 'forms_art'):
        monkeypatch.setattr(iba, name, lambda *a: [])
    for name in ('kinds_of', 'forms_of', 'town_map_symbols'):
        monkeypatch.setattr(iba, name, lambda *a: {})
    for name in ('picture', 'egg_card_icon', 'egg_icon', 'town_map_art', 'pokedex_area_art', 'weather_fog_art', 'diploma_art'):
        monkeypatch.setattr(iba, name, lambda *a: {})
    monkeypatch.setattr(iba, 'slot_machine_art', lambda *a: {'symbols': {}})
    iba.main()
    assert listing(tmp_path / 'assets') == sorted(['battle/mail_%s.png' % m for m in MAILS] + ['battle/slot_machine.json'])
    record = json.loads((tmp_path / 'data' / 'rom-check-battle-art.json').read_text())
    assert [m['name'] for m in record['mails']] == ['mail_' + m for m in MAILS]


def test_the_move_effects_stage_runs_to_its_end_on_an_empty_game(tmp_path):
    """Its main path is no function: the script is run as Setup runs it."""
    for part in ('sequence', 'particle'):
        (tmp_path / 'romfs' / 'bin' / 'battle' / 'waza' / part).mkdir(parents=True)
    done = subprocess.run([sys.executable, os.path.join(HERE, 'import_letsgo_effects.py'), str(tmp_path / 'romfs'), str(tmp_path / 'out')],
                          capture_output=True, text=True)
    assert done.returncode == 0, done.stderr
    assert 'letsgo_effects: 0 moves, 0 pictures, 0 models' in done.stdout
    assert listing(tmp_path / 'out') == ['effects.json']


# The GBA's sound renderer as the music stage calls it: a song of 1100 frames a pass at 100 frames a second.
RENDERER = '''
FMT_MP2K, MP2K_SAMPLE_RATE = 1, 100
def extract_songs(rom, numbers, table):
    return b'song', FMT_MP2K
class Mp2kRenderer:
    def __init__(self, pak, song, loop_count, fade_ms):
        self.left, self.ended = 1100 * (loop_count or 1), False
    def render(self, frames):
        given = min(frames, self.left)
        self.left -= given
        self.ended = given < frames
        return (1000).to_bytes(2, 'little') * 2 * given
    def close(self):
        pass
'''


def test_the_music_stage_runs_to_its_end(tmp_path, monkeypatch):
    """The script has no function to call: a copy of it runs in a made-up folder, with a made-up renderer and file."""
    import runpy
    import shutil
    import types
    (tmp_path / 'tools').mkdir()
    shutil.copy2(os.path.join(TOOLS, 'import_music.py'), tmp_path / 'tools')
    native = tmp_path / 'reference' / 'gba-audio-tools' / 'src' / 'gba_audio'
    native.mkdir(parents=True)
    (native / '__init__.py').write_text('')
    (native / 'native.py').write_text(RENDERER)
    (native / '_native-local.pyd').write_bytes(b'')
    (native / '_native-local.pyd.patch').write_text('made')
    revision = '45e84ba8a5a47b22e56dac7e4e87b1ac605bcb19'
    (tmp_path / 'reference' / 'gba-audio-tools' / 'REVISION').write_text(revision)
    import music_patch
    named = {'mus_pallet': 300, 'mus_route1': 291, 'mus_vs_wild': 298, 'mus_vs_trainer': 297, 'mus_victory_wild': 311,
             'mus_victory_trainer': 310, 'mus_caught': 322, 'mus_new_game_instruct': 323, 'mus_new_game_intro': 324, 'mus_new_game_exit': 325}
    rom = Rom()
    table = rom.put(bytes(8 * 400), 'gSongTable')
    for number, (name, song) in enumerate(sorted(named.items())):
        struct.pack_into('<I', rom.bytes, table + 8 * song, 0x08000001 + number)
        rom.lines.append('%08x\tg\t0\t%s' % (0x08000001 + number, name))
    folder(tmp_path, rom, 'firered.tsv')
    real = hashlib.sha1

    class Usa:
        def __init__(self, data):
            self.data = data

        def hexdigest(self):
            return '41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc' if self.data == bytes(rom.bytes) else real(self.data).hexdigest()

    monkeypatch.setattr(hashlib, 'sha1', Usa)
    monkeypatch.setattr(music_patch, 'patch_id', lambda: 'made')
    monkeypatch.setattr(music_patch, 'with_gain', lambda pcm: pcm)
    for name in ('gba_audio', 'gba_audio.native'):
        monkeypatch.delitem(sys.modules, name, raising=False)
    monkeypatch.setattr(sys, 'path', list(sys.path))
    runpy.run_path(str(tmp_path / 'tools' / 'import_music.py'), run_name='__main__')
    sys.modules.pop('gba_audio.native', None)
    sys.modules.pop('gba_audio', None)
    record = json.loads((tmp_path / 'data' / 'rom-check-music.json').read_text())
    waves = [f for f in listing(tmp_path / 'assets') if f.endswith('.wav')]
    assert waves == sorted('music/%s.wav' % name for name in record['songs']) and len(waves) == 66
    assert 'music/pallet.loop.json' in listing(tmp_path / 'assets')
