"""Workers for the Let's Go importers (Setup's import speed, 0.17.2).

A player's Setup and the developers' release proofs run these importers on one PC: they use every core but one, not one.
`workers()` says how many; the setting FR3D_IMPORT_WORKERS forces it (1 = the one-core run, in this process, exactly the
loop that was there before). Every user of the pool gives back the same files as the one-core run: a unit of work
(a room, a Pokemon, a picture, a part of the field) writes files nobody else writes, and its results come back
in the order the units were given, never the order they finished, so what is written afterwards is the same.

How many units run at once is also a matter of memory (D-776, the owner's 0.19.0 headline: imports died of MemoryError and took
the PC's other work with them). `MemoryGate` decides it from memory measured in the run itself, never from a figure set by hand:
the most a worker process has held, read from the workers, and the commit free on the PC at the moment a unit would start.
"""
import concurrent.futures
import concurrent.futures.process
import contextlib
import json
import multiprocessing
import os
import queue
import sys
import threading
import time


class WorkerDied(RuntimeError):
    """A process of the pool ended while units were left: it could not start (its own error is above it in the log) or it crashed."""


def workers(units=None, memory_each=0):
    """How many processes to use: FR3D_IMPORT_WORKERS when it is a whole number of 1 or more, else every core but one (at
    least 1). `units` caps it at the number of units of work; `memory_each` (bytes one worker may need) caps it at what the
    machine has free (or at most FR3D_IMPORT_MEMORY bytes, when a run is held to a figure by hand), so a PC
    with little memory runs fewer workers instead of swapping."""
    raw = os.environ.get('FR3D_IMPORT_WORKERS', '').strip()
    if raw.isdigit() and int(raw) >= 1:
        n = int(raw)
    else:
        n = max(1, (os.cpu_count() or 2) - 1)
        if memory_each:
            free = free_memory()
            if os.environ.get('FR3D_IMPORT_MEMORY', '').isdigit():
                free = min(free, int(os.environ['FR3D_IMPORT_MEMORY'])) if free else int(os.environ['FR3D_IMPORT_MEMORY'])
            if free:
                n = min(n, max(1, int(free // memory_each)))
    if units is not None:
        n = min(n, max(1, units))
    return n


def free_memory():
    """The physical memory not in use, in bytes; 0 when it cannot be read (then nothing is capped by it)."""
    try:
        if sys.platform == 'win32':
            return int(_memory_status().free)
        return os.sysconf('SC_PAGE_SIZE') * os.sysconf('SC_AVPHYS_PAGES')
    except (OSError, ValueError, AttributeError):
        return 0


def _memory_status():
    import ctypes

    class Status(ctypes.Structure):
        _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong), ('total', ctypes.c_ulonglong),
                    ('free', ctypes.c_ulonglong), ('page_total', ctypes.c_ulonglong), ('page_free', ctypes.c_ulonglong),
                    ('virtual_total', ctypes.c_ulonglong), ('virtual_free', ctypes.c_ulonglong), ('extended', ctypes.c_ulonglong)]
    s = Status()
    s.length = ctypes.sizeof(Status)
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(s)):
        raise ctypes.WinError()
    return s


def free_commit():
    """What the PC can still give its processes, in bytes, now. Windows: the commit left (GlobalMemoryStatusEx ullAvailPageFile),
    which is what an allocation fails on: a MemoryError comes when it is used up, whatever physical memory is free. Elsewhere:
    MemAvailable of /proc/meminfo."""
    if sys.platform == 'win32':
        return int(_memory_status().page_free)
    with open('/proc/meminfo') as f:
        for line in f:
            if line.startswith('MemAvailable:'):
                return int(line.split()[1]) * 1024
    raise OSError('/proc/meminfo has no MemAvailable')


class ProcessMemory:
    """The memory of one process, by its id: (what it holds now, the most it has held), in bytes. Windows: its commit
    (PagefileUsage, PeakPagefileUsage); the process is opened once and kept open, so the counters can still be read after it
    has ended (they live as long as a handle does), and `close` lets it go. Elsewhere: VmRSS and VmHWM of /proc/<id>/status;
    those end with the process, so an ended process holds 0 and its peak is the last one read while it ran."""

    def __init__(self, pid):
        self.pid, self.handle, self.last = pid, None, 0
        if sys.platform == 'win32':
            import ctypes
            k32 = ctypes.WinDLL('kernel32', use_last_error=True)
            k32.OpenProcess.restype = ctypes.c_void_p
            h = k32.OpenProcess(0x1000, False, pid)        # PROCESS_QUERY_LIMITED_INFORMATION
            if not h:
                raise ctypes.WinError(ctypes.get_last_error())
            self.handle, self._k32 = h, k32

    def read(self):
        if sys.platform == 'win32':
            import ctypes

            class Counters(ctypes.Structure):
                _fields_ = [('cb', ctypes.c_ulong), ('faults', ctypes.c_ulong), ('peak_working_set', ctypes.c_size_t),
                            ('working_set', ctypes.c_size_t), ('peak_paged_pool', ctypes.c_size_t), ('paged_pool', ctypes.c_size_t),
                            ('peak_nonpaged_pool', ctypes.c_size_t), ('nonpaged_pool', ctypes.c_size_t),
                            ('commit', ctypes.c_size_t), ('peak_commit', ctypes.c_size_t)]
            c = Counters()
            c.cb = ctypes.sizeof(Counters)
            if not self._k32.K32GetProcessMemoryInfo(ctypes.c_void_p(self.handle), ctypes.byref(c), c.cb):
                raise ctypes.WinError(ctypes.get_last_error())
            return int(c.commit), int(c.peak_commit)
        try:
            with open('/proc/%d/status' % self.pid) as f:
                fields = dict(line.split(':', 1) for line in f if ':' in line)
        except FileNotFoundError:
            return 0, self.last
        if 'VmRSS' not in fields:         # an ended process not yet reaped
            return 0, self.last
        now, peak = (int(fields[k].split()[0]) * 1024 for k in ('VmRSS', 'VmHWM'))
        self.last = max(self.last, peak)
        return now, self.last

    def close(self):
        if self.handle:
            import ctypes
            self._k32.CloseHandle(ctypes.c_void_p(self.handle))
            self.handle = None


