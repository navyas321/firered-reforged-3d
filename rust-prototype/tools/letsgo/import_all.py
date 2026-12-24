"""Import every Let's Go asset the 3D remake uses, from your own Let's Go RomFS, in the right order.

usage: python tools/letsgo/import_all.py <Let's Go RomFS root> [--only stage.py,stage.py] [--preflight]

--preflight: only what the run would check in its first seconds (the RomFS folders, the stage names, each stage's script, the python modules), then
'preflight ok: <what was checked>' and exit 0, or 'FAIL: <the first miss>' and exit 3. Nothing is imported, locked or written.

The RomFS root is the folder that contains bin/archive/ (field, pokemon, chara, background),
extracted from your own copy of Pokemon: Let's Go, Pikachu! or Eevee! (with its update applied).
Nothing is downloaded. Writes into rust-prototype/assets/:
  letsgo/            Pallet Town + Route 1 scenery, kit pieces, the rooms' pieces, battle arenas and sky
  models/            Red, every person and thing of the people table, the Pokemon, slice-models.json
  letsgo_effects/    the move effects' pictures and models and their manifest (import_letsgo_effects.py)
Then copy those folders into the assets/ folder next to the game exe (see README).

Order matters: the field importer unpacks the textures the kit importer reuses, the people importer
lists the kit's pieces, and the manifest assets/models/slice-models.json is seeded first. Needs Python 3.10+ with numpy, lz4, texture2ddecoder and Pillow.
"""
import importlib.util, json, os, shutil, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import par  # noqa: E402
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


PRINT = threading.Lock()


def say(*words):
    with PRINT:
        print(*words, flush=True)


EXIT_STOPPED = 3      # stopped.EXIT_STOPPED: a stage that ends with some maps not whole
STOPPED_STAGES = []   # the stages that ended so; the run ends with the same code after the last stage (main)


def run(script, *args, started=None, env=None):
    """One stage. Setup reads the "== <script>" lines: the first says the stage began (its progress), the second how
    long it took (its log). `started` (a list) is given the process, so a failed run can end the others."""
    say('==', script, *args)
    began = time.time()
    proc = subprocess.Popen([sys.executable, '-u', os.path.join(HERE, script), *args], cwd=ROOT, env=env,
                            creationflags=0x4000 if sys.platform == 'win32' else 0)   # BELOW_NORMAL: a player's PC is in use during Setup; what a stage starts inherits it
    if started is not None:
        started.append(proc)
    code = proc.wait()
    if code == EXIT_STOPPED:      # stop-named-not-fatal: the stage went on to its end and named the maps that stopped ("STOPPED MAP <map>: step <step>: <error>")
        STOPPED_STAGES.append(script)
    elif code:
        raise subprocess.CalledProcessError(code, [script, *args])
    say('==', script, 'took', round(time.time() - began), 's')


# The stages in the order they run, and the folder each takes as its second argument: True the scenery's (assets/letsgo),
# False none (the people and the Pokémon write assets/models themselves), 'effects' the move effects' own (assets/letsgo_effects).
STAGES = [
    ('import_letsgo_field.py', True),
    ('import_letsgo_kit.py', True),
    ('import_letsgo_rooms.py', True),
    ('import_letsgo_battle.py', True),
    ('import_letsgo_spawns.py', True),
    ('import_letsgo_trainers.py', False),
    ('import_letsgo_pokemon.py', False),
    ('import_letsgo_effects.py', 'effects'),
    ('import_letsgo_items.py', 'assets'),             # D-592: Let's Go's own item icons (assets/letsgo_items); takes the assets folder
    ('import_letsgo_world.py', True),                # 2.0.0: the world as Let's Go made it (assets/letsgo/world); FireRed's data must stand
]


