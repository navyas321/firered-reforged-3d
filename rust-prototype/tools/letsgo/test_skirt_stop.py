"""skirt-material-stop: the map run stopped twice in the wet rules. The skirt asked a planned shore's file for a material by the part of its name before '|' (the file holds
the whole name), and a step wrote a scene file in place, so stopped.give_back could not put the old one back."""
import ast
import glob
import json
import os

import gf2glb
import harbour_rules as hr
import import_letsgo_field as field
import riser_skirt
import wet_rules
import world_fit

HERE = os.path.dirname(os.path.abspath(__file__))
SHORE_MATERIAL = "cliff01_com|soil05_com"


def quads(path, faces, material, node):
    """One scene file of quads, each four (x, y, z) corners."""
    g = gf2glb.GLB()
    mi = g.material(material, None, False, True, color=(0.5, 0.4, 0.3, 1.0))
    pos, idx = [], []
    for four in faces:
        base = len(pos)
        pos += four
        idx += [base, base + 1, base + 2, base, base + 2, base + 3]
    prim = dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), "VEC3"), TEXCOORD_0=g.acc([(x, z) for x, _, z in pos], "VEC2")),
                indices=g.acc(idx, "SCALAR", comp=5125, target=34963), material=mi, mode=4)
    g.j["meshes"].append(dict(primitives=[prim]))
    g.j["nodes"].append(dict(name=node, mesh=0))
    g.j["scenes"][0]["nodes"].append(0)
    g.save(path)


def made_up(out):
    """Land in rows 0-4 over a sea in rows 5-7; rows 0-1 a plate a step above rows 2-4, with a cliff face on the west half only (the cut cliff), the east half an open rim."""
    tiles = [".........."] * 5 + ["WWWWWWWWWW"] * 3
    w, h = len(tiles[0]), len(tiles)
    fm = dict(tiles=tiles, cells=[0x12B | (1 << 10)] * (w * h), id="t")
    grid = [[0.6 if z < 2 else 0.0] * (w + 1) for z in range(h + 1)]
    top = 0.6
    plate = lambda rows, y: [[(x - 0.5, y, z - 0.5), (x - 0.5, y, z + 0.5), (x + 0.5, y, z + 0.5), (x + 0.5, y, z - 0.5)] for z in rows for x in range(w)]
    quads(os.path.join(out, "ground.glb"), plate((0, 1), top) + plate((2, 3, 4), 0.0), "grass01_com|grass01_com", "area")
    quads(os.path.join(out, "cliff.glb"), [[(-0.5, 0.0, 1.5), (4.3, 0.0, 1.5), (4.3, top, 1.5), (-0.5, top, 1.5)]], "cliff01_com|cliff01_com", "area_cliff")
    quads(os.path.join(out, "sea.glb"), [[(x - 0.5, -0.5, z - 0.5), (x - 0.5, -0.5, z + 0.5), (x + 0.5, -0.5, z + 0.5), (x + 0.5, -0.5, z - 0.5)] for z in (5, 6, 7) for x in range(w)],
          "sea_com", "sea")
    json.dump(dict(res=1, width=w, height=h, grid=grid, ponds=[], buildings=[], sea_level=-0.5), open(os.path.join(out, "t_height.json"), "w"))
    scenes = [dict(path="letsgo/%s.glb" % n, sha256="old") for n in ("ground", "cliff", "sea")]
    json.dump({"t": dict(scenes=scenes)}, open(os.path.join(out, "scenery.json"), "w"))
    return fm


def run_unit(out, fm):
    field.pool_world({"t": fm})
    try:
        field.wet_unit_made((out, "t", json.load(open(os.path.join(out, "scenery.json")))["t"]))
    finally:
        field.pool_world(None)


def planned_shore(path):
    wet_rules.write_banks(path, [([((0.0, 4.5), (9.0, 4.5), 0.0, 0.0, -0.8, (0, 1))], os.path.join(os.path.dirname(path), "cliff.glb"), "cliff01_com|cliff01_com", None)])


