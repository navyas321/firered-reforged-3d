"""The review of #1697: every underground map of world.json goes through the plan, the pool and fall rules and the floor writer; no map may stop the import."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
MADE = os.environ.get('FIRERED_MADE_LETSGO') or os.path.join(os.path.dirname(os.path.dirname(PROTO)), 'runs', 'line-follow', 'assets', 'letsgo')
import cave_plan
import game_data
import scenery_kinds
import terrain
from PIL import Image  # noqa: E402



def maps():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    return {m['id']: m for m in (world.values() if isinstance(world, dict) else world)}


def made_height(mid):
    """The line's made height file of `mid` where this tree has one (FIRERED_MADE_LETSGO), else a made-up floor: walked cells at 0, a level a map's fall can be under."""
    path = os.path.join(MADE, mid + '_height.json')
    if os.path.exists(path):
        with open(path, encoding='utf-8') as f:
            h = json.load(f)
        return h['res'], h['grid']
    return None


def test_every_underground_map_is_planned_watered_and_laid(tmp_path):
    png = str(tmp_path / 'p.png')
    Image.new('RGB', (4, 4), (90, 80, 70)).save(png)
    looks = dict(floor=(png, 0.25), cliff=(png, 0.25))
    every = maps()
    stopped = []
    for mid in cave_plan.row_maps(every):
        fm = every[mid]
        w, h = len(fm['tiles'][0]), len(fm['tiles'])
        got = made_height(mid)
        res, own = got if got else (cave_plan.RES, [[-3.0 if fm['tiles'][j // 4][i // 4] == 'X' else 0.0 for i in range(w * 4)] for j in range(h * 4)])
        try:
            p = cave_plan.plan(fm, hint=lambda x, z: terrain.sample(res, own, x, z), up=cave_plan.up_ladders(fm))
            if res == cave_plan.RES:
                grid = cave_plan.water_heights(fm, p, own, res)
                assert len(grid) == len(own)
            cave_plan.lay(str(tmp_path), mid, fm, p, looks, rock=cave_plan.rock_over([], p))
        except Exception as e:      # every map is tried, so the list is whole
            stopped.append((mid, repr(e)[:160]))
    assert not stopped, stopped


def test_a_fall_with_no_pool_at_its_foot_takes_the_models_own_bottom():
    """Seafoam B3F: rock south of the fall. The foot came from the nearest walked level and lay over the head pool."""
    rows = ['XXXXX', 'XWWWX', 'XWWWX', 'XXFXX', 'XXFXX', 'XXXXX', 'X...X']
    w = len(rows[0])
    fm = dict(id='made_up_fall', tiles=[''.join('W' if c in 'WF' else 'X' if c == 'X' else '.' for c in r) for r in rows],
              behaviors=[0x13 if c == 'F' else 0 for r in rows for c in r], cells=[3 << 12] * (w * len(rows)), warps=[], tilesets=['primary/general', 'secondary/cave'])
    p = cave_plan.plan(fm)
    own = [[-3.0 if fm['tiles'][j // 4][i // 4] == 'X' else 0.0 for i in range(w * 4)] for j in range(len(rows) * 4)]
    grid = cave_plan.water_heights(fm, p, own, 4)
    assert grid[3 * 4][2 * 4] > grid[4 * 4 + 3][2 * 4], 'the fall falls'


def test_a_second_layout_is_laid_at_the_first_plans_heights():
    every = maps()
    import stand_in
    fm = every['three_island_dunsparce_tunnel']
    shown = stand_in.layouts(fm)
    main = max((m for _, m in shown), key=lambda m: sum(c != 'X' for r in m['tiles'] for c in r))
    base = cave_plan.plan(main, up=cave_plan.up_ladders(main))
    for _, lfm in shown:
        p = cave_plan.same_heights(cave_plan.plan(lfm, up=cave_plan.up_ladders(lfm)), base)
        assert all(p['top'][c] == base['top'][c] for c in p['top'] if c in base['top']), lfm['id']


def test_a_kept_level_still_gets_its_pit_side_and_the_face_under_a_wall_reaches_the_models_rock():
    w = 4
    fm = dict(id='made_up_pit', tiles=['XXXX', 'X..X', 'XXXX'], behaviors=[0, 0, 0, 0, 0, 0x66, 0, 0, 0, 0, 0, 0], cells=[3 << 12] * 12, warps=[], tilesets=['primary/general', 'secondary/cave'])
    p = cave_plan.plan(fm, own=lambda x, z, y: True)
    assert (2, 1) in p['kept']
    quads, _ = cave_plan.faces(fm, p)
    over_kept = [q for q in quads.get("floor", []) if sum(v[0] for v in q) / 4 > 1.5]      # (the pit is cell (1,1): its own cell lays the floor round it)
    assert quads.get('wall') and not over_kept, 'the side of the pit, and no flat floor over the kept one'
    plain = cave_plan.plan(fm)
    high = [('cliff001_01_r010d01', [(1.0, 2.5, 0.0), (2.0, 2.5, 0.0), (1.0, 3.0, 0.0)])]
    assert scenery_kinds.kind('cliff001_01_r010d01', True) == 'rock'
    over = cave_plan.rock_over([(m, t, None) for m, t in high], plain)
    assert over(1, 1, (0, -1)) == 2.5 and over(1, 1, (-1, 0)) is None


def test_a_boulder_firered_draws_stands_in_a_model_cave(tmp_path):
    import import_letsgo_field as field
    every = maps()
    fm = every['rock_tunnel_1f']
    cells, scene = field.cave_stones_scene(str(tmp_path), 'rock_tunnel_1f', fm, lambda x, z: 0.0, str(tmp_path))
    assert len(cells) == 36 and scene['path'] == 'letsgo/rock_tunnel_1f_stones.glb' and (tmp_path / 'rock_tunnel_1f_stones.glb').exists()
    EMPTY = dict(fm, tiles=['.'])
    assert field.cave_stones_scene(str(tmp_path), 'x', EMPTY, lambda x, z: 0.0, str(tmp_path)) == (set(), None)


def test_a_thing_moves_with_the_floor_and_walls_do_not():
    p = dict(top={(0, 0): (1.0, 1.0)})
    md = dict(res=1, holes=[[False]], grid=[[0.25]])
    assert cave_plan.thing_lift(p, [[1.0]], 1, md, 2.0, 0.0, 0.0, 0.0)(0.0, 0.0) == 0.375
    assert cave_plan.stays(True)('cliff001_01_r010d01') and not cave_plan.stays(True)('ladder001_r023d01')


def test_no_cave_bends_its_models_walls_or_ceiling():
    """BUG-78d662b5 (Mt. Moon B2F's pale pole from floor to sky): one vertex of the model's ceiling was brought down to the floor by the terrace bend, a sliver
    5.5 tiles long. A planned cave bends nothing: the bend is gone, and what is not a thing stays where Let's Go has it."""
    import import_letsgo_field as field
    assert not hasattr(field, 'terrace_bend')
    keeps = cave_plan.stays(True)
    for name in ('cliff002_01_r020d01_grd003_02', 'cliff001_02_r004d01_grd004_03', 'grd009_r004d02'):
        assert keeps(name), name
