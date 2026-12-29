import os

import standing_world


def made(tmp_path, holder):
    """A made-up run mid-swap: the old file gone, the new one not yet laid, the lock held by `holder`."""
    world = tmp_path / 'run' / 'assets' / 'letsgo' / 'world'
    world.mkdir(parents=True)
    lock = tmp_path / 'run' / 'swap.pid'
    lock.write_text(str(holder))
    return world, lock


def test_a_swap_in_hand_is_waited_out(tmp_path):
    world, lock = made(tmp_path, os.getpid())
    waited = []

    def the_swap_ends(seconds):
        waited.append(seconds)
        (world / 'zone.json').write_text('whole')
        lock.unlink()

    with standing_world.reading(str(world), sleep=the_swap_ends):
        assert (world / 'zone.json').read_text() == 'whole'
        assert lock.read_text() == str(os.getpid()), 'a run that would swap now waits on the read'
    assert waited and not lock.exists()


def test_a_lock_of_a_run_that_is_gone_is_taken_over(tmp_path, monkeypatch):
    world, lock = made(tmp_path, 12345)
    monkeypatch.setattr(standing_world, 'alive', lambda pid: False)
    with standing_world.reading(str(world), sleep=lambda s: None):
        assert lock.read_text() == str(os.getpid())
    assert not lock.exists()


def test_where_no_world_stands_nothing_is_made(tmp_path):
    with standing_world.reading(str(tmp_path / 'none' / 'assets' / 'letsgo' / 'world')):
        pass
    assert not (tmp_path / 'none').exists()
