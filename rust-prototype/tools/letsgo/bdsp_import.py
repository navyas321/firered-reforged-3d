"""Brilliant Diamond importer, the part 0.18.0 builds: models and the nine clips of kinds 152 to 386, one .glb each.

usage: python -I tools/letsgo/bdsp_import.py <Brilliant Diamond RomFS root> <output folder> [--kinds 152-386 | 152,163,248] [--dry-run] [--plain] [--report] [--no-people] [--no-balls]
       or: python -I tools/letsgo/bdsp_import.py --refresh-numbers <the game's assets folder>      (sizes and strides again from the made models; opens no game file)
       or: python -I tools/letsgo/bdsp_import.py <output folder> --nsp=<game.nsp> [--update-nsp=<update.nsp>] --keys=<prod.keys> --work=<scratch folder> [--hactool=<hactool.exe>]

The RomFS root is the folder holding Data/StreamingAssets/AssetAssistant, unpacked from your own copy of Pokemon Brilliant
Diamond (with its update 1.3.0, v393216). Needs Python 3.10+, UnityPy 1.24.2 and Pillow (bdsp_unity.py); nothing is downloaded.

It is OFF by default everywhere: Setup does not run it (the recipe `bdsp_pokemon` in installer/recipes.json is disabled), and nothing
else calls it. By default the finished stages run (bdsp_stages.py): per kind and form the normal, shiny and female looks under
<output>/models/<key>/, the manifest <output>/models/slice-models.json merged beside any Let's Go entries, and <output>/bdsp-report.json
(per kind and look: every material written or left out with how, the submeshes Unity does not draw, the roles with no clip; the failures).
--plain keeps the 0.18.0 flat pmNNNN.glb output, with the same per-kind report.

--read-in-place (with --nsp, --update-nsp, --keys, --work): Setup's first step; the reader (bdsp_nsp.py) opens the files in place and writes only what the
kinds read into <work>/romfs (under 0.8 GB), no copy and no unpack; the stages then run on that folder. Ends 1 with `bdsp: <sentence>` if it cannot.

A game table that cannot be read ends the run with its error before anything is written. A kind that fails to read is listed under `failed`
in the report and the run goes on with the rest (BD-10); the run then exits 1.
"""
import inspect
import json
import os
import shutil
import sys
import tempfile
import time
import traceback
import types

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bdsp_clips as bc
import bdsp_reader as br
import bdsp_stages as st
import par


def parse_kinds(text):
    """'152-386' or '152,163,248' or '152-160,248' -> a sorted list of kind numbers (1 to 493)."""
    out = set()
    for part in text.split(','):
        part = part.strip()
        if not part:
            continue
        lo, _, hi = part.partition('-')
        a, b = int(lo), int(hi or lo)
        if a > b or a < 1 or b > 493:
            raise ValueError('kinds must be inside 1-493: %r' % part)
        out.update(range(a, b + 1))
    return sorted(out)


# What nothing in the game uses is not made (review of D-1291, one recipe row): the female looks (no rule picks a female model; the table's female HIT row is
# still read, so its frames stay in the entry) and the Land clip (models.rs plays no landing; Let's Go's models carry none). A test may switch them back on.
FEMALE_LOOKS = False
UNUSED_ROLES = ('Land',)

_STAND_IN = {}      # the reader a run in this process uses when it is not bdsp_unity itself (a test's stand-in; it cannot be handed to a worker)


