"""FT-5 (D-278): the fine-tune table's rows are checked by machine. A row whose pack or part does not exist fails; a
row that gives what the general rule already gives fails (the rule has caught up: the row should go); a row of an
unknown kind of correction is refused. The checks against the packs need your own Let's Go files
(FIRERED_LETSGO_ROMFS) and are skipped without them; the table's own shape is checked always.
Run: python -m pytest tools/letsgo/test_model_tuning.py (or run the file)."""
import json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import model_tuning

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def test_an_unknown_kind_of_correction_is_refused():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 't.json')
        json.dump({'rows': [{'pack': 'pm0001_00', 'part': 'EyeL', 'fix': 'paint_it_red', 'value': 1, 'why': 'x'}]}, open(p, 'w'))
        try:
            model_tuning.load(p)
        except ValueError:
            return
        raise AssertionError('an unknown kind of correction was taken')


def test_the_table_loads():
    model_tuning.load()


def test_a_missing_table_stops_the_import():
    """BL-3135: 0.7.6's Setup carried the scripts but not model_tuning.json, and the import ran without a word with no
    corrections. The table's own place missing is an error; another path given that is not there still reads empty."""
    with tempfile.TemporaryDirectory() as d:
        absent = os.path.join(d, 'model_tuning.json')
        old = model_tuning.TABLE
        model_tuning.TABLE = absent
        try:
            model_tuning.load(absent)
        except FileNotFoundError:
            pass
        else:
            raise AssertionError('a missing table was taken as empty')
        finally:
            model_tuning.TABLE = old
        assert model_tuning.load(os.path.join(d, 'other.json')) == []


def test_every_row_names_a_real_part_and_changes_something():
    rows = model_tuning.load()
    if not rows:
        return
    if not ROMFS or not os.path.isdir(ROMFS):
        try:
            import pytest
            pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        except ImportError:
            print('skipped: FIRERED_LETSGO_ROMFS is not set')
            return
    from test_eyes import normal_model
    from gf2glb import decode_vertices
    import char2glb
    failures = []
    for r in rows:
        path = os.path.join(ROMFS, 'bin', 'archive', 'pokemon', r['pack'] + '.gfpak')
        if not os.path.exists(path):
            failures.append('%s: no such pack' % r['pack'])
            continue
        m = normal_model(path)
        if r['fix'] == 'eye_pair_step':
            # EY-10's tie: the row's pair must be a tie the rule leaves alone, and its step one of the tied steps.
            import gfpak, bntx
            left, _, right = r['part'].partition('/')
            with tempfile.TemporaryDirectory() as t:
                for _, d in gfpak.read(path):
                    if d[:4] == b'BNTX':
                        bntx.export(d, t)
                real = model_tuning.find
                model_tuning.find = lambda *a: None
                try:
                    _, rep = char2glb.eye_pair_rests(m, t, True, None, r['pack'])
                finally:
                    model_tuning.find = real
            hit = [x for x in rep if x['left'] == left and x['right'] == right]
            if not hit:
                failures.append('%s %s: no such eye pair' % (r['pack'], r['part']))
            elif hit[0]['state'] != 'tie':
                failures.append('%s %s: the rule does not leave this pair to the table (%s)' % (r['pack'], r['part'], hit[0]['state']))
            elif not any(abs(s - r['value']) < 1e-4 for s in hit[0]['steps']):
                failures.append('%s %s: %r is not one of the tied steps %s' % (r['pack'], r['part'], r['value'], hit[0]['steps']))
            continue
        mats = [(i, x) for i, x in enumerate(m['materials']) if x['name'] == r['part']]
        if not mats:
            failures.append('%s %s: no such part' % (r['pack'], r['part']))
            continue
        if r['fix'] == 'eye_rest_translate':
            mi, mat = mats[0]
            raw = []
            for mesh in m['meshes']:
                _, cols = decode_vertices(mesh)
                for p in mesh['polys']:
                    if p['material'] == mi and 3 in cols:
                        raw += [cols[3][v] for v in set(p['faces'])]
            row = tuple(char2glb.laid_translate(t, mat['values'].get('ColorUVScale' + a, 1.0)) for t, a in zip(r['value'], 'UV'))
            if raw and tuple(char2glb.eye_rest_translate_by_rule(mat, raw)) == row:
                failures.append('%s %s: the row gives what the rule gives; remove it' % (r['pack'], r['part']))
    assert not failures, '\n'.join(failures)


if __name__ == '__main__':
    test_an_unknown_kind_of_correction_is_refused()
    test_the_table_loads()
    test_every_row_names_a_real_part_and_changes_something()
    print('ok')
