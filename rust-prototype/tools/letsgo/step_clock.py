"""Wall-clock time of each step of one map's scenery import, and of a part process's start-up work, said in the import's log.

Why (row setup-areas-stage-chain, design SETUP-AREAS-CHAIN step 1): the log had no clock times and no per-step seconds, so nobody could say which
step of a slow map (Route 23, Celadon, Saffron, Pewter) takes the time. `import_letsgo_field.import_map` calls `StepClock.mark(name)` at the end of
each step; every second of the map falls into exactly one step, because a step is the time since the previous mark (the first since the start, the last
since the last mark to `finish`). A test holds the marks in the code to STEPS (test_step_clock.py).
"""
import functools
import os
import time

# The steps of one map's import, in the order import_map runs them. Each name is used by exactly one `clock.mark` in import_map (the last, `entry`, is
# the time from the last mark to `finish`).
STEPS = (
    'models',       # the map's models loaded and measured, the ground's first reading (up to the log line "N model(s); ledge cells")
    'heights',      # edge levelling, blending, softening, ledge ground, stairs: the map's height grid
    'entries',      # which model's band holds each entry, water kept under bridges, ponds
    'buildings',    # pass 1 and 2: doors paired with entries, a building for every entry, hidden buildings, grass patches
    'scenes',       # pass 3: each model's own scene, water, holes, ponds, ramps, the height file's contents (up to `made[mid]`)
    'cover',        # how much of each cell the models cover, boxes, rails, blocked cells with a side nothing shows
    'fill_pool',    # the kept file written and the neighbours' kept files read for the fills (up to area_rules.fill)
    'fill',         # area_rules.fill: which thing stands on each blocked cell
    'fill_meshes',  # each filling thing converted once and merged into the map's fills scene
    'census',       # the covered/bare census and the height file written
    'entry',        # ships, sea edges, the manifest entry, the footprint check
)

_STARTUP = {}      # name -> [seconds, calls]: work a part process does for every map or once for its first, not per step


def startup(name):
    """Decorator: the wall seconds of every call of the function are added to the process's start-up work `name`."""
    def wrap(fn):
        @functools.wraps(fn)
        def timed(*args, **kwargs):
            t0 = time.time()
            try:
                return fn(*args, **kwargs)
            finally:
                entry = _STARTUP.setdefault(name, [0.0, 0])
                entry[0] += time.time() - t0
                entry[1] += 1
        return timed
    return wrap


def startup_line(clear=True):
    """One log line: the start-up work of this process so far (a call inside a map's step is also inside that step's seconds)."""
    parts = ', '.join('%s %.1f s (%d call%s)' % (n, s, c, '' if c == 1 else 's') for n, (s, c) in sorted(_STARTUP.items())) or 'none timed'
    if clear:
        _STARTUP.clear()
    return 'start-up work of this process: ' + parts


_CALLS = {}      # name -> [seconds, calls]: the heavy calls inside a map's steps (a call inside another is in both)


def tally(name):
    """Decorator: the wall seconds of every call are added to `name`, said for each map (`calls_line`)."""
    def wrap(fn):
        @functools.wraps(fn)
        def timed(*args, **kwargs):
            t0 = time.time()
            try:
                return fn(*args, **kwargs)
            finally:
                entry = _CALLS.setdefault(name, [0.0, 0])
                entry[0] += time.time() - t0
                entry[1] += 1
        return timed
    return wrap


def calls_line(mid):
    """One log line for the map just made: what each timed call took since the last line, the most first."""
    parts = ', '.join('%s %.1f (%d)' % (n, s, c) for n, (s, c) in sorted(_CALLS.items(), key=lambda kv: -kv[1][0])) or 'none timed'
    _CALLS.clear()
    return '%s: calls (s): %s' % (mid, parts)


class phase:
    """Context manager: says one line when a phase of the import begins and one when it ends, each with the time of day, so every later
    saving is measured from the log (`field clock:` lines; nothing else of the run changes)."""

    def __init__(self, name, log=print, now=time.time):
        self.name, self.log, self.now = name, log, now

    def __enter__(self):
        self.t0 = self.now()
        self.log(clock_line(self.name, 'began', self.t0))
        return self

    def __exit__(self, *exc):
        t1 = self.now()
        self.log(clock_line(self.name, 'ended', t1, t1 - self.t0))
        return False