def peak_memory():
    """The most this process has held so far, in bytes (ProcessMemory of itself)."""
    m = ProcessMemory(os.getpid())
    try:
        return m.read()[1]
    finally:
        m.close()


# The most one part of the field import has held in a real run ("field memory:" lines, a part's peak commit, one map to a part): route23 in the run of 1.3.2
# (12-21), "field memory: route23 6148087808 bytes at most". Only used to tell a player, before the field stage, that the memory it may take is below what its
# biggest map needs (`memory_note`); it decides nothing, the gate below still measures each run.
FIELD_LARGEST_PEAK = 6_148_087_808


def _gb(n):
    return '%.1f GB' % (n / (1 << 30))


def memory_note(free, share, largest=FIELD_LARGEST_PEAK):
    """The plain words Setup says before the field stage when the memory it may take (`share` of the `free` memory at the start; import_all.py gives 1.0,
    since what the other stages claim is taken off as they go) is below what the stage's biggest map needs at its peak (`largest`): how much is free,
    how much the biggest map needs, and what to do. None when it is enough, or when the free memory could not be read (free = 0). It says so and Setup goes on: it stops nothing."""
    if not free or free * share >= largest:
        return None
    return ('memory: this PC has about %s of memory free and the scenery step may use %s of it; its biggest map needs about %s at its peak. '
            'Close other programs (a browser, a game) now, or Setup will be slow or stop with "ran out of memory". Setup goes on.'
            % (_gb(free), _gb(int(free * share)), _gb(largest)))


def out_of_memory(what):
    """The error that ends a unit of work whose process ran out of memory (a MemoryError), named for the player: Setup's `stop_cause` shows the last
    line of the stage's last traceback, so this text is that line ("MemoryError: <what> ran out of memory ...") instead of a bare "MemoryError"."""
    try:
        left = ' (about %s of memory could still be given when it stopped)' % _gb(free_commit())
    except (OSError, ValueError, AttributeError):
        left = ''
    return MemoryError('%s ran out of memory%s: close other programs (a browser, a game) and run Setup again' % (what, left))


FIGURE_FILE_ENV = 'FR3D_IMPORT_FIGURE_FILE'


def gate_file(path, gate):
    """The figure file of the gate `gate` that sits beside the stage's own figure file `path` (`name.txt` -> `name-<gate>.txt`): one file per gate, so a
    pass of small units (the walls, the borders) never starts from the figure of a pass of large ones (the wet rules). No gate name: the stage's file."""
    if not path or not gate:
        return path
    root, ext = os.path.splitext(path)
    return '%s-%s%s' % (root, gate, ext)


def read_figure(path):
    """The figure a MemoryGate kept in `path` (bytes), or 0 when there is none or it cannot be read."""
    if not path:
        return 0
    try:
        with open(path, encoding='ascii') as f:
            raw = f.read().strip()
        return int(raw) if raw.isdigit() else 0
    except OSError:
        return 0


UNITS_SUFFIX = '.units.json'
MARGIN = 1.15      # a unit's kept figure is its own earlier peak plus this margin (a wrong low figure is an out-of-memory run)


def read_units(path):
    """The figure each unit kept in `path` + UNITS_SUFFIX ({unit name: bytes}), or {} when there is none or it cannot be read."""
    if not path:
        return {}
    try:
        with open(path + UNITS_SUFFIX, encoding='ascii') as f:
            raw = json.load(f)
        return {str(k): int(v) for k, v in raw.items() if isinstance(v, int) and v > 0}
    except (OSError, ValueError, AttributeError):
        return {}


def write_units(path, units):
    """Keeps each unit's own peak ({unit name: bytes}) for the next run (a file of its own, replaced whole); a folder that cannot be written keeps nothing."""
    if not path:
        return
    try:
        with open(path + UNITS_SUFFIX + '.part', 'w', encoding='ascii') as f:
            json.dump({str(k): int(v) for k, v in sorted(units.items())}, f)
        os.replace(path + UNITS_SUFFIX + '.part', path + UNITS_SUFFIX)
    except OSError:
        pass


def write_figure(path, figure):
    """Keeps `figure` in `path` for the next run (a file of its own, replaced whole); a folder that cannot be written keeps nothing."""
    try:
        with open(path + '.part', 'w', encoding='ascii') as f:
            f.write(str(int(figure)))
        os.replace(path + '.part', path)
    except OSError:
        pass