def make_variant(unit):
    """One variant (a kind's form): its looks read and written as models, its folder put in place, and the manifest entry it makes. The unit of work
    run_ordered hands to a worker, so everything it needs is in the unit (picklable) and everything it gives back is in the result: the key, the entry
    (None when it failed), the error text (None when it did not), the looks' report and the blend lines. It writes only the variant's own folder."""
    import importlib
    import bdsp_clips as bc
    import bdsp_measure as bm
    import import_letsgo_pokemon as lp      # drawn_height: Let's Go's size rule (D-16, D-33)
    bu = importlib.import_module(unit['reader']) if unit['reader'] else _STAND_IN['bu']
    v, models, romfs = unit['v'], unit['models'], unit['romfs']
    blends, looks, entry, error = [], {}, None, None
    try:
        st.restore_folder(os.path.join(models, v['key']))     # before anything can fail this kind: a killed run's only copy of its folder
        made, clips, speed, missing = {}, None, {}, []
        shared, tracks_of = ({}, {}) if 'shared' in inspect.signature(bu.read_kind).parameters else (None, None)      # the looks of a variant read what they share once
        if st.shiny_problems(v):
            raise ValueError('; '.join(st.shiny_problems(v)))
        for look, row, _ in st.files_of(v):
            if look.startswith('female') and not FEMALE_LOOKS:
                continue
            try:
                sk, meshes, materials, chosen, rep = bu.read_kind(romfs, row, shared=shared) if shared is not None else bu.read_kind(romfs, row)
                looks[look] = dict(bundle=row['AssetBundleName'], materials=rep['materials'], undrawn_submeshes=rep['undrawn_submeshes'],
                                   missing_roles=rep['missing_roles'])
                chosen = {r: c for r, c in chosen.items() if r not in UNUSED_ROLES}
                rep = dict(rep, missing_roles=[r for r in rep['missing_roles'] if r not in UNUSED_ROLES])
                lacking = [r for r in bc.REQUIRED if r not in chosen]
                if lacking or not meshes:
                    raise ValueError(('no clip for ' + ', '.join(lacking)) if lacking else 'no mesh could be read')
                data, report = br.write_model(sk, meshes, materials, chosen, tracks_of=tracks_of)
                br.parse_glb(data)
            except MemoryError:
                raise      # BUG-aa84dea0: not a look that cannot be read: the variant is made again alone
            except Exception as ex:
                raise ValueError('%s: %s: %s' % (look, type(ex).__name__, ex))      # BD-10: a look that cannot be read fails the kind
            made[look] = data
            blends += ['%s %s: %s: %s, alpha x %r' % (v['key'], look, m['material'], m.get('blend') or 'alpha', m.get('alpha_factor', 1.0))
                       for m in rep['materials'] if m.get('blend') or 'alpha_factor' in m]
            if look == 'normal':
                clips, missing = report, rep['missing_roles']
                speed = {r: bc.travel_speed(chosen[r][1], unit['origin_hash']) for r in ('Idle', 'Walk', 'Run') if r in chosen}
        kept = st.keep_looks(made)
        # The tables first, then the measure and the entry: a kind that fails on any of them fails before any of its files is written (a rerun
        # into the same folder never meets files whose manifest entry is an older run's).
        if unit['number'] is None or unit['hit'] is None:     # a kind the tables do not hold is a failure of that kind, not an entry without numbers
            raise ValueError('the tables hold no %s for %s' % ('PokemonInfo row' if unit['number'] is None else 'MotionTimingData row with a hit frame',
                                                               (v['kind'], v['form'])))
        if v['female'] and unit['female_hit'] is None:     # the female look takes the female row of the table: without it the run fails
            raise ValueError('the tables hold no MotionTimingData row with a hit frame for the female look %s' % ((v['kind'], v['form'], int(v['female']['Sex'])),))
        st.game_key(v['kind'], v['form'])                 # BD-23: a look the game has no key for fails here, named
        # BD-23: the size it is drawn at, by Let's Go's rule on its own height (bdsp_measure.py); measured on a scratch copy of the normal look and the
        # entry made BEFORE a file is written to the model's folder: nothing that can fail a kind comes after its folder is put in place.
        with tempfile.TemporaryDirectory() as scratch:      # one scratch file of the normal look for all its measures (one write, not three)
            probe = os.path.join(scratch, v['key'] + '.glb')
            with open(probe, 'wb') as f:
                f.write(kept['normal'][0])
            own = bm.own_height(probe)
            e = st.manifest_entry(v, kept, clips, unit['number'], unit['hit'], speed, female_hits=unit['female_hit'] if v['female'] else None,
                                  own_m=round(own, 4), drawn_m=lp.drawn_height(own),
                                  measures=dict(st.measured_fields(kept['normal'][0], v['key'], recorded=[round(speed[r], 4) for r in ('Idle', 'Walk', 'Run')], path=probe),
                                                **st.field_idle_fields(kept['normal'][0], path=probe)))
        # The kind's folder is replaced whole, only when every file is written (st.put_folder).
        st.put_folder(os.path.join(models, v['key']), {v['key'] + dict(st.LOOKS)[look] + '.glb': data for look, (data, _) in kept.items()})
        e['missing_roles'] = missing
        entry = e
    except MemoryError:
        raise
    except Exception as ex:      # BD-10: one bad kind is listed, never fatal
        error = '%s: %s' % (type(ex).__name__, ex)
        traceback.print_exc(limit=2)
    result = dict(key=v['key'], entry=entry, error=error, looks=looks, blends=blends)
    if error is None:
        st.keep(models, v['key'], unit['of'], result)
    return result


