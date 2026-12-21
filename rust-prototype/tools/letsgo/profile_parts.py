"""FR3D_PROFILE_PARTS=<dir>: every process of an import (the run's parent, and each part: one map) writes one cProfile file there when it ends, named
`<maps>-<pid>.prof` (`parent` for the run's own process). Unset: nothing is imported, timed or written, and Setup never sets it. Read a file with
`python -m pstats <file>`. Standard library only."""
import os


def run_named(name, call):
    """call() as it is, under cProfile when FR3D_PROFILE_PARTS names a folder: its file is `<name>-<pid>.prof` (the rooms import: one file for each room a worker
    makes, the run's parent writing `parent`)."""
    folder = os.environ.get('FR3D_PROFILE_PARTS')
    if not folder:
        return call()
    import cProfile
    os.makedirs(folder, exist_ok=True)
    pr = cProfile.Profile()
    try:
        return pr.runcall(call)
    finally:
        pr.dump_stats(os.path.join(folder, '%s-%d.prof' % (name[:80], os.getpid())))


def run(call, argv):
    """call() as it is, under cProfile when FR3D_PROFILE_PARTS names a folder. argv = the process's arguments (romfs, out, maps...)."""
    folder = os.environ.get('FR3D_PROFILE_PARTS')
    if not folder:
        return call()
    import cProfile
    os.makedirs(folder, exist_ok=True)
    maps = [a for a in argv[3:] if not a.startswith('--')]
    name = '-'.join(maps) if maps else 'parent'
    pr = cProfile.Profile()
    try:
        return pr.runcall(call)
    finally:
        pr.dump_stats(os.path.join(folder, '%s-%d.prof' % (name[:80], os.getpid())))
