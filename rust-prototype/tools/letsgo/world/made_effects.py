"""Let's Go's environment effects (cave drips, mists, torch fires, a fountain's jet): where its placement list 9 sets them down, as a zone file
writes them (`effects`), and their particle files read by the reader the moves' effects use, as world/effects.json and world/effects/pictures."""
import json
import os

from .zones import CELL

LIST = 9                              # the placement list that holds them
NONE = 0xcbf29ce484222645             # a row's condition mark when it has none (FNV-1a of no name)
PARTICLES = 'bin/field/effect/particle'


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


def grain(made, e, slots, infos, out_dir):
    """A card whose first picture is a shape drawn once and whose second one tiles is drawn as the one laid over the other: the shape
    alone is a solid beam with cut ends (the forest's light shafts). How Let's Go slides the grain and what its further pictures do
    are not read: the grain lies still."""
    from PIL import Image, ImageChops
    picture = e.get('picture')
    if not picture or 'mesh' in e or 'trail' in e or len(slots) < 2:
        return
    shape, over = slots[0], slots[1]
    if shape.get('wrap') != ['clamp', 'clamp'] or over.get('wrap') != ['repeat', 'repeat'] or not over.get('file'):
        return
    with Image.open(os.path.join(out_dir, picture['file'])) as img:
        out = img.convert('RGBA')
    info = infos.get(over['picture'])
    with Image.open(os.path.join(out_dir, 'pictures', over['file'] + '.png')) as img:
        cover = made.mapped(img, info['map']) if info and info['map'] != made.SAME else img.convert('RGBA')
    rel = 'made/pictures/%s-over-%s.png' % (picture['file'].rsplit('/', 1)[-1][:-len('.png')], over['file'])
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    ImageChops.multiply(out, cover.resize(out.size)).save(os.path.join(out_dir, rel))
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
            lent = made.give_borrowed(os.path.join(romfs, *PARTICLES.split('/')[:-1]), data, out_dir, infos := dict(r['pictures']))
            laid = made.merge(0, {key: lg_particles.read(data, world=True)}, {key: {'emitters': told}})['files']
            for (i, emitter), picture in lent.items():
                if i < len(laid[key]) and laid[key][i]['name'] == emitter:
                    laid[key][i]['picture'] = dict(picture)
            made.lay(laid, {key: infos}, out_dir)
            for i, e in enumerate(laid[key]):
                if i < len(told) and told[i]['name'] == e['name']:
                    grain(made, e, told[i]['slots'], r['pictures'], out_dir)
            made.square_ends(laid, out_dir)
            made.open_cards(laid, out_dir)
            effects[name] = {'emitters': [dict(e, set=t['set']) for e, t in zip(laid[key], r['emitters'])]}
        except MemoryError:
            raise
        except Exception as e:      # that effect is not drawn; the world stage goes on
            log('world: the effect %s: not made: %s: %s' % (name, type(e).__name__, e))
            not_made.append(name)
    with open(os.path.join(world, 'effects.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'effects': effects, 'not_made': not_made}, f, separators=(',', ':'))
