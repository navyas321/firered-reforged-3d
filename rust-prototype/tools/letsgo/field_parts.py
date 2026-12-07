"""The scenery import's parts, made by several processes at once (Setup's import speed, 0.17.2).

import_letsgo_field.py makes the new maps in parts (a part is a run of maps one process makes one after another: the memory of a
run grows with each map). What a map reads of another map is that map's own files and nothing a process holds (R1, design
SETUP-BY-AREA section 5): the height file of each neighbour BEFORE it in the table, to be levelled to it, and the kept file
(`<map>_kept.json`) of each map before it in the table that its fills take from. So what a part makes does not depend on which
maps are in it nor on how the parts are scheduled. A part waits for the EARLIER parts holding such a map (`dependencies`); nothing of a
LATER part is read. Several parts that do not wait for each other run at once, each in a folder of its own (its output
and its work folder), with only those maps' height and kept files in its output folder. The finished part's files are moved into the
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

PART_MEMORY = 4 << 30    # what a process making a part may hold (measured peak: 3.6 GB for a part of four maps), for the number run at once
FIELD_LINE = re.compile(r'^field: (\S+) \((\d+) of (\d+)\)\s*$')


def partition(order, v1_maps, size=4):
    """The parts, as they always were: the maps up to Route 25, then V-1's maps (Vermilion City and Routes 5, 6 and 11), then the rest in parts of `size`."""
    cut = order.index('route25') + 1 if 'route25' in order else len(order)
    rest = order[cut:]
    v1 = [m for m in rest if m in v1_maps]
    later = [m for m in rest if m not in v1_maps]
    return [p for p in [order[:cut], v1] + [later[i:i + size] for i in range(0, len(later), size)] if p]


def dependencies(parts, neighbours):
    """{part index: the indexes of the earlier parts it waits for}: those holding a map one of its maps reads (`neighbours` {map: the maps it is
    beside or takes fills from})."""
    where = {m: i for i, part in enumerate(parts) for m in part}
    out = {}
    for j, part in enumerate(parts):
        out[j] = {where[n] for m in part for n in neighbours.get(m, ()) if n in where and where[n] < j}
    return out


def read_json(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def run_parts(parts, neighbours, out, work, launch, say=print, workers=None, released=()):
    """Makes every part and puts the result into `out` (which holds what the released importer made: the maps `released`, which a part may
    be beside). `launch(index, part, part_out, part_work, base)` starts the process of a part and returns a subprocess.Popen whose output
    (stdout and stderr in one) is read here; the lines "field: <map> (n of N)" it prints are numbered here by the maps begun so far, in
    whichever part. A process that fails stops the run: the others are ended and the error raised. Returns nothing; scenery.json in `out`
    then holds the released maps' entries and each part's, in the parts' order."""
    deps = dependencies(parts, neighbours)
    where = {m: i for i, part in enumerate(parts) for m in part}
    total = sum(len(p) for p in parts)
    bases = [sum(len(p) for p in parts[:j]) for j in range(len(parts))]
    capacity = par.workers(len(parts), PART_MEMORY) if workers is None else max(1, min(workers, len(parts)))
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
            if n in entries or n in base_entries:
                height = os.path.join(out, n + '_height.json')
                if os.path.exists(height):
                    shutil.copy2(height, os.path.join(part_out, n + '_height.json'))
                    seeded[n] = entries.get(n) or base_entries[n]
                kept = os.path.join(out, n + '_kept.json')
                if os.path.exists(kept):
                    shutil.copy2(kept, os.path.join(part_out, n + '_kept.json'))      # R1: what the map kept standing, for the fills of the maps after it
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
