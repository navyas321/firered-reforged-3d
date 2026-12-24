"""The scenery import's parts, made by several processes at once (Setup's import speed, 0.17.2).

import_letsgo_field.py makes the new maps in parts (a part is a run of maps one process makes one after another: the memory of a
run grows with each map). What a map reads of another map is that map's own files and nothing a process holds (R1, design
SETUP-BY-AREA section 5): the height file of each neighbour BEFORE it in the table, to be levelled to it, and the kept file
(`<map>_kept.json`) of each map before it in the table that its fills take from. So what a part makes does not depend on which
maps are in it nor on how the parts are scheduled. A part waits for the EARLIER parts holding such a map (`dependencies`); nothing of a
LATER part is read. Several parts that do not wait for each other run at once, each in a folder of its own (its output
and its work folder), with only those maps' height and kept files in its output folder. How many run at once is also a matter of
memory (par.MemoryGate): the first part runs alone until one map of it is made; then a part starts only when the PC's commit free now,
less what the running parts may still take, holds the most a part process has held so far (each part process says its own peak as
each of its maps is made: "field memory: <map> <bytes> bytes at most"). The finished part's files are moved into the
output folder and its entries put into scenery.json in the parts' own order, so the files are the files of one process.
Which keys of those two files a map's import reads is pinned in import_letsgo_field.py (HEIGHT_READS, edge_band); an update asks, as each
reader's turn comes, whether that changed (run_parts' `keep`, import_letsgo_field.Cascade).
"""
import glb_stage
import json
import traceback
import errno
import os
import re
import shutil
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import par  # noqa: E402
import step_clock  # noqa: E402

FIELD_LINE = re.compile(r'^field: (\S+) \((\d+) of (\d+)\)\s*$')
MEMORY_LINE = re.compile(r'^field memory: (\S+) (\d+) bytes at most\s*$')     # a part process's own peak, said as each of its maps is made
TIME_LINE = re.compile(r'^field time: (\S+) ([\d.]+) s, peak (\d+) bytes, (\d+) model\(s\)\s*$')     # one line per map at its end: its seconds, its process's peak, the models it kept
SLOWEST = 10      # how many maps the table at the end of the run lists
STOP_LINE = re.compile(r'^STOP (\S+): ')     # FR3D_FIELD_COLLECT=1: a map's stop, said by the process that made it
STOPS = []                                    # the STOP lines the parent has seen from its parts (a proof job's list)
NO_MEMORY_LINE = re.compile(r'^(\S+\.)?MemoryError\b')      # the last line of a part that ran out of memory (par.out_of_memory)


def time_line(mid, seconds, peak, models):
    """The line a part says as each of its maps ends (TIME_LINE): the map, its seconds, the most its process has held (commit, bytes) and how many models it kept."""
    return f'field time: {mid} {seconds:.1f} s, peak {peak} bytes, {models} model(s)'


def slowest_table(rows, n=SLOWEST):
    """The table of the slowest maps, one line each, slowest first: rows are (map, seconds, peak bytes, models). Empty when no map said its line."""
    ordered = sorted(rows, key=lambda r: (-r[1], r[0]))[:n]
    return [f'field slowest: {k + 1:2d}. {m} {s:.1f} s, peak {p / (1 << 30):.2f} GB, {c} model(s)' for k, (m, s, p, c) in enumerate(ordered)]


def collecting():
    """stop-named-not-fatal: always. Each map's own stop is said as "STOP <map>: <message>" and the run goes on, so one run lists every map that stops (Setup
    too: it finishes with the other maps made); `finish_collecting` hands the list to stopped.py, whose report ends the run with exit code 3. What is no
    map's own (no memory, a full disk, a killed worker) still stops the run (`attempt`)."""
    return True


def not_the_maps(stop):
    """A stop that is no map's own: no memory, a full disk."""
    return isinstance(stop, MemoryError) or (isinstance(stop, OSError) and stop.errno in (errno.ENOSPC, errno.EDQUOT))


