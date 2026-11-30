"""Import every Let's Go asset the 3D remake uses, from your own Let's Go RomFS, in the right order.

usage: python tools/letsgo/import_all.py <Let's Go RomFS root>

The RomFS root is the folder that contains bin/archive/ (field, pokemon, chara, background),
extracted from your own copy of Pokemon: Let's Go, Pikachu! or Eevee! (with its update applied).
Nothing is downloaded. Writes into rust-prototype/assets/:
  letsgo/            Pallet Town + Route 1 scenery, kit pieces, the rooms' pieces, battle arenas and sky
  models/            Red, every person and thing of the people table, the Pokemon, slice-models.json
Then copy those two folders into the assets/ folder next to the game exe (see README).

Order matters: the field importer unpacks the textures the kit importer reuses, the people importer
lists the kit's pieces, and the manifest assets/models/slice-models.json is seeded first. Needs Python 3.10+ with numpy, lz4, texture2ddecoder and Pillow.
"""
import json, os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
ASSETS = os.path.join(ROOT, 'assets')
MODELS = os.path.join(ASSETS, 'models')
# The player and the first five Pokemon; every other person and thing comes from the people table
# (people-models.json, BL-3109), added by import_letsgo_trainers.py.
SEED = [
    ('red', 1.75), ('bulbasaur', 0.7), ('charmander', 0.85), ('squirtle', 0.72),
    ('pidgey', 0.5), ('rattata', 0.45),
]


def heavy_lock():
    """The machine lock (LG-19, tools/pc_lock.py): an import is a heavy job, one at a time on this PC. Only in the
    developers' checkout, where tools/pc_lock.py exists and the repository root holds .git. Setup's own import runs
    from the importer folder Setup unpacks (make_payload.py copies named files and tools/letsgo/*.py only, so there is
    no pc_lock.py, and no .git): there this does nothing at all, and Setup's import is exactly what it was. A caller
    that already holds the slot (env FR3D_PC_LOCK_HELD names it) is not made to wait for itself (pc_lock.enter)."""
    import contextlib
    if not os.path.exists(os.path.join(os.path.dirname(ROOT), '.git')):
        return contextlib.nullcontext()
    tools = os.path.dirname(HERE)
    if not os.path.exists(os.path.join(tools, 'pc_lock.py')):
        return contextlib.nullcontext()
    sys.path.insert(0, tools)
    try:
        from pc_lock import pc_lock
    finally:
        sys.path.remove(tools)
    return pc_lock('heavy', 'import_all.py')


def seed_manifest():
    path = os.path.join(MODELS, 'slice-models.json')
    existing = []
    if os.path.exists(path):
        existing = json.load(open(path, encoding='utf-8'))
    have = {e['key'] for e in existing}
    for key, height in SEED:
        os.makedirs(os.path.join(MODELS, key), exist_ok=True)
        if key not in have:
            existing.append({'key': key, 'file': f'models/{key}/{key}.glb', 'height': height, 'clip_speed': [0, 0, 0]})
    tmp = path + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(existing, f, indent=2)
    os.replace(tmp, path)
    print('model manifest:', len(existing), 'keys')


def run(script, *args):
    print('==', script, *args, flush=True)
    subprocess.run([sys.executable, os.path.join(HERE, script), *args], cwd=ROOT, check=True)


def main(romfs):
    archive = os.path.join(romfs, 'bin', 'archive')
    missing = [d for d in ('field', 'pokemon', 'chara', 'background') if not os.path.isdir(os.path.join(archive, d))]
    if missing:
        raise SystemExit(f'{romfs} does not look like a Let\'s Go RomFS root (missing bin/archive/{missing})')
    os.makedirs(MODELS, exist_ok=True)
    seed_manifest()
    out = os.path.join(ASSETS, 'letsgo')
    run('import_letsgo_field.py', romfs, out)
    run('import_letsgo_kit.py', romfs, out)
    run('import_letsgo_rooms.py', romfs, out)
    run('import_letsgo_battle.py', romfs, out)
    run('import_letsgo_trainers.py', romfs)
    run('import_letsgo_pokemon.py', romfs)
    print('done: copy', out, 'and', MODELS, 'into the assets folder next to the game exe')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    with heavy_lock():
        main(sys.argv[1])
