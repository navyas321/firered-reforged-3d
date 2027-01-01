"""Setup's stage for the made world (group letsgo_world, installer/recipes/letsgo_world): the reader, then the layers, then the maker.

    python import_letsgo_world.py <Let's Go's files (romfs)> <assets/letsgo> [<Brilliant Diamond's files (romfs)>] [--only <zone,zone>]

With --only the world is read and laid whole and only the named zones are made and dressed: what differs from the line, made again.

Writes <assets/letsgo>/world (world/FORM.md). The layers lay FireRed on the zones, so they read FireRed's own data folder beside `assets`
(world.json, field.json). NOT YET IN SETUP: it runs once it stands in import_all.STAGES and its group in _order.json.

THE STEPS, in the order `make` calls them when the stage is switched on, and what each needs:
  1. reader  (world/read.py make, every zone of all_zones): Let's Go's files (argv 1). Writes <world>/zones and index.json.
  2. layers  (layers/lay.py lay): those zones, and FireRed's world.json and field.json from the data folder beside `assets`. Writes <world>/layers.
  3. added   (layers/added/make.py write): world.json, field.json and step 1's zones. The places FireRed has and Let's Go lacks.
  4. maker   (world/make_zone.py make_world): Let's Go's files, the zones and layers. Writes models, pieces and pictures. What it takes from
             another zone (dress.json: road001, r010d0101, t001r0101, gogo_park01, road010_1, town001, town002, t006r0301, r023d0101, r020d0101, t007r0801; made_furniture.FROM) is read
             from that zone's file in <world>/zones, so step 1 reads the whole world.
  5. dress   (world/sinnoh_dress.py make): Brilliant Diamond's unpacked files (argv 3); without them the added places keep step 4's look.

Going on after a stop: the maker's records, one a finished zone (goes_on, FR3D_LETSGO_GOES_ON=1). A zone that cannot be made is named as
Setup names a stopped map and the rest are made; the run then ends with EXIT_STOPPED. No memory and no disk stop the run as for every stage.
Memory: one zone's models are held at a time (world/make_zone.py lets gf2glb's caches go after each), by one worker. Ahead of each step and
after each zone the stage reads what the PC can still give and stops with a plain line when that is under NEEDS."""
import collections
import json
import os
import contextlib
import re
import shutil
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)      # before the importer's own modules: Setup starts a stage isolated (test_isolated_start.py)
import arenas  # noqa: E402
import dress_beside  # noqa: E402
import named_write  # noqa: E402
import par  # noqa: E402
import read_cache  # noqa: E402
import stopped  # noqa: E402
for folder in ('layers', 'world'):
    sys.path.append(os.path.join(HERE, folder))

# What a step must be able to take before it starts. The largest single zone seen (a route or town of the real world, read on a dozen zones)
# held 1.5 GB: that is what a PC must be able to give, and twice it is asked, for the zones not read.
NEEDS = 3 << 30
LARGEST = 21 * (1 << 30) // 10      # its whole step's measured peak, 2.1 GB committed, all 414 places


@contextlib.contextmanager
def claimed():
    """The world runs one place at a time and has no gate of its own: beside the other importers it claims what its largest place takes
    in their folder of claims (par.CLAIMS_ENV), so their gates leave it that."""
    claims = os.environ.get(par.CLAIMS_ENV, '').strip()
    if not claims:
        yield
        return
    mine = par.claim_file(claims, os.getpid())
    with contextlib.suppress(OSError), par.claims_lock(claims):
        par.write_figure(mine, LARGEST)
    try:
        yield
    finally:
        with contextlib.suppress(OSError):
            os.remove(mine)


def room():
    free = par.free_commit()
    if free < NEEDS:
        raise SystemExit('world: the PC ran out of memory to go on (about %.1f GB can still be given, %d GB is needed): '
                         'close other programs (a browser, a game) and run Setup again' % (free / (1 << 30), NEEDS >> 30))


REFUSED = re.compile(r'^world: (\S+) refused: (.*)$', re.S)