WORLD_STAGE = 'import_letsgo_world.py'
# What a stage needs made first (0.17.2: the stages that need nothing of each other run at once). The kit reads the textures the
# scenery importer exports early in its run (area02's, once the released maps are made: the file RELEASED_MARK says so), the people list
# the kit's pieces, and the people and the Pokemon both read and write assets/models/slice-models.json (so one after the other, in
# the order they always had: its entries come out in that order). The rooms, the battle arenas, the spawns and the move effects
# read the RomFS alone and write files of their own.
AFTER = {
    'import_letsgo_kit.py': 'import_letsgo_field.py',
    'import_letsgo_trainers.py': 'import_letsgo_kit.py',
    'import_letsgo_pokemon.py': 'import_letsgo_trainers.py',
}
RELEASED_MARK = os.path.join(HERE, 'work', 'field-released.done')    # made by import_letsgo_field.py in its work folder
# The share of the memory free at the start each stage's workers may hold (the scenery's parts are the biggest; par.workers reads it).
MEMORY_SHARE = {'import_letsgo_field.py': 0.65, 'import_letsgo_rooms.py': 0.3}
# The two shares split the PC between the scenery and the rooms because both run in a whole import. When only one of them runs (an
# update that remakes only named rooms, or only maps), it takes at least this share: the 0.3 share made the rooms one at a time on a
# 32 GB PC, about four at once without it (speed review 12-14, the owner's OK). Not 0.9: a measured rooms run under 0.9 on a busy PC
# (12-14 15:23, six heavy jobs at once) ran out of memory; 0.6 doubles the rooms' share and leaves the scenery its own 0.65.
# par.MemoryGate still checks the PC's free commit at every start.
ALONE_SHARE = 0.6


def share_of(script, scripts):
    """The share of the memory free at the start that `script`'s workers may hold, when the stages `scripts` run together."""
    heavy = [s for s in MEMORY_SHARE if s in scripts]
    if script in MEMORY_SHARE and len(heavy) == 1:
        return max(MEMORY_SHARE[script], ALONE_SHARE)
    return MEMORY_SHARE.get(script, 0.25)


def write_shares(folder, free, running):
    """Speed review rec 3: one budget for the stages that run together. Writes, for each stage of `running`, the bytes it may hold now in its own file
    in `folder` (par.MemoryGate.current_share reads it at every start): the share_of the stages still running, so when the scenery ends the rooms
    take its share, and the other way round, instead of a figure fixed at the start. Returns the files by stage."""
    files = {}
    for script in running:
        path = os.path.join(folder, 'share-%s.txt' % script[:-len('.py')])
        with open(path + '.part', 'w', encoding='ascii') as f:
            f.write(str(int(free * share_of(script, running))))
        os.replace(path + '.part', path)
        files[script] = path
    say('memory share: free %.1f GB, %s' % (free / (1 << 30), ', '.join(
        '%s %.1f GB' % (s[len('import_letsgo_'):-len('.py')] if s.startswith('import_letsgo_') else s[:-len('.py')], free * share_of(s, running) / (1 << 30))
        for s in files)))
    return files


def figure_file(script, arguments):
    """The file in a stage's own assets folder that keeps the most one of its units has held (par.MemoryGate: the next run starts from it
    instead of running its first unit alone), or None for a stage that takes no folder."""
    folder = arguments[1] if len(arguments) > 1 else None
    if not folder:
        return None
    return os.path.join(folder, '.import-memory-%s.txt' % script[:-len('.py')])


def chosen(only):
    """The stages to run: all of them, or the ones `only` names ("a.py,b.py"), in the stages' own order. A name that
    is no stage stops the import: a misspelt stage must not pass as a stage that had nothing to do."""
    if only is None:
        return list(STAGES)
    names = [n for n in only.split(',') if n]
    unknown = [n for n in names if n not in [s for s, _ in STAGES]]
    if unknown or not names:
        raise SystemExit(f'--only: no stage named {unknown} (stages: {[s for s, _ in STAGES]})')
    return [(s, out) for s, out in STAGES if s in names]


MODULES = ('numpy', 'lz4', 'texture2ddecoder', 'PIL')

