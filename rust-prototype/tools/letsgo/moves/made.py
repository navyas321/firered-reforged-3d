"""What Setup makes for a move that is played as its own game made it: <letsgo_effects>/made/<number>.json =
{format, move: the read move (FORM.md), files: {particle file: [emitter record with its picture]}}. The game reads it
(src/made_move.rs); a move without the file keeps our look."""
import json
import os

from . import lg, lg_particles

MOVES = (26, 53)            # the test moves (D-1522) that Let's Go has; the rest follow once these three read well
FORMAT = 1


def merge(move, records, manifest):
    """`records` {file name: emitter records}, `manifest` effects.json's `particles` (by path under the particle folder)."""
    by_name = {rel.replace('\\', '/').rsplit('/', 1)[-1]: entry['emitters'] for rel, entry in manifest.items()}
    files = {}
    for name, emitters in records.items():
        told = by_name.get(name, [])
        out = []
        for i, e in enumerate(emitters):
            e = dict(e)
            slots = told[i]['slots'] if i < len(told) and told[i]['name'] == e['name'] else []
            first = next((s for s in slots if s.get('file')), None)
            if first:
                # the manifest holds a picture's stem
                e['picture'] = {'file': 'pictures/%s.png' % first['file'], 'across': first.get('across') or 1, 'down': first.get('down') or 1,
                                'frames': first.get('frames') or 1}
            out.append(e)
        files[name] = out
    return {'format': FORMAT, 'move': move, 'files': files}


def make(waza, out_dir, manifest):
    """Writes made/<number>.json for the MOVES from the game's files under `waza`; returns the numbers made. A move whose files do
    not read is left out (it keeps our look) and said."""
    done = []
    for number in MOVES:
        try:
            with open(os.path.join(waza, 'sequence', 'ew%03d.bseq' % number), 'rb') as f:
                move = lg.read(f.read(), number)
            records = {}
            for step in move['steps']:
                if step['do'] == 'particle' and step['file'] not in records:
                    rel = next(r for r in manifest['particles'] if r.replace('\\', '/').rsplit('/', 1)[-1] == step['file'])
                    with open(os.path.join(waza, 'particle', rel), 'rb') as f:
                        records[step['file']] = lg_particles.read(f.read())
        except Exception as e:                          # the move keeps our look; Setup goes on
            print('  move not made:', number, type(e).__name__, e)
            continue
        os.makedirs(os.path.join(out_dir, 'made'), exist_ok=True)
        with open(os.path.join(out_dir, 'made', '%d.json' % number), 'w', encoding='utf-8', newline='\n') as f:
            json.dump(merge(move, records, manifest['particles']), f, separators=(',', ':'))
        done.append(number)
    return done
