"""The real-path proof of R1 (design SETUP-BY-AREA section 5): what the scenery import writes for a map does not depend on
which maps the run makes, nor on how many processes make them. On the real game files.

usage: python -I couplings_proof.py <RomFS: the folder holding bin\\archive> <scratch folder, outside every tree>
                                    [--alone map,map,...] [--every] [--before <a letsgo folder made before R1>] [--keep]

What it does, in <scratch>:
  1. whole\\out   one whole field import, as Setup runs it (the released maps, then every part, as many at once as the PC allows).
  2. redo\\out    a copy of whole\\out in which each `--alone` map is made again ALONE, one process each (what an update that
                 changes one area will run). Default: eight maps spread over the table, among them one beside a map after it in
                 the table (Route 5), one that takes fills from three maps (the Saffron border) and a cave floor.
                 Each map's files (its scenes, fills, heights, kept file and walls, and its scenery.json entry) must be the bytes
                 of the whole import.
  3. `--every`:   apart\\out, every map made alone from an empty folder, one process per map in the table's order, compared
                 the same way (the long form: one process per map against a few parts).
  4. `--before`:  the fills sheet (fills_sheet.py) of that older import against whole\\out, into <scratch>\\fills.
Writes <scratch>\\couplings-proof.json (per map: same or the files that differ) and, LAST and only when every compared map is the
same, <scratch>\\couplings-proof.ok. Exit 0 then, 1 otherwise. Scratch folders of a passing run are removed unless --keep (whole\\out
is kept: it is the "after" of the fills sheet and of any stills).
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
FIELD = os.path.join(HERE, 'import_letsgo_field.py')
RELEASED = os.path.join(HERE, '..', 'letsgo_released', 'import_letsgo_field.py')
SAMPLE = ('route22', 'pewter', 'mt_moon_b1f', 'route5', 'route11', 'route12', 'victory_road_2f', 'saffron_connection')


def run(args, env, log):
    t0 = time.time()
    with open(log, 'a', encoding='utf-8') as f:
        f.write('\n$ %s\n' % ' '.join(args))
        f.flush()
        code = subprocess.run([sys.executable, '-I', '-u'] + args, env=env, stdout=f, stderr=subprocess.STDOUT).returncode
    if code != 0:
        raise SystemExit('FAILED (exit %d): %s; see %s' % (code, ' '.join(args), log))
    return (time.time() - t0) / 60


def sha(path):
    return hashlib.sha256(open(path, 'rb').read()).hexdigest() if os.path.exists(path) else None


def files_of(out, mid, entry):
    """The files a map owns in an import: its scenes (the fills' scene among them), heights, kept file and walls."""
    names = [os.path.basename(s['path']) for s in entry.get('scenes', [])]
    names += [mid + '_height.json', mid + '_kept.json', mid + '_walls.json']
    return {n: sha(os.path.join(out, n)) for n in names}


def differing(a_out, b_out, mid):
    """The names of a map's files that differ between two imports ('scenery.json entry' for its manifest entry); [] when the same."""
    a = json.load(open(os.path.join(a_out, 'scenery.json'), encoding='utf-8'))
    b = json.load(open(os.path.join(b_out, 'scenery.json'), encoding='utf-8'))
    if mid not in a or mid not in b:
        return ['scenery.json entry (missing)']
    fa, fb = files_of(a_out, mid, a[mid]), files_of(b_out, mid, b[mid])
    return (['scenery.json entry'] if a[mid] != b[mid] else []) + sorted(n for n in set(fa) | set(fb) if fa.get(n) != fb.get(n))


def main(argv):
    args = argv[1:]
    flag = lambda name: (args.remove(name) or True) if name in args else False
    def value(name):
        if name in args:
            i = args.index(name)
            v = args[i + 1]
            del args[i:i + 2]
            return v
        return None
    keep, every, alone, before = flag('--keep'), flag('--every'), value('--alone'), value('--before')
    if len(args) != 2:
        print(__doc__)
        return 2
    romfs, scratch = os.path.abspath(args[0]), os.path.abspath(args[1])
    import import_letsgo_field as imp
    order = [m for m in imp.table_order() if m in imp.MAPS and not imp.MAPS[m].get('released')] + list(imp.HARBOURS)
    sample = [m for m in (alone.split(',') if alone else SAMPLE) if m]
    unknown = [m for m in sample if m not in order]
    if unknown:
        raise SystemExit('not maps the import makes: %s' % ', '.join(unknown))
    os.makedirs(scratch, exist_ok=True)
    ok_file, log = os.path.join(scratch, 'couplings-proof.ok'), os.path.join(scratch, 'couplings-proof.log')
    for old in (ok_file, log):
        if os.path.exists(old):
            os.remove(old)
    env = lambda name, **more: dict(os.environ, FR3D_LETSGO_WORK=os.path.join(scratch, name, 'work'), **more)
    out_of = lambda name: os.path.join(scratch, name, 'out')
    for name in ('whole', 'redo', 'apart'):
        shutil.rmtree(os.path.join(scratch, name), ignore_errors=True)
    result = dict(minutes={}, redo={}, apart={})

    # 1. the whole import, as Setup runs it
    whole = out_of('whole')
    os.makedirs(whole)
    result['minutes']['whole'] = round(run([FIELD, romfs, whole], env('whole'), log), 1)
    print('whole import: %.1f min' % result['minutes']['whole'], flush=True)

    # 2. some maps made again alone, in a copy of the whole import (later maps' files lie there too: none may be read)
    redo = out_of('redo')
    shutil.copytree(whole, redo)
    t0 = time.time()
    for mid in sample:
        run([FIELD, romfs, redo, mid], env('redo'), log)
        result['redo'][mid] = differing(whole, redo, mid)
        print('alone, in the whole import: %s: %s' % (mid, 'the same files' if not result['redo'][mid] else 'DIFFERENT: ' + ', '.join(result['redo'][mid])), flush=True)
    result['minutes']['redo'] = round((time.time() - t0) / 60, 1)

    # 3. every map alone from nothing, one process per map
    if every:
        apart = out_of('apart')
        os.makedirs(apart)
        t0 = time.time()
        run([RELEASED, romfs, apart], env('apart'), log)
        run(['-c', 'import sys; sys.path.insert(0, %r); import import_letsgo_field as f; f.write_walls(%r)' % (HERE, apart)], env('apart'), log)
        for mid in order:
            run([FIELD, romfs, apart, mid], env('apart'), log)
            result['apart'][mid] = differing(whole, apart, mid)
            print('alone, from nothing: %s: %s' % (mid, 'the same files' if not result['apart'][mid] else 'DIFFERENT: ' + ', '.join(result['apart'][mid])), flush=True)
        result['minutes']['apart'] = round((time.time() - t0) / 60, 1)

    # 4. the fills sheet against an import made before R1
    if before:
        import fills_sheet
        fills_sheet.main(['fills_sheet.py', os.path.abspath(before), whole, os.path.join(scratch, 'fills')])

    bad = sorted({m for part in ('redo', 'apart') for m, d in result[part].items() if d})
    result['same'] = not bad
    json.dump(result, open(os.path.join(scratch, 'couplings-proof.json'), 'w'), indent=1)
    if not keep and not bad:
        for name in ('redo', 'apart'):
            shutil.rmtree(os.path.join(scratch, name), ignore_errors=True)
        shutil.rmtree(os.path.join(scratch, 'whole', 'work'), ignore_errors=True)
    if bad:
        print('couplings proof: FAILED: %d map(s) differ when made alone: %s' % (len(bad), ', '.join(bad)))
        return 1
    open(ok_file, 'w').write('same\n')
    print('couplings proof: OK: %d map(s) made alone are the files of the whole import (%s)' % (
        len(result['redo']) + len(result['apart']), ', '.join('%s %.1f min' % kv for kv in result['minutes'].items())))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