def reader(romfs, world, say):
    from world import plates, read
    read.make(romfs, world, read.all_zones(romfs), say=say)
    plates.write(romfs, world)


def layers(world, data, only=None):
    import lay
    return lay.lay(world, data, read=None, only=only)      # the zones are there: the reader ran


def maker(romfs, world, work, log, only=None, beside=None):
    import make_zone
    make_zone.make_world(romfs, world, work, log=log, only=only, workers=None, tick=lambda done, of: log('world: place %d of %d' % (done, of)),
                         **(dict(made=beside.place) if beside else {}))
    if beside:
        beside.wait()      # before the effects write into the zone files
    from world import made_effects
    made_effects.make(romfs, world, log=log)      # Let's Go's cave drips, mists, fires and jet, for every zone that places one
    from world import made_sounds
    made_sounds.make(romfs, world, log=log)       # the fountains' own sounds


# FireRed's maps that are no place of the world: a Center's upper floor (the owner's design: nothing is made of it), and Saffron_Connection,
# the city's edge as routes 5, 7 and 8 show it past their gate houses: no warp, nobody on it, and no walk reaches it (the gates stand between,
# and their far doors open into Saffron itself, which Let's Go has)
NO_PLACE = ('saffron_connection',)


def under(place, zone, sets):
    """`zone` saying whether its place is under the open sky (open_sky.py), and lit so: the open air's lights at the whole of daylight where it
    is, else those of its kind. A harbour or a deck stands on the sea under its sky and keeps the light it has. A cave the maker dresses as a
    room (dress.json: the Tanoby chambers, built of dressed stone, which FireRed draws lit whole) is lit as a room and stays a cave."""
    import open_sky
    from world.read import light_keys
    sky = open_sky.of(place)
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'world', 'dress.json'), encoding='utf-8') as f:
        built = str(json.load(f)['places'].get(zone.get('zone'), '')).startswith('room')
    kind = 'route' if sky and not open_sky.on_the_sea(place) else 'room' if built and zone['kind'] == 'cave' else zone['kind']
    return dict(zone, sky=sky, **light_keys(kind, sets))


def ring_of(zone, place, attributes):
    """FireRed's border block as the made zone carries it past its edge (world/skirt.py past), or None: an open-air town, route or wood, and
    a cave under the open sky (a crag's summit) whose border is land, not sky."""
    import open_sky
    import wall_kinds
    from world import skirt
    if zone['kind'] in skirt.OUTDOOR or zone['kind'] == 'cave' and zone.get('sky') and not open_sky.border(place):
        return wall_kinds.border(place, attributes)
    return None


