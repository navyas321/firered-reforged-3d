import json
import os

import import_letsgo_battle as battle


def test_an_arena_is_made_again_only_when_its_pack_or_its_code_changed(tmp_path, monkeypatch):
    """Setup's arenas stage made every arena again for one row that touched a cave's ring (6.9 minutes on an update)."""
    romfs, out = tmp_path / 'romfs', tmp_path / 'out'
    packs = romfs / 'bin' / 'archive' / 'background'
    packs.mkdir(parents=True)
    names = ['btl_N_grass', 'btl_N_cave', 'btl_F_cave']
    for name in names:
        (packs / (name + '.gfpak')).write_bytes(name.encode())
    monkeypatch.setattr(battle, 'STAGES', {'btl_N_grass': [], 'btl_N_cave': []})
    monkeypatch.setattr(battle, 'FAR', {})
    monkeypatch.setattr(battle.arenas, 'read', lambda romfs: {})
    monkeypatch.setattr(battle.battle_waiting, 'write', lambda *a: None)
    made = []
    def convert(romfs, name, dst):
        made.append(name)
        with open(dst, 'w') as f:
            f.write(name)
        return dict(triangles=len(name))
    monkeypatch.setattr(battle, 'convert_stage', convert)
    def run():
        made.clear()
        battle.main(str(romfs), str(out))
        with open(out / 'battle' / 'battle.json') as f:
            return sorted(made), json.load(f)
    first, manifest = run()
    assert first == sorted(names)
    assert run() == ([], manifest), 'nothing changed: nothing made, the same list'
    (packs / 'btl_N_cave.gfpak').write_bytes(b'new')
    assert run()[0] == ['btl_N_cave']
    (out / 'battle' / 'btl_N_grass.glb').write_text('torn')
    assert run()[0] == ['btl_N_grass']
    real = battle.key_of
    monkeypatch.setattr(battle, 'CODE', battle.CODE[:-1])
    assert run()[0] == sorted(names), 'a change of the shared code makes all again'
    assert real(str(romfs), 'btl_F_cave') == battle.key_of(str(romfs), 'btl_F_cave')
