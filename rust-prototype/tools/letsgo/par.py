"""Workers for the Let's Go importers (Setup's import speed, 0.17.2).

A player's Setup and the developers' release proofs run these importers on one PC: they use every core but one, not one.
`workers()` says how many; the setting FR3D_IMPORT_WORKERS forces it (1 = the one-core run, in this process, exactly the
loop that was there before). Every user of the pool gives back the same files as the one-core run: a unit of work
(a room, a Pokemon, a picture, a part of the field) writes files nobody else writes, and its results come back
in the order the units were given, never the order they finished, so what is written afterwards is the same.
"""
import concurrent.futures
import concurrent.futures.process
import multiprocessing
import multiprocessing.connection
import os
import sys
import threading


class WorkerDied(RuntimeError):
    """A process of the pool ended while units were left: it could not start (its error is above it in the log) or it crashed."""


def workers(units=None, memory_each=0):
    """How many processes to use: FR3D_IMPORT_WORKERS when it is a whole number of 1 or more, else every core but one (at
    least 1). `units` caps it at the number of units of work; `memory_each` (bytes one worker may need) caps it at what the
    machine has free (or at most FR3D_IMPORT_MEMORY bytes: import_all.py gives each stage its share, since several run at once), so a PC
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
    result)` as its result comes back (in the order they finish). An error in a unit stops the run and is raised here; a worker
    process that ends while units are left stops it with `WorkerDied`, naming the process and its exit code."""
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
    # A worker is started with this process's sys.path (multiprocessing spawn's preparation data) and imports this module by name to
    # unpickle its work, so this module's own folder is on sys.path while the pool runs, whoever imported it and however (12-09:
    # import_battle_art took the folder off before its pool ran, and every worker died at start with "No module named 'par'").
    here = os.path.dirname(os.path.abspath(__file__))
    added = here not in sys.path
    if added:
        sys.path.insert(0, here)
    ex = pool(n, initializer, initargs)
    futures = {}
    stop_r, stop_w = multiprocessing.Pipe(duplex=False)
    dead = concurrent.futures.Future()
    whole = False
    try:
        for i, unit in enumerate(units):
            if started:
                started(i, unit)
            futures[ex.submit(func, unit)] = i
        # Every process of the pool has been started by now: the executor starts them as units are submitted (CPython
        # concurrent/futures/process.py `_adjust_process_count`, called by `submit`), never later. The executor alone does not
        # always see one end: with a large unit waiting in its call queue's pipe, a worker that died at start left the run waiting
        # for ever at no CPU (12-09, the battle pictures' import). So the processes themselves are watched.
        threading.Thread(target=_watch, args=(list(ex._processes.values()), stop_r, dead), daemon=True).start()
        left = set(futures)
        while left:
            done, _ = concurrent.futures.wait(left | {dead}, return_when=concurrent.futures.FIRST_COMPLETED)
            if dead.done():
                raise WorkerDied(dead.result())
            for fut in done:
                left.discard(fut)
                if isinstance(fut.exception(), concurrent.futures.process.BrokenProcessPool):
                    # The executor saw a process end first: the watcher sees it too, and names it.
                    raise WorkerDied(dead.result())
                i = futures[fut]
                results[i] = fut.result()
                if finished:
                    finished(i, units[i], results[i])
        whole = True
    finally:
        stop_w.send(None)
        if added:
            sys.path.remove(here)
        if whole:
            ex.shutdown(wait=True)
        else:
            # The run stops: its processes go. The call queue's feeder thread may be blocked writing a unit into its pipe, which no
            # process reads any more, and the executor's own thread waits for it (process.py terminate_broken -> join_thread): once the
            # processes have ended, this process lets go of the pipe's reading end, so the write fails and the feeder ends.
            processes = list(ex._processes.values())
            for p in processes:
                p.terminate()
            for p in processes:
                p.join()
            ex._call_queue.cancel_join_thread()
            ex._call_queue._reader.close()
            ex.shutdown(wait=False, cancel_futures=True)
    return results


def _watch(processes, stop, dead):
    """Waits for the pool's processes to end or for `stop`; a process that ended first sets `dead` to what is known of it."""
    ready = multiprocessing.connection.wait([p.sentinel for p in processes] + [stop])
    if stop in ready:
        return
    gone = [p for p in processes if p.sentinel in ready]
    dead.set_result('a worker process of the pool ended with units left (%s): it could not start or it crashed; its own error is in the '
                    'log above' % ', '.join('pid %d, exit code %s' % (p.pid, p.exitcode) for p in gone))