def test_a_planned_shores_run_is_named_as_its_file_names_it(tmp_path):
    bank = str(tmp_path / "t_bank.glb")
    hr.write_walk(str(tmp_path / "src.glb"), [((0, 0), SHORE_MATERIAL)], {}, [], [[0.0] * 3], 1)
    wet_rules.write_banks(bank, [([((0.0, 0.5), (1.0, 0.5), 0.0, 0.0, -0.8, (0, 1))], str(tmp_path / "src.glb"), SHORE_MATERIAL, None)])
    src, name = riser_skirt.bank_pick_by_level([], bank)(((0.0, 1.0), (1.0, 1.0), 0.0, 0.0, -0.8))
    assert name == SHORE_MATERIAL
    riser_skirt.write_skirt(str(tmp_path / "t_skirt.glb"), [((src, name), [((0.0, 1.0), (1.0, 1.0), 0.5, 0.5, 0.0, (0.0, 1.0), 0.0, 1.0)], 0.5)])


def test_the_wet_unit_runs_to_its_end_with_a_planned_shore_a_cut_cliff_and_a_skirt_and_writes_no_file_in_place(tmp_path):
    out = str(tmp_path / "out")
    os.makedirs(out)
    fm = made_up(out)
    planned_shore(os.path.join(out, "t_bank.glb"))
    entry = json.load(open(os.path.join(out, "scenery.json")))
    entry["t"]["scenes"].append(dict(path="letsgo/t_bank.glb", sha256="old"))
    json.dump(entry, open(os.path.join(out, "scenery.json"), "w"))
    # what stopped.Guard does: a hard link to every file the map has; a step that writes one in place changes the link too
    keep = str(tmp_path / "keep")
    os.makedirs(keep)
    held = {}
    for f in glob.glob(os.path.join(out, "*.glb")):
        link = os.path.join(keep, os.path.basename(f))
        os.link(f, link)
        held[link] = open(link, "rb").read()
    run_unit(out, fm)
    assert os.path.exists(os.path.join(out, "t_skirt.glb")), "the made-up map has a skirt"
    assert world_fit.glb_triangles(os.path.join(out, "t_skirt.glb"))
    assert [k for k, b in held.items() if open(k, "rb").read() != b] == [], "no file written in place"


def test_no_step_of_the_wet_unit_writes_a_scene_file_in_place():
    """Every module the wet unit's steps come from puts its files as new ones (glb_stage.put)."""
    roots = ["wet_rules", "glow_decals", "rock_tips", "hung_layers", "low_over_walked", "ledge_paving", "riser_skirt", "cave_mouth", "entrance_slab", "decal_late", "hill_mound",
             "one_sea_files", "lip_close"]
    seen, todo = set(), list(roots)
    while todo:
        name = todo.pop()
        path = os.path.join(HERE, name + ".py")
        if name in seen or not os.path.exists(path):
            continue
        seen.add(name)
        for n in ast.walk(ast.parse(open(path, encoding="utf-8").read())):
            if isinstance(n, ast.Import):
                todo += [a.name for a in n.names]
            elif isinstance(n, ast.ImportFrom) and n.module:
                todo.append(n.module)
    bad = []
    for name in sorted(seen - {"gfpak", "import_letsgo_rooms", "import_letsgo_kit", "quay_room", "door_table_file"}):      # not steps of this unit: extraction, rooms, the kit
        for n in ast.walk(ast.parse(open(os.path.join(HERE, name + ".py"), encoding="utf-8").read())):
            if isinstance(n, ast.Call) and getattr(n.func, "id", None) == "open" and len(n.args) > 1 and isinstance(n.args[1], ast.Constant) and n.args[1].value in ("wb", "r+b", "ab"):
                to = ast.unparse(n.args[0])
                if not any(k in to for k in ("tmp", "part", "png", "mine")):
                    bad.append("%s:%d %s" % (name, n.lineno, to))
    assert bad == []
