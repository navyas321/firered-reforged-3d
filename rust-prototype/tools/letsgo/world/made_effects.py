"""Let's Go's environment effects (cave drips, mists, torch fires, a fountain's jet): where its placement list 9 sets them down, as a zone file
writes them (`effects`), and their particle files read by the reader the moves' effects use, as world/effects.json and world/effects/pictures."""
import copy
import json
import os

from .zones import CELL
from .placing import EFFECTS as LIST, effects as placed, NONE      # noqa: F401  (the reading asks placing.py alone)

PARTICLES = 'bin/field/effect/particle'
BATTLE_PARTICLES = 'bin/battle/waza/particle'


# A waterfall (BUG-5e1a7b92): Let's Go's cave water falls as a sheet of its own with sliding pictures. A zone's fall cells place
# that effect, whole (its sheets, foam and ripple), stretched over the cells.
FALL = 'ef_env_cave_water_fall'
FALL_FILE = 'bin/field/effect/particle/ef_env_cave/ef_env_cave_water.ptcl'
# The made slope under a fall runs on the very plane from the top line to the foot line, and the shore beside the foot stands over its
# water: a fall on that plane was drawn inside the ground and not seen. Our own figure, cells.
LIFT = 0.15


def falls_rows(zone, log=print):
    """The effect rows of a zone's waterfalls: one for each block of its fall cells, with the line it tops on (`top`: [y, z], the water
    above, the block's north edge), the line it lands on (`foot`, its south edge) and how many cells it is wide. Nothing of the file is
    stretched (`scale` 1). A block with no drop (water level above and below) has no water to fall: no row."""
    import made_ground
    left = dict(made_ground.flights(zone, 'waterfall')) if zone.get('cells') else {}
    rows = []
    while left:
        block, todo = {}, [min(left, key=lambda c: (c[1], c[0]))]
        while todo:
            c = todo.pop()
            if c in left:
                block[c] = left.pop(c)
                todo += [(c[0] + dx, c[1] + dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))]
        xs, zs = [x for x, _ in block], [z for _, z in block]
        wide, long_ = max(xs) - min(xs) + 1, max(zs) - min(zs) + 1
        # from the water above (the row north of the block) to the water below (the row south of it); where rock stands there instead,
        # the block's own edge (a fall out of the rock)
        def level(x, z, other, edge):
            if not (0 <= z < len(zone['heights']) and 0 <= x < len(zone['heights'][z])):
                return other
            if 0 <= z < len(zone['cells']) and x < len(zone['cells'][z]) and zone['cells'][z][x] == '#' and (x, z) not in block:
                return edge
            return zone['heights'][z][x] / 100
        top = max(level(x, min(zs) - 1, h + climb / 4, h + climb / 2) for (x, z), (h, climb) in block.items() if z == min(zs))
        foot = min(level(x, max(zs) + 1, h - climb / 4, h - climb / 2) for (x, z), (h, climb) in block.items() if z == max(zs))
        if top <= foot:
            log('world: %s: the fall cells at (%d, %d) lie level: no falling water there' % (zone.get('zone'), min(xs), min(zs)))
            continue
        water = landing(zone, min(xs), max(xs) + 1, max(zs) + 1, min(zs), foot)
        top, foot = round(top + LIFT, 4), round(foot + LIFT, 4)
        rows.append(dict(name=FALL, file=FALL_FILE, at=[min(xs) + wide / 2, round(foot, 4), min(zs) + long_ / 2], turn=0.0, scale=[1, 1, 1],
                         top=[round(top, 4), float(min(zs))], foot=[round(foot, 4), float(max(zs) + 1)], wide=wide,
                         **({'water': water} if water else {})))
    return rows


DIAMOND = 'ef_f_bg_waterfall_01'


def landing(zone, x0, x1, foot, top, level):
    """The box a fall's foam may show in, over its own water alone (BUG-5e1a7bcc; a figure of ours from Brilliant Diamond's Victory Road: as
    wide as the water, half the fall's width high), or None where no water lies at its foot: the fall's columns [x0, x1] to the foot line, the
    run of water south of it, as far as every cell of that run is water and no further than the fall is wide."""
    cells, pools = zone.get('cells', []), {tuple(c) for c in zone.get('pools', ())}
    wet = lambda x, z: (x, z) in pools or 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '~'
    if not all(wet(x, foot) for x in range(x0, x1)):
        return None
    left, right = x0, x1
    while wet(left - 1, foot):
        left -= 1
    while wet(right, foot):
        right += 1
    south = foot
    while south - foot < x1 - x0 and all(wet(x, south) for x in range(left, right)):
        south += 1
    high = (x1 - x0) / 2
    return dict(fall=[x0, x1], pool=[left, right], z=[max(foot - high, float(top)), foot, south], level=round(level, 4), high=high)


