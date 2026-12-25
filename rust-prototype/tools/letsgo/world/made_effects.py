"""Let's Go's environment effects (cave drips, mists, torch fires, a fountain's jet): where its placement list 9 sets them down, as a zone file
writes them (`effects`), and their particle files read by the reader the moves' effects use, as world/effects.json and world/effects/pictures."""
import json
import os

from .zones import CELL

LIST = 9                              # the placement list that holds them
NONE = 0xcbf29ce484222645             # a row's condition mark when it has none (FNV-1a of no name)
PARTICLES = 'bin/field/effect/particle'
BATTLE_PARTICLES = 'bin/battle/waza/particle'


def placed(rows, origin):
    """The `effects` of a zone from the rows of its list 9 (source.rows): a row never put anywhere is left out (a script places it)."""
    out = []
    for row in rows:
        name = row and next((s for s in row['strings'] if s.endswith('.ptcl')), None)
        if not name:
            continue
        x, y, z = row['at']
        e = {'name': name.rsplit('/', 1)[-1][:-len('.ptcl')], 'file': name, 'at': [round(x / CELL - origin[0], 3), round(y / CELL, 3), round(z / CELL - origin[1], 3)],
             'turn': round(row['yaw'], 3), 'scale': [round(v, 4) for v in row['scale']]}
        if row.get('mark') not in (None, NONE):
            e['when'] = '%016x' % row['mark']
        out.append(e)
    return out


def named(world):
    """{effect name: its particle file in Let's Go's files} of every zone of the made world."""
    top = os.path.join(world, 'zones')
    out = {}
    for f in sorted(os.listdir(top)):
        if f.endswith('.json'):
            with open(os.path.join(top, f), encoding='utf-8') as fh:
                out.update({e['name']: e['file'] for e in json.load(fh).get('effects', [])})
    return out


def shapes_elsewhere(particles, data, r, out_dir):
    """The second picture of each emitter that names one lying in another particle file (`lg_particle`'s `unnamed`), saved in
    `out_dir`: ({emitter's number: its slot, with its `file`}, {picture name: its row})."""
    import lg_particle
    import import_letsgo_effects
    from moves import made
    ids = {i for e in r['emitters'] for k, i in e.get('unnamed', ()) if k == 1}
    held, rows = {}, {}
    for i, (path, picture) in made.holders(particles, ids).items() if ids else ():
        with open(path, 'rb') as f:
            other = f.read()
        reading = lg_particle.read(other)
        if picture in reading['pictures'] and reading['bntx']:
            held[picture] = (other, reading)
            rows[i] = (picture, reading['pictures'][picture])
    out, infos = {}, {}
    for n, e in enumerate(lg_particle.read(data, rows)['emitters'] if rows else ()):
        for slot in e['slots']:
            if slot['slot'] != 1 or slot['picture'] not in held or not any(k == 1 for k, _i in r['emitters'][n].get('unnamed', ())):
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


def grain(made, e, slots, infos, out_dir):
    """A card of two pictures, one a shape and one a tiling grain, is drawn as the one laid over the other. Where the first is a shape
    drawn once (the forest's light shafts) the grain lies over it; where the first tiles and the second is a sheet of several shapes
    (Pokemon Tower's mist) the sheet's cells are what is drawn, each broken by the grain. One picture alone is a solid beam with cut
    ends, or a slab with straight edges. How Let's Go slides the grain and what its third picture does are not read: the grain lies still."""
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
        over = second['file']
    elif first.get('wrap') == tiles and first.get('cells', 1) == 1 and second.get('cells', 1) > 1:
        shape = load(os.path.join('pictures', second['file'] + '.png'), second)
        across, down = second.get('across') or 1, second.get('down') or 1
        cell = (shape.width // across, shape.height // down)
        with Image.open(os.path.join(out_dir, picture['file'])) as img:
            noise = img.convert('RGBA').resize(cell)
        # (Where the game draws no depth fade the grain the file names a second time lies over it too: one alone left the floor covered.
        # A floor mist it does fade wears it once: held still, the second is the first's own square, and the mist was all but invisible.)
        if not e.get('soft') and len(slots) > 2 and slots[2].get('file') and slots[2].get('wrap') == tiles and slots[2].get('cells', 1) == 1:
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
        if e.get('soft'):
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


def make(romfs, world, log=print):
    """world/effects.json: {"effects": {name: {"emitters": the made moves' form of a particle file (moves/FORM.md, "Particle files"),
    each with its set's name}}, "not_made": [names]}, for every effect a zone places; their pictures under world/effects, which an
    emitter's `picture.file` is said from."""
    import lg_particle
    import import_letsgo_effects      # the reader and the maker's steps the moves' effects use: need the tool folder on the path
    from moves import lg_particles, made
    out_dir = os.path.join(world, 'effects')
    folder = os.path.join(out_dir, 'pictures')
    effects, seen, saved, not_made = {}, {}, {}, []
    for name, file in sorted(named(world).items()):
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
            records = [{k: v for k, v in e.items() if k != 'said'} for e in lg_particles.read(data, world=True)]
            laid = made.merge(0, {key: records}, {key: {'emitters': told}})['files']
            for (i, emitter), picture in lent.items():
                if i < len(laid[key]) and laid[key][i]['name'] == emitter:
                    laid[key][i]['picture'] = dict(picture)
            made.lay(laid, {key: infos}, out_dir)
            shapes, more = shapes_elsewhere(os.path.join(romfs, *PARTICLES.split('/')[:-1], 'particle'), data, r, folder)
            for i, e in enumerate(laid[key]):
                if i < len(told) and told[i]['name'] == e['name']:
                    if told[i].get('soft'):      # the game fades this card by the scene behind it
                        e['soft'] = told[i]['soft']
                    slots = sorted(told[i]['slots'] + [shapes[i]], key=lambda s: s.get('slot', 0)) if i in shapes else told[i]['slots']
                    grain(made, e, slots, {**r['pictures'], **more}, out_dir)
            steps = made.tables(data, r)
            for i, e in enumerate(laid[key]):
                unpack(e, out_dir)
                white(e, out_dir)
                if i in steps:
                    made.in_step(e, steps[i])
            made.square_ends(laid, out_dir)
            made.open_cards(laid, out_dir)
            for e, said in zip(laid[key], told):
                if 'mesh' in e and 'picture' not in e and e['name'] == said['name'] and not said['slots'] and not said.get('unnamed'):
                    e['picture'] = plain(out_dir)
                    # it stands in the world: one is born as the last one ends
                    e.update(loop=True, every=e['life'], duration=e['life'])
            effects[name] = {'emitters': [dict(e, set=t['set']) for e, t in zip(laid[key], r['emitters'])]}
        except MemoryError:
            raise
        except Exception as e:      # that effect is not drawn; the world stage goes on
            log('world: the effect %s: not made: %s: %s' % (name, type(e).__name__, e))
            not_made.append(name)
    with open(os.path.join(world, 'effects.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'effects': effects, 'not_made': not_made}, f, separators=(',', ':'))
