"""Setup's stage for the made world (group letsgo_world, installer/recipes/letsgo_world): the reader, then the layers, then the maker.

    python import_letsgo_world.py <Let's Go's files (romfs)> <assets/letsgo>

Writes <assets/letsgo>/world (world/FORM.md). The layers lay FireRed on the zones, so they read FireRed's own data folder beside `assets`
(world.json, field.json). NOT YET IN SETUP: it runs once it stands in import_all.STAGES and its group in _order.json.

Going on after a stop: the maker's records, one a finished zone (goes_on, FR3D_LETSGO_GOES_ON=1). A zone that cannot be made is named as
Setup names a stopped map and the rest are made; the run then ends with EXIT_STOPPED. No memory and no disk stop the run as for every stage.
Memory: one source model is held at a time (187 MB at most on wave 0's six), by one worker, so there is no gate to ask."""
import os
import re
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)      # before the importer's own modules: Setup starts a stage isolated (test_isolated_start.py)
import stopped  # noqa: E402
for folder in ('layers', 'world'):
    sys.path.append(os.path.join(HERE, folder))

REFUSED = re.compile(r'^world: (\S+) refused: (.*)$', re.S)


def reader(romfs, world, say):
    from world import read
    read.make(romfs, world, read.all_zones(romfs), say=say)


def layers(world, data):
    import lay
    return lay.lay(world, data, read=None)      # the zones are there: the reader ran


def maker(romfs, world, work, log):
    import make_zone
    make_zone.make_world(romfs, world, work, log=log)


def make(romfs, out, say=print, steps=(reader, layers, maker)):
    """The world under `out`/world. Returns the zones that could not be made."""
    read_zones, lay_layers, make_models = steps
    world = os.path.join(out, 'world')
    data = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(out))), 'data')
    lacking = [f for f in ('world.json', 'field.json') if not os.path.isfile(os.path.join(data, f))]
    if lacking:
        raise SystemExit("The world is laid on FireRed's own maps and %s is not in %s: FireRed's part of Setup comes first." % (lacking[0], data))
    os.makedirs(world, exist_ok=True)
    read_zones(romfs, world, say)
    say(lay_layers(world, data))
    refused = []

    def log(line):
        say(line)
        hit = REFUSED.match(line)
        if hit:
            refused.append(hit.group(1))
            say('STOPPED MAP %s: step world: %s' % (hit.group(1), hit.group(2)))

    work = os.path.join(world, '.work')
    os.makedirs(work, exist_ok=True)
    try:
        make_models(romfs, world, work, log)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return refused


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    sys.exit(stopped.EXIT_STOPPED if make(sys.argv[1], sys.argv[2], say=lambda line: print(line, flush=True)) else 0)