# The fields stride_speed.measure_glb writes into an entry (a refresh drops the old ones before it writes the new).
STRIDE_KEYS = ('stride_speed', 'plant_start_s', 'hop_over', 'clip_rate', 'clip_warp', 'clip_s', 'clip_air', 'field_idle')


def numbers_of(unit):
    """(path, recorded clip_speed) -> what the entry's size and stride come from, measured on the made model as make_variant measures it (the same bytes,
    the same functions): its own height (rounded as the entry's own_m), the height it is drawn at (Let's Go's rule, drawn_height) and the stride fields.
    A unit of work for par.run_ordered: no game file is opened."""
    import bdsp_measure as bm
    import import_letsgo_pokemon as lp
    path, recorded = unit
    own = round(bm.own_height(path), 4)
    return dict(own=own, drawn=lp.drawn_height(own), measures=dict(st.measured_fields(open(path, 'rb').read(), os.path.basename(path), recorded=recorded), **st.field_idle_fields(open(path, 'rb').read())))


def refresh_numbers(assets):
    """Brilliant Diamond's drawn sizes and strides written again from its made models (Let's Go's Pokemon were made again, and the size rule and the
    stride measure are theirs): every entry of <assets>/models/slice-models.json that Brilliant Diamond made gets `height`, `scale` and the stride
    fields measured anew on its own file; nothing else of it changes and no game file and no model is made. Returns how many entries were refreshed."""
    path = os.path.join(assets, 'models', 'slice-models.json')
    if not os.path.exists(path):
        return 0
    manifest = json.load(open(path, encoding='utf-8'))
    todo = [e for e in manifest if e.get('source') == 'bdsp' and e.get('bd_key') and e.get('file') and e.get('clip_speed')]
    units = [(os.path.join(assets, *e['file'].split('/')), list(e['clip_speed'])) for e in todo]
    for e, made in zip(todo, par.run_ordered(numbers_of, units, memory=True, again_alone=True,
                                             again_name=lambda u: 'Brilliant Diamond %s' % os.path.basename(u[0]))):
        if not (made['own'] > 0 and made['drawn'] and made['drawn'] > 0):
            raise ValueError('%s: a height of %r drawn at %r is no size' % (e['bd_key'], made['own'], made['drawn']))
        e['height'] = made['drawn']
        e['scale'] = round(made['drawn'] / made['own'], 5)
        for k in STRIDE_KEYS:
            e.pop(k, None)
        e.update(made['measures'])
    with open(path + '.tmp', 'w', encoding='utf-8') as f:
        f.write(st.dumps(manifest))
    os.replace(path + '.tmp', path)
    print('bdsp: %d sizes and strides written again from the models already made' % len(todo), flush=True)
    return len(todo)