def attempt(mid, make, say=lambda line: print(line, flush=True)):
    """(True, what `make()` returns), or, when `make` stops on the map's own account (a SystemExit or any error), (False, None) after saying "STOP <mid>: <message>".
    No memory and a full disk are raised: they are the run's, not the map's."""
    try:
        return True, make()
    except (SystemExit, Exception) as stop:
        if not_the_maps(stop):
            if isinstance(stop, MemoryError):
                raise par.out_of_memory(f'field: {mid}') from stop      # Setup's stop shows this line, not a bare "MemoryError"
            raise
        say(f'STOP {mid}: {type(stop).__name__}: {stop}')
        if not isinstance(stop, SystemExit):      # an error no rule named: where it happened, so that the next run's line names itself
            for f in traceback.extract_tb(stop.__traceback__)[-4:]:
                print(f'  at {os.path.basename(f.filename)}:{f.lineno} in {f.name}: {f.line}', flush=True)
        return False, None


def note(line):
    """The parent takes a STOP line a part said into its list."""
    if STOP_LINE.match(line):
        STOPS.append(line)


def kill_part(proc):
    """End a part and everything it started: its process tree, and its pool workers when the part is already dead (they are then no longer in
    its tree on Windows, and they keep the part's output pipe open, so the parent's read of it never ends: sea1, 12-17, 16 minutes). Workers
    are found by the parent id every multiprocessing child has on its command line."""
    pid = proc.pid
    if os.name == 'nt':
        if proc.poll() is None:      # a dead part's number may be another process's by now: only a live one is ended by number
            subprocess.run(['taskkill', '/PID', str(pid), '/T', '/F'], capture_output=True)
        subprocess.run(['powershell', '-NoProfile', '-Command',
                        "Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'parent_pid=%d(\\D|$)' } | ForEach-Object { taskkill /PID $_.ProcessId /T /F | Out-Null }" % pid],
                       capture_output=True)
    elif proc.poll() is None:
        proc.kill()


def run_part(cmd, env):
    """One part in a process, its output shown as it comes. Collecting, the STOP lines are noted on the way; a part that fails still stops the run."""
    if not collecting():
        subprocess.run(cmd, check=True, env=env)
        return
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding='utf-8', errors='replace', bufsize=1, env=env)

    def pump():
        for raw in proc.stdout:
            line = raw.rstrip('\r\n')
            print(line, flush=True)
            note(line)
    reader = threading.Thread(target=pump, daemon=True)
    reader.start()
    code = proc.wait()
    # The pipe ends when the part AND everything that holds it ends: a pool worker or helper left running by a part that is over keeps it open, and a read
    # to the pipe's end never returned (sea1, 12-17, 16 minutes). The part's own end ends the wait: its lines get a few seconds to arrive, then what still
    # holds the pipe is ended (kill_part) and the reader let go.
    reader.join(10)
    if reader.is_alive():
        kill_part(proc)
        reader.join(10)
    if code:
        raise subprocess.CalledProcessError(code, cmd)


def finish_collecting(add):
    """The maps a part said it stopped: handed to `add(map, message)` (stopped.STOPPED), which ends the run with exit 3 after the last passes. Nothing when none stopped."""
    for line in STOPS:
        mid, _, text = line[len('STOP '):].partition(': ')
        add(mid, text)


def partition(order, v1_maps, size=1):
    """The parts: by default every map its own part (row setup-areas-stage-chain: the longest wait was a chain of PARTS, 2662 s, while the chain of
    MAPS with today's edges is 1666 s; what a map reads of another is that map's files, so a part of one map reads the same). The maps are in the order
    the parts always held them: the maps up to Route 25, then V-1's maps (Vermilion City and Routes 5, 6 and 11), then the rest. With `size` above 1
    (FR3D_LETSGO_FIELD_PART_SIZE, for a byte-for-byte comparison with the older cut) the maps up to Route 25 are one part, V-1's another, and the rest are
    in parts of `size`."""
    cut = order.index('route25') + 1 if 'route25' in order else len(order)
    rest = order[cut:]
    v1 = [m for m in rest if m in v1_maps]
    later = [m for m in rest if m not in v1_maps]
    if size <= 1:
        return [[m] for m in order[:cut] + v1 + later]
    return [p for p in [order[:cut], v1] + [later[i:i + size] for i in range(0, len(later), size)] if p]