def falls_table(world, effects, parts):
    """Turns every zone's fall rows into what plays and writes it into `effects` ({name: {"emitters"}}): Diamond's parts (`parts`:
    bd_particles.field's, their pictures said) on a face of the fall's own block (wide, drop, long) where they are at hand; else Let's Go's
    cave fall's foot (`effects[FALL]`'s emitters but its two sheets) once at each foot cell. The name `FALL` is left nowhere."""
    records = effects.get(FALL, {}).get('emitters')
    if not parts and records is None:
        return
    top = os.path.join(world, 'zones')
    for f in sorted(os.listdir(top)):
        if not f.endswith('.json'):
            continue
        path = os.path.join(top, f)
        with open(path, encoding='utf-8') as fh:
            zone = json.load(fh)
        falls = [r for r in zone.get('effects', []) if r['name'] == FALL]
        if not falls:
            continue
        rows = [r for r in zone['effects'] if r['name'] != FALL]
        for row in falls:
            wide, drop, long_ = row['wide'], round(row['top'][0] - row['foot'][0], 4), round(row['foot'][1] - row['top'][1], 4)
            if not parts:
                rows += foot_rows(row)
                effects[FALL_FOOT] = dict(emitters=foot_of(records))
                continue
            laid = diamond_over(parts, wide, drop, long_)
            name = '%s_%g_%g_%g' % (DIAMOND, wide, drop, long_)
            if 'water' not in row:      # onto dry ground: no foam and no mist, the sheet and lip alone
                name, laid = name + '_dry', [e for e in laid if 'mesh' in e]
            rows.append(dict(row, name=name, file='bd'))
            effects[name] = dict(emitters=laid)
        zone['effects'] = rows
        with open(path, 'w', encoding='utf-8', newline='\n') as fh:
            json.dump(zone, fh, separators=(',', ':'))
    effects.pop(FALL, None)


# Where only Let's Go is at hand the fall is the zone's own water on its slope, and of its cave fall only what stands at the foot is laid, once
# per foot cell. Its two sheets are a wall trickle's parts (a hair a tenth of a cell wide, one needing rock right behind it): laid over open
# water they read as two dark hairlines (seen), so no fall wears them.
FALL_FOOT = FALL + '_foot'
SHEETS = ('basecolor', 'center')


def foot_of(records):
    """What the cave fall does at its foot: every emitter but its two sheets."""
    return [e for e in records if e['name'] not in SHEETS]


def foot_rows(row):
    """The rows of the foot's emitters for one fall (`row`: falls_rows'): one at the middle of each of its foot cells, on the foot line."""
    x, foot_y, foot_z = row['at'][0] - row['wide'] / 2, row['foot'][0], row['foot'][1]
    return [dict(name=FALL_FOOT, file=FALL_FILE, at=[x + i + 0.5, foot_y, foot_z], turn=0.0, scale=[1, 1, 1]) for i in range(row['wide'])]


# Where Diamond's files are at hand, its own outdoor fall (`ef_f_bg_waterfall_01`, read by moves/bd_particles.field): every part at its
# own size, only the sheet laid from the foot line to the top line.
SHEET_WIDE, SHEET_HIGH = 3.0, 4.75      # its sheet, in cells
FRAMES = 60      # the world's effects play at 60 a second (src/world_effects.rs RATE), Diamond's scrolls are by the second


def at_rate(e, rate):
    """An emitter said in frames of a file that counts `rate` a second (moves/FORM.md `rate`), said in the world's `FRAMES`."""
    k = FRAMES / rate
    if k == 1:
        return e
    out = dict(e)
    for key in ('delay', 'duration', 'every', 'life'):
        if key in out:
            out[key] = round(out[key] * k)
    for key in ('speed', 'spin', 'rate', 'push', 'outward'):
        if key in out:
            out[key] = round(out[key] / k, 6)
    if 'velocity' in out:
        out['velocity'] = [round(v / k, 6) for v in out['velocity']]
    if 'fall' in out:
        out['fall'] = [round(v / k / k, 6) for v in out['fall']]
    if 'drag' in out:
        out['drag'] = round(out['drag'] ** (1 / k), 6)
    if 'more_bursts' in out:
        out['more_bursts'] = [[round(at * k), n] for at, n in out['more_bursts']]
    if 'path' in out:
        out['path'] = [[round(p[0] * k), *p[1:]] for p in out['path']]
    return out


