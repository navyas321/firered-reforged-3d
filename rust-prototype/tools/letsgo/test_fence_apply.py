"""fences-one-rule, the importer's side on a made map, to its end: the plan over a made model, a donor, the runs seated on the ground."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fence_apply  # noqa: E402


def box(x0, x1, z0, z1, y1, mat="fence01"):
    pts = [(x0, 0.0, z0), (x0, 0.0, z1), (x1, 0.0, z1), (x1, 0.0, z0), (x0, y1, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0)]
    faces = [(0, 1, 2), (0, 2, 3), (4, 5, 6), (4, 6, 7), (0, 4, 5), (0, 5, 1), (3, 2, 6), (3, 6, 7)]
    return [(mat, tuple(pts[i] for i in f)) for f in faces]


def part(n, tris):
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    return dict(key=(n, 0), kind="fence", group=n, tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)), low=0.0,
                centre=((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2))


def test_a_map_through_the_plan_the_donor_and_the_seating(monkeypatch):
    fm = dict(tiles=["......", ".XXXX.", "......", "......"], cells=[0] * 24, behaviors=[0] * 24, source="made")
    monkeypatch.setattr(fence_apply.fence_plan, "fence_cells", lambda f: {(x, 1) for x in range(1, 5)})
    monkeypatch.setattr(fence_apply.area_rules, "things", lambda parts: [dict(kind="fence", parts=[p], bbox=p["bbox"], centre=p["centre"]) for p in parts])
    # a model fence that runs a cell and a half down into the walked ground: it goes, and the run is made
    stray = part(1, box(1.0, 1.1, 1.0, 2.6, 0.5))
    md = dict(cave=False, root=(0.0, 0.0, 0.01), aparts=[stray], shift={})
    plan = fence_apply.plan_map(fm, [md], 0.01)
    assert [r["source"] for r in plan["runs"]] == ["made"] and md["fence_planned"], plan["runs"]
    donor = part(2, box(0.0, 1.0, 3.0, 3.1, 0.5))
    monkeypatch.setattr(fence_apply.area_rules, "whole_fences", lambda pool: [("m1", dict(parts=[donor], centre=donor["centre"]))])
    monkeypatch.setattr(fence_apply.area_rules, "sources", lambda things, kind: [])
    chosen = fence_apply.donors(plan, [], {"m1"})
    assert list(chosen) == [0] and fence_apply.source_of(chosen[0])["parts"] == [[2, 0]]
    assert fence_apply.covered(plan, chosen) == {(x, 1) for x in range(1, 5)}
    seated = fence_apply.seat(plan["runs"][0], lambda x, z: 0.25)
    assert seated["posts"] and all(p[1] == 0.25 for p in seated["posts"]) and seated["spans"] == plan["runs"][0]["spans"]
    assert fence_apply.plan_map(fm, [dict(md, cave=True)], 0.01) is None, "a cave has no outdoor fence"


def test_a_gates_fence_material_and_a_fence_over_surfed_water_go_as_over_a_walked_cell(monkeypatch):
    fm = dict(tiles=["......", ".XXXX.", "......", "......"], cells=[0] * 24, behaviors=[0] * 24, source="made")
    monkeypatch.setattr(fence_apply.fence_plan, "fence_cells", lambda f: {(x, 1) for x in range(1, 5)})
    gate = dict(part(3, box(1.0, 1.1, 1.0, 2.6, 0.5)), kind="building")
    monkeypatch.setattr(fence_apply.area_rules, "things", lambda parts: [dict(kind=p["kind"], parts=[p], bbox=p["bbox"], centre=p["centre"]) for p in parts])
    monkeypatch.setattr(fence_apply.area_rules, "fence_material_parts", lambda others, cave: [dict(p, kind="fence") for p in others if p["key"] == (3, 0)])
    md = dict(cave=False, root=(0.0, 0.0, 0.01), aparts=[gate], shift={})
    fence_apply.plan_map(fm, [md], 0.01)
    assert md["fence_planned"], "a gate's fence on a walked cell goes"
    wet = dict(fm, tiles=["......", ".XXXX.", "XXXXXX", "......"])
    pond = part(4, box(2.0, 3.0, 2.0, 2.1, 0.5))
    md = dict(cave=False, root=(0.0, 0.0, 0.01), aparts=[pond], shift={})
    fence_apply.plan_map(wet, [md], 0.01)
    assert not md["fence_planned"], "scenery over blocked ground stays"
    md = dict(md, water=(dict(wet, tiles=["......", ".XXXX.", "X..XXX", "......"]), 0.0))
    fence_apply.plan_map(wet, [md], 0.01)
    assert md["fence_planned"], "over water one surfs on it goes"


def test_the_plans_cells_are_covered_leave_the_walls_file_and_are_not_given_their_low_cover_back(tmp_path):
    import json
    import import_letsgo_field as imp
    import wall_faces
    heights = {'cover': [[0.49, 0.49, 0.49]]}
    lowered = {(0, 0): 0.6, (1, 0): 0.7}
    fence_apply.claim(heights, lowered, {(1, 0), (2, 0)})
    assert heights['cover'] == [[0.49, 1.0, 1.0]] and lowered == {(0, 0): 0.6} and heights['fence'] == [[1, 0], [2, 0]]
    left = imp.walls_without_no_cube(str(tmp_path), 'a', [(0, 0), (1, 0), (2, 0)], heights)
    assert left == [(0, 0)]
    assert json.load(open(tmp_path / wall_faces.walls_name('a'))) == {'cells': [[0, 0]]}
