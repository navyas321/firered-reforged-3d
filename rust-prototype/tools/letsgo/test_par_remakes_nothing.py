"""par.py is the run's queue and its memory figures: it changes no made file, so a figure changed in it makes neither the reading nor a
place again (a standing-world run made all 249 places again for one)."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'world'))

import make_zone  # noqa: E402
import read_cache  # noqa: E402


def tree(root, figure):
    for name, text in (('world/read.py', 'def units():\n    import par\n'), ('world/make_zone.py', 'import par\nimport shapes\n'),
                       ('shapes.py', 'HIGH = 1\n'), ('par.py', 'ROOM = %d\n' % figure)):
        path = root / name
        path.parent.mkdir(exist_ok=True)
        path.write_text(text)
    return str(root)


def test_a_changed_figure_in_par_remakes_nothing(tmp_path, monkeypatch):
    hashes = []
    for n, figure in enumerate((1, 2)):
        os.mkdir(tmp_path / str(n))
        root = tree(tmp_path / str(n), figure)
        monkeypatch.setattr(read_cache, 'HERE', root)
        hashes.append((make_zone.maker_code.__wrapped__(root), sorted(os.path.basename(p) for p in read_cache._closure(('world/read.py', 'world/make_zone.py')))))
    assert hashes[0] == hashes[1]
    assert 'par.py' not in hashes[0][1] and 'shapes.py' in hashes[0][1]
    (tmp_path / '1' / 'shapes.py').write_text('HIGH = 2\n')
    assert make_zone.maker_code.__wrapped__(str(tmp_path / '1')) != hashes[0][0], 'a module that makes files still counts'