# A card's lengths, which follow the fall's width as its place across does (a 3-wide fall's cards stood two cells high on a 2-wide one and out
# into the rock beside it: BUG-5e1a7bcc). Counts, lives, alphas and shares stay.
CARD_LENGTHS = ('size', 'radius', 'position_random', 'speed', 'velocity', 'radial', 'fall', 'soft')


def at_measure(e, across):
    """A fall's card `e` (at_rate's) told for a fall `across` times Diamond's 3 wide, its flight mirrored in z as its place is (in the file +z
    is away from the eye: unturned, the mist flew out over the walker), and depth tested: Diamond's mist is drawn over everything, ours over
    RED too (the player's rim share keeps the banks from cutting it instead)."""
    out = {k: v for k, v in e.items() if k != 'through'}
    for key in CARD_LENGTHS:
        if key in out:
            out[key] = [round(v * across, 6) + 0.0 for v in out[key]] if isinstance(out[key], list) else round(out[key] * across, 6)
    for key in ('velocity', 'fall'):
        if key in out:
            out[key] = [out[key][0], out[key][1], 0.0 - out[key][2]]
    return out


def diamond_over(parts, wide, drop, long_):
    """Diamond's parts over a block `wide` by `long_` cells that drops `drop`, about the block's middle at the foot's height, in the
    particles' units. Sheet (`base*`): upright in the file, laid on the slope from the foot line (south) to the top line (north); the lip
    (`edge`) hangs on the top line, the wave lies level from the foot line, the rest stands at the foot, as far in front of it as the file
    stands it behind its root. A wider fall takes the whole set again, round(wide / 3) times, each scaled across to fit.
    A READING OF OURS: a part's picture runs toward the foot at the fastest of its controller's scrolls down the picture (the file has two
    lists for each picture, taken as where it starts and how fast it moves)."""
    from moves import bd_particles
    copies = max(1, round(wide / SHEET_WIDE))
    across = wide / (SHEET_WIDE * copies)
    foot, top = long_ * 50, -long_ * 50
    out = []
    for i in range(copies):
        middle = (-wide / 2 + wide * (i + 0.5) / copies) * 100
        for part in parts:
            e = at_rate({k: v for k, v in part.items() if k not in ('at', 'scroll')}, bd_particles.RATE)
            if 'mesh' in part:
                if part['name'].startswith('base'):
                    up = lambda y: (y / 100 + SHEET_HIGH / 2) / SHEET_HIGH      # 0 at its foot, 1 at its top
                    pos = [[x * across + middle, up(y) * drop * 100, foot - up(y) * long_ * 100] for x, y, _ in part['mesh']['pos']]
                else:
                    y0, z0 = (drop * 100, top) if part['name'] == 'edge' else (0.0, foot)
                    pos = [[x * across + middle, y + y0, z + z0] for x, y, z in part['mesh']['pos']]
                e['mesh'] = dict(part['mesh'], pos=[[round(c, 4) + 0.0 for c in p] for p in pos])
                speed = max((abs(v) for _u, v in part.get('scroll', [[], []])[1]), default=0.0)
                if speed:
                    e['slide'] = [[1.0, 1.0, 0.0, round(speed / FRAMES, 4)]]
            else:
                x, y, z = part['at']
                e = at_measure(e, across)
                e['path'] = [[0, round(middle + x * across * 100, 4) + 0.0, round(y * 100, 4) + 0.0, round(foot - z * across * 100, 4) + 0.0]]
            out.append(e)
    return out


def falls(world, diamond):
    """world/effects.json's falls, and every zone's fall rows: `diamond`: (its outdoor fall's prefab, the shared bundles) as bytes, where
    the player has Diamond's files, else None and Let's Go's cave fall is taken apart (`falls_table`)."""
    from moves import bd_particles
    path = os.path.join(world, 'effects.json')
    with open(path, encoding='utf-8') as f:
        table = json.load(f)
    parts = None
    if diamond:
        images = {}
        parts = bd_particles.field(*diamond, images=images)
        folder = os.path.join(world, 'effects', 'made', 'pictures')
        os.makedirs(folder, exist_ok=True)
        for e in parts:
            name, (across, down) = e.pop('texture', None), e.pop('sheet', (1, 1))
            linear = e.pop('linear', False)
            if name:
                rel = 'made/pictures/bd-%s.png' % name
                images[name].save(os.path.join(world, 'effects', rel))
                e['picture'] = dict(file=rel, across=across, down=down, frames=across * down, **({'linear': True} if linear else {}))
    falls_table(world, table['effects'], parts)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(table, f, separators=(',', ':'))


