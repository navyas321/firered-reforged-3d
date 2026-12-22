"""BUG-0d2e0eb3: FireRed's white work tables of Silph Co. and the Rocket floors (the striped top, the clipboards on it) were named blinds and a notice on a wall,
so they stood as white blocks in the room's wall stripes."""
import json
import os

KINDS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'room-kinds.json')


def test_the_work_tables_cells_are_office_desks():
    with open(KINDS, encoding='utf-8') as f:
        rows = json.load(f)['rows']
    kind = {i: r['kind'] for r in rows if r['tileset'] == 'secondary/silph_co' for i in r['ids']}
    assert {i: kind.get(i) for i in '2b8 2b9 2ba 397 398'.split()} == dict.fromkeys('2b8 2b9 2ba 397 398'.split(), 'office desk')


ROOMS = ["SilphCo_%s" % f for f in ("2F", "3F", "4F", "5F", "6F", "7F", "8F", "10F")]


def test_every_work_table_of_silphs_floors_is_a_desk_made_for_its_run(tmp_path):
    import import_letsgo_rooms as R
    with open(os.path.join(os.path.dirname(KINDS), 'room-plans.json'), encoding='utf-8') as f:
        plans = json.load(f)['rooms']
    for name in ROOMS:
        runs = {(round(p['size'][0], 3), round(p['size'][1], 3)) for p in plans[name] if p['kind'] == 'office desk'}
        assert runs, name + ' has no work table'
        (tmp_path / name).mkdir()
        (tmp_path / name / 'x.glb').write_bytes(b'')
        entry = {'path': 'letsgo/rooms/x.glb'}
        R.made_runs_of(entry, plans[name], 'office desk', R.office_desk_piece, str(tmp_path / name), 'x', colour=(0.8, 0.8, 0.84))
        assert {tuple(f['want']) for f in entry['fitted']} == runs, name
        for f in entry['fitted']:
            assert abs(f['size'][0] - f['want'][0]) < 0.2 and abs(f['size'][2] - f['want'][1]) < 0.2, (name, f)
