"""BUG-16feee5f: the Tower's stairs had gaps: its treads are of block01, which counts as ground, so the ground cut split them like lawn. The ground cut never
touches a mesh that belongs to a building, whatever its material is called (the Tower's treads; Pewter Museum's tiled plinth)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402


def bones(*paths):
    """The model's bones from node paths, parents first, as gf2glb reads them ({name, parent})."""
    out, index = [], {}
    for p in paths:
        seg = p.split("/")
        for i in range(len(seg)):
            key = "/".join(seg[:i + 1])
            if key not in index:
                index[key] = len(out)
                out.append(dict(name=seg[i], parent=index.get("/".join(seg[:i]), -1)))
    return out, index


def model(meshes):
    """`meshes`: [(node path, material name)]: (bones, groups, meshes, materials) of a made model."""
    bs, index = bones(*[p for p, _ in meshes])
    names = sorted({m for _, m in meshes})
    groups = [dict(bone=index[p], mesh=i) for i, (p, _) in enumerate(meshes)]
    return dict(bones=bs, groups=groups, materials=[dict(name=n) for n in names], meshes=[dict(polys=[dict(material=names.index(m))]) for _, m in meshes])


def test_every_mesh_of_a_building_is_left_out_of_the_ground_cut_and_the_lawn_is_not():
    m = model([("root/town005_00_obj/tower005_00/a2e7", "block01_area08"),          # the treads: called ground
               ("root/town005_00_obj/tower005_00/tower005_00_009", "bldg_gym_wall02_com"),
               ("root/town003_00_obj/bldg_nibi_museum/plinth", "tile01_03_area03"),  # the museum's plinth: called paving
               ("root/town003_00_obj/bldg_nibi_museum/nibi_m_wall01/w", "wall02_01_area03"),
               ("root/town005_00_obj/block005_01/f2e4", "block02_area08"),           # a kerb on the lawn: no building
               ("root/town005_00_terrain/floor005_01/x", "flagstones01_area08")])
    own = gf2glb.building_groups(m["bones"], m["groups"], m["meshes"], m["materials"])
    assert own == {0, 1, 2, 3}, own


def test_a_buildings_steps_are_not_laid_on_the_ground_either():
    # the laid ground (paving over a hole) drops what lies over it: the Tower's treads, over the door's paving, went with it
    skip = gf2glb.lay_skips(10, {10}, set(), {}, {}, {})
    assert skip(0, 0, (1, 2, 3)), "a building's face"
    lawn = gf2glb.lay_skips(40, {10}, {1}, {(0, 3): 0}, {(0, 6): 0}, {(0, 9): 0})
    assert not lawn(0, 0, (7, 8, 9)), "a lawn face is laid"
    assert [lawn(0, 0, (1, 2, 3)), lawn(0, 3, (7, 8, 9)), lawn(0, 6, (7, 8, 9)), lawn(0, 9, (7, 8, 9))] == [True] * 4, "a face that is gone or already re-cut is left"