def add_falls(world, log=print):
    """Each zone file's falls, placed once: a second run changes nothing."""
    top = os.path.join(world, 'zones')
    for f in sorted(os.listdir(top)):
        if not f.endswith('.json'):
            continue
        path = os.path.join(top, f)
        with open(path, encoding='utf-8') as fh:
            zone = json.load(fh)
        had = zone.get('effects', [])
        now = [e for e in had if not e['name'].startswith((FALL, DIAMOND))] + falls_rows(zone, log)
        if now != had:
            zone['effects'] = now
            with open(path, 'w', encoding='utf-8', newline='\n') as fh:
                json.dump(zone, fh, separators=(',', ':'))


def named(world):
    """{effect name: its particle file in Let's Go's files} of every zone of the made world."""
    top = os.path.join(world, 'zones')
    out = {}
    for f in sorted(os.listdir(top)):
        if f.endswith('.json'):
            with open(os.path.join(top, f), encoding='utf-8') as fh:
                out.update({e['name']: e['file'] for e in json.load(fh).get('effects', [])})
    return out


# Effects a scene plays, which no zone places. The S.S. Anne's funnel smoke, water and confetti are her leaving demo's own (ev0440).
# (in their names' order, as they are made) The first is Let's Go's walking dust, the puff under a walker's feet: the game plays it at the
# dock truck's wheels.
SCENES = {'ef_chara_walk_soil_smoke': PARTICLES + '/chara_walk_soil/ef_chara_walk_soil_smoke.ptcl',
          **{name: 'bin/demo/res/effect/ev0440_ship/particle/%s.ptcl' % name for name in ('ev0440_ShipSmoke', 'ev0440_TickerTape01', 'ev0440_WaterSplash')}}


def all_effects(world):
    """{effect name: its particle file} of everything effects.json is made with: the zones' effects and the scenes'."""
    return {**named(world), **SCENES}


def shapes_elsewhere(particles, data, r, out_dir):
    """`of_slot` for the second picture."""
    return of_slot(particles, data, r, out_dir, 1)


def of_slot(particles, data, r, out_dir, number):
    """The picture in slot `number` of each emitter that names one its file's table lacks (`lg_particle`'s `unnamed`), saved in
    `out_dir`: ({emitter's number: its slot, with its `file`}, {picture name: its row}). Its name is found in another file's table,
    the field's effects' or a scene's (the S.S. Anne's mask, BUG-5e1a7bb5); the picture is taken from the asking file's own
    archive where that holds one of the name."""
    import lg_particle
    import import_letsgo_effects
    from moves import made
    ids = {i for e in r['emitters'] for k, i in e.get('unnamed', ()) if k == number}
    held, rows = {}, {}
    scenes = os.path.normpath(os.path.join(particles, '..', '..', '..', 'demo', 'res', 'effect'))
    for i, (path, picture) in made.holders(particles, ids, scenes).items() if ids else ():
        if picture in r['pictures'] and r['bntx']:
            other, reading = data, r
        else:
            with open(path, 'rb') as f:
                other = f.read()
            reading = lg_particle.read(other)
        if picture in reading['pictures'] and reading['bntx']:
            held[picture] = (other, reading)
            rows[i] = (picture, reading['pictures'][picture])
    out, infos = {}, {}
    for n, e in enumerate(lg_particle.read(data, rows)['emitters'] if rows else ()):
        for slot in e['slots']:
            if slot['slot'] != number or slot['picture'] not in held or not any(k == number for k, _i in r['emitters'][n].get('unnamed', ())):
                continue
            other, reading = held[slot['picture']]
            files = import_letsgo_effects.export_pictures(other, reading, {(slot['picture'], '')}, out_dir, {}, {})
            out[n] = dict(slot, file=files.get((slot['picture'], '')))
            infos[slot['picture']] = reading['pictures'][slot['picture']]
    return out, infos


def _edges(img):
    """Whether the picture's alpha still shows at its border (`moves/made.open_cards`' measure)."""
    alpha = img.getchannel('A')
    w, h = alpha.size
    return any(alpha.crop(side).getextrema()[1] > 32 for side in ((0, 0, 1, h), (w - 1, 0, w, h), (0, 0, w, 1), (0, h - 1, w, h)))


def _shows_edges(path):
    from PIL import Image
    with Image.open(path) as img:
        return _edges(img.convert('RGBA'))


