"""D-1467: the rooms made almost one at a time in a player's Setup. A rooms worker keeps what it grew to; when it stands idle the next room
goes to it. The gate counted that idle worker's memory AND a whole new room on top (and let the idle one grow too), so with a share of the PC
(import_all gives the rooms 0.3 beside the maps) a finished room let no new one start until only one was left running."""
import par

GB = 1 << 30


class Held:
    def __init__(self, now):
        self.now = now

    def read(self):
        return self.now, self.now


def rooms(monkeypatch, tmp_path, share):
    monkeypatch.setenv(par.FIGURE_FILE_ENV, str(tmp_path / 'figure.txt'))
    monkeypatch.setenv('FR3D_IMPORT_MEMORY', str(int(share * GB)))
    monkeypatch.delenv('FR3D_IMPORT_MEMORY_FILE', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_RESERVE_GB', raising=False)
    gate = par.MemoryGate('rooms')
    gate.measure(2 * GB)      # the most a room's worker has held
    return gate


def test_a_room_that_goes_to_an_idle_worker_is_not_counted_twice(tmp_path, monkeypatch):
    """6.6 GB of share, three workers of 1.7 GB, one of them just done: three rooms fit (3 x 2 GB), and the third starts."""
    gate = rooms(monkeypatch, tmp_path, 6.6)
    workers = [Held(int(1.7 * GB))] * 3
    assert gate.may_start(2, workers, free=20 * GB), 'the third room goes to the worker that is idle'
    assert gate.may_start(1, workers, free=20 * GB)
    assert not gate.may_start(3, workers, free=20 * GB), 'a fourth would pass the share'


def test_the_commit_left_still_holds_a_room_back(tmp_path, monkeypatch):
    gate = rooms(monkeypatch, tmp_path, 64)
    workers = [Held(int(1.7 * GB))] * 3
    still = 3 * int(0.3 * GB)      # the two running rooms' workers and the idle one the new room goes to may each grow to 2 GB
    assert gate.may_start(2, workers, free=still + 1024)
    assert not gate.may_start(2, workers, free=still - GB // 10)


def test_idle_workers_that_fill_the_share_still_count(tmp_path, monkeypatch):
    gate = rooms(monkeypatch, tmp_path, 6)
    assert not gate.may_start(1, [Held(int(1.7 * GB))] * 4, free=20 * GB), 'two busy (2 GB each) and two idle (1.7 GB each) is 7.4 GB'
