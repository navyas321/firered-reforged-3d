"""Import clock 1.3.1: the border pass cut a map's files once per neighbour and every cut asked `take_trees` of every file, which made the file's standing pieces again
(Celadon alone: over three minutes). The pieces are made once while the file's bytes stay what they were and again after a change. Made-up thing, no game files."""
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import standing_glb  # noqa: E402
import wet_rules  # noqa: E402
from test_seat_fill_held import thing  # noqa: E402

KINDS = ('tree', 'hedge', 'boulder')
NO_GROUND = lambda x, z: []      # noqa: E731


def made():
    folder = tempfile.mkdtemp()
    a = thing(folder)
    b = os.path.join(folder, 'b.glb')
    shutil.copy(a, b)
    return folder, [a, b]


def neighbours():
    # three neighbours' cells at water level -1: the first holds nothing, the second the tree at x 0, the third the tree at x 1
    return [{(40, 40): -1.0}, {(0, 0): -1.0}, {(1, 0): -1.0}]


def run(files, cache):
    out = []
    for sub in neighbours():
        for f in files:
            if not cache:
                wet_rules.forget_tree_pieces()
            out.append(wet_rules.take_trees(f, sub, NO_GROUND, kinds=KINDS))
    return out, [open(f, 'rb').read() for f in files]


def test_the_trees_taken_and_the_files_left_are_the_same():
    _, f1 = made()
    _, f2 = made()
    plain = run(f1, False)
    held = run(f2, True)
    assert held == plain
    assert any(feet for feet, _ in plain[0]), 'the made-up cells take a tree'


def test_the_pieces_are_made_once_for_a_file_that_stays_as_it_is():
    _, files = made()
    made_n = []
    real = standing_glb.Glb.pieces

    def counting(self, node, m):
        made_n.append(node)
        return real(self, node, m)
    standing_glb.Glb.pieces = counting
    try:
        wet_rules.forget_tree_pieces()
        for _ in range(4):
            wet_rules.take_trees(files[0], {(40, 40): -1.0}, NO_GROUND, kinds=KINDS)
        assert len(made_n) == 1, made_n      # four neighbours, one file that no cut changed
        wet_rules.take_trees(files[0], {(0, 0): -1.0}, NO_GROUND, kinds=KINDS)      # takes a tree: the file changes
        n = len(made_n)
        wet_rules.take_trees(files[0], {(40, 40): -1.0}, NO_GROUND, kinds=KINDS)
        assert len(made_n) == n + 1, 'made again for the changed file'
    finally:
        standing_glb.Glb.pieces = real
        wet_rules.forget_tree_pieces()
