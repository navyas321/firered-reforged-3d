"""Brilliant Diamond importer, the part 0.18.0 builds: models and the nine clips of kinds 152 to 386, one .glb each.

usage: python -I tools/letsgo/bdsp_import.py <Brilliant Diamond RomFS root> <output folder> [--kinds 152-386 | 152,163,248] [--dry-run] [--plain]
       or: python -I tools/letsgo/bdsp_import.py <output folder> --nsp=<game.nsp> [--update-nsp=<update.nsp>] --keys=<prod.keys> --work=<scratch folder> [--hactool=<hactool.exe>]

The RomFS root is the folder holding Data/StreamingAssets/AssetAssistant, unpacked from your own copy of Pokemon Brilliant
Diamond (with its update 1.3.0, v393216). Needs Python 3.10+, UnityPy 1.24.2 and Pillow (bdsp_unity.py); nothing is downloaded.

It is OFF by default everywhere: Setup does not run it (the recipe `bdsp_pokemon` in installer/recipes.json is disabled), and nothing
else calls it. By default the finished stages run (bdsp_stages.py): per kind and form the normal, shiny and female looks under
<output>/models/<key>/, the manifest <output>/models/slice-models.json merged beside any Let's Go entries, and <output>/bdsp-report.json
(per kind and look: every material written or left out with how, the submeshes Unity does not draw, the roles with no clip; the failures).
--plain keeps the 0.18.0 flat pmNNNN.glb output, with the same per-kind report.

A game table that cannot be read ends the run with its error before anything is written. A kind that fails to read is listed under `failed`
in the report and the run goes on with the rest (BD-10); the run then exits 1.
"""
import json
import os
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
        if st.shiny_problems(v):
            raise ValueError('; '.join(st.shiny_problems(v)))
        for look, row, _ in st.files_of(v):
            try:
                sk, meshes, materials, chosen, rep = bu.read_kind(romfs, row)
                looks[look] = dict(bundle=row['AssetBundleName'], materials=rep['materials'], undrawn_submeshes=rep['undrawn_submeshes'],
                                   missing_roles=rep['missing_roles'])
                lacking = [r for r in bc.REQUIRED if r not in chosen]
                if lacking or not meshes:
                    raise ValueError(('no clip for ' + ', '.join(lacking)) if lacking else 'no mesh could be read')
                data, report = br.write_model(sk, meshes, materials, chosen)
                br.parse_glb(data)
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
        with tempfile.TemporaryDirectory() as scratch:
            probe = os.path.join(scratch, v['key'] + '.glb')
            with open(probe, 'wb') as f:
                f.write(kept['normal'][0])
            own = bm.own_height(probe)
        e = st.manifest_entry(v, kept, clips, unit['number'], unit['hit'], speed, female_hits=unit['female_hit'] if v['female'] else None,
                              own_m=round(own, 4), drawn_m=lp.drawn_height(own),
                              measures=st.measured_fields(kept['normal'][0], v['key'], recorded=[round(speed[r], 4) for r in ('Idle', 'Walk', 'Run')]))   # foot-slide-rate: stride_speed, plant_start_s, clip_warp, clip_rate
        # The kind's folder is replaced whole, only when every file is written (st.put_folder).
        st.put_folder(os.path.join(models, v['key']), {v['key'] + dict(st.LOOKS)[look] + '.glb': data for look, (data, _) in kept.items()})
        e['missing_roles'] = missing
        entry = e
    except Exception as ex:      # BD-10: one bad kind is listed, never fatal
        error = '%s: %s' % (type(ex).__name__, ex)
        traceback.print_exc(limit=2)
    return dict(key=v['key'], entry=entry, error=error, looks=looks, blends=blends)


def finish(romfs, out, kinds, catalog, bu, bb):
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
    done = [0]

    def progress(i, unit, made):
        """One line as each variant comes back (the order they finish in is no matter), so a log shows the loop moving and its pace."""
        done[0] += 1
        print('bdsp: variant %d/%d %s: %s (%.0f s)' % (done[0], len(units), made['key'], 'failed' if made['error'] else 'made', time.time() - t0), flush=True)

    print('bdsp: %d variants to make' % len(units), flush=True)
    for made in par.run_ordered(make_variant, units, n=None if reader else 1, memory=True, finished=progress):
        per_kind[made['key']] = made['looks']
        blends += made['blends']
        if made['error'] is None:
            entries.append(made['entry'])
        else:
            failed[made['key']] = made['error']
    # The seven balls Let's Go has no model of (bdsp_balls.py): one that cannot be read is listed with the failed kinds, never fatal.
    print('bdsp: balls (%.0f s)' % (time.time() - t0), flush=True)
    ball_entries, ball_failed, ball_reports = bb.write_balls(romfs, models)
    entries += ball_entries
    failed.update(ball_failed)
    os.makedirs(models, exist_ok=True)
    with open(path + '.tmp', 'w', encoding='utf-8') as f:      # under a temporary name, then renamed (as Let's Go's importer writes its list): a killed run never leaves half a list
        f.write(st.dumps(st.merge_manifest(manifest, entries)))
    os.replace(path + '.tmp', path)
    summary = dict(asked=len(variants), written=len(entries), failed=failed, seconds=round(time.time() - t0, 1),
                   blends=blends, kinds=per_kind, balls=ball_reports)
    with open(os.path.join(out, 'bdsp-report.json'), 'w', encoding='utf-8') as f:
        json.dump(summary, f, indent=1)
    print('bdsp: %d of %d models written (%d balls), %d failed, %.0f s' % (len(entries), len(variants) + len(bb.BALLS), len(ball_entries), len(failed), summary['seconds']))
    return 1 if failed else 0


def main(argv):
    args = [a for a in argv if not a.startswith('--')]
    flags = [a for a in argv if a.startswith('--')]
    kinds_text = next((f.split('=', 1)[1] for f in flags if f.startswith('--kinds=')), '%d-%d' % (br.FIRST_KIND, br.LAST_KIND))
    opt = lambda name: next((f.split('=', 1)[1] for f in flags if f.startswith(name + '=')), None)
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
        return finish(romfs, out, kinds, catalog, bu, bdsp_balls)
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
