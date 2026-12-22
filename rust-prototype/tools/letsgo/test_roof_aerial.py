"""BUG-2f7c85f3 (Tower roof): FireRed's aerial is thin and short (of a 16 pixel cell: pole 4 wide, 19 high), never a pillar before the camera."""
import os
import tempfile

import import_letsgo_rooms as R


def test_the_aerial_has_fireds_own_measure():
    w, h, d = R.lamp_post_piece(os.path.join(tempfile.mkdtemp(), "a.glb"), 1.0, 2.0)[0]
    assert w <= 0.4 and d <= 0.4 and abs(h - 1.2) < 0.01