def take_made(made, assets, keep_records=False):
    """The second half of an import made beside Let's Go's (bd-models-beside): what finish() wrote into the folder `made` is moved into the game's
    `assets`, each model's folder whole, and its entries merged into the game's list (bdsp_stages.merge_manifest). No game file is opened and no
    model is made. `keep_records` (the run that made them failed some kinds): the records of the folders moved go along, so the next run, which makes
    into the game's assets, takes them as made. Sizes and strides are the models' own (Let's Go's rules, read from their own files), so nothing is measured again."""
    source = os.path.join(made, 'models')
    listed = os.path.join(source, 'slice-models.json')
    if not os.path.exists(listed):
        print('bdsp: nothing was made to take in')
        return 0
    entries = json.load(open(listed, encoding='utf-8'))
    models = os.path.join(assets, 'models')
    os.makedirs(models, exist_ok=True)
    for name in sorted({e['file'].split('/')[1] for e in entries}):
        src, dst = os.path.join(source, name), os.path.join(models, name)
        st.restore_folder(dst)
        if not os.path.isdir(src):
            continue
        new, old = dst + '.new', dst + '.old'
        for stale in (new, old):
            if os.path.isdir(stale):
                shutil.rmtree(stale)
        shutil.move(src, new)      # a rename on one drive; copied whole to another, and only then swapped in
        if os.path.isdir(dst):
            os.replace(dst, old)
        os.replace(new, dst)
        if os.path.isdir(old):
            shutil.rmtree(old)
        record = os.path.join(source, st.goes_on.RECORDS, 'bd-' + name + '.json')
        if keep_records and os.path.exists(record):
            os.makedirs(os.path.join(models, st.goes_on.RECORDS), exist_ok=True)
            shutil.move(record, os.path.join(models, st.goes_on.RECORDS, 'bd-' + name + '.json'))
    path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else []
    with open(path + '.tmp', 'w', encoding='utf-8') as f:
        f.write(st.dumps(st.merge_manifest(manifest, entries)))
    os.replace(path + '.tmp', path)
    print('bdsp: %d models taken into the game' % len(entries), flush=True)
    return len(entries)


