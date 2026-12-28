"""stop-named-not-fatal: a map whose own rule raises stops only itself.

A per-map step of the importer's last passes (the border pass, the wet rules, the late bare check, the walls) runs each map through `Guard`: when the map's own rule
raises, the files the map had before the step are put back (a step writes a map's files in place, so a copy is taken first), the unit returns a `Stopped` instead of
its result, and the run goes on with the other maps. The parent notes each stopped map with `note` and says them all at the end (`report`); the run's exit is
`EXIT_STOPPED` (3) when any stopped. A failure that is no map's own stops the run as before: no memory (MemoryError, par.WorkerDied), no disk (ENOSPC), the run being stopped.
Standard library only."""
import glb_stage
import contextlib
import errno
import os
import shutil
import tempfile
import time

EXIT_STOPPED = 3
KEEP = '.stop-keep'        # a folder of `out`: the files a step may have to put back, one folder per map and step, taken away when the unit ends (the shared folder: `keeping`)
STOPPED = []               # in the parent: [(map, step, error text)], in the order they were noted


class Stopped:
    """What a guarded unit returns in place of its result when the map's own rule raised (picklable: it comes back from a worker process)."""

    def __init__(self, mid, step, error):
        self.mid, self.step, self.error = mid, step, error


def not_the_maps(e):
    """True for a failure that is no map's own: memory, a full disk, the run being stopped."""
    return isinstance(e, (MemoryError, KeyboardInterrupt, SystemExit)) or (isinstance(e, OSError) and e.errno in (errno.ENOSPC, errno.EDQUOT))


def owned(out, mid, others=()):
    """The files of `out` that are map `mid`'s: named `<mid>_...`, but not another map's whose name starts with `mid_` (viridian_forest is not viridian's)."""
    longer = [o + '_' for o in others if o.startswith(mid + '_')]
    return sorted(f for f in os.listdir(out) if f.startswith(mid + '_') and not any(f.startswith(o) for o in longer)
                  and os.path.isfile(os.path.join(out, f)))


def make_folder(path, tries=5):
    """True when the folder `path` is there; False where it cannot be made after a few tries (Windows answers "access denied" for a folder just taken away, for a
    moment). A failure that is no map's own (memory, a full disk) is raised."""
    for n in range(tries):
        try:
            os.makedirs(path, exist_ok=True)
            return True
        except OSError as e:
            if not_the_maps(e):
                raise
            time.sleep(0.05 * (n + 1))
    return False


_HELD = set()      # in the parent: the shared folders a `keeping` round the present one holds


@contextlib.contextmanager
def keeping(out):
    """In the parent, round a pass of guarded units, and round the passes of a run that follow one another: the shared folder of copies is made ahead and taken
    away after the last unit, also when a stop ends it. No unit takes it away: one did while another was making its own folder in it, and Windows answered "access
    denied" (stop-keep-race). A `keeping` inside another leaves the folder to the outer one, so no pass makes it while it is being taken away. Where it cannot be
    made the pass goes on without it: each unit finds its own place (`own_folder`)."""
    path = os.path.abspath(os.path.join(out, KEEP))
    if path in _HELD or not os.path.isdir(out):
        yield
        return
    make_folder(path)
    _HELD.add(path)
    try:
        yield
    finally:
        _HELD.discard(path)
        shutil.rmtree(path, ignore_errors=True)


def own_folder(path, tries=5):
    """A unit's folder for its copies, empty (what a killed run left in it goes). Where it cannot be made after a few tries, a folder of the unit's own in the temp
    folder: the guard is never what stops a run."""
    shutil.rmtree(path, ignore_errors=True)
    return path if make_folder(path, tries) else tempfile.mkdtemp(prefix='stop-keep-')


class Guard:
    """`Guard(step, func, whole)(unit)`: func(unit) where unit[0] is the folder and unit[1] the map; a Stopped when the map's own rule raises, its files put back.
    `whole`: True: copy all the map's files first (a step that writes them in place); a tuple of file name endings: only those files; False: the step writes nothing
    before it can raise (held in memory, written at the end)."""

    def __init__(self, step, func, whole=True, others=()):
        self.step, self.func, self.whole, self.others = step, func, whole, tuple(others)

    def files(self, out, mid):
        names = owned(out, mid, self.others)
        return [f for f in names if f.endswith(self.whole)] if isinstance(self.whole, tuple) else names

    def __call__(self, unit):
        out, mid = unit[0], unit[1]
        keep = os.path.join(out, KEEP, '%s-%s' % (self.step.replace(' ', '_'), mid))
        before, held = None, {}
        if self.whole:
            before = self.files(out, mid)
            keep = own_folder(keep)
            for f in before:
                held[f] = hold(os.path.join(out, f), os.path.join(keep, f), link=self.whole is True)
        try:
            result = self.func(unit)
        except Exception as e:  # noqa: BLE001
            if not_the_maps(e) and not isinstance(e, MemoryError):
                raise
            if before is not None:      # also when memory ran out: the unit may be made again alone, from the files as they were
                for f in self.files(out, mid):
                    if f not in before:
                        os.remove(os.path.join(out, f))      # a file the stopped step made
                for f in before:
                    give_back(os.path.join(keep, f), os.path.join(out, f), held[f])
            if not_the_maps(e):
                raise
            return Stopped(mid, self.step, '%s: %s' % (type(e).__name__, e))
        finally:
            if before is not None:
                shutil.rmtree(keep, ignore_errors=True)      # the unit's own folder only
        return result


def stamp(path):
    st = os.stat(path)
    return st.st_size, st.st_mtime_ns


def hold(path, keep, link):
    """Keep a file as it is now: a hard link (no bytes copied; the steps write a file as a new one put in its place: glb_stage.put, os.replace) or, where
    that cannot be (`link` False, no links on the volume), a copy. Returns what to check before giving it back."""
    if link:
        try:
            os.link(path, keep)
            return True, stamp(path)
        except OSError:
            pass
    glb_stage.again(shutil.copy2, path, keep)
    return False, None


def give_back(keep, path, held):
    linked, was = held
    if linked and os.path.exists(path) and os.path.samefile(keep, path):
        if stamp(path) != was:
            raise RuntimeError('a step wrote %s in place; the file it had cannot be put back' % os.path.basename(path))      # no map's own failure: the run stops
        return      # not written at all
    glb_stage.again(os.replace, keep, path) if linked else glb_stage.again(shutil.copy2, keep, path)


def note(result):
    """In the parent: True when `result` is a Stopped (and it is kept for the end's report); the caller leaves that map as it was."""
    if isinstance(result, Stopped):
        STOPPED.append((result.mid, result.step, result.error))
        print('STOPPED MAP %s: step %s: %s' % STOPPED[-1], flush=True)      # said at once: the report at the end names it again, and a reader takes a map once
        return True
    return False


def report(log=print):
    """One line for each stopped map, all of them at once; returns how many."""
    for mid, step, error in STOPPED:
        log('STOPPED MAP %s: step %s: %s' % (mid, step, error))
    if STOPPED:
        log('%d map(s) stopped, not whole: %s' % (len(STOPPED), ', '.join(sorted({m for m, _, _ in STOPPED}))))
    return len(STOPPED)


def exit_code():
    return EXIT_STOPPED if STOPPED else 0


def left_out(step, wanted, made, say=print):
    """Names what a step was asked to make and did not, in a line of its own (none where all were made); gives those names."""
    wanted = set(wanted)
    missing = sorted(str(one) for one in wanted - set(made))
    if missing:
        say('%s: %d of %d not made: %s' % (step, len(missing), len(wanted), ', '.join(missing)))
    return missing
