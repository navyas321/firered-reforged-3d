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