def unpack(e, out_dir):
    """A picture of packed masks (blue is the outside, the inverse of alpha; red and green two different shapes) worn by an
    emitter of two colours is no colour picture: drawn as one, the body came out a bright green. Its green (the whole body,
    fading to the rim) says where the first colour lies over the second: a reading."""
    from PIL import Image, ImageChops, ImageStat
    picture, one, two = e.get('picture'), e.get('colour'), e.get('colour_2')
    if not picture or not one or not two or [c[1:] for c in one] == [c[1:] for c in two]:
        return
    with Image.open(os.path.join(out_dir, picture['file'])) as img:
        red, green, blue, alpha = img.convert('RGBA').split()
    if (alpha.getextrema()[0] == 255 or ImageStat.Stat(ImageChops.difference(blue, ImageChops.invert(alpha))).mean[0] > 3
            or ImageStat.Stat(ImageChops.difference(red, green)).mean[0] <= 8):
        return
    rel = 'made/pictures/%s-weight.png' % picture['file'].rsplit('/', 1)[-1][:-len('.png')]
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    Image.merge('RGBA', (green, green, green, alpha)).save(os.path.join(out_dir, rel))
    picture.update(file=rel, linear=True)
    e['combine'] = 'mix'


def grain(made, e, slots, infos, out_dir, shift=False):
    """A card of two pictures, one a shape and one a tiling grain, is drawn as the one laid over the other. Where the first is a shape
    drawn once (the forest's light shafts) the grain lies over it; where the first tiles and the second is a sheet of several shapes
    (Pokemon Tower's mist) the sheet's cells are what is drawn, each broken by the grain. One picture alone is a solid beam with cut
    ends, or a slab with straight edges. A grain laid here lies still: a shape drawn once
    whose further pictures have their own scale or slide is kept apart instead (`laid_apart`). `shift`: the emitter's program
    reads the first picture only to shift where the sheet is read, and the card's cover is the sheet times the third picture.
    The shafts' own program (read): the colour is the shape times the grain plus the third picture, and the cover is the shape's
    alone."""
    from PIL import Image, ImageChops
    picture = e.get('picture')
    if not picture or 'mesh' in e or 'trail' in e or len(slots) < 2 or not slots[1].get('file'):
        return
    first, second = slots[0], slots[1]

    def load(name, slot):
        info = infos.get(slot['picture'])
        with Image.open(os.path.join(out_dir, name)) as img:
            return made.mapped(img, info['map']) if info and info['map'] != made.SAME else img.convert('RGBA')

    tiles = ['repeat', 'repeat']
    if first.get('wrap') == ['clamp', 'clamp'] and second.get('wrap') == tiles:
        with Image.open(os.path.join(out_dir, picture['file'])) as img:
            shape = img.convert('RGBA')
        out = ImageChops.multiply(shape, load(os.path.join('pictures', second['file'] + '.png'), second).resize(shape.size))
        third = next((t for t in slots[2:] if t.get('file') and t.get('wrap') == tiles), None)
        if third:
            out = ImageChops.add(out, load(os.path.join('pictures', third['file'] + '.png'), third).resize(shape.size))
        out.putalpha(shape.getchannel('A'))
        over = second['file']
    elif first.get('wrap') == tiles and first.get('cells', 1) == 1 and second.get('cells', 1) > 1:
        shape = load(os.path.join('pictures', second['file'] + '.png'), second)
        across, down = second.get('across') or 1, second.get('down') or 1
        cell = (shape.width // across, shape.height // down)
        with Image.open(os.path.join(out_dir, picture['file'])) as img:
            noise = img.convert('RGBA').resize(cell)
        # A shifted sheet (the program's own sum): the third picture breaks the puffs and is their cover; the first is in no alpha.
        third = shift and len(slots) > 2 and slots[2].get('file') and slots[2].get('wrap') == tiles and slots[2].get('cells', 1) == 1
        if third:
            noise = load(os.path.join('pictures', slots[2]['file'] + '.png'), slots[2]).resize(cell)
        # (Where the game draws no depth fade the grain the file names a second time lies over it too: one alone left the floor covered.
        # A floor mist it does fade wears it once: held still, the second is the first's own square, and the mist was all but invisible.)
        if not third and not e.get('soft') and len(slots) > 2 and slots[2].get('file') and slots[2].get('wrap') == tiles and slots[2].get('cells', 1) == 1:
            noise = ImageChops.multiply(noise, load(os.path.join('pictures', slots[2]['file'] + '.png'), slots[2]).resize(cell))
        # The puffs stand on the floor, which cuts each card along its middle: Let's Go fades them there by depth, the game draws no
        # depth fade, so the fade is in the picture (whole in the top quarter, nothing from the middle down) and the card stays upright.
        # (a card that lies flat on the floor is not cut by it)
        if e.get('draw') != 'flat' and not e.get('soft'):
            fade = Image.new('L', (1, cell[1]))
            fade.putdata([round(255 * min(1.0, max(0.0, (0.5 - (y + 0.5) / cell[1]) / 0.25))) for y in range(cell[1])])
            noise = ImageChops.multiply(noise, Image.merge('RGBA', [fade.resize(cell)] * 4))
            for key in ('turn_random', 'spin', 'spin_random', 'fall'):      # (nor sinks: its clear half would go under)
                e.pop(key, None)
        cover = Image.new('RGBA', shape.size)
        for x in range(across):
            for y in range(down):
                cover.paste(noise, (x * cell[0], y * cell[1]))
        out = ImageChops.multiply(shape, cover)
        if e.get('soft') and not third:
            # A mist the game fades: its cover is the grain over the whole card, faded to nothing over the outer quarter of the way
            # from the middle (our fade; how Let's Go ends a card is not read). The puffs stay in the colour alone: as the cover,
            # about 130 cards on the floor lay as white patches where Let's Go lays an even veil.
            grey = load(e['picture']['file'], first).resize(cell).getchannel('A')
            def at(i, n):
                return max(0.0, min(i, n - 1 - i) / n)
            was = list(grey.getdata())
            grey.putdata([round(was[y * cell[0] + x] * min(1.0, min(at(x, cell[0]), at(y, cell[1])) / 0.125))
                          for y in range(cell[1]) for x in range(cell[0])])
            alpha = Image.new('L', shape.size)
            for x in range(across):
                for y in range(down):
                    alpha.paste(grey, (x * cell[0], y * cell[1]))
            out.putalpha(alpha)
        over = second['file'] if e.get('draw') == 'flat' or e.get('soft') else second['file'] + '-soft'      # (its own name: the flat card wrote over it)
        picture.update(across=across, down=down, frames=second.get('frames') or 1)
        picture.pop('tiles', None)
    elif _shows_edges(os.path.join(out_dir, picture['file'])) and not _edges(load(os.path.join('pictures', second['file'] + '.png'), second)):
        # The first picture reaches its card's border (a swirl): alone it is a square with hard edges. The shape is another
        # of the file's pictures, one that fades before its border; each further single picture lies over it too.
        with Image.open(os.path.join(out_dir, picture['file'])) as img:
            out = img.convert('RGBA')
        for slot in slots[1:]:
            if slot.get('file') and slot.get('cells', 1) == 1:
                out = ImageChops.multiply(out, load(os.path.join('pictures', slot['file'] + '.png'), slot).resize(out.size))
        over = second['file']
    else:
        return
    rel = 'made/pictures/%s-over-%s.png' % (picture['file'].rsplit('/', 1)[-1][:-len('.png')], over)
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    out.save(os.path.join(out_dir, rel))
    picture['file'] = rel


def laid_apart(made, name, e, read, slots, infos, out_dir):
    """The record of a card of two or three pictures, one of which slides, with the pictures kept apart, each by the file's own
    scale and speed (moves/FORM.md, `places`); so is a shape drawn once under a grain the file lays at its own scale. `read` is the
    emitter as `lg_particles.read(places=True)` gives it. None where nothing slides (one still picture says the same) or where the
    pictures cannot be kept apart: that card is laid as one still picture (`grain`)."""
    places = read.get('places') or []
    by_slot = {s.get('slot'): s for s in slots if s.get('file')}
    if 'mesh' in e or 'trail' in e or len(by_slot) < 2 or 0 not in by_slot:
        return None
    of = lambda k: places[k] if k < len(places) else {}
    slides = any('slide' in of(k) for k in by_slot)
    if 'shift' in read:
        return _apart_shifted(made, name, e, read, by_slot, [of(1), of(0), of(2)], infos, out_dir) if slides else None
    shape = (by_slot[0].get('wrap') == ['clamp', 'clamp'] and by_slot.get(1, {}).get('wrap') == ['repeat', 'repeat']
             and any('times' in of(k) for k in (1, 2)))
    # Covers the program adds (the leaving S.S. ANNE's mist and splashes, BUG-5e1a7bb5) cannot be baked as one grain over a shape:
    # baked, the first picture alone was worn. Whole pictures whose first two tile: their card's edge shows nothing.
    adds = ((read.get('said') or {}).get('_AlphaTexture1BlendType') == 1 and all(s.get('cells', 1) == 1 for s in by_slot.values())
            and all(by_slot.get(k, {}).get('wrap') == ['repeat', 'repeat'] for k in (0, 1)))
    if not (slides or shape or adds):
        return None
    told = dict(name=e.get('name'), slots=slots, unnamed=[])
    return made._apart_one(name, {**e, 'said': read.get('said'), 'places': places}, told, infos, out_dir)


def _apart_shifted(made, name, e, read, by_slot, places, infos, out_dir):
    """A card whose program reads its first picture only to shift where the second is read: the second is the card's picture, the
    first and third are worn by the player, and `places` are in that order. Where the sheet lies in another field effect's file the
    moves' maker left the card one picture: it is built here the same way. A picture drawn twice under a shift is left as it was."""
    first, seen = by_slot[0], by_slot.get(1)
    if not seen or any(list(s.get('repeat') or [1, 1]) != [1, 1] for s in (first, seen)):
        return None
    r = copy.deepcopy(e)
    # Built anew with the file's own words: they say how the third joins (added for a flame, not multiplied) and which channel
    # is its see-through; the effect's records are read without them.
    r.update(shift=read['shift'], bend_over=read.get('bend_over'), said=read.get('said'))
    made.shifted(r, seen, first, [by_slot[k] for k in sorted(by_slot)], [])
    if r.get('unmasked'):
        return None
    made.lay({name: [r]}, {name: infos}, out_dir)
    r.pop('said', None)
    r.pop('mask', None)
    r['places'] = places
    return r


def bare(e):
    """A world effect's stripe is drawn alone: the card at its head is the picture the stripe takes, and Let's Go shows no head (the
    Cycling Road's wind: one thin line a streak)."""
    if 'trail' in e:
        e['draw'] = 'none'


def plain(out_dir):
    """The picture of a mesh whose file names none (a fountain's jet): white, so that it shows the colour and the blend the file
    gives it. The game draws no emitter without a picture."""
    from PIL import Image
    rel = 'made/pictures/plain.png'
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    Image.new('RGBA', (4, 4), (255, 255, 255, 255)).save(os.path.join(out_dir, rel))
    return {'file': rel, 'across': 1, 'down': 1, 'frames': 1}


def white(e, out_dir):
    """`combine` colour: the particle's colour alone, the picture's own taken as white and its see-through kept. The game
    multiplies the two, so the picture is made white. Only a grey mask of the file's own is (the same number in all four): not one
    this maker laid together (`-over-`), nor one with no see-through of its own."""
    from PIL import Image
    picture = e.get('picture')
    if e.get('combine') != 'colour' or not picture or '-over-' in picture['file']:
        return
    with Image.open(os.path.join(out_dir, picture['file'])) as img:
        r, g, b, alpha = img.convert('RGBA').split()
    low, high = alpha.getextrema()
    if low == 255 or not high or any(c.tobytes() != alpha.tobytes() for c in (r, g, b)):
        return
    out = Image.new('RGBA', alpha.size, (255, 255, 255, 255))
    out.putalpha(alpha)
    rel = 'made/pictures/%s-white.png' % picture['file'].rsplit('/', 1)[-1][:-len('.png')]
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    out.save(os.path.join(out_dir, rel))
    picture['file'] = rel


def effect_of(name, records, read):
    """The made effect's table row: its records, each with its set's name as the file says it (`read`)."""
    return {'emitters': [dict(e, set=t['set']) for e, t in zip(records, read)]}


def laid_on_water(e):
    """A field emitter of stand byte 1 lies flat (BUG-5e1a7bae). A READING: nobody has read that byte and no frame of a cave fall's
    foot was found (D-2034); facing the eye, the splash's ring frames stood as two hoops at the foot of every cave fall, and Let's
    Go's one still shows a flat smudge there. In the field's files it is the fall foot's `waterfall` alone; the battle's 70 odd
    emitters of the byte (grains, flashes, balls) are left as they are."""
    if 'stand 1' in e.get('unread', ()):
        e['draw'] = 'flat'
        e['unread'] = [u for u in e['unread'] if u != 'stand 1']
    return e


def make(romfs, world, log=print):
    """world/effects.json: {"effects": {name: {"emitters": the made moves' form of a particle file (moves/FORM.md, "Particle files"),
    each with its set's name}}, "not_made": [names]}, for every effect a zone places or a scene plays (SCENES); their pictures under world/effects, which an
    emitter's `picture.file` is said from."""
    import lg_particle
    import import_letsgo_effects      # the reader and the maker's steps the moves' effects use: need the tool folder on the path
    from moves import lg_particles, made
    out_dir = os.path.join(world, 'effects')
    folder = os.path.join(out_dir, 'pictures')
    effects, seen, saved, not_made = {}, {}, {}, []
    add_falls(world, log)
    for name, file in sorted(all_effects(world).items()):
        path = os.path.join(romfs, *file.split('/'))
        if not os.path.isfile(path):
            log('world: the effect %s: no file %s, not made' % (name, file))
            not_made.append(name)
            continue
        try:
            os.makedirs(folder, exist_ok=True)
            with open(path, 'rb') as f:
                data = f.read()
            r = lg_particle.read(data)
            wanted = {(s['picture'], import_letsgo_effects.form_of(s)) for e in r['emitters'] for s in e['slots']}
            files = import_letsgo_effects.export_pictures(data, r, wanted, folder, seen, saved) if wanted and r['bntx'] else {}
            told = [dict(e, slots=[dict(s, file=files.get((s['picture'], import_letsgo_effects.form_of(s)))) for s in e['slots']]) for e in r['emitters']]
            key = name + '.ptcl'
            # (a picture the file does not hold lies in another field effect's file, or, for a torch's sparks, only in a battle's)
            infos, lent = dict(r['pictures']), {}
            for held in (PARTICLES, BATTLE_PARTICLES):
                for who, picture in made.give_borrowed(os.path.join(romfs, *held.split('/')[:-1]), data, out_dir, infos).items():
                    lent.setdefault(who, picture)
            # The moves' own words for joining an emitter's pictures (`said`) are a move's: a field effect keeps its pictures as
            # they are, shaped by the grain or sheet laid over them.
            records = [laid_on_water({k: v for k, v in e.items() if k != 'said'}) for e in lg_particles.read(data, world=True)]
            own = None      # each picture's own place, read only for a card that may be kept apart
            laid = made.merge(0, {key: records}, {key: {'emitters': told}})['files']
            for (i, emitter), picture in lent.items():
                if i < len(laid[key]) and laid[key][i]['name'] == emitter:
                    laid[key][i]['picture'] = dict(picture)
            made.lay(laid, {key: infos}, out_dir)
            shapes, more = shapes_elsewhere(os.path.join(romfs, *PARTICLES.split('/')[:-1], 'particle'), data, r, folder)
            thirds, rows = of_slot(os.path.join(romfs, *PARTICLES.split('/')[:-1], 'particle'), data, r, folder, 2)
            more = {**more, **rows}
            for i, e in enumerate(laid[key]):
                if i < len(told) and told[i]['name'] == e['name']:
                    if told[i].get('soft'):      # the game fades this card by the scene behind it
                        e['soft'] = told[i]['soft']
                    slots = sorted(told[i]['slots'] + [shapes[i]], key=lambda s: s.get('slot', 0)) if i in shapes else told[i]['slots']
                    if i in thirds:      # its program multiplies it in, however the first is wrapped (BUG-5e1a7bb5)
                        slots = slots + [thirds[i]]
                    apart = None
                    if len(slots) > 1:
                        own = own or lg_particles.read(data, world=True, places=True)
                        apart = laid_apart(made, key, e, own[i], slots, {**r['pictures'], **more}, out_dir)
                    if apart is None:
                        grain(made, e, slots, {**r['pictures'], **more}, out_dir, shift=bool(told[i].get('first_shifts')))
                    else:
                        laid[key][i] = apart
            steps = made.tables(data, r)
            for i, e in enumerate(laid[key]):
                unpack(e, out_dir)
                white(e, out_dir)
                bare(e)
                if i in steps:
                    made.stepped(e, steps[i])
            made.square_ends(laid, out_dir)
            made.open_cards(laid, out_dir)
            for e, said in zip(laid[key], told):
                if 'mesh' in e and 'picture' not in e and e['name'] == said['name'] and not said['slots'] and not said.get('unnamed'):
                    e['picture'] = plain(out_dir)
            effects[name] = effect_of(name, laid[key], r['emitters'])
        except MemoryError:
            raise
        except Exception as e:      # that effect is not drawn; the world stage goes on
            log('world: the effect %s: not made: %s: %s' % (name, type(e).__name__, e))
            not_made.append(name)
    with open(os.path.join(world, 'effects.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'effects': effects, 'not_made': not_made}, f, separators=(',', ':'))