def reserve():
    """Bytes of the commit free now that the gate leaves for other programs beside each unit it starts: FR3D_IMPORT_RESERVE_GB, set by the line's own import
    (games and compiles run beside it); unset, as on a player's PC, nothing is held back."""
    return int(float(os.environ.get('FR3D_IMPORT_RESERVE_GB') or 0) * (1 << 30))


def keep_free():
    """Bytes of PHYSICAL memory a second unit must leave free: FR3D_IMPORT_KEEP_FREE_GB, set by the developers' world run (12-28: nineteen makers of a
    gigabyte each left 1 GB of 32 to the games and compiles beside them, for the commit, which the page file adds to, still said 24); unset, as on a
    player's PC, nothing."""
    return int(float(os.environ.get('FR3D_IMPORT_KEEP_FREE_GB') or 0) * (1 << 30))


# Where a developer's PC can read what a gate waits for (import_all.py names the folder, beside Setup's kept figures in the install's .setup-cache): one
# file a process, "<bytes> <since>", while a unit waits for memory. tools/install-memory.ps1 then leaves that much free beside our own runs (owner 12-31:
# Setup goes first). On a player's PC nothing reads it.
WAIT_ENV = 'FR3D_IMPORT_WAIT_DIR'


class SetupWait:
    """The file that says what this process's gate waits for. `say(need)`: the bytes of physical memory the refused unit and the running ones may still
    take, or None when nothing waits for memory (the file goes). Its age says it is current: it is written again at every look."""

    def __init__(self, folder=None):
        folder = os.environ.get(WAIT_ENV, '').strip() if folder is None else folder
        self.path = os.path.join(folder, 'gate-wait-%d.txt' % os.getpid()) if folder else None
        self.since = None

    def say(self, need):
        if not self.path:
            return
        try:
            if need is None:
                if self.since is not None:
                    self.since = None
                    os.remove(self.path)
                return
            if self.since is None:
                self.since = int(time.time())
            with open(self.path + '.part', 'w', encoding='ascii') as f:
                f.write('%d %d\n' % (need, self.since))
            os.replace(self.path + '.part', self.path)
        except OSError:
            pass      # a folder that cannot be written, or a reader holding the file: the next look writes it


# Setup runs Brilliant Diamond's importer beside Let's Go's (bd-models-beside). A gate sees only its own workers, so the two share a folder of claims:
# what each importer's process may still take (its running units' rest and the unit it has just let start), one file per process, read and written
# under one lock, so the same free memory is never given twice.
CLAIMS_ENV = 'FR3D_IMPORT_CLAIMS'
# Named for Brilliant Diamond's process alone: a file that is there while Let's Go's import runs. Until it is gone few of its units run at once
# (beside_cap) and BESIDE_RESERVE stays free beside them (one large map's growth), so Let's Go's maps keep the memory; after, all the memory allows.
BESIDE_ENV = 'FR3D_IMPORT_BESIDE'
BESIDE_RESERVE = 6 << 30


def total_memory():
    """The physical memory of the PC, in bytes."""
    if sys.platform == 'win32':
        return int(_memory_status().total)
    return os.sysconf('SC_PAGE_SIZE') * os.sysconf('SC_PHYS_PAGES')


def beside_cap():
    """2 units beside Let's Go on a PC with 32 GB (Windows reports a little less), 1 below that."""
    return 2 if total_memory() >= 28 << 30 else 1


def process_alive(pid):
    if sys.platform == 'win32':
        import ctypes
        k32 = ctypes.WinDLL('kernel32', use_last_error=True)
        k32.OpenProcess.restype = ctypes.c_void_p
        handle = k32.OpenProcess(0x1000, False, pid)        # PROCESS_QUERY_LIMITED_INFORMATION (never os.kill: on Windows it ends the process)
        if not handle:
            return ctypes.get_last_error() == 5             # refused: it is there
        code = ctypes.c_ulong()
        got = k32.GetExitCodeProcess(ctypes.c_void_p(handle), ctypes.byref(code))
        k32.CloseHandle(ctypes.c_void_p(handle))
        return not got or code.value == 259                 # STILL_ACTIVE
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        pass
    return True


@contextlib.contextmanager
def claims_lock(folder):
    """One process at a time, on a lock file of the folder. A lock that cannot be had within a few seconds raises OSError."""
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, 'claims.lock'), 'a+b') as f:
        f.seek(0)
        if sys.platform == 'win32':
            import msvcrt
            msvcrt.locking(f.fileno(), msvcrt.LK_LOCK, 1)
            try:
                yield
            finally:
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
        else:
            import fcntl
            fcntl.flock(f, fcntl.LOCK_EX)
            yield


def claim_file(folder, pid):
    return os.path.join(folder, 'claim-%d.txt' % pid)


def other_claims(folder):
    """What the other importers' processes have claimed, in bytes; the claim of a process that has ended is dropped."""
    total = 0
    for name in os.listdir(folder):
        if not (name.startswith('claim-') and name.endswith('.txt') and name[6:-4].isdigit()):
            continue
        pid = int(name[6:-4])
        if pid == os.getpid():
            continue
        if process_alive(pid):
            total += read_figure(os.path.join(folder, name))
        else:
            with contextlib.suppress(OSError):
                os.remove(os.path.join(folder, name))
    return total


