"""Setup goes on after a stop (D-1426, D-1454): the models. A model's record is the room record of goes_on.py, written after all its
files: what the model adds to its list sits in the record's `rooms`. A model whose record and files agree is not made again."""
import goes_on
import par


def kept(dest, name):
    """What a run before recorded for this model, or None (no record, a file gone or cut short, or not a run that goes on)."""
    got = goes_on.read(dest, name) if goes_on.on() else None
    return got[0]['rooms'] if got else None


def run(func, jobs, names, dest, finished, **how):
    """par.run_ordered over the jobs that have no record, each held one said by `finished` first and not handed to a worker (a worker
    that only reads a record would be measured as what a model takes). Results in the jobs' order."""
    results = [kept(dest, name) for name in names]
    for i, got in enumerate(results):
        if got:
            finished(i, jobs[i], got)
    rest = [i for i, got in enumerate(results) if not got]
    for i, got in zip(rest, par.run_ordered(func, [jobs[i] for i in rest], finished=finished, **how)):
        results[i] = got
    return results


def keep(dest, name, held, files):
    """`files`: the model's files, paths inside `dest`, all of them written."""
    if goes_on.on():
        goes_on.record(dest, name, dict(rooms=held, scaled=[], walls=[], left=[], copies=[], unbound={}), files)
