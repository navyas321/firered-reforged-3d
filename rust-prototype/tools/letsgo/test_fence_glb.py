"""fences-one-rule: a donor's file split into a post and a span, on a made donor."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fence_glb  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402
import room_cover  # noqa: E402


def box_of(path):
    pts = [v for _, _, _, _, tris in room_cover._glb_prims(path)[2] for t in tris for v in t]
    return [(round(min(v[i] for v in pts), 3), round(max(v[i] for v in pts), 3)) for i in range(3)]


def test_a_donor_running_along_z_becomes_a_post_at_the_origin_and_a_span_along_x(tmp_path):
    src = str(tmp_path / "src.glb")
    posts = [((4.9, 0.0, z - 0.1), (5.1, 0.5, z + 0.1)) for z in (1.0, 2.5)]
    rails = [((4.96, 0.3, 0.8), (5.04, 0.35, 2.7))]      # one rail running past both posts
    rooms._made_parts(src, [("post", (1.0, 1.0, 1.0, 1.0), posts), ("rail", (0.5, 0.5, 0.5, 1.0), rails)])
    post, span, length = fence_glb.split(src, str(tmp_path / "post.glb"), str(tmp_path / "span.glb"))
    assert length == 1.5
    assert box_of(post) == [(-0.1, 0.1), (0.0, 0.5), (-0.1, 0.1)]
    assert box_of(span) == [(0.0, 1.5), (0.3, 0.35), (-0.04, 0.04)]


def test_a_panel_with_no_posts_is_one_span(tmp_path):
    src = str(tmp_path / "src.glb")
    rooms._made_parts(src, [("panel", (1.0, 1.0, 1.0, 1.0), [((2.0, 0.0, 2.95), (4.0, 0.4, 3.05))])])
    post, span, length = fence_glb.split(src, str(tmp_path / "post.glb"), str(tmp_path / "span.glb"))
    assert post is None and length == 2.0 and box_of(span) == [(0.0, 2.0), (0.0, 0.4), (-0.05, 0.05)]


def test_the_made_runs_of_a_plan_are_merged_from_their_donor(tmp_path):
    import glb_merge
    import world_fit
    src = str(tmp_path / "src.glb")
    rooms._made_parts(src, [("post", (1.0, 1.0, 1.0, 1.0), [((-0.1, 0.0, z - 0.1), (0.1, 0.5, z + 0.1)) for z in (0.0, 1.0)]),
                            ("rail", (1.0, 1.0, 1.0, 1.0), [((-0.02, 0.3, 0.0), (0.02, 0.35, 1.0))])])
    donor = fence_glb.split(src, str(tmp_path / "post.glb"), str(tmp_path / "span.glb"))
    run = dict(source="made", posts=[(2.0, 0.0, 3.0), (2.0, 0.0, 4.0), (2.0, 0.0, 5.0)], spans=[(0, 1, 1.0), (1, 2, 1.0)])
    model = dict(source="model", posts=[], spans=[])
    got = fence_glb.sources([run, model], lambda r: donor)
    out = str(tmp_path / "fences.glb")
    glb_merge.merge(got, out)
    pts = [v for _, _, t in world_fit.glb_triangles(out, materials=True) for v in t]
    box = [(round(min(v[i] for v in pts), 2), round(max(v[i] for v in pts), 2)) for i in range(3)]
    assert box == [(1.9, 2.1), (0.0, 0.5), (2.9, 5.1)], box


def test_a_converted_donor_is_read_through_its_root(tmp_path):
    import json
    import struct
    src = str(tmp_path / "src.glb")
    rooms._made_parts(src, [("panel", (1.0, 1.0, 1.0, 1.0), [((200.0, 0.0, 295.0), (400.0, 40.0, 305.0))])])
    data = open(src, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + n])
    j["nodes"].append(dict(name="letsgo_root", translation=[1.0, 0.0, -1.0], scale=[0.01, 0.01, 0.01], children=j["scenes"][0]["nodes"]))
    j["scenes"][0]["nodes"] = [len(j["nodes"]) - 1]
    body = json.dumps(j).encode()
    body += b" " * (-len(body) % 4)
    rest = data[20 + n:]
    open(src, "wb").write(struct.pack("<III", 0x46546C67, 2, 20 + len(body) + len(rest)) + struct.pack("<II", len(body), 0x4E4F534A) + body + rest)
    _, span, length = fence_glb.split(src, str(tmp_path / "post.glb"), str(tmp_path / "span.glb"))
    assert abs(length - 2.0) < 1e-6 and box_of(span) == [(0.0, 2.0), (0.0, 0.4), (-0.05, 0.05)], (length, box_of(span))


def test_a_run_is_merged_by_the_donors_own_span_on_the_drawn_ground(tmp_path):
    import glb_merge
    import world_fit
    src = str(tmp_path / "src.glb")
    rooms._made_parts(src, [("post", (1.0, 1.0, 1.0, 1.0), [((-0.1, 0.0, z - 0.1), (0.1, 0.5, z + 0.1)) for z in (0.0, 2.0)]),
                            ("rail", (1.0, 1.0, 1.0, 1.0), [((-0.02, 0.3, 0.0), (0.02, 0.35, 2.0))])])
    donor = fence_glb.split(src, str(tmp_path / "post.glb"), str(tmp_path / "span.glb"))
    assert abs(donor[2] - 2.0) < 1e-5
    run = dict(source="made", cells=[], lines=[[(2.0, 3.0), (2.0, 7.0)]], posts=[(2.0, 0.0, 3.0)], spans=[], ground=lambda x, z: 1.0)
    got = fence_glb.sources([run], lambda r: donor)
    out = str(tmp_path / "fences.glb")
    glb_merge.merge(got, out)
    pts = [v for _, _, t in world_fit.glb_triangles(out, materials=True) for v in t]
    assert [(round(min(v[i] for v in pts), 2), round(max(v[i] for v in pts), 2)) for i in range(3)] == [(1.9, 2.1), (1.0, 1.5), (2.9, 7.1)]
    assert sum(len(p) for f, p in got if f.endswith("span.glb")) == 2, "two spans of 2.0, not four of 1.0"
