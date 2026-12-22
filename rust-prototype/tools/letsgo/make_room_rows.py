"""Maps batch 3: one row of rooms.json for every indoor map that has no hand row, by the rules of room_rules.json.

usage: python make_room_rows.py [--check] [world.json] [rooms.json]
Writes (or with --check only compares) the generated rows: a row with a "rule" key is generated, one without is by hand and is never
changed. The generated rows are the last lines of the "rooms" list, one per line, in the order of world.json. FR3D_GAME_DATA's
world.json (else data/world.json) says which maps there are."""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import game_data  # noqa: E402
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
RULES = os.path.join(HERE, 'room_rules.json')
ROOMS = os.path.join(ROOT, 'rooms.json')


def world_path():
    return game_data.data_file('world.json', ROOT)


def row(map_id, letsgo, building, rule, turned, status='', roof=False):
    r = {'map': map_id, 'letsgo': letsgo, 'building': building}
    if turned:
        r['turned'] = True
    if status:
        r['status'] = status
    r['rule'] = rule
    if roof:
        r['roof'] = True      # a roof has parapets only (rooms.rs `plan`), named by its rule's `roof` list
    return r


def generate(maps, hand_rows, rules):
    """The generated rows: [row] for every indoor map of `maps` (world.json's list) not in `hand_rows` ({map: row})."""
    out = {}
    by_map = dict(hand_rows)
    for m in maps:
        src = m['source']
        if not m.get('indoor') or src in hand_rows:
            continue
        tilesets = m.get('tilesets') or []
        # SR-3 (design SEVII-look-by-rule.md section 6): a map on a no-row tileset (primary/general: the S.S. ANNE's rooms, the Sevii harbours)
        # gets no generated row, unless its secondary tileset has a room of its own in the `tilesets` table (the harbours' island_harbor).
        if any(t in rules['no_row_tilesets'] for t in tilesets) and not any(t in rules['tilesets'] for t in tilesets[1:]):
            continue
        made = None
        for rule in rules['rules']:
            hit = re.search(rule['match'], src)
            if not hit:
                continue
            town = hit.groupdict().get('town')
            if rule.get('needs_town'):
                t = rules['towns'].get(town)
                if t is None:
                    continue
                made = row(src, rule['letsgo'].replace('{t}', t), rule['building'], rule['id'], rule.get('turned'))
            elif 'like' in rule:
                one = rule['like'].replace('{town}', town)
                base = by_map.get(one) or out.get(one)
                if base is None:
                    continue
                made = row(src, base['letsgo'], rule['building'], rule['id'], rule.get('turned'))
            elif 'by_name' in rule:
                letsgo = rule['by_name'].get(src)
                if letsgo is None:
                    continue
                made = row(src, letsgo, rule['building'], rule['id'], rule.get('turned'), roof=src in rule.get('roof', ()))
                if src in rule.get('wall_tint', {}):
                    made['wall_tint'] = rule['wall_tint'][src]     # FireRed's colour of the wall, over the model's picture
            if made:
                break
        if made is None:
            donor = next((rules['tilesets'][t] for t in tilesets[1:] if t in rules['tilesets']), None)
            if donor is None:
                raise SystemExit(f'make_room_rows: no rule for {src} ({tilesets}): add one to room_rules.json')
            made = row(src, donor['letsgo'], donor['building'], 'tileset:' + next(t for t in tilesets[1:] if t in rules['tilesets']), True)
            if donor.get('quay'):
                made['quay'] = donor['quay']      # D-1389: a harbour: the quay laid over this hall (quay_room)
        waits = rules['waits']
        why = waits['maps'].get(src) or next((waits['tilesets'][t] for t in tilesets if t in waits['tilesets']), '')
        if why:
            made['status'] = why
            made['rule'] = made.pop('rule')
        out[src] = made
        by_map[src] = made
    return list(out.values())


def line(r):
    return '  ' + json.dumps(r, ensure_ascii=False)


def rewrite(text, rows):
    """rooms.json's text with its generated rows (lines holding "rule") replaced by `rows`, kept as the last lines of the "rooms" list."""
    nl = '\r\n' if '\r\n' in text else '\n'
    lines = text.split(nl)
    start = next(i for i, l in enumerate(lines) if l.startswith(' "rooms": ['))
    end = next(i for i in range(start, len(lines)) if lines[i].startswith(' ],'))
    body = [l for l in lines[start + 1:end] if '"rule"' not in l]
    body = [l.rstrip(',') for l in body]
    body += [line(r) for r in rows]
    body = [l + ',' for l in body[:-1]] + body[-1:] if body else body
    return nl.join(lines[:start + 1] + body + lines[end:])


def hand_rows(text):
    data = json.loads(text)
    return {r['map']: r for r in data['rooms'] if 'rule' not in r}


def main(argv):
    check = '--check' in argv
    args = [a for a in argv[1:] if not a.startswith('--')]
    world = args[0] if args else world_path()
    rooms = args[1] if len(args) > 1 else ROOMS
    maps = json.load(open(world, encoding='utf-8'))['maps']
    rules = json.load(open(RULES, encoding='utf-8'))
    text = open(rooms, encoding='utf-8', newline='').read()
    rows = generate(maps, hand_rows(text), rules)
    new = rewrite(text, rows)
    if check:
        if new != text:
            print('rooms.json is not what make_room_rows.py writes')
            return 1
        print('ok', len(rows), 'generated rows')
        return 0
    open(rooms, 'w', encoding='utf-8', newline='').write(new)
    print('wrote', len(rows), 'generated rows to', rooms)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