class MemoryGate:
    """Whether one more unit of work may start now, from memory measured in this run, never from a figure set by hand.
    `measure(peak)` is told the most a worker process held by the end of a unit (a room, a map): the figure is the largest of
    those and of the peaks the workers have reached so far. Until one unit has been measured, one unit runs alone, unless a figure kept from an earlier run (below) or shipped with the importer
    (field_peaks.py, the field parts) stands in. Then another
    starts only when the commit free now (free_commit), less what the running workers may still take (each up to the figure, from
    what it holds now), leaves the figure for it, and the physical memory free does too (physical_holds); and, when FR3D_IMPORT_MEMORY gives this importer a share of the PC (import_all.py
    runs stages at once), only when what the workers hold, may still take and the new one's figure stay within that share.
    A unit is always let start while none of this importer's runs: an importer never waits for memory other programs hold."""

    def __init__(self, gate=None):
        self.measured = 0
        raw = os.environ.get('FR3D_IMPORT_MEMORY', '').strip()
        if raw and not raw.isdigit():
            raise ValueError('FR3D_IMPORT_MEMORY must be a whole number of bytes, not %r' % raw)
        self.share = int(raw) if raw else None
        # The most a unit of this importer has held in any earlier run on this PC (import_all.py names the file, in the stage's own assets
        # folder): until a unit of this run is measured it stands in for the measurement, so the first unit need not run alone (speed review
        # 12-14, the owner's OK). It is a measurement, never a figure set by hand, and only ever the largest seen, so it errs high; once this
        # run measures a unit, this run's own figure decides, as before.
        self.kept_file = gate_file(os.environ.get(FIGURE_FILE_ENV) or None, gate)
        self.kept = read_figure(self.kept_file)
        self.own = read_units(self.kept_file)      # each unit's own peak in an earlier run, by name (a part of the field, a map of the wet rules)
        # A first install has measured nothing: the world's zones start from the last whole import's peak of each (field_peaks.py), so a zone not yet made is
        # never taken for a small one. What this PC measures stands before it, and only that is kept.
        self.shipped = {}
        self.floor = 0      # the least one unit is ever taken for, whatever this run has measured so far
        self.needs = None      # the physical memory the last refused start wanted; None when it was not memory that refused it
        if gate == 'world':      # its units are 'world:<zone>'
            import field_peaks
            self.shipped = {'world:%s' % m: b for m, b in field_peaks.WORLD.items()}

    def measure(self, peak, unit=None, own=None):
        """A unit's peak. `unit` (a name): the unit's own peak `own` (`_measured`'s third; its worker's lifetime `peak` without one) is kept by
        name too (read_units), so the next run reserves each unit's own figure, not what an earlier unit of the same worker held."""
        self.measured = max(self.measured, peak)
        if unit is not None:
            self.own[unit] = int(own or peak)
            write_units(self.kept_file, self.own)
        if self.kept_file and self.measured > self.kept:
            self.kept = self.measured
            write_figure(self.kept_file, self.kept)

    def figure_for(self, *names):
        """The figure to reserve for a unit made of the units `names` (a part of several maps): the largest own peak among them plus MARGIN, or None
        when any of them has none (then the largest figure of any unit stands, as it always did)."""
        got = [self.own.get(n) or self.shipped.get(n) for n in names]
        if self.shipped and self.measured:      # a map the shipped figures do not know (one added since): the largest of them, never the small one just measured
            got = [g or max(self.shipped.values()) for g in got]
        if not got or not all(got):
            return None
        return int(max(got) * MARGIN)

    def current_share(self):
        """The bytes this importer may hold: the file FR3D_IMPORT_MEMORY_FILE names (import_all.py rewrites it when another stage ends and its share
        is let go) when there is one that reads, else FR3D_IMPORT_MEMORY as it was at the start."""
        path = os.environ.get('FR3D_IMPORT_MEMORY_FILE', '').strip()
        if path:
            try:
                with open(path, encoding='ascii') as f:
                    raw = f.read().strip()
                if raw.isdigit():
                    return int(raw)
            except OSError:
                pass
        return self.share

    def may_start(self, running, workers, free=None, figure=None, running_figures=None, paired=False):
        """_may_start, with what another importer beside this one claims (CLAIMS_ENV) taken off the free memory first and this one's claim
        written under the same lock; and, beside Let's Go's import (BESIDE_ENV), no more than beside_cap() units."""
        self.needs = None
        beside = beside_now()
        if beside and running >= beside_cap():
            return False
        self.extra = BESIDE_RESERVE if beside else 0
        folder = os.environ.get(CLAIMS_ENV, '').strip()
        if folder:
            try:
                with claims_lock(folder):
                    others = other_claims(folder)
                    given = (free_commit() if free is None else free) - others
                    ok = self._may_start(running, workers, given, figure, running_figures, paired, others=others, told=free)
                    write_figure(claim_file(folder, os.getpid()), self.still + (self.begin if ok else 0))
                    return ok
            except OSError:
                pass      # a folder that cannot be locked or read: this gate decides alone
        return self._may_start(running, workers, free, figure, running_figures, paired, told=free)

    def release(self):
        """This process claims nothing more (its pass of units is over)."""
        folder = os.environ.get(CLAIMS_ENV, '').strip()
        if folder:
            with contextlib.suppress(OSError):
                os.remove(claim_file(folder, os.getpid()))

    def _may_start(self, running, workers, free, figure, running_figures, paired, others=0, told=None):
        """`running`: the units of work running now; `workers`: ProcessMemory of each worker process that may hold memory now
        (running a unit or idle between units). A running unit whose worker is not among them yet (a process just started)
        may still take the whole figure. `free`: the commit free now (default free_commit()).
        `figure`: the bytes the unit that would start may take (figure_for), `running_figures`: the same for each running unit (in the order of
        `workers` when `paired` and there are as many; else only their sum counts against what the workers hold: a pool's workers are not tied to a unit). Left out, one figure serves all: the largest
        any unit has held (this run's, or the kept one), as before; a unit whose figure is not known takes that one."""
        start = max(self.measured or self.kept, self.floor)
        if running == 0 and not others:      # nothing runs here or beside: one always starts, so the run cannot stand
            self.still, self.begin = 0, figure or start
            return True
        self.still, self.begin = 0, 0
        if figure is None and not start:
            # nothing measured: a second unit waits; the first, beside another importer's claims, needs the reserve alone
            return running == 0 and (free_commit() if free is None else free) >= reserve() + self.extra
        held = [w.read() for w in workers]
        share = self.current_share()
        if figure is None and running_figures is None:
            # A worker that stands idle keeps what it grew to and the new unit goes to it: it is not counted a second time, and the other idle
            # ones grow no further. Busy after this start: the running units' workers and the new one's, taken as those that hold least (they
            # have the most to grow). Counted twice, a share of the PC let the rooms run almost one at a time (D-1467).
            figure = max([start] + [peak for _, peak in held])
            nows = sorted(now for now, _ in held)
            grows = sum(max(0, figure - now) for now in nows[:running + 1]) + figure * max(0, running + 1 - len(nows))
            self.still = sum(max(0, figure - now) for now in nows[:running]) + figure * max(0, running - len(nows))
            self.begin = grows - self.still
            if (free_commit() if free is None else free) - grows < reserve() + self.extra:
                self.needs = grows + others
                return False
            if running and not physical_holds(grows + others, told):      # one unit of its own always runs
                self.needs = grows + others
                return False
            return share is None or sum(nows) + grows <= share
        else:
            begin = figure or start
            each = [(f or start or begin) for f in (running_figures if running_figures is not None else [None] * running)]
            if paired and len(each) == len(held):
                still = sum(max(0, max(f, peak) - now) for f, (now, peak) in zip(each, held))
            else:
                still = max(0, sum(each) - sum(now for now, _ in held))
            still += begin * max(0, running - len(each)) if len(each) < running else 0
        self.still, self.begin = still, begin
        if (free_commit() if free is None else free) - still < begin + reserve() + self.extra:
            self.needs = still + begin + others
            return False
        # and the physical memory, by what the running units may still take from the workers that hold least (an idle worker's kept memory is
        # not theirs)
        most, nows = sorted(each, reverse=True), sorted(now for now, _ in held)
        taken = sum(max(0, f - now) for f, now in zip(most, nows)) + sum(most[len(nows):]) + begin * max(0, running - len(each))
        if running and not physical_holds(taken + begin + others, told):
            self.needs = taken + begin + others
            return False
        if share is not None and sum(now for now, _ in held) + still + begin > share:
            return False
        return True


