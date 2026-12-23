"""Let's Go's environment effects (cave drips, mists, torch fires, a fountain's jet): where its placement list 9 sets them down, as a zone file
writes them (`effects`), and their particle files made as the moves' are, as world/effects.json and world/effects."""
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


def held(made, emitters):
    """Why an effect's emitters are not the game's to play yet (the gate the made moves go through), sorted."""
    why = set()
    for e in emitters:
        why |= made.not_drawn(e)
        if e.get('travels') and not e.get('per_unit'):
            why.add('fires as it travels, spacing unknown')
        if e.get('shape') == 'mesh':
            why.add('born on a mesh')
        if 'trail_part' in e and not made.TRAIL_PARTS_SETTLED:
            why.add("a trail's length and width are not settled")
    return sorted(why)


def make(romfs, world, log=print):
    """world/effects.json: {"effects": {name: {"emitters": the made moves' emitter records (moves/FORM.md, "Particle files"), going
    on}}, "not_made": [names]}, for every effect a zone places; their pictures under world/effects, named from there. An effect with no
    file, one that does not read and one the player would leave a part of out are not made, and said."""
    import import_letsgo_effects      # the moves' own readers: need the tool folder on the path
    import lg_particle
    from moves import lg_particles, made
    out = os.path.join(world, 'effects')
    folder = os.path.join(out, 'pictures')
    effects, seen, saved, not_made = {}, {}, {}, []
    for name, file in sorted(named(world).items()):
        path = os.path.join(romfs, *file.split('/'))
        try:
            if not os.path.isfile(path):
                raise FileNotFoundError('no file ' + file)
            with open(path, 'rb') as f:
                data = f.read()
            records = {name: lg_particles.read(data, world=True)}
            r = lg_particle.read(data)
            os.makedirs(folder, exist_ok=True)
            wanted = {(s['picture'], import_letsgo_effects.form_of(s)) for e in r['emitters'] for s in e['slots']}
            files = import_letsgo_effects.export_pictures(data, r, wanted, folder, seen, saved) if wanted and r['bntx'] else {}
            told = [dict(name=e['name'], slots=[dict(s, file=files.get((s['picture'], import_letsgo_effects.form_of(s)))) for s in e['slots']])
                    for e in r['emitters']]
            infos = {name: dict(r['pictures'])}
            lent = made.give_borrowed(os.path.join(romfs, *os.path.dirname(PARTICLES).split('/')), data, out, infos[name])
            emitters = made.merge(None, records, {name: {'emitters': told}})['files'][name]
            for (i, called), picture in lent.items():
                if i < len(emitters) and emitters[i]['name'] == called:
                    emitters[i]['picture'] = dict(picture)
            why = held(made, emitters)
            if why:
                raise ValueError('; '.join(why))
            made.lay({name: emitters}, infos, out)
        except MemoryError:
            raise
        except Exception as e:                          # the zone goes without it; Setup goes on
            log('world: the effect %s is not made: %s: %s' % (name, type(e).__name__, e))
            not_made.append(name)
            continue
        effects[name] = {'emitters': emitters}
    os.makedirs(world, exist_ok=True)
    with open(os.path.join(world, 'effects.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'effects': effects, 'not_made': not_made}, f, separators=(',', ':'))
