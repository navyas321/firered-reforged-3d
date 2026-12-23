"""Let's Go's environment effects (cave drips, mists, torch fires, a fountain's jet): where its placement list 9 sets them down, as a zone file
writes them (`effects`), and their particle files read by the reader the moves' effects use, as world/effects.json and world/effects/pictures."""
import json
import mmap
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


def make(romfs, world, log=print):
    """world/effects.json: {"effects": {name: {"emitters": the form of the moves' effects.json `particles`}}, "pictures": {stem: {file, w, h}},
    "not_made": [names]}, for every effect a zone places."""
    import import_letsgo_effects      # the reader the moves' effects use: needs the tool folder on the path
    import lg_particle
    folder = os.path.join(world, 'effects', 'pictures')
    effects, seen, saved, not_made = {}, {}, {}, []
    for name, file in sorted(named(world).items()):
        path = os.path.join(romfs, *file.split('/'))
        if not os.path.isfile(path):
            log('world: the effect %s: no file %s, not made' % (name, file))
            not_made.append(name)
            continue
        os.makedirs(folder, exist_ok=True)
        with open(path, 'rb') as f:
            m = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
        try:
            r = lg_particle.read(m)
            wanted = {(s['picture'], import_letsgo_effects.form_of(s)) for e in r['emitters'] for s in e['slots']}
            files = import_letsgo_effects.export_pictures(m, r, wanted, folder, seen, saved) if wanted and r['bntx'] else {}
        finally:
            m.close()
        effects[name] = {'emitters': [dict({k: e[k] for k in ('set', 'name', 'unnamed') if k in e},
                                           slots=[dict(s, file=files.get((s['picture'], import_letsgo_effects.form_of(s)))) for s in e['slots']])
                                      for e in r['emitters']]}
    pictures = {stem: dict(file='effects/pictures/%s.png' % stem, **info) for stem, info in saved.items() if info}
    with open(os.path.join(world, 'effects.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'effects': effects, 'pictures': pictures, 'not_made': not_made}, f, separators=(',', ':'))