def physical_holds(grows, given=None):
    """Whether the physical memory free holds `grows` bytes more and leaves keep_free(). The commit says nothing of it: the page file adds to
    the commit, and Setup's places filled 31.7 GB of memory while 30 GB of commit was still free (BUG-5e1a7c6a). Unread (0): it caps nothing.
    `given`: the memory free a caller of may_start gave, which stands for both kinds; the developers' keep-free reads the PC all the same."""
    free = free_memory() if given is None or keep_free() else given
    return not free or free - grows >= keep_free()


def beside_now():
    """Whether this importer runs beside Let's Go's and that one still runs."""
    mark = os.environ.get(BESIDE_ENV, '').strip()
    return bool(mark) and os.path.exists(mark)


def priority_class():
    """A worker's priority on Windows: below normal; idle beside Let's Go's import, which then takes the cores first."""
    return 0x40 if beside_now() else 0x4000      # IDLE_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS


def start_worker(initializer=None, initargs=(), pids=None):
    """What every pool process runs first: it works at below-normal priority (a player's PC is in use while Setup runs; the game or a
    browser keeps its share), says its process id on `pids` (a queue: run_ordered reads each worker's memory by it), then the
    caller's own `initializer`."""
    if pids is not None:
        pids.put(os.getpid())
    try:
        if sys.platform == 'win32':
            import ctypes
            ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(), priority_class())
        else:
            os.nice(5)
    except (OSError, AttributeError):
        pass
    if initializer:
        initializer(*initargs)


