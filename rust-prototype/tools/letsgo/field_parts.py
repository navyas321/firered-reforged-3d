"""The scenery import's parts, made by several processes at once (Setup's import speed, 0.17.2).

import_letsgo_field.py makes the new maps in parts (a part is a run of maps one process makes one after another: the memory of a
run grows with each map, and a map is levelled to the maps made before it and filled from the models they kept). The parts, and
the maps in each, are fixed (`partition`), so what a part makes does not depend on how the parts are scheduled. What a part reads
of the others is the height file of each map beside one of its own maps that an EARLIER part made (`dependencies`); nothing of a
LATER part (a map not yet made is levelled to its neighbour's mean, as it always was). A part therefore starts once the parts holding
its neighbours are done, and several parts that do not wait for each other run at once, each in a folder of its own (its output
and its work folder), with only those neighbours' height files in its output folder. The finished part's files are moved into the
output folder and its entries put into scenery.json in the parts' own order, so the files are the files of one process.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import par  # noqa: E402

PART_MEMORY = 4 << 30    # what a process making the largest part may hold (measured peak: 3.6 GB for a part of four maps)
MAP_MEMORY = 1 << 30     # what one map of a part adds to a process's peak (3.6 GB over four maps is under a GiB each) ...
PART_FLOOR = 3 << 29     # ... and what any part needs before its first map (a part of one map, as the plan pass's, measures 1.5 GiB)


MARGIN = 1.25            # what a measured part is counted over its measure (the measure is of cells, not of what the importer holds)
REFERENCE_CELLS = 4096   # a map of this many cells (64 x 64) adds MAP_MEMORY; a smaller map adds less, a larger one more
PART_CEILING = 6 << 30   # a measured part is never counted over this (a part is at most four maps)


def part_memory(part, cells=None):
    """What a process making `part` may hold, in bytes. Without `cells` ({map: its cell count}) it is counted by its maps: a part of one map
    needs far less than a part of four (0.18.0, Setup's speed), at most PART_MEMORY. With `cells` (0.19.0) each map is counted by its own
    size, with MARGIN over it, and the 4 GiB limit is lifted: a part that measures smaller is held to what it measures, between PART_FLOOR
    and PART_CEILING."""
    if cells is None or any(m not in cells for m in part):
        return min(PART_MEMORY, max(PART_FLOOR, MAP_MEMORY * len(part)))
    measured = sum(MAP_MEMORY * cells[m] / REFERENCE_CELLS for m in part)
    return int(min(PART_CEILING, max(PART_FLOOR, MARGIN * measured)))


FIELD_LINE = re.compile(r'^field: (\S+) \((\d+) of (\d+)\)\s*$')


def partition(order, v1_maps, size=4):
    """The parts, as they always were: the maps up to Route 25, then V-1's maps (Vermilion City and Routes 5, 6 and 11), then the rest in parts of `size`."""
    cut = order.index('route25') + 1 if 'route25' in order else len(order)
    rest = order[cut:]
    v1 = [m for m in rest if m in v1_maps]
    later = [m for m in rest if m not in v1_maps]
    return [p for p in [order[:cut], v1] + [later[i:i + size] for i in range(0, len(later), size)] if p]


def dependencies(parts, neighbours, planned=()):
    """{part index: the indexes of the earlier parts it waits for}: those holding a map beside one of its maps (`neighbours` {map: the maps beside it}),
    except the `planned` maps, whose heights a plan pass already made."""
    where = {m: i for i, part in enumerate(parts) for m in part}
    out = {}
    for j, part in enumerate(parts):
        out[j] = {where[n] for m in part for n in neighbours.get(m, ()) if n in where and where[n] < j and n not in planned}
    return out


def read_json(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def run_parts(parts, neighbours, out, work, launch, say=print, workers=None, released=(), plan=None, budget=None, cells=None):
    """Makes every part and puts the result into `out` (which holds what the released importer made: the maps `released`, which a part may
    be beside). `launch(index, part, part_out, part_work, base)` starts the process of a part and returns a subprocess.Popen whose output
    (stdout and stderr in one) is read here; the lines "field: <map> (n of N)" it prints are numbered here by the maps begun so far, in
    whichever part. A process that fails stops the run: the others are ended and the error raised. Returns nothing; scenery.json in `out`
    then holds the released maps' entries and each part's, in the parts' order."""
    # plan = (the maps of the first part, the folder of the plan pass, the function that makes it): the plan pass makes every decision of those
    # maps in their order and leaves their heights and what each keeps standing (import_letsgo_field.py, FR3D_FIELD_PLAN). Each of them is then
    # a part of its own, waiting for nothing, and a part beside one of them takes that map's height from the plan.
    planned, plan_out, plan_entries = (), None, {}
    if plan:
        planned, plan_out, run_plan = plan
        run_plan()
        planned = set(planned)
        plan_manifest = os.path.join(plan_out, 'scenery.json')
        plan_entries = read_json(plan_manifest) if os.path.exists(plan_manifest) else {}
        parts = [[m] for m in parts[0]] + list(parts[1:])
    deps = dependencies(parts, neighbours, planned)
    where = {m: i for i, part in enumerate(parts) for m in part}
    total = sum(len(p) for p in parts)
    bases = [sum(len(p) for p in parts[:j]) for j in range(len(parts))]
    # Several parts run at once: as many as there are cores, and (when the PC's free memory is known, `budget`) as many as their own memory
    # estimates (`part_memory`) fit in it, at least one. An explicit `workers` is the number and nothing else.
    capacity = par.workers(len(parts)) if workers is None else max(1, min(workers, len(parts)))
    if budget is None and workers is None:
        budget = par.memory_budget() or None
    manifest_path = os.path.join(out, 'scenery.json')
    base_entries = read_json(manifest_path) if os.path.exists(manifest_path) else {}
    entries = {}                    # map -> its manifest entry, from the parts done
    done, running, pending = set(), {}, list(range(len(parts)))
    lock = threading.Lock()
    begun = [0]

    def start(j):
        part = parts[j]
        part_out = os.path.join(work, 'part%d' % j, 'out')
        part_work = os.path.join(work, 'part%d' % j, 'work')
        os.makedirs(part_out, exist_ok=True)
        os.makedirs(part_work, exist_ok=True)
        seeded = {}
        beside = {n for m in part for n in neighbours.get(m, ()) if n not in part}
        for n in sorted(beside):
            if n in entries or n in base_entries or n in planned:
                height = os.path.join(plan_out if n in planned else out, n + '_height.json')
                if os.path.exists(height):
                    shutil.copy2(height, os.path.join(part_out, n + '_height.json'))
                    seeded[n] = (plan_entries.get(n) if n in planned else None) or entries.get(n) or base_entries[n]
        if seeded:
            with open(os.path.join(part_out, 'scenery.json'), 'w', encoding='utf-8') as f:
                json.dump(seeded, f, indent=1)
        proc = launch(j, part, part_out, part_work, bases[j])
        reader = threading.Thread(target=pump, args=(proc,), daemon=True)
        reader.start()
        running[j] = (proc, reader, part_out, part_work, set(os.listdir(part_out)))

    def pump(proc):
        for raw in proc.stdout:
            line = raw.rstrip('\r\n')
            m = FIELD_LINE.match(line)
            with lock:
                if m:
                    begun[0] += 1
                    line = 'field: %s (%d of %d)' % (m.group(1), begun[0], total)
                say(line)

    def finish(j):
        proc, reader, part_out, part_work, seeds = running.pop(j)
        reader.join()
        for name in sorted(os.listdir(part_out)):
            if name in seeds or name == 'scenery.json':
                continue
            os.replace(os.path.join(part_out, name), os.path.join(out, name))
        made = read_json(os.path.join(part_out, 'scenery.json')) if os.path.exists(os.path.join(part_out, 'scenery.json')) else {}
        for m in parts[j]:
            if m in made:
                entries[m] = made[m]
        shutil.rmtree(os.path.join(work, 'part%d' % j), ignore_errors=True)
        done.add(j)

    try:
        while pending or running:
            for j in list(pending):
                if len(running) >= capacity:
                    break
                if budget is not None and running and sum(part_memory(parts[k], cells) for k in running) + part_memory(parts[j], cells) > budget:
                    continue
                if deps[j] <= done:
                    pending.remove(j)
                    start(j)
            time.sleep(0.2)
            for j in list(running):
                code = running[j][0].poll()
                if code is None:
                    continue
                if code != 0:
                    running[j][1].join()
                    raise subprocess.CalledProcessError(code, 'the scenery part of %s' % ', '.join(parts[j]))
                finish(j)
    except BaseException:
        for proc, *_ in running.values():
            if proc.poll() is None:
                proc.terminate()
        raise
    manifest = dict(base_entries)
    for part in parts:
        for m in part:
            if m in entries:
                manifest[m] = entries[m]
    with open(manifest_path, 'w') as f:
        json.dump(manifest, f, indent=1)