# What each stage reads from the player's own RomFS, as the stage's code reads it unconditionally (paths from the RomFS root, '/'-separated): a folder
# ('dir'), a file ('file'), or the first of several files that is there ('any': Pikachu's dump has encount_data_p.bin, Eevee's encount_data_e.bin).
# A dump that lacks one (a partial copy, another tool's folder layout) stops here with the file named, not later in a stage with a raw traceback.
READS = {
    'import_letsgo_field.py': [('dir', 'bin/archive/field')],
    'import_letsgo_kit.py': [('file', 'bin/archive/field/buildmodel.gfpak')],
    'import_letsgo_rooms.py': [('dir', 'bin/field/model'), ('dir', 'bin/field/model/anm'), ('file', 'bin/archive/field/buildmodel.gfpak')],
    'import_letsgo_battle.py': [('dir', 'bin/archive/background'), ('file', 'bin/battle/data_table/wait_camera.prmb'),
                                ('dir', 'bin/battle/waza/camera/wait'),
                                ('dir', 'bin/battle/waza/camera/ball'), ('dir', 'bin/battle/waza/camera/toujou'),
                                ('file', 'bin/archive/capture/capture_game.gfpak')]
                               + [('file', 'bin/battle/waza/sequence/ee%d.bseq' % n) for n in (330, 410, 420, 450, 460)],
    'import_letsgo_spawns.py': [('any', ('bin/field/param/encount/encount_data_p.bin', 'bin/field/param/encount/encount_data_e.bin')),
                                ('file', 'bin/field/param/placement/table/ZoneNameHashTable.tbl')],
    'import_letsgo_trainers.py': [('dir', 'bin/archive/chara/data/tr'), ('dir', 'bin/archive/chara/data/ob')],
    'import_letsgo_pokemon.py': [('dir', 'bin/archive/pokemon'), ('file', 'bin/pokelib/personal/personal_total.bin')],
    'import_letsgo_effects.py': [('dir', 'bin/battle/waza'), ('dir', 'bin/battle/waza/sequence')],
    'import_letsgo_items.py': [('file', 'bin/archive/capture/capture_game.gfpak'), ('file', 'bin/message/English/common/itemname.dat'),
                               ('file', 'bin/app/icon_item/itemdummy.arc')],
    'import_letsgo_world.py': [('dir', 'bin/archive/field'), ('file', 'bin/field/param/placement/table/ZoneNameHashTable.tbl')],
}
ROOT_DIRS = ('field', 'pokemon', 'chara', 'background')   # bin/archive/<these>: what a Let's Go RomFS root has, whatever stage runs


def romfs_misses(romfs, stages):
    """What the chosen stages read that the player's RomFS does not have, as words (empty = all there): the four archive folders of a RomFS root, then,
    for each stage, each folder or file in READS, named with the stage that needs it. Reads only."""
    misses = []
    archive = os.path.join(romfs, 'bin', 'archive')
    missing = [f'bin/archive/{d}' for d in ROOT_DIRS if not os.path.isdir(os.path.join(archive, d))]
    seen = set(missing)
    for script, _ in stages:
        for kind, what in READS.get(script, []):
            if kind == 'any':
                if not any(os.path.isfile(os.path.join(romfs, *w.split('/'))) for w in what):
                    missing.append(' or '.join(what) + f' (for {script})')
                continue
            if what in seen:
                continue
            seen.add(what)
            path = os.path.join(romfs, *what.split('/'))
            if not (os.path.isdir(path) if kind == 'dir' else os.path.isfile(path)):
                missing.append(f'{what} (for {script})')
    if missing:
        misses.append(f"{romfs} does not look like a Let's Go RomFS root: it lacks {', '.join(missing)}")
    return misses


def preflight(romfs, only=None):
    """The misses a run would meet in its first seconds, as a list of words (empty = go): the RomFS folders main() reads, the stages --only names, a script
    for each stage, the python modules the stages import. Reads only (the line's hand-in check, design/PROCESS-AUDIT-MECHANISMS-2026-12-13.md M1)."""
    misses = []
    try:
        stages = chosen(only)
    except SystemExit as e:
        misses.append(str(e))
        stages = []
    misses = romfs_misses(romfs, stages) + misses
    absent = [s for s, _ in stages if not os.path.isfile(os.path.join(HERE, s))]
    if absent:
        misses.append(f'no script for the stage(s) {absent} in {HERE}')
    lacking = [m for m in MODULES if importlib.util.find_spec(m) is None]
    if lacking:
        misses.append(f'python lacks the module(s) {lacking}: the stages import them')
    return misses


def main(romfs, only=None):
    """only: run these stages alone, over the assets folders as they are (Setup does this when only some of the
    groups are out of date: it puts the game's own folders here first, so a stage finds what the others made)."""
    stages = chosen(only)
    lacking = romfs_misses(romfs, stages)
    if lacking:
        raise SystemExit(lacking[0])
    os.makedirs(MODELS, exist_ok=True)
    seed_manifest()
    out = os.path.join(ASSETS, 'letsgo')
    effects = os.path.join(ASSETS, 'letsgo_effects')
    arguments = {script: [romfs, *([effects] if takes_out == 'effects' else [ASSETS] if takes_out == 'assets' else [out] if takes_out else [])] for script, takes_out in stages}
    if par.workers() <= 1:
        for script, _ in stages:       # one core (FR3D_IMPORT_WORKERS=1, or a PC with one): the stages one after another, as they always were
            run(script, *arguments[script])
    else:
        run_together([s for s, _ in stages], arguments)
    print('done: copy', out, ',', MODELS, 'and', effects, 'into the assets folder next to the game exe')
    if STOPPED_STAGES:
        print('done with maps stopped (see the STOPPED MAP lines of', ', '.join(STOPPED_STAGES) + ')')
        sys.exit(EXIT_STOPPED)


