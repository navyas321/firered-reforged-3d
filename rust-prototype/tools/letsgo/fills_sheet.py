"""The fills of two scenery imports side by side (R1 of design SETUP-BY-AREA section 5: the fidelity check when the pool a map's
fills come from changes).

usage: python fills_sheet.py <before: a folder holding scenery.json> <after: the same of the other import> <out folder> [map ...]

Reads each map's `<map>_height.json` (`fill`: what stands on each blocked cell the models leave bare, and the model it came
from) in both folders. Writes, into <out folder>:
  fills.md        one row per map: the cells filled, how many changed their thing, how many have none, were shrunk or dropped,
                  before and after, and where the after-fills come from (the map's own models, a neighbour's kept file, the rest
                  of its area). The maps whose fills changed are the ones to look at in the game.
  fills-<map>.png for each map whose fills changed: its cells from above, before on the left and after on the right. A cell one
                  walks on is pale, a blocked cell grey; a fill is coloured by its kind (tree green, rock brown, fence orange,
                  sign blue), darker when it was shrunk; a bare cell with no thing is red; a cell whose thing changed has a
                  white frame on the right.
Needs data/world.json (the map's cells) and Pillow for the pictures (without Pillow only fills.md is written). Changes nothing
in either import. The last line printed is the count of maps whose fills changed.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

KIND = {'tree': (46, 140, 62), 'rock': (140, 102, 64), 'fence': (224, 150, 40), 'sign': (60, 120, 220)}
CELL = 8


def load(folder):
    path = os.path.join(folder, 'scenery.json')
    return json.load(open(path, encoding='utf-8')) if os.path.exists(path) else {}


def fills_of(folder, mid):
    """{(x, z): the fill row} of a map, or None when the import has no height file for it."""
    path = os.path.join(folder, mid + '_height.json')
    if not os.path.exists(path):
        return None
    return {tuple(f['cell']): f for f in json.load(open(path, encoding='utf-8')).get('fill', [])}


def thing_of(f):
    """What stands on a cell, as far as the eye can tell: the model and the part it is, its size; None for a bare cell."""
    s = f.get('source') if f.get('drawn') else None
    return None if not s else (s['model'], s['group'], s['first'], f.get('scale', 1.0))


def tiers(folder, mid, entry, fills):
    """How many of a map's drawn fills come from its own models, from a neighbour's kept file, from the rest of its area."""
    own = {m['model'] for m in entry.get('models', [])}
    near = set()
    hp = os.path.join(folder, mid + '_height.json')
    for src in (json.load(open(hp, encoding='utf-8')).get('fill_from') or []) if os.path.exists(hp) else []:
        kp = os.path.join(folder, src + '_kept.json')
        if os.path.exists(kp):
            near.update(m['model'] for m in json.load(open(kp, encoding='utf-8'))['models'])
    out = dict(own=0, near=0, area=0)
    for f in fills.values():
        t = thing_of(f)
        if t:
            out['own' if t[0] in own else 'near' if t[0] in near else 'area'] += 1
    return out


def count(fills):
    drawn = [f for f in fills.values() if thing_of(f)]
    return dict(cells=len(fills), drawn=len(drawn), none=sum(1 for f in fills.values() if not thing_of(f)),
                shrunk=sum(1 for f in drawn if f.get('shrunk')), dropped=sum(1 for f in fills.values() if f.get('dropped')))


def compare(before, after):
    """The cells whose thing differs between two imports of a map ({cell: fill row} each)."""
    return sorted(c for c in set(before) | set(after) if thing_of(before.get(c, {})) != thing_of(after.get(c, {})))


def picture(fm, before, after, changed, path):
    from PIL import Image, ImageDraw
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    gap = 3 * CELL
    img = Image.new('RGB', (2 * w * CELL + gap, h * CELL), (20, 20, 24))
    d = ImageDraw.Draw(img)
    for side, fills in enumerate((before, after)):
        ox = side * (w * CELL + gap)
        for z, row in enumerate(fm['tiles']):
            for x, ch in enumerate(row):
                colour = (150, 150, 150) if ch == 'X' else (90, 140, 200) if ch == 'W' else (226, 232, 214)
                f = fills.get((x, z))
                if f is not None:
                    t = thing_of(f)
                    colour = (214, 48, 48) if not t else tuple(int(v * (0.6 if f.get('shrunk') else 1.0)) for v in KIND.get(f.get('kind'), (120, 60, 160)))
                d.rectangle([ox + x * CELL, z * CELL, ox + (x + 1) * CELL - 2, (z + 1) * CELL - 2], fill=colour)
        if side:
            for x, z in changed:
                d.rectangle([ox + x * CELL - 1, z * CELL - 1, ox + (x + 1) * CELL - 1, (z + 1) * CELL - 1], outline=(255, 255, 255))
    img.save(path)


def main(argv):
    if len(argv) < 4:
        print(__doc__)
        return 2
    before_dir, after_dir, out = argv[1], argv[2], argv[3]
    os.makedirs(out, exist_ok=True)
    after_manifest = load(after_dir)
    maps = None
    try:
        import register_areas
        maps = register_areas.world()
    except (OSError, ValueError) as e:
        print('no data/world.json here (%s): no pictures' % e)
    try:
        import PIL  # noqa: F401
    except ImportError:
        maps = None
        print('Pillow is not installed: no pictures')
    rows, changed_maps = [], []
    for mid in argv[4:] or list(after_manifest):
        before, after = fills_of(before_dir, mid), fills_of(after_dir, mid)
        if before is None or after is None:
            rows.append('| %s | %s |' % (mid, 'not in the import before' if before is None else 'not in the import after'))
            continue
        changed = compare(before, after)
        cb, ca, tier = count(before), count(after), tiers(after_dir, mid, after_manifest.get(mid, {}), after)
        rows.append('| %s | %d | %d | %d -> %d | %d -> %d | %d -> %d | %d / %d / %d |' % (
            mid, ca['cells'], len(changed), cb['none'], ca['none'], cb['shrunk'], ca['shrunk'], cb['dropped'], ca['dropped'], tier['own'], tier['near'], tier['area']))
        if changed:
            changed_maps.append(mid)
            if maps is not None and mid in maps:
                picture(maps[mid], before, after, changed, os.path.join(out, 'fills-%s.png' % mid))
    with open(os.path.join(out, 'fills.md'), 'w', encoding='utf-8') as f:
        f.write('# Fills before and after\n\nbefore: `%s`\n\nafter: `%s`\n\n' % (before_dir, after_dir))
        f.write('| map | bare blocked cells | cells whose thing changed | with no thing | shrunk | dropped | after: own / neighbour / rest of the area |\n|---|---|---|---|---|---|---|\n')
        f.write('\n'.join(rows) + '\n\nMaps to look at in the game (their fills changed): %s\n' % (', '.join(changed_maps) or 'none'))
    print('fills sheet: %s' % os.path.join(out, 'fills.md'))
    print('maps whose fills changed: %d of %d' % (len(changed_maps), len(rows)))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