def finish(romfs, out, kinds, catalog, bu, bb, report=True, balls=True, people=False):
    """The finished importer (0.20.0 stages, bdsp_stages.py): per kind and form the normal, shiny and female looks, the model's folder
    models/<key>/ and the manifest slice-models.json beside it, with the game's per-kind numbers and hit frames where the tables read; and the seven
    balls by `bb` (bdsp_balls; the tests give a stand-in, as `bu` stands in for bdsp_unity)."""
    variants = st.choose_variants(catalog, set(kinds))
    print('bdsp: PokemonInfo row fields: %s' % ', '.join(sorted(catalog[0])))     # the real names, for the log (BD-19)
    # A table that cannot be read ends the run (st.TableError, or SystemExit from the reader), named: no numbers and no hit frames is not a model.
    numbers = st.kind_numbers(catalog)
    timing = bu.read_motion_timing(romfs)
    print('bdsp: MotionTimingData: %d rows, fields: %s' % (len(timing), ', '.join(sorted(timing[0]))))
    hits = st.hit_frames(timing)
    models = os.path.join(out, 'models')
    path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else []
    entries, failed, t0 = [], {}, time.time()
    for problem in st.coverage_problems(kinds, {int(r['MonsNo']) for r in catalog}, variants):     # a kind or form the table lacks fails the run, named
        failed['table'] = (failed.get('table', '') + '; ' if 'table' in failed else '') + problem
    blends, per_kind = [], {}
    origin_hash = bc.crc_path(br.SKELETON_ROOT)
    # The variants are made by every core but one (par.run_ordered, as Let's Go's Pokemon are; FR3D_IMPORT_WORKERS=1: by this one, in order). A variant writes
    # only its own folder; what it adds to the list, the report and the failures is put together here after, in the variants' own order, so the files, the
    # manifest and the report are those of a one-core run. A stand-in reader (a test's) cannot be handed to another process: those run here, one by one.
    reader = getattr(bu, '__name__', None) if isinstance(bu, types.ModuleType) and sys.modules.get(getattr(bu, '__name__', None)) is bu else None
    _STAND_IN['bu'] = bu
    units = []
    for v in variants:
        key_n, key_h = (v['kind'], v['form']), (v['kind'], v['form'], int(v['normal']['Sex']))
        key_f = (v['kind'], v['form'], int(v['female']['Sex'])) if v['female'] else None
        units.append(dict(romfs=romfs, models=models, v=v, origin_hash=origin_hash, reader=reader, number=numbers.get(key_n), hit=hits.get(key_h),
                          female_hit=hits.get(key_f) if key_f else None))
    for u in units:
        u['of'] = st.stamp_of([u['v'], u['number'], u['hit'], u['female_hit']])
    stood = {u['v']['key']: st.kept(models, u['v']['key'], u['of']) for u in units}
    todo = [u for u in units if stood[u['v']['key']] is None]
    done = [len(units) - len(todo)]

    def progress(i, unit, made):
        """One line as each variant comes back (the order they finish in is no matter), so a log shows the loop moving and its pace."""
        done[0] += 1
        print('bdsp: variant %d/%d %s: %s (%.0f s)' % (done[0], len(units), made['key'], ('failed: ' + made['error']) if made['error'] else 'made', time.time() - t0), flush=True)

    print('bdsp: %d variants to make' % len(units), flush=True)
    if done[0]:
        print('bdsp: %d of them made whole by the run that stopped' % done[0], flush=True)
    new = iter(par.run_ordered(make_variant, todo, n=None if reader else 1, memory=True, finished=progress, again_alone=True,
                               again_name=lambda u: 'Brilliant Diamond %s' % u['v']['key'],
                               peak_line=lambda u: 'bdsp:%s_%s_%s' % (u['v']['kind'], u['v']['form'], u['v']['normal']['Sex'])))
    for u in units:      # in the variants' own order, made now or before
        made = stood[u['v']['key']] or next(new)
        per_kind[made['key']] = made['looks']
        blends += made['blends']
        if made['error'] is None:
            entries.append(made['entry'])
        else:
            failed[made['key']] = made['error']
    # The seven balls Let's Go has no model of (bdsp_balls.py): one that cannot be read is listed with the failed kinds, never fatal.
    print('bdsp: balls (%.0f s)' % (time.time() - t0), flush=True)
    ball_entries, ball_failed, ball_reports = bb.write_balls(romfs, models) if balls else ([], {}, {})      # a run for some kinds only (--no-balls) leaves the balls it has
    entries += ball_entries
    failed.update(ball_failed)
    os.makedirs(models, exist_ok=True)
    with open(path + '.tmp', 'w', encoding='utf-8') as f:      # under a temporary name, then renamed (as Let's Go's importer writes its list): a killed run never leaves half a list
        f.write(st.dumps(st.merge_manifest(manifest, entries)))
    os.replace(path + '.tmp', path)
    if people:      # bd-trainer-classes (D-1322): the trainer classes Let's Go has no person of, made from Brilliant Diamond's own trainers; a class that cannot be made is
        import bdsp_people     # listed, and the game draws its Let's Go stand-in
        print('bdsp: people (%.0f s)' % (time.time() - t0), flush=True)
        try:
            bdsp_people.check_table(bu.read_trainer_types(romfs))
            failed.update(bdsp_people.make_people(romfs, out, bu))
        except (bdsp_people.PeopleError, SystemExit) as ex:
            failed['people'] = str(getattr(ex, 'code', None) or ex)
    summary = dict(asked=len(variants), written=len(entries), failed=failed, seconds=round(time.time() - t0, 1),
                   blends=blends, kinds=per_kind, balls=ball_reports)
    if report:      # a 2 MB file nothing reads: written only when asked for (--report); the failures are in the log lines above and in the last line
        with open(os.path.join(out, 'bdsp-report.json'), 'w', encoding='utf-8') as f:
            json.dump(summary, f, indent=1)
    if not failed and not os.environ.get(par.BESIDE_ENV):      # made beside Let's Go: not in the game yet, a stopped Setup still needs them
        st.forget(models)
    print('bdsp: %d of %d models written (%d balls), %d failed, %.0f s' % (len(entries), len(variants) + len(bb.BALLS), len(ball_entries), len(failed), summary['seconds']))
    return 1 if failed else 0