def run_together(scripts, arguments, runner=None, mark=RELEASED_MARK):
    """The stages at once, each as soon as the stage it needs (AFTER) is made, one thread to a stage. A stage that fails ends the others (and
    their helpers), and its error is raised. Each stage gets its share of the memory free now (MEMORY_SHARE), for the workers it starts.
    `runner` (default `run`) starts one stage; `mark` is the file the scenery importer makes when the kit may begin."""
    runner = runner or run
    try:
        os.remove(mark)
    except OSError:
        pass
    free = par.free_memory()
    # The scenery step's biggest map needs more than its share of this PC's free memory: say so in plain words and go on (par.memory_note).
    if 'import_letsgo_field.py' in scripts:
        note = par.memory_note(free, share_of('import_letsgo_field.py', scripts))
        if note:
            print(note, flush=True)
    finished = {s: threading.Event() for s in scripts}
    processes, failures = [], []
    share_dir = tempfile.mkdtemp(prefix='fr3d-shares-') if free else None
    share_lock = threading.Lock()
    alive = set(scripts)
    share_files = write_shares(share_dir, free, alive) if share_dir else {}

    def work(script):
        env = dict(os.environ)
        if free:
            env['FR3D_IMPORT_MEMORY'] = str(int(free * share_of(script, scripts)))
            env['FR3D_IMPORT_MEMORY_FILE'] = share_files[script]
        kept = figure_file(script, arguments[script])
        if kept:
            env[par.FIGURE_FILE_ENV] = kept
        need = AFTER.get(script)
        if need in finished:
            # the kit needs only what the scenery importer makes first: wait for that, or for the whole stage
            while not finished[need].is_set() and not (script == 'import_letsgo_kit.py' and os.path.exists(mark)) and not failures:
                finished[need].wait(0.5)
        if failures:
            return
        try:
            try:
                runner(script, *arguments[script], started=processes, env=env)
            except Exception:
                if script != WORLD_STAGE or failures or len(scripts) == 1:
                    raise
                # The world stops itself when the PC can give too little, likeliest while the other stages hold its memory: it waits for
                # them and goes on alone, from its records.
                say('the world waits for the other steps and goes on after them')
                for other in scripts:
                    while other != script and not finished[other].is_set() and not failures:
                        finished[other].wait(0.5)
                if failures:
                    return
                runner(script, *arguments[script], started=processes, env=env)
        except BaseException as e:  # noqa: BLE001
            failures.append(e)
            for proc in list(processes):
                end_tree(proc)
        finished[script].set()
        if share_dir:
            with share_lock:      # its share is let go: the stages still running take it (rec 3)
                alive.discard(script)
                if alive:
                    write_shares(share_dir, free, alive)

    threads = [threading.Thread(target=work, args=(s,)) for s in scripts]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if share_dir:
        shutil.rmtree(share_dir, ignore_errors=True)      # every stage has ended, passed or failed: nothing reads its share now
    if failures:
        raise failures[0]


def end_tree(proc):
    """Ends a stage's process and the helpers it started (Windows: taskkill /T; elsewhere the process itself)."""
    if proc.poll() is not None:
        return
    if sys.platform == 'win32':
        subprocess.run(['taskkill', '/PID', str(proc.pid), '/T', '/F'], capture_output=True)
    else:
        proc.kill()


if __name__ == '__main__':
    args = sys.argv[1:]
    only = None
    if '--only' in args:
        i = args.index('--only')
        if i + 1 >= len(args):
            raise SystemExit(__doc__)
        only = args[i + 1]
        del args[i:i + 2]
    check_only = '--preflight' in args
    if check_only:
        args.remove('--preflight')
    if len(args) != 1:
        raise SystemExit(__doc__)
    if check_only:
        misses = preflight(args[0], only)
        if misses:
            print('FAIL: ' + misses[0])
            for m in misses[1:]:
                print('  also: ' + m)
            sys.exit(3)
        print(f"preflight ok: the RomFS folders of {args[0]} (field, pokemon, chara, background), the stage names, each stage's script, python's {', '.join(MODULES)}")
        sys.exit(0)
    with heavy_lock():
        main(args[0], only)