def pool(n, initializer=None, initargs=(), pids=None, fresh=False):
    """A pool of `n` processes (spawned: the same on Windows and elsewhere, and no forked state); each runs `initializer(*initargs)` once, first
    (and puts its process id on `pids`, a queue of the spawn context, when given). `fresh`: each process takes ONE unit and ends (Python 3.11 and later),
    so the most it held is that unit's own, never the sum of the units a reused worker has done before it (speed review rec 2)."""
    extra = {'max_tasks_per_child': 1} if fresh and sys.version_info >= (3, 11) else {}     # Python 3.11 and later (Setup's own is 3.12)
    return concurrent.futures.ProcessPoolExecutor(max_workers=n, mp_context=multiprocessing.get_context('spawn'), initializer=start_worker,
                                                  initargs=(initializer, initargs, pids), **extra)


SAMPLE_EVERY = 0.05      # seconds between the looks at a worker's memory while its unit runs


def _measured(func, unit):
    """func(unit) in a worker, with the most the worker process has held by its end (for MemoryGate), and the most it held WHILE this unit ran.
    The second is the unit's own: a worker's peak counter is its whole life's and Windows has no way to set it anew. Where the counter rose during
    the unit, the unit set the new figure and it is exact; where it did not, the unit stayed under an earlier unit's peak, and the most seen at the
    looks taken while it ran stands (a rise and fall between two looks is missed)."""
    memory = ProcessMemory(os.getpid())
    try:
        now, before = memory.read()
        seen, done = [now], threading.Event()

        def look():
            while not done.wait(SAMPLE_EVERY):
                seen.append(memory.read()[0])

        looking = threading.Thread(target=look, daemon=True)
        looking.start()
        try:
            got = func(unit)
        finally:
            done.set()
            looking.join()
        now, after = memory.read()
        return got, after, after if after > before else max(seen + [now])
    finally:
        memory.close()


class GateFigures:
    """What a gated pass of units says of its memory (BUG-5e1a7c6a): how many units waited at the gate and the longest wait, the lowest physical
    memory seen free beside the gate's floor, and the most one unit held by its own measure."""

    def __init__(self):
        self.since, self.waited, self.longest, self.lowest, self.own = {}, set(), 0.0, None, 0

    def refused(self, unit, now):
        """Unit `unit` was asked for at `now` seconds and the memory did not hold it."""
        self.waited.add(unit)
        self.since.setdefault(unit, now)

    def started(self, unit, now):
        if unit in self.since:
            self.longest = max(self.longest, now - self.since.pop(unit))

    def free(self, bytes_free):
        """The physical memory free at a look (0: it could not be read)."""
        if bytes_free:
            self.lowest = bytes_free if self.lowest is None else min(self.lowest, bytes_free)

    def said(self, floor):
        low = 'not read' if self.lowest is None else _gb(self.lowest)
        return ('; %d units waited at the gate, longest %.0f s; lowest physical memory free %s (the gate\'s floor %s); most one unit held %s'
                % (len(self.waited), self.longest, low, _gb(floor), _gb(self.own)))


def memory_line(peak_line, unit, peak):
    """The log's line for the most a worker had held by the end of `unit` (`run_ordered`'s `peak_line`: the unit's name), as the field's parts say theirs."""
    print('field memory: %s %d bytes at most' % (peak_line(unit), peak), flush=True)


class NoMemory:
    """What a unit under `run_ordered(again_alone=True)` returns in place of its result when its process ran out of memory (picklable)."""


class _Caught:
    """func(unit), a MemoryError returned as NoMemory, so the other units go on (picklable where `func` is)."""

    def __init__(self, func):
        self.func = func

    def __call__(self, unit):
        try:
            return self.func(unit)
        except MemoryError:
            return NoMemory()


@contextlib.contextmanager
def _own_folder_first():
    """While a pool runs, this module's own folder is FIRST on sys.path. A worker is started with this process's sys.path (multiprocessing
    spawn's preparation data) and imports this module by name to unpickle its work, so the folder must be there, whoever imported it and however
    (12-09: a system Python run of import_battle_art, which took the folder off before its pool ran, had every worker die at start with
    "No module named 'par'"; Setup's embedded Python lists the folder in its ._pth, make_payload.py). First: tools/letsgo_released holds modules of
    the same names (import_letsgo_field, terrain, world_fit), and with that folder ahead a worker imported the released one and died at start
    (12-21, a test process; a run of the importer itself has only its own folder on the path)."""
    here = os.path.dirname(os.path.abspath(__file__))
    added = sys.path[:1] != [here]
    if added:
        sys.path.insert(0, here)
    try:
        yield
    finally:
        if added:
            sys.path.remove(here)


def _again_alone(func, units, n, started, finished, initializer, initargs, memory, longest_first, gate, unit_key, fresh, peak_line=None, again_name=None):
    """run_ordered(again_alone=True): the run, then each unit that ran out of memory once more, alone in a new process."""
    late = []      # (place handed out, unit)

    def done(i, unit, result):
        if isinstance(result, NoMemory):
            late.append((i, unit))
        elif finished:
            finished(i, unit, result)
    results = run_ordered(_Caught(func), units, n, started, done, initializer, initargs, memory, longest_first, gate, unit_key, fresh, peak_line=peak_line)
    for i, unit in sorted(late, key=lambda x: x[0]):
        # the unit is (folder, map, ...) or (map, ...): named for the log
        name = again_name(unit) if again_name else unit_key(unit) if unit_key else ' '.join([gate or 'unit'] + [x for x in unit[:2] if isinstance(x, str) and os.sep not in x and '/' not in x])
        print('%s ran out of memory: made again alone' % name, flush=True)
        place = next(j for j, u in enumerate(units) if u is unit)
        try:
            with _own_folder_first(), pool(1, initializer, initargs) as ex:
                results[place] = ex.submit(func, unit).result()
        except MemoryError as e:
            raise out_of_memory(name) from e
        if finished:
            finished(i, unit, results[place])
    return results