class InPlaceError(Exception):
    """Reading the game files in place did not work: one plain sentence for the log (never a key, never a path of the keys file)."""


_ASSISTANT = 'Data/StreamingAssets/AssetAssistant/'


def needed_paths(game):
    """The RomFS files the stages open: the Pokemon Database and Dpr bundles (with their shared shaders), the Battle table and the seven
    ball sequences, the seven balls. Nothing else of the game's 18,022 files. Raises InPlaceError when a table is absent."""
    import bdsp_balls as bb
    want = set(game.list(_ASSISTANT + 'Pokemon Database/')) | set(game.list(_ASSISTANT + 'Dpr/'))
    tables = [_ASSISTANT + 'Dpr/masterdatas', _ASSISTANT + 'Battle/battle_masterdatas']
    for t in tables:
        if t not in game.files:
            raise InPlaceError('the game holds no file ' + t.rsplit('/', 1)[1])
    want.update(tables)
    from moves import made                            # the moves played as this game made them
    want.update(made.needed_bd(game))
    import bdsp_people
    want.update(bdsp_people.needed_paths(game))      # bd-trainer-classes: the people of the trainer classes Let's Go has no person of
    want.update(p for s in bb.SEQUENCES for p in game.list(_ASSISTANT + 'Battle/btlv/waza/sequence/' + s) if p.endswith(s))
    for n, _ in bb.BALLS:
        want.update(game.list(_ASSISTANT + 'Characters/objects/ob02%02d_00' % n))
    return sorted(want)


def read_in_place(nsp_path, keys_path, work, update_path=None, opener=None, error=None, moves_only=False):
    """Opens the player's game file (and update) in place with bdsp_nsp and writes just the files the stages read into <work>/romfs; returns that
    folder. Nothing is copied or unpacked; the keys stay in memory. Raises InPlaceError."""
    if opener is None or error is None:
        import bdsp_nsp
        opener, error = opener or bdsp_nsp.open_game, error or bdsp_nsp.NspError
    dest = os.path.join(work, 'romfs')
    try:
        game = opener(nsp_path, keys_path, update_nsp=update_path)
        if moves_only:
            from moves import made
            paths = made.needed_bd(game)
        else:
            paths = needed_paths(game)
        written = game.materialize(paths, dest)
        from moves import made                        # what the moves just read say they need more: other effects, their waves
        waves = made.needed_bd_worn(game, dest) + made.needed_bd_waves(game, dest)
        if waves:
            written += game.materialize(waves, dest)
            paths = list(paths) + waves
    except InPlaceError:
        raise
    except error as e:
        raise InPlaceError(str(e))
    except OSError as e:
        raise InPlaceError('a file could not be read or written (%s)' % type(e).__name__)
    except Exception as e:
        raise InPlaceError('an unexpected %s' % type(e).__name__)
    print('bdsp: game files read in place (%d files, %.0f MB written)' % (len(paths), written / 1e6), flush=True)
    return dest


def unitypy_ready():
    """Load the Unity reader and its picture decoders now: a PC without UnityPy stops here in a moment with one plain line, not after the game's files
    were opened (1.0.0's stage ran 5.5 minutes first). Returns the line to print, or None when the reader loads."""
    import bdsp_unity as bu
    try:
        bu._unitypy()
    except (SystemExit, ImportError) as e:
        return 'bdsp: ' + str(getattr(e, 'code', None) or e)
    return None


