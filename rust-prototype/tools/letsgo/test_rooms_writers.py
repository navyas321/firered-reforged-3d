"""The rooms step, as test_skirt_stop.py goes over the wet unit: a step that puts a file does so as a new one (glb_stage.put), so that a hard
link to the old file keeps its bytes, and the rooms' own modules take no first of a file's own list with a bare next()."""
import ast
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOTS = ["import_letsgo_rooms", "room_cover", "quay_room", "import_letsgo_kit"]
NOT_SCENES = {"gfpak", "door_table_file"}      # extraction of Let's Go's archives, and a table handed between processes: no scene file
FILE_LISTS = ("['materials']", "['nodes']", "['meshes']", "['images']", "['textures']")


def _modules():
    seen, todo = set(), list(ROOTS)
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
    return sorted(seen - NOT_SCENES)


def _calls(modules):
    for name in modules:
        for n in ast.walk(ast.parse(open(os.path.join(HERE, name + ".py"), encoding="utf-8").read())):
            if isinstance(n, ast.Call):
                yield name, n


def test_no_step_of_the_rooms_writes_a_scene_file_in_place():
    bad = []
    for name, n in _calls(_modules()):
        if getattr(n.func, "id", None) == "open" and len(n.args) > 1 and isinstance(n.args[1], ast.Constant) and n.args[1].value in ("wb", "r+b", "ab"):
            to = ast.unparse(n.args[0])
            if not any(k in to for k in ("tmp", "part", "png", "mine")):
                bad.append("%s:%d %s" % (name, n.lineno, to))
    assert bad == []


def test_no_step_of_the_rooms_takes_the_first_of_a_files_list_bare():
    bad = ["%s:%d %s" % (name, n.lineno, ast.unparse(n)) for name, n in _calls(ROOTS)
           if getattr(n.func, "id", None) == "next" and len(n.args) == 1 and any(k in ast.unparse(n) for k in FILE_LISTS)]
    assert bad == []