def run_ordered(func, units, n=None, started=None, finished=None, initializer=None, initargs=(), memory=False, longest_first=None, gate=None, unit_key=None, fresh=False, again_alone=False,
                peak_line=None, again_name=None):
    """[func(unit) for unit in units], the units done by `n` processes (default `workers(len(units))`), the results in the
    units' own order. `func` must be a function a module defines at its top (a worker process imports it by name) and
    its units and results must be picklable. One process (n = 1, or one unit) runs the units here, one after another (after
    `initializer(*initargs)`, so a worker's own setup is the same either way).
    `memory`: a unit is handed to a worker only when MemoryGate lets it start (the first alone, then by the most a worker has held),
    so at most `n` run at once and fewer when the PC's memory would not hold them; else `n` run at once from the start.
    `started(i, unit)` is called, in this process, as unit i is handed to a worker (in the units' order); `finished(i, unit,
    result)` as its result comes back (in the order they finish). An error in a unit stops the run and is raised here; a worker process
    that ends while units are left (the executor's BrokenProcessPool) stops it with `WorkerDied`, naming each process and its exit code.
    Python 3.12 (Setup's embedded Python, make_payload.py; CI) raises that by itself. Python 3.10's executor can wait for ever instead
    when a large unit is queued (terminate_broken joins a feeder blocked on its pipe; fixed in 3.12): run the importers with 3.12.
    `longest_first(unit)`: a figure for how long a unit will take (a size of what it reads: nothing measured in this run); the units are handed to the
    workers by it, the largest first (equal figures in the units' own order), so a long unit does not begin last and end the run alone. The results are
    still returned in the units' own order; `started` and `finished` are given the unit's place in the order it was handed out.
    `unit_key(unit)` (memory only): the unit's name for MemoryGate's kept figures: a unit starts when ITS own peak of an earlier run (plus a margin) fits, each
    running unit reserves its own, and this run's peak of each is kept by name. `fresh` (memory only): a new process for each unit (see `pool`).
    `peak_line(unit)` (memory only): the unit's name in a "field memory:" line, said as each unit ends; it changes nothing the gate decides.
    `again_alone`: a unit that runs out of memory does not end the run: the others go on, then it is made once more, alone in a new process;
    `finished` is called for it then. It must leave its files as they were before it (stopped.Guard does). Out of memory again: MemoryError.
    `again_name(unit)`: what the log and that error call the unit (the gate's figures are not by it)."""
    units = list(units)
    if again_alone:
        return _again_alone(func, units, n, started, finished, initializer, initargs, memory, longest_first, gate, unit_key, fresh, peak_line, again_name)
    if longest_first is not None and len(units) > 1:
        order = sorted(range(len(units)), key=lambda i: -longest_first(units[i]))      # (sorted is stable: equal figures keep the units' order)
        got = run_ordered(func, [units[i] for i in order], n, started, finished, initializer, initargs, memory, None, gate, unit_key, fresh, peak_line=peak_line)
        results = [None] * len(units)
        for place, i in enumerate(order):
            results[i] = got[place]
        return results
    n = workers(len(units)) if n is None else min(n, max(1, len(units)))
    results = [None] * len(units)
    if n <= 1:
        if initializer:
            initializer(*initargs)
        for i, unit in enumerate(units):
            if started:
                started(i, unit)
            results[i] = func(unit)
            if peak_line and memory:
                memory_line(peak_line, unit, peak_memory())
            if finished:
                finished(i, unit, results[i])
        return results
    with _own_folder_first():
        if memory:
            return _run_gated(func, units, n, started, finished, initializer, initargs, results, gate, unit_key, fresh, peak_line)
        # The pool's processes as they were started (the executor starts them at `submit` and empties its own table once it is broken),
        # so a broken pool can name them.
        seen = {}
        with pool(n, initializer, initargs) as ex:
            futures = {}
            try:
                for i, unit in enumerate(units):
                    if started:
                        started(i, unit)
                    futures[ex.submit(func, unit)] = i
                    seen.update(ex._processes)
                for fut in concurrent.futures.as_completed(futures):
                    i = futures[fut]
                    results[i] = fut.result()
                    if finished:
                        finished(i, units[i], results[i])
            except concurrent.futures.process.BrokenProcessPool as e:
                for fut in futures:
                    fut.cancel()
                raise _died(seen, e) from e
            except BaseException:
                for fut in futures:
                    fut.cancel()
                raise
    return results


def _died(seen, e):
    """The WorkerDied for a broken pool: the processes that have ended, by their exit codes (the executor may still be stopping the others)."""
    ended = [(pid, p.exitcode) for pid, p in sorted(seen.items()) if p.exitcode is not None]
    return WorkerDied('a worker process of the pool ended with units left (%s): it could not start or it crashed; its own '
                      'error is in the log above (%s)' % (', '.join('pid %d, exit code %s' % x for x in ended) or 'none seen ended yet', e))


