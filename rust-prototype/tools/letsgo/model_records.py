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
    that only reads a record would be measured as what a model takes). Results in the jobs' order. A model whose making runs out of
    memory (`func` must let MemoryError through) is made again alone; a second time the run ends, naming it."""
    results = [kept(dest, name) for name in names]
    for i, got in enumerate(results):
        if got:
            finished(i, jobs[i], got)
    rest = [i for i, got in enumerate(results) if not got]
    named = {id(jobs[i]): names[i] for i in rest}
    for i, got in zip(rest, par.run_ordered(func, [jobs[i] for i in rest], finished=finished, again_alone=True,
                                            again_name=lambda job: named[id(job)], **how)):
        results[i] = got
    return results


def _call(job):
    func, args, kwargs = job
    return func(*args, **kwargs)


def alone(name, func, *args, **kwargs):
    """func(*args, **kwargs) here, for a maker that makes its models one after another. Out of memory: once more in a process of its own
    (`func` and what it is given must be picklable); again: MemoryError naming `name`."""
    return par.run_ordered(_call, [(func, args, kwargs)], n=1, memory=True, again_alone=True, again_name=lambda job: name)[0]


def keep(dest, name, held, files):
    """`files`: the model's files, paths inside `dest`, all of them written."""
    if goes_on.on():
        goes_on.record(dest, name, dict(rooms=held, scaled=[], walls=[], left=[], copies=[], unbound={}), files)