class Timeline:
    """The phases of a run one after another: `to(name)` ends the phase running (if any) and begins `name`; `end()` ends the last."""

    def __init__(self, log=print, now=time.time):
        self.log, self.now, self.current, self.t0 = log, now, None, None

    def to(self, name=None):
        t = self.now()
        if self.current is not None:
            self.log(clock_line(self.current, 'ended', t, t - self.t0))
        self.current, self.t0 = name, t
        if name is not None:
            self.log(clock_line(name, 'began', t))

    def end(self):
        self.to(None)


def run_timeline():
    """The Timeline of the field importer's run. A process that makes one part of a run (field_parts sets FR3D_LETSGO_FIELD_BASE) says
    nothing: it began phases it never ended, 158 lines of them in a run."""
    part = os.environ.get('FR3D_LETSGO_FIELD_BASE') is not None
    return Timeline((lambda line: None) if part else (lambda line: print(line, flush=True)))


def clock_line(name, event, t, seconds=None):
    """`field clock: <name> began|ended HH:MM:SS.s` (an end also says its seconds)."""
    return 'field clock: %s %s %s' % (name, event, clock_text(t)) + ('' if seconds is None else ', %.1f s' % seconds)


class Laps:
    """Where one map's minutes of a pass go: `lap(rule)` gives the rule the time since the lap before (or since the start)."""

    def __init__(self, now=time.time):
        self.now, self.seconds, self.since = now, {}, now()

    def lap(self, rule):
        t = self.now()
        self.seconds[rule] = self.seconds.get(rule, 0.0) + t - self.since
        self.since = t


def rule_lines(step, maps_seconds, began):
    """One `field clock:` line for each rule of a pass, most first: `maps_seconds` is each map's `Laps.seconds`. The time is the workers'
    seconds added up over the maps (with 4 workers the run's own minutes are about a quarter of it), and `began` the pass's start."""
    total, maps = {}, {}
    for one in maps_seconds:
        for rule, s in one.items():
            total[rule] = total.get(rule, 0.0) + s
            maps[rule] = maps.get(rule, 0) + 1
    return ['field clock: %s rule %s began %s, %.1f worker minutes over %d map(s)' % (step, rule, clock_text(began), total[rule] / 60.0, maps[rule])
            for rule in sorted(total, key=lambda r: (-total[r], r))]


def clock_text(t):
    return time.strftime('%H:%M:%S', time.localtime(t)) + ('%.1f' % (t % 1))[1:]


class StepClock:
    def __init__(self, now=time.time):
        self.now = now
        self.start = self.last = now()
        self.seconds = {}
        self._next = 0

    def mark(self, name):
        """Ends step `name`: the seconds since the previous mark (or the start) are its own. Steps are marked in STEPS' order, each once."""
        i = STEPS.index(name)
        if i < self._next or name == STEPS[-1]:
            raise ValueError('step %r marked out of order or twice (next is %r)' % (name, STEPS[self._next]))
        t = self.now()
        # A step the map's path skipped has no time of its own: it is 0 and the time falls into the step marked next.
        for skipped in STEPS[self._next:i]:
            self.seconds[skipped] = 0.0
        self.seconds[name] = t - self.last
        self.last = t
        self._next = i + 1

    def finish(self):
        """Ends the last step (`entry`) and returns the whole map's seconds. The steps' seconds then add up to it exactly."""
        t = self.now()
        for skipped in STEPS[self._next:-1]:
            self.seconds[skipped] = 0.0
        self.seconds[STEPS[-1]] = t - self.last
        self.last = t
        self.end = t
        return t - self.start

    def line(self, mid):
        total = self.end - self.start
        steps = ', '.join('%s %.1f' % (n, self.seconds[n]) for n in STEPS)
        return '%s: steps (s): %s; total %.1f s; from %s to %s' % (mid, steps, total, clock_text(self.start), clock_text(self.end))