ROWS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'bdsp_pokemon')


def model_rows(rows=ROWS):
    """Setup's rows that ask for Brilliant Diamond's models again; none where the recipes are not at hand (a player's PC)."""
    if not os.path.isdir(rows):
        return []
    return sorted(n[:-5] for n in os.listdir(rows) if n.endswith('.json') and not n.startswith(('_', 'moves-')))


def note_rows(models, rows=ROWS):
    """Says in <models> which model rows its Pokemon were made with."""
    if model_rows(rows):
        os.makedirs(models, exist_ok=True)
        with open(os.path.join(models, 'bdsp-rows.txt.tmp'), 'w', encoding='utf-8') as f:
            f.write('\n'.join(model_rows(rows)) + '\n')
        os.replace(os.path.join(models, 'bdsp-rows.txt.tmp'), os.path.join(models, 'bdsp-rows.txt'))


def moves_only(flags, rows=ROWS):
    """Whether no Pokemon is read or made: `--moves`, unless `--behind=<set>` is given and that set's models were made before a model row
    (a film set takes its models from the set before it, so a mend of a model would never be in one)."""
    if '--moves' not in flags:
        return False
    made = next((f.split('=', 1)[1] for f in flags if f.startswith('--behind=')), None)
    if made is None:
        return True
    try:
        with open(os.path.join(made, 'models', 'bdsp-rows.txt'), encoding='utf-8') as f:
            have = set(f.read().split())
    except FileNotFoundError:
        have = set()
    new = [r for r in model_rows(rows) if r not in have]
    if new:
        print('bdsp: the models of %s are behind %d rows (%s): the Pokemon are made too' % (made, len(new), ', '.join(new[:5])), flush=True)
    return not new


def wait_beside(assets):
    """Names the folder this importer's memory gate says its wait in (par.WAIT_ENV), the one Let's Go's import uses: `.setup-cache/memory` of the
    install the made models go into (`assets`: the install's own assets folder, or `.setup-cache/bdsp-made/assets` beside Let's Go). No
    `.setup-cache`: nothing is named."""
    parts = os.path.abspath(assets).split(os.sep)
    cache = os.sep.join(parts[:parts.index('.setup-cache') + 1]) if '.setup-cache' in parts else os.path.join(os.path.dirname(os.sep.join(parts)), '.setup-cache')
    if not os.path.isdir(cache):
        return
    folder = os.path.join(cache, 'memory')
    try:
        os.makedirs(folder, exist_ok=True)
    except OSError:
        return
    os.environ[par.WAIT_ENV] = folder