def dependencies(parts, neighbours):
    """{part index: the indexes of the earlier parts it waits for}: those holding a map one of its maps reads (`neighbours` {map: the maps it is
    beside or takes fills from})."""
    where = {m: i for i, part in enumerate(parts) for m in part}
    out = {}
    for j, part in enumerate(parts):
        out[j] = {where[n] for m in part for n in neighbours.get(m, ()) if n in where and where[n] < j}
    return out


def chains(deps):
    """{part: how many parts stand in the longest chain behind it, itself counted} (deps: `dependencies`: a part waits only for earlier ones).
    Ready parts are handed out by it, so the maps that others wait for do not start last."""
    length = {j: 1 for j in deps}
    for j in sorted(deps, reverse=True):
        for d in deps[j]:
            length[d] = max(length[d], length[j] + 1)
    return length


def read_json(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def kept_line(maps, why, n, total):
    """The progress line of a part an update keeps as the folder holds it (`run_parts`' `keep`): counted like a map begun, so Setup's count
    still runs to its end ("field: <map> kept, <why> (n of N)")."""
    return 'field: %s kept, %s (%d of %d)' % (' '.join(maps), why, n, total)


def run_parts(parts, neighbours, out, work, launch, say=print, workers=None, released=(), keep=None, first=(), finished=None):
    """Makes every part and puts the result into `out` (which holds what the released importer made: the maps `released`, which a part may
    be beside). `launch(index, part, part_out, part_work, base)` starts the process of a part and returns a subprocess.Popen whose output
    (stdout and stderr in one) is read here; the lines "field: <map> (n of N)" it prints are numbered here by the maps begun so far, in
    whichever part. `workers` (default par.workers) is the most parts run at once; par.MemoryGate decides each start within it, from the
    most a part process has held as each of its maps ends (its "field memory:" line, said by the process itself). A process that fails stops
    the run: the others are ended and the error raised. Returns nothing; scenery.json in `out` then holds the released maps' entries and
    each part's, in the parts' order.
    `keep(part, made[, snapshots])` (an update that names some maps: import_letsgo_field.Cascade.keep) is asked once for each part, as soon as every part
    it waits for is done or (edge-early) running with its edge final, and before it starts; `made` is the maps of the parts made and done in this run, and those
    running with their edge final, whose folders are `snapshots` {map: the part's folder} (the argument is left out when there are none). None: the part is made. Else it is
    why the part is not made: it counts as done at once, its maps' files stay as `out` holds them, and `kept_line` is said. Unset, every
    part is made, as before.
    `first`: maps in a fixed order of preference. While no unit has been measured (par.MemoryGate: no figure of this run or a kept one) and nothing runs, the
    part of the first of them that reads no earlier map starts instead of the part that is first in the table, so the unit that runs alone is a quick one
    and the memory is measured in seconds; a map reads only maps before it (R1), so the files are the same whichever part goes first. When `keep` asks (an update names its maps and holds the readers' files) the part
    that goes first is chosen among the parts to be made that read no earlier part that is made (quickest_to_make): the one `first` names, else the one with the fewest maps."""
    deps = dependencies(parts, neighbours)
    behind = chains(deps)
    # EDGE-EARLY: a part waits for the earlier parts it reads of only until each has said its edge data is final (`<map>_edge.done` in its folder), not until it
    # ends; off with FR3D_FIELD_EDGE_EARLY=0. An update's `keep` (Cascade) is asked at that same moment: what it compares of a map still running is its
    # edge snapshot (`<map>_edge.json`, `<map>_kept.json` in the part's folder), exactly the files the maps beside it read, equal to the final ones.
    early = os.environ.get('FR3D_FIELD_EDGE_EARLY', '1') != '0'
    where = {m: i for i, part in enumerate(parts) for m in part}
    total = sum(len(p) for p in parts)
    bases = [sum(len(p) for p in parts[:j]) for j in range(len(parts))]
    capacity = par.workers(len(parts)) if workers is None else max(1, min(workers, len(parts)))
    gate = par.MemoryGate('field-parts')
    manifest_path = os.path.join(out, 'scenery.json')
    base_entries = read_json(manifest_path) if os.path.exists(manifest_path) else {}
    entries = {}                    # map -> its manifest entry, from the parts done
    done, running, pending = set(), {}, list(range(len(parts)))
    made_maps, asked = set(), set()     # the maps of the parts made and done; the parts `keep` was asked about
    lock = threading.Lock()
    # KEEP-GOING (dev line imports only: FR3D_FIELD_KEEP_GOING=1; Setup never sets it, and without it nothing below differs from a run that stops at the first
    # failed part): a failed part does not end the run. Its maps are said "field: FAILED <maps> rc <code>" and collected, a part that waits for it goes on as
    # if it were done (it reads that part's files as they lie in `out`: the dev run starts from a copy of the last release's assets), every other part is made,
    # and at the end the run raises once, naming every failed map, after writing <work>/field-failed.json.
    keep_going = os.environ.get('FR3D_FIELD_KEEP_GOING') == '1'
    failed = []                     # (maps, return code) of the parts that failed under keep-going
    begun = [0]
    numbers = {}                    # map -> the number its progress line was given: a map made again keeps it
    short = set()                   # the parts that said they ran out of memory
    alone = []                      # import-memory-stop: those parts, to be made again one at a time, each with nothing beside it
    again = set()                   # the parts on that second turn: a second MemoryError ends the run
    map_times = []                  # (map, seconds, peak bytes, models) from each map's "field time:" line, for the table of the slowest
    # Where the run's time goes (row setup-takes-68-min-areas-stage-46: measured first, nothing cut by a guess): per part when it began and how long it
    # ran, and for the whole run how long parts waited, each moment counted once under the one reason no pending part could start: none was ready,
    # its parts it reads of not done (dependencies); else all workers busy (capacity); else the memory gate said no (memory). Said through `say` as "field timing:" lines; no file depends on any of it.
    clock = time.monotonic
    t_begin = clock()
    began, ran = {}, {}
    held_for = {'capacity': 0.0, 'memory': 0.0, 'dependencies': 0.0}
    busy_seconds = [0.0]                # the sum over time of the parts running: its mean is busy_seconds / elapsed
    stamp = [t_begin, None, 0]          # the last look at the clock, the reason a part was held then (None: none was), the parts running then

    def edge_part(n):
        """The running part that makes map `n` when every map of it has said its edge data is final, else None."""
        if not early or n in entries:      # (a map in `base_entries` but made in this run, an update's, is still read from its snapshot: `out` holds the old files)
            return None
        k = where.get(n)
        if k is None or k not in running:
            return None
        return k if all(os.path.exists(os.path.join(running[k][2], m + '_edge.done')) for m in parts[k]) else None

    def ready_to_start(j):
        """Every part `j` reads of is done, or (edge-early) running with its edge final."""
        return all(d in done or (early and d in running and edge_part_of(d)) for d in deps[j])

    def edge_part_of(d):
        return all(os.path.exists(os.path.join(running[d][2], m + '_edge.done')) for m in parts[d])

    def start(j):
        part = parts[j]
        part_out = os.path.join(work, 'part%d' % j, 'out')
        part_work = os.path.join(work, 'part%d' % j, 'work')
        shutil.rmtree(os.path.join(work, 'part%d' % j), ignore_errors=True)      # what a run that died left (an edge marker of the old part) never stands for this one
        os.makedirs(part_out, exist_ok=True)
        os.makedirs(part_work, exist_ok=True)
        seeded = {}
        beside = {n for m in part for n in neighbours.get(m, ()) if n not in part}
        for n in sorted(beside):
            early_from = edge_part(n)
            if early_from is not None:       # EDGE-EARLY: the part making `n` is running and has said its edge is final: its snapshot stands for its height file
                src = os.path.join(running[early_from][2], n + '_edge.json')
                glb_stage.again(shutil.copy2, src, os.path.join(part_out, n + '_height.json'))
                kept = os.path.join(running[early_from][2], n + '_kept.json')
                if os.path.exists(kept):
                    glb_stage.again(shutil.copy2, kept, os.path.join(part_out, n + '_kept.json'))
                seeded[n] = {'edge_early': True}
            elif n in entries or n in base_entries:
                height = os.path.join(out, n + '_height.json')
                if os.path.exists(height):
                    glb_stage.again(shutil.copy2, height, os.path.join(part_out, n + '_height.json'))
                    seeded[n] = entries.get(n) or base_entries[n]
                kept = os.path.join(out, n + '_kept.json')
                if os.path.exists(kept):
                    glb_stage.again(shutil.copy2, kept, os.path.join(part_out, n + '_kept.json'))      # R1: what the map kept standing, for the fills of the maps after it
        if seeded:
            with open(os.path.join(part_out, 'scenery.json'), 'w', encoding='utf-8') as f:
                json.dump(seeded, f, indent=1)
        proc = launch(j, part, part_out, part_work, bases[j])
        try:
            memory = par.ProcessMemory(proc.pid)     # what it holds now, for what the running parts may still take
        except BaseException:
            proc.kill()
            proc.wait()
            raise
        reader = threading.Thread(target=pump, args=(proc, j), daemon=True)
        reader.start()
        running[j] = (proc, reader, part_out, part_work, set(os.listdir(part_out)), memory)
        began[j] = clock()
        say('field timing: part %d (%s) began at %.0f s with %d part(s) already running' % (j, ' '.join(part), began[j] - t_begin, len(running) - 1))
        say(step_clock.clock_line('part %d (%s)' % (j, ' '.join(part)), 'began', time.time()))

    def pump(proc, j):
        for raw in proc.stdout:
            line = raw.rstrip('\r\n')
            if NO_MEMORY_LINE.match(line):
                short.add(j)
            m = FIELD_LINE.match(line)
            held = MEMORY_LINE.match(line)
            timed = TIME_LINE.match(line)
            with lock:
                if timed:
                    map_times.append((timed.group(1), float(timed.group(2)), int(timed.group(3)), int(timed.group(4))))
                if held:
                    gate.measure(int(held.group(2)), unit=held.group(1))      # a map of it is made: the most the process has held by now, kept for that map by name
                if m:
                    if m.group(1) not in numbers:
                        begun[0] += 1
                        numbers[m.group(1)] = begun[0]
                    line = 'field: %s (%d of %d)' % (m.group(1), numbers[m.group(1)], total)
                note(line)
                say(line)

    def finish(j):
        proc, reader, part_out, part_work, seeds, memory = running.pop(j)
        reader.join(30)
        kill_part(proc)      # a part that ended well leaves nothing running; if a worker still holds its pipe it goes now
        memory.close()
        for name in sorted(os.listdir(part_out)):
            if name.endswith(('_edge.json', '_edge.done')):
                os.remove(os.path.join(part_out, name))      # EDGE-EARLY: what the maps beside it took; not part of the made files
                continue
            if name in seeds or name == 'scenery.json':
                continue
            glb_stage.again(os.replace, os.path.join(part_out, name), os.path.join(out, name))
        made = read_json(os.path.join(part_out, 'scenery.json')) if os.path.exists(os.path.join(part_out, 'scenery.json')) else {}
        for m in parts[j]:
            if m in made:
                entries[m] = made[m]
        if finished:      # import-stop-keeps: its files are whole in `out`: its entry is written and its key kept now, not when the run ends
            with open(manifest_path + '.part', 'w') as f:
                json.dump(dict(base_entries, **entries), f, indent=1)
            glb_stage.again(os.replace, manifest_path + '.part', manifest_path)
            finished()
        shutil.rmtree(os.path.join(work, 'part%d' % j), ignore_errors=True)
        done.add(j)
        made_maps.update(parts[j])
        ran[j] = clock() - began[j]
        say('field timing: part %d (%s) ran %.0f s' % (j, ' '.join(parts[j]), ran[j]))
        say(step_clock.clock_line('part %d (%s)' % (j, ' '.join(parts[j])), 'ended', time.time(), ran[j]))

    def look():
        """Adds the time since the last look to the reason a part was held at that look (and to the parts' time running)."""
        now = clock()
        gap = now - stamp[0]
        if stamp[1]:
            held_for[stamp[1]] += gap
        busy_seconds[0] += gap * stamp[2]
        stamp[0] = now

    def why_held():
        """The one reason pending parts cannot start now, or None when none is pending."""
        if not pending:
            return None
        ready = [j for j in pending if ready_to_start(j)]
        if not ready:
            return 'dependencies'
        return 'capacity' if len(running) >= capacity else 'memory'

    def ask(j):
        """`keep` is asked once for part `j`, when every part it reads of is done (a part it does not wait for is later and never read): what decides
        is in files that no longer change. A part kept is done at once (True), so a later part that waits only for it is asked in the same pass."""
        asked.add(j)
        snaps = {m: running[d][2] for d in deps[j] if d in running for m in parts[d]}      # EDGE-EARLY: parts still running, their edge final
        why = keep(parts[j], set(made_maps) | set(snaps), snaps) if snaps else keep(parts[j], set(made_maps))
        if why is None:
            return False
        pending.remove(j)
        done.add(j)
        with lock:
            begun[0] += len(parts[j])
            say(kept_line(parts[j], why, begun[0], total))
        return True

    def quickest_to_make():
        """UPDATE-FIRST-PART: in an update (`keep` asks) with nothing measured, nothing running and nothing kept from an earlier run, the part that goes
        first and runs alone: of the parts to be made that read no earlier part that is made (every part they read of is kept, so done), the one that
        `first` names, else the one with the fewest maps (a quick one: the memory is measured when its first map ends). `keep` is asked in the table's order
        for the parts that are ready, as the loop does, and what it says does not depend on the order (nothing is made yet); None when no part is ready to make."""
        ready = []
        for j in list(pending):
            if all(d in done for d in deps[j]):
                if j in asked or not ask(j):
                    ready.append(j)
        # (a part kept by the pass above may make a later one ready: asked in turn, in the table's order, until none changes)
        again = True
        while again:
            again = False
            for j in list(pending):
                if j not in ready and j not in asked and all(d in done for d in deps[j]):
                    if not ask(j):
                        ready.append(j)
                    again = True
        if not ready:
            return None
        for m in first:
            if m in where and where[m] in ready:
                return where[m]
        return min(ready, key=lambda j: (len(parts[j]), j))

    first_part = next((where[m] for m in first if m in where and not deps[where[m]]), None) if keep is None else None
    try:
        while pending or running or alone:
            look()
            # import-memory-stop: a part that ran out of memory beside the others is made again once nothing else runs, and nothing starts beside it
            if alone and not running and (not pending or not any(ready_to_start(j) for j in pending)):
                j = alone.pop(0)
                again.add(j)
                short.discard(j)
                start(j)
            if first_part in pending and not running and not gate.measured and not gate.kept:
                pending.remove(first_part)
                start(first_part)
            elif keep is not None and pending and not running and not gate.measured and not gate.kept:
                chosen = quickest_to_make()
                if chosen is not None:
                    pending.remove(chosen)
                    start(chosen)
            for j in sorted(pending, key=lambda k: -behind[k]):      # (stable: the table's order among equals)
                if again & set(running):
                    break
                if not ready_to_start(j):
                    continue
                if keep is not None and j not in asked and ask(j):
                    continue
                if len(running) >= capacity:
                    break
                with lock:
                    # Speed review rec 1: the part that would start reserves ITS maps' own peak (kept from an earlier run), and each running part its own,
                    # not the largest any map has held; a part with a map of no kept figure takes the largest, as before.
                    room = gate.may_start(len(running), [r[5] for r in running.values()], figure=gate.figure_for(*parts[j]),
                                          running_figures=[gate.figure_for(*parts[k]) for k in running], paired=True)
                if not room:
                    continue      # a later map that fits starts in its place; this one starts when it fits, at the latest when nothing runs
                pending.remove(j)
                start(j)
            stamp[1], stamp[2] = why_held(), len(running)
            time.sleep(0.2)
            for j in list(running):
                code = running[j][0].poll()
                if code is None:
                    continue
                if code != 0:
                    running[j][1].join(10)      # its last line is read before it is judged
                if code != 0 and j in short and j not in again:
                    kill_part(running[j][0])
                    running.pop(j)[5].close()
                    shutil.rmtree(os.path.join(work, 'part%d' % j), ignore_errors=True)
                    alone.append(j)
                    with lock:
                        say('field: %s ran out of memory beside the others: made again alone after them' % ' '.join(parts[j]))
                    continue
                if code != 0 and keep_going:
                    kill_part(running[j][0])
                    running[j][1].join(10)
                    running.pop(j)[5].close()
                    shutil.rmtree(os.path.join(work, 'part%d' % j), ignore_errors=True)
                    failed.append((list(parts[j]), code))
                    done.add(j)                 # the parts that wait for it go on, reading its files as they lie
                    with lock:
                        say('field: FAILED %s rc %d' % (' '.join(parts[j]), code))
                    continue
                if code != 0:
                    kill_part(running[j][0])      # its pool workers may hold the pipe open: they go too, the reader ends, the run fails at once
                    running[j][1].join(10)
                    raise subprocess.CalledProcessError(code, 'the scenery part of %s' % ', '.join(parts[j]))
                finish(j)
    except BaseException:
        for proc, *_ in running.values():
            kill_part(proc)
        for proc, reader, *_ in running.values():
            proc.wait()
            reader.join(10)      # its reader is done with the process before its memory handle is let go
        raise
    finally:
        gate.release()
        for *_, memory in running.values():
            memory.close()
    look()
    elapsed = clock() - t_begin
    say('field timing: %d part(s) in %.0f s, %.2f parts running on average; a part was held %.0f s for a free worker, %.0f s by the memory gate, '
        '%.0f s for the parts it reads of (each moment counts once, under the one reason no pending part could start: none was ready = the parts it reads of; '
    'else a free worker, else the memory gate)'
        % (len(parts), elapsed, busy_seconds[0] / elapsed, held_for['capacity'], held_for['memory'], held_for['dependencies']))
    longest = sorted(ran, key=lambda k: -ran[k])[:8]
    say('field timing: the longest parts: ' + '; '.join('%s %.0f s' % (' '.join(parts[k]), ran[k]) for k in longest))
    for row in slowest_table(map_times):
        say(row)
    manifest = dict(base_entries)
    for part in parts:
        for m in part:
            if m in entries:
                manifest[m] = entries[m]
    with open(manifest_path, 'w') as f:
        json.dump(manifest, f, indent=1)
    if failed:
        maps = [m for ms, _ in failed for m in ms]
        with open(os.path.join(work, 'field-failed.json'), 'w', encoding='utf-8') as f:
            json.dump(maps, f, indent=1)
        raise subprocess.CalledProcessError(failed[0][1], 'the scenery part of %s' % ', '.join(maps))
