"""The standing world read WHOLE or not at all. A world run lays its files in under the run folder's `swap.pid` (the lock holds the
pid of who has it, and one whose process is gone is taken over). A test that reads the world holds the same lock while it reads: it
waits out a swap in hand, and a run's swap waits the few seconds of the read."""
import contextlib
import ctypes
import os
import time


def alive(pid):
    if os.name != 'nt':
        return os.path.exists('/proc/%d' % pid)
    k = ctypes.windll.kernel32
    h = k.OpenProcess(0x1000, False, pid)      # PROCESS_QUERY_LIMITED_INFORMATION
    if not h:
        return False
    code = ctypes.c_ulong()
    k.GetExitCodeProcess(h, ctypes.byref(code))
    k.CloseHandle(h)
    return code.value == 259                   # STILL_ACTIVE


def _held_by(lock):
    try:
        with open(lock) as f:
            return f.read().strip()
    except OSError:
        return ''


@contextlib.contextmanager
def reading(world, sleep=time.sleep):
    """`world`: a made `world` folder (<run>/assets/letsgo/world). With no run folder there is nothing to wait for."""
    run = os.path.abspath(os.path.join(world, '..', '..', '..'))
    if not os.path.isdir(run):
        yield
        return
    lock, mine = os.path.join(run, 'swap.pid'), str(os.getpid())
    while True:
        try:
            with open(lock, 'x') as f:
                f.write(mine)
            break
        except FileExistsError:
            held = _held_by(lock)
            if held.isdigit() and not alive(int(held)):
                with contextlib.suppress(OSError):
                    os.remove(lock)
            else:
                sleep(1)
        except PermissionError:                # the holder is removing it this instant
            sleep(1)
    try:
        yield
    finally:
        if _held_by(lock) == mine:
            os.remove(lock)