def main(argv):
    args = [a for a in argv if not a.startswith('--')]
    flags = [a for a in argv if a.startswith('--')]
    if '--refresh-numbers' in flags:      # python bdsp_import.py --refresh-numbers <the game's assets folder>: no game file, no model made
        if len(args) != 1:
            print(__doc__)
            return 2
        refresh_numbers(args[0])
        return 0
    if '--take-made' in flags:      # python bdsp_import.py --take-made <made assets> <the game's assets>: what was made beside Let's Go goes in
        if len(args) != 2:
            print(__doc__)
            return 2
        take_made(*args, keep_records='--keep-records' in flags)
        return 0
    kinds_text = next((f.split('=', 1)[1] for f in flags if f.startswith('--kinds=')), '%d-%d' % (br.FIRST_KIND, br.LAST_KIND))
    opt = lambda name: next((f.split('=', 1)[1] for f in flags if f.startswith(name + '=')), None)
    if '--read-in-place' in flags or opt('--nsp'):      # before any game file is opened or unpacked: the reader must load
        failure = unitypy_ready()
        if failure:
            print(failure)
            return 1
    if '--read-in-place' in flags:      # the first step of Setup's stage: only the files the kinds read, into <work>/romfs; the stages run after, on that folder
        if not opt('--nsp') or not opt('--keys') or not opt('--work'):
            print(__doc__)
            return 2
        try:
            read_in_place(opt('--nsp'), opt('--keys'), opt('--work'), opt('--update-nsp'), moves_only=moves_only(flags))
        except InPlaceError as e:
            print('bdsp: ' + str(e))
            return 1
        return 0
    if opt('--nsp'):
        # your own game files: hactool opens them into <work>/romfs first (bdsp_romfs.py); then the stages run on that folder
        import bdsp_romfs as rf
        if len(args) != 1 or not opt('--keys') or not opt('--work'):
            print(__doc__)
            return 2
        try:
            t_unpack = time.time()
            romfs = rf.unpack(opt('--nsp'), opt('--keys'), opt('--work'), opt('--update-nsp'), opt('--hactool') or 'hactool')
            print('bdsp: game files unpacked (%.0f s)' % (time.time() - t_unpack), flush=True)
        except rf.RomfsError as e:
            print('bdsp: ' + str(e))
            return 1
        args = [romfs, args[0]]
    if len(args) != 2:
        print(__doc__)
        return 2
    romfs, out = args
    wait_beside(out)
    if moves_only(flags):       # only the moves played as this game made them: no Pokemon is read or made
        from moves import made
        print('bdsp: moves played as the game made them: %d' % len(made.make_bd_from(romfs, os.path.join(out, 'letsgo_effects'))), flush=True)
        return 0
    kinds = parse_kinds(kinds_text)
    import bdsp_unity as bu
    catalog = bu.read_catalog(romfs)
    rows = br.choose_rows(catalog, set(kinds))
    absent = [k for k in kinds if k not in rows]
    print('bdsp: %d kinds asked, %d in the game table%s' % (len(kinds), len(rows), (', absent: %s' % absent) if absent else ''))
    if '--dry-run' in flags:
        for k in sorted(rows):
            print('  %d -> %s' % (k, json.dumps(br.bundle_names(rows[k]['AssetBundleName']))))
        return 0
    if '--plain' not in flags:
        import bdsp_balls
        result = finish(romfs, out, kinds, catalog, bu, bdsp_balls, report='--report' in flags, balls='--no-balls' not in flags, people='--no-people' not in flags)
        if not result:
            note_rows(os.path.join(out, 'models'))
        from moves import made
        print('bdsp: moves played as the game made them: %d' % len(made.make_bd_from(romfs, os.path.join(out, 'letsgo_effects'))), flush=True)
        return result
    os.makedirs(out, exist_ok=True)
    reports, failed, t0 = {}, {}, time.time()
    for k in sorted(rows):
        try:
            sk, meshes, materials, chosen, rep = bu.read_kind(romfs, rows[k])
            missing_required = [r for r in bc.REQUIRED if r not in chosen]
            if missing_required:
                raise ValueError('no clip for %s' % ', '.join(missing_required))
            if not meshes:
                raise ValueError('no mesh could be read')
            data, clips = br.write_model(sk, meshes, materials, chosen)
            j, _ = br.parse_glb(data)                    # what was written reads back
            with open(os.path.join(out, 'pm%04d.glb' % k), 'wb') as f:
                f.write(data)
            rep.update(clips=clips, bytes=len(data), nodes=len(j['nodes']), meshes=len(j['meshes']), skins=len(j.get('skins', [])))
            reports[str(k)] = rep
        except Exception as e:      # BD-10: one bad kind is listed, never fatal
            failed[str(k)] = '%s: %s' % (type(e).__name__, e)
            traceback.print_exc(limit=2)
    summary = dict(asked=len(kinds), written=len(reports), failed=failed, seconds=round(time.time() - t0, 1), kinds=reports)
    with open(os.path.join(out, 'bdsp-report.json'), 'w', encoding='utf-8') as f:
        json.dump(summary, f, indent=1)
    print('bdsp: %d of %d kinds written, %d failed, %.0f s' % (len(reports), len(kinds), len(failed), summary['seconds']))
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