# A unit passed over this many times by later units that fitted is asked alone until it starts: the largest is never starved.
PASSED_OVER = 8


class Queue:
    """The units still to start, in their order. The first that the gate lets start goes (a small one does not wait behind a large one that
    memory does not hold), until one has been passed over PASSED_OVER times: then it alone is asked. With nothing running the gate lets the
    first start whatever its figure, so the run always goes on."""

    def __init__(self, count):
        self.waiting, self.passed = list(range(count)), {}

    def __bool__(self):
        return bool(self.waiting)

    def take(self, figure_of, asks, refused):
        """The unit that starts now, taken off the queue, or None. `figure_of(i)`: the unit's figure (None: not known); `asks(i)`: whether the
        gate lets it start; `refused(i)`: told of each it did not. A figure no smaller than one already refused is not asked again."""
        least = None
        for place, i in enumerate(self.waiting):
            figure = figure_of(i)
            if least is None or (figure is not None and figure < least):
                if asks(i):
                    for passed in self.waiting[:place]:
                        self.passed[passed] = self.passed.get(passed, 0) + 1
                    del self.waiting[place]
                    return i
                refused(i)
                if figure is None:      # the same figure for every unit: none later fits either
                    return None
                least = figure
            if self.passed.get(i, 0) >= PASSED_OVER:
                return None
        return None


def _run_gated(func, units, n, started, finished, initializer, initargs, results, gate=None, unit_key=None, fresh=False, peak_line=None):
    """run_ordered(memory=True) with more than one process: the units handed out one by one as MemoryGate lets them start."""
    pids = multiprocessing.get_context('spawn').Queue()
    name = gate or getattr(func, '__name__', 'units')
    gate, procs, futures, queued, seen = MemoryGate(gate), {}, {}, Queue(len(units)), {}
    # D-1466: what held the pool back, for its `timing:` line: each unit's seconds from handed out to back, and the seconds a unit waited.
    began, out_at, ran, held_worker, held_memory = time.monotonic(), {}, 0.0, 0.0, 0.0
    figures, waiter = GateFigures(), SetupWait()
    try:
        with pool(n, initializer, initargs, pids, fresh) as ex:
            try:
                while queued or futures:
                    while True:
                        try:
                            pid = pids.get_nowait()
                        except queue.Empty:
                            break
                        procs[pid] = ProcessMemory(pid)
                    def figure_of(i):
                        return None if unit_key is None else gate.figure_for(unit_key(units[i]))

                    def asks(i):
                        if unit_key is None:
                            return gate.may_start(len(futures), list(procs.values()))
                        return gate.may_start(len(futures), list(procs.values()), figure=figure_of(i),
                                              running_figures=[figure_of(j) for j in futures.values()])
                    while queued and len(futures) < n:
                        i = queued.take(figure_of, asks, lambda j: figures.refused(j, time.monotonic()))
                        if i is None:
                            break
                        if started:
                            started(i, units[i])
                        futures[ex.submit(_measured, func, units[i])] = i
                        out_at[i] = time.monotonic()
                        figures.started(i, out_at[i])
                        seen.update(ex._processes)
                    # Held back by memory, the gate is asked again each second (other programs may let memory go); else the next result.
                    waits_for = None if not queued else 'worker' if len(futures) >= n else 'memory'
                    since = time.monotonic()
                    figures.free(free_memory())
                    waiter.say(gate.needs if waits_for == 'memory' else None)
                    done, _ = concurrent.futures.wait(futures, timeout=1.0,      # a look at the memory each second, to the last unit
                                                      return_when=concurrent.futures.FIRST_COMPLETED)
                    if waits_for == 'worker':
                        held_worker += time.monotonic() - since
                    elif waits_for == 'memory':
                        held_memory += time.monotonic() - since
                    for fut in done:
                        i = futures.pop(fut)
                        ran += time.monotonic() - out_at.pop(i)
                        results[i], peak, own = fut.result()
                        figures.own = max(figures.own, own)
                        gate.measure(peak, unit=None if unit_key is None else unit_key(units[i]), own=own)
                        if peak_line:
                            memory_line(peak_line, units[i], peak)
                        if unit_key is not None:      # the log keeps each unit's own peak: what start figures are taken from (field_peaks.py)
                            print('unit memory: %s %d bytes at most' % (unit_key(units[i]), own), flush=True)
                        if finished:
                            finished(i, units[i], results[i])
            except concurrent.futures.process.BrokenProcessPool as e:
                for fut in futures:
                    fut.cancel()
                raise _died(seen, e) from e
            except BaseException:
                for fut in futures:
                    fut.cancel()
                raise
    finally:
        gate.release()
        waiter.say(None)
        wall, share = time.monotonic() - began, gate.current_share()
        print('%s timing: %d units, %.1f at once on average, held %.0f s for a free worker, %.1f s by the memory gate; largest unit %.1f GB%s%s'
              % (name, len(units), ran / wall if wall else 0, held_worker, held_memory, max(gate.measured, gate.floor) / (1 << 30),
                 '' if share is None else ', share %.1f GB' % (share / (1 << 30)), figures.said(keep_free())), flush=True)
        for m in procs.values():
            m.close()
        pids.close()
        pids.join_thread()
    return results
