"""Workers for the Let's Go importers (Setup's import speed, 0.17.2).

A player's Setup and the developers' release proofs run these importers on one PC: they use every core but one, not one.
`workers()` says how many; the setting FR3D_IMPORT_WORKERS forces it (1 = the one-core run, in this process, exactly the
loop that was there before). Every user of the pool gives back the same files as the one-core run: a unit of work
(a room, a Pokemon, a picture, a part of the field) writes files nobody else writes, and its results come back
in the order the units were given, never the order they finished, so what is written afterwards is the same.
"""
import concurrent.futures
import multiprocessing
import os
import sys


def workers(units=None, memory_each=0):
    """How many processes to use: FR3D_IMPORT_WORKERS when it is a whole number of 1 or more, else every core but one (at
    least 1). `units` caps it at the number of units of work; `memory_each` (bytes one worker may need) caps it at what the
    machine has free (or at most FR3D_IMPORT_MEMORY bytes: import_all.py gives each stage its share, since several run at once), so a PC
    with little memory runs fewer workers instead of swapping."""
    n = forced_workers()
    if n is None:
        n = max(1, (os.cpu_count() or 2) - 1)
        if memory_each:
            free = memory_budget()
            if free:
                n = min(n, max(1, int(free // memory_each)))
    if units is not None:
        n = min(n, max(1, units))
    return n


def forced_workers():
    """FR3D_IMPORT_WORKERS when it is a whole number of 1 or more (a count given by hand), else None."""
    raw = os.environ.get('FR3D_IMPORT_WORKERS', '').strip()
    return int(raw) if raw.isdigit() and int(raw) >= 1 else None


def memory_budget():
    """The memory this stage's workers may hold together: what the machine has free now, or at most FR3D_IMPORT_MEMORY bytes (import_all.py
    gives each stage its share); 0 when neither can be read (then nothing is capped by it)."""
    free = free_memory()
    if os.environ.get('FR3D_IMPORT_MEMORY', '').isdigit():
        free = min(free, int(os.environ['FR3D_IMPORT_MEMORY'])) if free else int(os.environ['FR3D_IMPORT_MEMORY'])
    return free


def free_memory():
    """The physical memory not in use, in bytes; 0 when it cannot be read (then nothing is capped by it)."""
    try:
        if sys.platform == 'win32':
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong), ('total', ctypes.c_ulonglong),
                            ('free', ctypes.c_ulonglong), ('page_total', ctypes.c_ulonglong), ('page_free', ctypes.c_ulonglong),
                            ('virtual_total', ctypes.c_ulonglong), ('virtual_free', ctypes.c_ulonglong), ('extended', ctypes.c_ulonglong)]
            s = Status()
            s.length = ctypes.sizeof(Status)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(s))
            return int(s.free)
        return os.sysconf('SC_PAGE_SIZE') * os.sysconf('SC_AVPHYS_PAGES')
    except (OSError, ValueError, AttributeError):
        return 0


def start_worker(initializer=None, initargs=()):
    """What every pool process runs first: it works at below-normal priority (a player's PC is in use while Setup runs; the game or a
    browser keeps its share), then the caller's own `initializer`."""
    try:
        if sys.platform == 'win32':
            import ctypes
            ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(), 0x4000)   # BELOW_NORMAL_PRIORITY_CLASS
        else:
            os.nice(5)
    except (OSError, AttributeError):
        pass
    if initializer:
        initializer(*initargs)


def pool(n, initializer=None, initargs=()):
    """A pool of `n` processes (spawned: the same on Windows and elsewhere, and no forked state); each runs `initializer(*initargs)` once, first."""
    return concurrent.futures.ProcessPoolExecutor(max_workers=n, mp_context=multiprocessing.get_context('spawn'), initializer=start_worker,
                                                  initargs=(initializer, initargs))


def run_ordered(func, units, n=None, started=None, finished=None, initializer=None, initargs=()):
    """[func(unit) for unit in units], the units done by `n` processes (default `workers(len(units))`), the results in the
    units' own order. `func` must be a function a module defines at its top (a worker process imports it by name) and
    its units and results must be picklable. One process (n = 1, or one unit) runs the units here, one after another (after
    `initializer(*initargs)`, so a worker's own setup is the same either way).
    `started(i, unit)` is called, in this process, as unit i is handed to a worker (in the units' order); `finished(i, unit,
    result)` as its result comes back (in the order they finish). An error in a unit stops the run and is raised here."""
    units = list(units)
    n = workers(len(units)) if n is None else min(n, max(1, len(units)))
    results = [None] * len(units)
    if n <= 1:
        if initializer:
            initializer(*initargs)
        for i, unit in enumerate(units):
            if started:
                started(i, unit)
            results[i] = func(unit)
            if finished:
                finished(i, unit, results[i])
        return results
    with pool(n, initializer, initargs) as ex:
        futures = {}
        for i, unit in enumerate(units):
            if started:
                started(i, unit)
            futures[ex.submit(func, unit)] = i
        try:
            for fut in concurrent.futures.as_completed(futures):
                i = futures[fut]
                results[i] = fut.result()
                if finished:
                    finished(i, units[i], results[i])
        except BaseException:
            for fut in futures:
                fut.cancel()
            raise
    return results