def added(world, data, say):
    """The places FireRed has and Let's Go lacks (layers/added/make.py `write`), a room Let's Go has a twin of as a copy of that room."""
    import alias
    import make_zone
    import open_sky
    import wall_kinds
    from added import copy, make as maker_of_added
    from world import haze
    from world import added_cells, skirt
    with open(os.path.join(data, 'world.json'), encoding='utf-8') as f:
        game = json.load(f)
    with open(os.path.join(data, 'field.json'), encoding='utf-8') as f:
        field = json.load(f)
    maps, table, zones = {m['id']: m for m in game['maps']}, alias.read(), {}
    for name in table.files:
        path = os.path.join(world, 'zones', name + '.json')
        if os.path.isfile(path):
            with open(path, encoding='utf-8') as f:
                zones[name] = json.load(f)
    lacking = [name for name in maps if name not in table.zone_of and not name.endswith('_center_2f') and name not in NO_PLACE]
    known = {name: maps[name] for name in table.zone_of if name in maps}
    rooms = {}
    for name in lacking:
        source = copy.source_of(maps[name], known, table.zones_of, zones)
        if source and not name.endswith('_elevator'):
            rooms[name] = zones[source]
    heals = {r['map']: (r['x'], r['y']) for r in game.get('respawns', [])}
    faults = maker_of_added.write(world, [maps[name] for name in lacking], {'floor': 'ground', 'light': 'room'}, field, rooms, heals)
    with open(os.path.join(world, 'lights.json'), encoding='utf-8') as f:
        sets = json.load(f)['sets']
    open_air = []
    for name in lacking:
        path = os.path.join(world, 'zones', name + '.json')
        if name not in rooms and os.path.isfile(path):
            with open(path, encoding='utf-8') as f:
                if json.load(f)['kind'] in ('town', 'route'):
                    open_air.append(maps[name])
    topped = wall_kinds.tops(open_air)      # the tiles of a mass of rock's flat top, by these places' own cells
    southed = wall_kinds.south_walls(open_air)      # and of its south wall
    hazes = haze.rows()
    with open(make_zone.DRESS, encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    for name in lacking:      # each added place: the light of its kind, and what FireRed draws on each blocked cell of an open-air one (the maker's edges)
        path = os.path.join(world, 'zones', name + '.json')
        if not os.path.isfile(path):
            continue
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        zone = under(maps[name], zone, sets)
        if zone['kind'] == 'cave':      # FireRed's boulders stand as rocks beside a cave's wall too (BUG-5e1a7c05)
            zone['boulders'] = wall_kinds.bouldered(maps[name], zone['cells'], zone.get('walls') or zone['cells'])[1]
            zone['rubble'] = wall_kinds.rubble(maps[name], zone['cells'], zone['boulders'])
            zone['slate'] = wall_kinds.slate(maps[name], zone['cells'])
            zone['snow_lumps_on_floor'] = wall_kinds.snow_lumps(maps[name], zone['cells'], zone['boulders'])
            zone['snow_white'] = wall_kinds.snow_white(maps[name], zone['cells'])
        if name not in rooms and zone['kind'] in ('town', 'route'):
            zone['walls'] = wall_kinds.of(maps[name], zone['cells'])
            zone['walls'], zone['boulders'] = wall_kinds.bouldered(maps[name], zone['cells'], zone['walls'])
            zone['tops'] = wall_kinds.top_rows(maps[name], zone['cells'], topped)
            faces = wall_kinds.face_rows(maps[name], zone['cells'])
            if any('U' in row for row in faces):      # a south wall is told by its tile
                zone['south_faces'] = faces
            lines = wall_kinds.line_rows(maps[name], zone['cells'])
            if any(row.strip() for row in lines):      # FireRed's drawn lines in its rock: a terrace between two (made_ground.rock_terraces)
                zone['rock_lines'] = lines
            rim = wall_kinds.rim_rows(maps[name], zone['cells'])
            if any('R' in row for row in rim):      # FireRed's rim rock over water wears rock (made_ground.rock_field)
                zone['rim_rock'] = rim
            rows = wall_kinds.south_rows(maps[name], zone['cells'], southed)
            if any('S' in row for row in rows):      # where the tiles split: the tops stand in their order (made_ground.tiered)
                zone['south_walls'] = rows
            elif any('T' in row for row in zone['tops']):
                print('world: %s: FireRed draws no south wall of its own here: its tops stand as they are' % name)
        if name not in rooms and (block := ring_of(zone, maps[name], game['metatile_attributes'])):
            zone['border'] = block      # what FireRed draws past its edge (world/skirt.py past)
        if name not in rooms:      # its ground's kind, its heights and a cave's walls, by FireRed's own cells (world/added_cells.py)
            zone = added_cells.applied(maps[name], zone)
            zone = wall_kinds.skied(maps[name], zone)      # no rock where FireRed draws the sky (after the cave's walls)
        # Let's Go's haze of the cave a place is dressed from (haze.json `dress`): a dark cave goes black with depth
        donor = kinds.get(make_zone.dress_kind(zone), {}).get('from')
        if 'fog' not in zone and (fog := haze.zone_fog(None, name, zone['width'], zone['height'], hazes, donor)):
            zone['fog'] = fog
        with open(path, 'w', encoding='utf-8') as f:
            json.dump(zone, f)
    for name, zone_name in table.zone_of.items():      # a place of Let's Go's own with the sky past its edge (Celadon's two roofs)
        zone, place = zones.get(zone_name), maps.get(name)
        if zone and place and open_sky.border(place):
            with open(os.path.join(world, 'zones', zone_name + '.json'), 'w', encoding='utf-8') as f:
                json.dump(under(place, zone, sets), f)
    level_seams(world, [n for n in lacking if n not in rooms])
    say('world: %d places Let\'s Go lacks made (%d of them copies of its rooms), %d with a fault' % (len(lacking), len(rooms), len(faults)))
    for name, found in faults.items():
        say('world: %s: %s' % (name, found[0]))


def level_seams(world, names):
    """Added places that join meet at one height where a walk crosses (world/added_cells.py `levelled`)."""
    from world import added_cells, skirt
    zones = {}
    for name in names:
        path = os.path.join(world, 'zones', name + '.json')
        if os.path.isfile(path):
            with open(path, encoding='utf-8') as f:
                zone = json.load(f)
            if zone.get('kind') in skirt.OUTDOOR:
                zones[name] = zone
    for name in added_cells.levelled(zones):
        with open(os.path.join(world, 'zones', name + '.json'), 'w', encoding='utf-8') as f:
            json.dump(zones[name], f)


ENVIRONMENTS = 'Data/StreamingAssets/AssetAssistant/Environments'


DIAMOND_EFFECTS = 'Data/StreamingAssets/AssetAssistant/Effects/'
DIAMOND_FALL = DIAMOND_EFFECTS + 'effect/prefab/field/ef_f_bg_waterfall_01'


def diamond_fall(second, work, say):
    """Brilliant Diamond's outdoor fall as (its prefab, the bundles its materials lie in), in bytes, or None without its files: from
    `second` (the unpacked files), else from the player's own game file as Setup hands it (`bd_files`), these files alone written under `work`."""
    wanted = [DIAMOND_FALL] + [DIAMOND_EFFECTS + name for name in ('effect_common', 'fxparticle')]
    root = second
    if not root:
        game_file, keys = os.environ.get('FR3D_BD_GAME'), os.environ.get('FR3D_BD_KEYS')
        if not (game_file and keys):
            return None
        import bdsp_nsp
        try:
            game = bdsp_nsp.open_game(game_file, keys, update_nsp=os.environ.get('FR3D_BD_UPDATE') or None)
            game.materialize([p for p in wanted if p in game.files], work)
        except (bdsp_nsp.NspError, OSError) as e:
            say('world: your Brilliant Diamond files could not be read (%s)' % type(e).__name__)
            return None
        root = work
    found = [os.path.join(root, *p.split('/')) for p in wanted]
    if not os.path.isfile(found[0]):
        return None
    held = []
    for path in found:
        if os.path.isfile(path):
            with open(path, 'rb') as f:
                held.append(f.read())
    return held[0], held[1:]


def bd_files(second, work, say):
    """Brilliant Diamond's rooms for the dress: a function from a bundle's name to its file, or None without them. `second`: the unpacked files.
    Else the player's own game file, where Setup hands it (FR3D_BD_GAME, FR3D_BD_UPDATE, FR3D_BD_KEYS: Setup unpacks nothing for the world): only
    the bundles the dress asks for are written, under `work`."""
    if second:
        return lambda bundle: os.path.join(second, *ENVIRONMENTS.split('/'), *bundle.split('/'))
    game_file, keys = os.environ.get('FR3D_BD_GAME'), os.environ.get('FR3D_BD_KEYS')
    if not (game_file and keys):
        return None
    import bdsp_nsp
    try:
        game = bdsp_nsp.open_game(game_file, keys, update_nsp=os.environ.get('FR3D_BD_UPDATE') or None)
    except (bdsp_nsp.NspError, OSError) as e:
        say('world: your Brilliant Diamond files could not be read (%s)' % type(e).__name__)
        return None

    def fetch(bundle):
        path = ENVIRONMENTS + '/' + bundle
        game.materialize([path], work)
        return os.path.join(work, *path.split('/'))
    return fetch


def dress(second, world, say, only=None):
    """The added places' second dress from Brilliant Diamond (world/sinnoh_dress.py). `<world>/dressed` says it was done (Setup makes the world
    again for a player who adds Brilliant Diamond later). Returns the places that failed."""
    mark, work = os.path.join(world, 'dressed'), os.path.join(world, '.bd')
    if os.path.exists(mark):
        os.remove(mark)
    fetch = bd_files(second, work, say)
    if not fetch:
        say('world: no Brilliant Diamond files given: the added places keep Let\'s Go\'s floor and walls')
        return []
    try:
        refused = dress_zones(fetch, world, say, only)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    with open(mark, 'w') as f:
        f.write('')
    return refused


def dresser(fetch, world, say):
    """one(zone's name): the second dress of that place, nothing of another read or written; False where it failed (said)."""
    import sinnoh_dress
    opened = {}

    def open_bundle(bundle):
        import bdsp_unity
        files = bdsp_unity.Bundles([fetch(bundle)])
        return files, collections.Counter(bdsp_unity.cab_of(o.assets_file.name) for o in files.of_type('Transform')).most_common(1)[0][0]

    def scene(bundle):
        if bundle not in opened:
            opened[bundle] = sinnoh_dress.read_bundle(open_bundle)(bundle)
        return opened[bundle]

    def one(name):
        try:
            with open(os.path.join(world, 'zones', name + '.json'), encoding='utf-8') as f:
                if json.load(f).get('source'):
                    return True
            sinnoh_dress.make(world, name, scene, say)
        except Exception as e:
            if stopped.not_the_maps(e):
                raise
            say('STOPPED MAP %s: step world dress: %s: %s' % (name, type(e).__name__, e))
            return False
        return True
    return one


def dress_zones(fetch, world, say, only):
    one = dresser(fetch, world, say)
    names = [os.path.splitext(f)[0] for f in sorted(os.listdir(os.path.join(world, 'zones')) if os.path.isdir(os.path.join(world, 'zones')) else [])]
    return [name for name in names if (only is None or name in only) and not one(name)]


def open_dresser(second, world, say):
    """`dresser` for a process of its own (dress_beside.py): it opens Brilliant Diamond's files itself."""
    return dresser(bd_files(second, os.path.join(world, '.bd'), say), world, say)


def added_names(world):
    """The zones Let's Go has no model of."""
    names = []
    for file in sorted(os.listdir(os.path.join(world, 'zones'))):
        with open(os.path.join(world, 'zones', file), encoding='utf-8') as f:
            if file.endswith('.json') and not json.load(f).get('source'):
                names.append(file[:-5])
    return names


def start_beside(second, world):
    """Step 5 begun beside step 4, or None: without Diamond's files, or where the PC has no room for one process more."""
    given = second or (os.environ.get('FR3D_BD_GAME') and os.environ.get('FR3D_BD_KEYS'))
    if not given or par.free_memory() < dress_beside.ROOM:
        return None
    mark = os.path.join(world, 'dressed')      # (it says the dress is done: not while it is under way)
    if os.path.exists(mark):
        os.remove(mark)
    return dress_beside.Beside(second, world, added_names(world), open_dresser)


# what a player reads on Setup's screen while the world is made: one line as each step starts (install.rs reads "world: step " and "world: place "), in the steps' order
SCREEN = ("world: step 1 of 5: Reading the world from your Let's Go",
          "world: step 2 of 5: Putting FireRed's people, doors and events into it",
          "world: step 3 of 5: Building the places FireRed has and Let's Go lacks",
          "world: step 4 of 5: Making the models and pictures of every place",
          "world: step 5 of 5: Dressing the added places from your Brilliant Diamond or Shining Pearl")
UNDRESSED = "world: step 5 of 5: The added places keep Let's Go's look (no Brilliant Diamond files)"


def forget(world, areas):
    """The places an update's recipe row names (`areas`: zone names with commas; installer/src/install.rs `world_areas`) are made again: their
    records go. "all:<rows>" drops every record, once for those rows: a stopped run of the same rows keeps what it has made. The maker takes
    every other place a record holds as it is, unless its zone file, what the layers ask of it or make_zone.MADE changed."""
    records = os.path.join(world, '.made')
    names = list(filter(None, (areas or '').split(',')))
    if (areas or '').startswith('all:'):
        mark = os.path.join(records, 'forgot')
        if os.path.isfile(mark):
            with open(mark) as f:
                if f.read() == areas:
                    return
        os.makedirs(records, exist_ok=True)
        names = [n[:-5] for n in os.listdir(records) if n.endswith('.json')]
    for name in names:
        record = os.path.join(records, name + '.json')
        if os.path.isfile(record):
            os.remove(record)
    if (areas or '').startswith('all:'):
        with open(mark, 'w') as f:
            f.write(areas)


@contextlib.contextmanager
def temp_in(folder):
    """Every temp folder made meanwhile, by this process and its workers, is made in `folder`."""
    names = ('TEMP', 'TMP', 'TMPDIR')
    before, own = {n: os.environ.get(n) for n in names}, tempfile.tempdir
    os.environ.update(dict.fromkeys(names, folder))
    tempfile.tempdir = folder
    try:
        yield
    finally:
        tempfile.tempdir = own
        for n, value in before.items():
            os.environ.pop(n, None)
            if value is not None:
                os.environ[n] = value


@claimed()
def make(romfs, out, say=print, steps=(reader, layers, added, maker, dress), second=None, only=None):
    """The world under `out`/world; `second`: Brilliant Diamond's unpacked files, where the player has them. Returns the zones that could not
    be made."""
    read_zones, lay_layers, add_places, make_models, dress_places = steps
    world = os.path.join(out, 'world')
    data = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(out))), 'data')
    lacking = [f for f in ('world.json', 'field.json') if not os.path.isfile(os.path.join(data, f))]
    if lacking:
        raise SystemExit("The world is laid on FireRed's own maps and %s is not in %s: FireRed's part of Setup comes first." % (lacking[0], data))
    os.makedirs(world, exist_ok=True)
    # The game reads the world only with this mark: a run that stops half way leaves the old maps (world_zone::folder).
    mark = os.path.join(world, 'whole')
    if os.path.exists(mark):
        os.remove(mark)
    # A run of named places over a whole world makes the reading, the layers and the added places apart and writes only those places (named_write.py).
    stands = world
    if only is not None and os.path.isfile(os.path.join(stands, 'index.json')):
        world = os.path.join(stands, '.named')
        shutil.rmtree(world, ignore_errors=True)
        os.makedirs(world)
    # (a tool's speed-up, tools/world_run.py: a run of named places takes a kept reading made of what is here now, read_cache.py)
    kept = os.environ.get('FR3D_WORLD_READ_CACHE')
    # a run of named places over a whole world writes theirs alone (named_write.py), so it lays theirs alone
    few = sorted(only) if only is not None and world != stands else None
    # (Setup asks it for its whole run too, FR3D_WORLD_READ_WHOLE: minutes of every update went to reading again what had not changed)
    say(SCREEN[0])
    if not (kept and (only is not None or os.environ.get('FR3D_WORLD_READ_WHOLE')) and read_cache.take(kept, world, data, romfs, say)):
        if kept:
            read_cache.watch()
        room()
        read_zones(romfs, world, say)
        if kept:
            read_cache.keep(kept, world, data, romfs, say=say)
    say(SCREEN[1])
    room()
    # (an update keeps the world folder: the two layer steps write every layer, so one an earlier build left is taken out first)
    shutil.rmtree(os.path.join(world, 'layers'), ignore_errors=True)
    # (the places joined to a named one have their layers copied too, so they are laid with it)
    few = sorted(named_write.touching(world, stands, few)) if few else few
    say(lay_layers(world, data, only=few) if few and lay_layers is layers else lay_layers(world, data))
    say(SCREEN[2])
    room()
    add_places(world, data, say)
    arenas.name_zones(world, arenas.read(romfs))      # where each place's battles are fought, for every zone read and added
    if world != stands:
        # every zone it read in again is made with the named ones: what only the maker lays on a zone is not in the file as read
        only = sorted(set(only) | named_write.lay(world, stands, only))
        shutil.rmtree(world, ignore_errors=True)
        world = stands
    say(SCREEN[3])
    forget(world, os.environ.get('FR3D_LETSGO_WORLD_AREAS'))
    refused = []

    def log(line):
        say(line)
        hit = REFUSED.match(line)
        if hit:
            refused.append(hit.group(1))
            say('STOPPED MAP %s: step world: %s' % (hit.group(1), hit.group(2)))
        room()      # the zone's record is kept: the next run goes on after it

    work = os.path.join(world, '.work')
    os.makedirs(work, exist_ok=True)
    beside = start_beside(second, world) if make_models is maker and dress_places is dress else None
    try:
        with temp_in(work):      # what a stopped run leaves of the maker's own folders goes with `work`, not left in the temp root
            make_models(romfs, world, work, log, **(dict(only=only) if only is not None else {}), **(dict(beside=beside) if beside else {}))
    finally:
        if beside:
            beside.close()
        shutil.rmtree(work, ignore_errors=True)
    say(SCREEN[4] if second or os.environ.get('FR3D_BD_GAME') else UNDRESSED)
    room()
    left = only
    if beside:      # what was dressed beside step 4 is told here; step 5 goes over the rest
        for line in beside.said:
            say(line)
        refused += [name for name in beside.refused if name not in refused]
        left = sorted(set(added_names(world) if only is None else only) - beside.done)
    refused += [name for name in dress_places(second, world, say, **(dict(only=left) if left is not None else {})) if name not in refused]
    if make_models is maker:      # everyone shows from play's camera: judged once, after every piece stands
        from world import made_effects
        bd = os.path.join(world, '.bd')
        try:      # the outdoor falls: Diamond's where the player has it
            made_effects.falls(world, diamond_fall(second, bd, say))
        finally:
            shutil.rmtree(bd, ignore_errors=True)
        import sight
        import plan
        for line in plan.stand_world(world):      # ahead of the judge: it leaves who sits where he is
            say(line)
        for line in sight.judge(world, data):
            say(line)
    # Nobody where a PC is used from, asked once more after every step: the added places are written after the layers step's ask, and
    # the judge above moves people (BUG-5e1a7c7b: PEWTER's, SAFFRON's and FOUR ISLAND's stayed shut in a whole run).
    import centre
    for line in centre.front_world(world):
        say(line)
    import plan      # and whoever now has no seat under him stands, asked after every step too (BUG-5e1a7c80)
    for line in plan.stand_world(world):
        say(line)
    if make_models is maker:      # then nobody of a Center in RED's way (BUG-5e1a7c9d), on a cell the camera shows
        views, maps, _ = sight._game(data)
        for line in centre.ways_world(world, maps, lambda layer, zone: sight.seer(world, layer, zone, views, {})):
            say(line)
    from world import bare
    # what is walked over nothing drawn, by place: the collision's checks cannot see it (a run of named places: those it wrote)
    bare.report(world, say, only=None if only is None else named_write.touching(world, world, only))
    from world import takes
    takes.report(world, say)     # the zones the game would refuse or choke on, found now and not at its start
    with open(mark, 'w') as f:
        f.write('')
    return refused


def arguments(argv):
    """(Let's Go's files, assets/letsgo, Brilliant Diamond's files or None, the zones of --only or None)."""
    argv, only = list(argv), None
    if '--only' in argv:
        at = argv.index('--only')
        only = [name.strip() for name in argv[at + 1].split(',') if name.strip()] if at + 1 < len(argv) else []
        del argv[at:at + 2]
    if len(argv) not in (2, 3) or only == []:
        raise SystemExit(__doc__)
    return argv[0], argv[1], (argv + [None])[2], only


if __name__ == '__main__':
    romfs, out, second, only = arguments(sys.argv[1:])
    sys.exit(stopped.EXIT_STOPPED if make(romfs, out, say=lambda line: print(line, flush=True), second=second, only=only) else 0)
