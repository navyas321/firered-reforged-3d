"""The ONE picture page of a release (LG-22, B4): the kinds and screens whose files changed, 400 px wide, a name under
each picture, a first line naming the exe hash and the import. Pictures are evidence; the machine counts are the gate.

usage (run through tools/release-page.ps1, which drives the game's hidden picture modes; these parts need no game):

  python -I tools/release_page.py worklist --files changed.txt [--old OLD --new NEW] [--kinds a,b] [--screens x,y] [--max-kinds 24]
      what to draw: JSON {kinds, screens, look_code_changed, importer_changed, notes, import_id}. changed.txt lists the
      changed files, one per line (git diff --name-only). OLD and NEW are two import manifests, by path: a JSON file
      {"models/pikachu/pikachu.glb": "<sha256>", ...} (or {"files": {...}}), or an assets folder (every file is hashed).
      An importer change means the kinds whose imported files differ between them.
  python -I tools/release_page.py screens
      the screens the page knows: which hidden mode draws them and which pictures to take.
  python -I tools/release_page.py manifest-id --path NEW
      the short id of an import manifest (the page's first line names it).
  python -I tools/release_page.py build --spec spec.json --out page.png
      resolves the pictures a spec names (look-sheet kinds, portraits, screen pictures) and makes the page.
  python -I tools/release_page.py montage --dir <folder of pictures> --out page.png [--header TEXT] [--columns 4] [--aspect 1.0]
      the page of every .png in a folder, a name (the file's) under each: the part that needs no game (tests use it).

Needs Pillow. Pages and pictures stay local: never committed, never in CI.
"""
import argparse
import fnmatch
import hashlib
import json
import os
import re
import sys

WIDTH = 400
BG = (36, 36, 40)
TEXT = (235, 235, 235)
DIM = (150, 150, 158)
MISSING = (120, 40, 40)

# The screens: which hidden mode draws them (run through tools/run-smoke.ps1), the pictures it leaves in the run's
# folder, and the files whose change means the screen should be looked at. Paths are from rust-prototype/.
SCREENS = {
    'team': {'mode': 'team-smoke', 'arguments': ['--team-smoke'], 'patterns': ['team-*.png'], 'max': 8,
             'files': ['src/team_screen.rs', 'src/team_smoke.rs', 'src/pokemon_screen.rs', 'src/evolution_screen.rs', 'src/learn.rs', 'src/name_entry.rs']},
    'bag': {'mode': 'team-smoke', 'arguments': ['--team-smoke'], 'patterns': ['bag-*.png'], 'max': 6,
            'files': ['src/bag_screen.rs', 'src/bag_draw.rs']},
    'service': {'mode': 'service-smoke', 'arguments': ['--service-smoke'], 'patterns': ['service-*.png'], 'max': 6,
                'files': ['src/service_smoke.rs']},
    'shop': {'mode': 'shop-smoke', 'arguments': ['--shop-smoke', '--field-scripts'], 'patterns': ['shop-*.png'], 'max': 10,
             'files': ['src/shop_smoke.rs', 'src/shop_screen.rs', 'src/shop_draw.rs', 'src/shops.rs']},
    'battle-flow': {'mode': 'battle-flow-smoke', 'arguments': ['--battle-flow-smoke'], 'patterns': ['battle-flow-*.png'], 'max': 8,
                    'files': ['src/battle_screen.rs', 'src/battle_director.rs', 'src/battle_stage.rs', 'src/battle_flow_smoke.rs']},
    'pad': {'mode': 'pad-smoke', 'arguments': ['--pad-smoke'], 'patterns': ['pad-smoke-*.png'], 'max': 6,
            'files': ['src/gamepad.rs', 'src/controller_routes.rs', 'src/prompt_keys.rs', 'src/input_gate.rs']},
    'launcher': {'mode': 'launcher-smoke', 'arguments': ['--launcher-smoke'], 'patterns': ['launcher-*.png'], 'max': 6,
                 'files': ['src/launcher.rs', 'src/launcher_smoke.rs']},
    'menu': {'mode': 'style-sheet', 'arguments': ['--style-sheet', 'style-sheet'], 'patterns': ['style-sheet/start-menu-720.png'], 'max': 2,
             'files': ['src/start_menu.rs', 'src/trainer_card.rs', 'src/pokedex_screen.rs', 'src/style_sheet.rs', 'src/portraits.rs',
                       'src/ui_icons.rs', 'src/ui_parts.rs', 'src/ui_tokens.rs']},
}
# The look sheet's own default kinds (KINDS in src/look_sheet.rs, decision D-46): the two pale ones, ten across the colours, people.
LOOK_DEFAULT = 'muk,grimer,pikachu,charizard,bulbasaur,squirtle,gengar,snorlax,jigglypuff,onix,magnemite,gastly,red,clerk,woman'.split(',')
# Code that changes how every model looks: the look sheet's default kinds are drawn when only this changed.
LOOK_CODE = ['src/letsgo_material.rs', 'src/models.rs', 'src/look_sheet.rs', 'shaders/*']
# What the importer is made of; a change here is looked at through the manifests, kind by kind.
IMPORTER = ['tools/letsgo/*.py', 'tools/letsgo/model_tuning.json', 'tools/import_*.py', 'people-models.json']
IMPORTER_NOT = ['tools/letsgo/test_*', 'tools/letsgo/render_*', 'tools/letsgo/import_diff.py', 'tools/letsgo/fit_check.py', 'tools/letsgo/floor_check.py']


def norm(path):
    p = path.replace('\\', '/').strip()
    return p[len('rust-prototype/'):] if p.startswith('rust-prototype/') else p


def matches(path, patterns):
    return any(fnmatch.fnmatch(path, pat) for pat in patterns)


# ---- manifests -------------------------------------------------------------------------------------------------


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def load_manifest(path):
    """{relative path: sha256} from a JSON manifest or from an assets folder (hashed)."""
    if os.path.isdir(path):
        out = {}
        prefix = 'models/' if os.path.exists(os.path.join(path, 'slice-models.json')) else ''
        for root, _, names in os.walk(path):
            for n in names:
                full = os.path.join(root, n)
                out[prefix + os.path.relpath(full, path).replace(os.sep, '/')] = sha256_file(full)
        return out
    doc = json.load(open(path, encoding='utf-8'))
    if isinstance(doc, dict) and isinstance(doc.get('files'), dict):
        doc = doc['files']
    out = {}
    for k, v in doc.items():
        out[k.replace('\\', '/')] = v.get('sha256') if isinstance(v, dict) else str(v)
    return out


def manifest_id(manifest):
    h = hashlib.sha256()
    for k in sorted(manifest):
        h.update(('%s %s\n' % (k, manifest[k])).encode('utf-8'))
    return h.hexdigest()[:12]


def kind_of(rel):
    m = re.match(r'(?:.*/)?models/([^/]+)/', rel)
    return m.group(1) if m else None


def changed_kinds(old, new):
    """The model keys with any file added, removed or different between the two manifests, sorted."""
    keys = set()
    for rel in set(old) | set(new):
        if old.get(rel) != new.get(rel):
            k = kind_of(rel)
            if k:
                keys.add(k)
    return sorted(keys)


def sample(items, n):
    """At most n of the items, evenly spaced, in order."""
    if len(items) <= n:
        return list(items)
    return [items[int(i * len(items) / n)] for i in range(n)]


def worklist(files, old=None, new=None, kinds=(), screens=(), max_kinds=24):
    files = [norm(f) for f in files if f.strip()]
    notes = []
    importer = any(matches(f, IMPORTER) and not matches(f, IMPORTER_NOT) for f in files)
    look_code = any(matches(f, LOOK_CODE) for f in files)
    out_screens = list(screens)
    for name, s in SCREENS.items():
        if name not in out_screens and any(matches(f, s['files']) for f in files):
            out_screens.append(name)
    out_kinds = list(kinds)
    import_id = 'unknown'
    if new:
        new_manifest = load_manifest(new)
        import_id = manifest_id(new_manifest)
    if importer:
        if old and new:
            diff = changed_kinds(load_manifest(old), new_manifest)
            notes.append('the importer changed: %d kinds differ between the two imports' % len(diff))
            if len(diff) > max_kinds:
                notes.append('showing %d of %d (name kinds with --kinds to choose)' % (max_kinds, len(diff)))
                diff = sample(diff, max_kinds)
            out_kinds += [k for k in diff if k not in out_kinds]
        else:
            notes.append('the importer changed but two import manifests (--old, --new) were not given: kinds not known')
    if look_code and not out_kinds:
        notes.append('look code changed: the look sheet draws its default kinds')
        out_kinds = list(LOOK_DEFAULT)
    return {'kinds': out_kinds, 'screens': out_screens, 'importer_changed': importer, 'look_code_changed': look_code,
            'notes': notes, 'import_id': import_id}


# ---- the page --------------------------------------------------------------------------------------------------


def _font():
    from PIL import ImageFont
    try:
        return ImageFont.load_default(size=10)
    except TypeError:
        return ImageFont.load_default()


def _fit_text(draw, text, font, width, lines):
    """The text broken into at most `lines` lines that fit `width`; the last one ends in '..' when cut."""
    words = re.split(r'(?<=[-_ ])', text)
    out, cur = [], ''
    for w in words:
        if draw.textlength(cur + w, font=font) <= width or not cur:
            cur += w
        else:
            out.append(cur)
            cur = w
    out.append(cur)
    out = [o.strip() for o in out if o.strip()]
    if len(out) > lines:
        out = out[:lines]
        out[-1] = out[-1] + '..'
    for i, line in enumerate(out):
        while draw.textlength(line, font=font) > width and len(line) > 3:
            line = line[:-3] + '..'
        out[i] = line
    return out


def render_page(header, groups, note=None, width=WIDTH):
    """groups: [{title, columns, aspect, items: [{image: PIL.Image or None, label}]}]. One image, `width` px wide.
    The first line is `header`; `note` (optional) is under it; each picture has its name under it."""
    from PIL import Image, ImageDraw
    font = _font()
    probe = ImageDraw.Draw(Image.new('RGB', (width, 10)))
    line_h = 13
    top = [header] + ([] if not note else _fit_text(probe, note, font, width - 12, 3))
    head_h = 8 + line_h * len(top) + 6
    rows = []  # (y, height, group, row items)
    y = head_h
    for g in groups:
        cols = max(1, int(g.get('columns', 4)))
        cell_w = width // cols
        pic_h = int((cell_w - 6) / float(g.get('aspect', 1.0)))
        cell_h = pic_h + 4 + line_h * 2 + 4
        if g.get('title'):
            rows.append(('title', y, line_h + 6, g['title']))
            y += line_h + 6
        items = g['items']
        for i in range(0, len(items), cols):
            rows.append(('row', y, cell_h, (g, items[i:i + cols], cell_w, pic_h)))
            y += cell_h
    page = Image.new('RGB', (width, max(y, head_h) + 4), BG)
    draw = ImageDraw.Draw(page)
    for i, line in enumerate(top):
        draw.text((6, 8 + i * line_h), line, fill=TEXT if i == 0 else DIM, font=font)
    for kind, y0, h, data in rows:
        if kind == 'title':
            draw.text((6, y0 + 3), data, fill=DIM, font=font)
            continue
        g, items, cell_w, pic_h = data
        for c, item in enumerate(items):
            x0 = c * cell_w
            box = (cell_w - 6, pic_h)
            img = item.get('image')
            if img is None:
                draw.rectangle([x0 + 3, y0, x0 + 3 + box[0] - 1, y0 + box[1] - 1], fill=MISSING)
                draw.text((x0 + 8, y0 + 6), 'MISSING', fill=TEXT, font=font)
            else:
                img = img.convert('RGB')
                scale = min(box[0] / img.width, box[1] / img.height)
                small = img.resize((max(1, int(img.width * scale)), max(1, int(img.height * scale))), Image.LANCZOS)
                page.paste(small, (x0 + 3 + (box[0] - small.width) // 2, y0 + (box[1] - small.height) // 2))
            for j, line in enumerate(_fit_text(draw, item['label'], font, cell_w - 6, 2)):
                tw = draw.textlength(line, font=font)
                draw.text((x0 + (cell_w - tw) / 2, y0 + pic_h + 4 + j * line_h), line, fill=TEXT, font=font)
    return page


def montage_dir(folder, header, columns=4, aspect=1.0, note=None):
    from PIL import Image
    names = sorted(n for n in os.listdir(folder) if n.lower().endswith('.png'))
    items = [{'image': Image.open(os.path.join(folder, n)), 'label': os.path.splitext(n)[0]} for n in names]
    return render_page(header, [{'columns': columns, 'aspect': aspect, 'items': items}], note)


# ---- spec -> pictures ------------------------------------------------------------------------------------------


def _open(path):
    from PIL import Image
    try:
        return Image.open(path)
    except (OSError, ValueError):
        return None


def look_items(folder, kinds, view):
    """One picture per kind from a --look-sheet folder: the `view` picture cut to the square look-sheet.json gives."""
    from PIL import Image
    try:
        data = json.load(open(os.path.join(folder, 'look-sheet.json'), encoding='utf-8'))
    except (OSError, ValueError):
        return [{'image': None, 'label': k} for k in kinds]
    by = {(p['key'], p['view']): p for p in data.get('pictures', [])}
    items = []
    for k in kinds:
        p = by.get((k, view)) or by.get((k, 'battle')) or by.get((k, 'field'))
        img = _open(os.path.join(folder, p['file'])) if p else None
        if img is not None and p.get('half', 0) > 0:
            x, y, half = p['x'], p['y'], p['half']
            img = img.convert('RGB').crop((int(x - half), int(y - half), int(x + half), int(y + half)))
        items.append({'image': img, 'label': k})
    return items


def portrait_items(folder, kinds):
    names = os.listdir(folder) if os.path.isdir(folder) else []
    items = []
    for k in kinds:
        hit = next((n for n in sorted(names) if re.fullmatch(r'\d{3}-%s\.png' % re.escape(k), n)), None)
        items.append({'image': _open(os.path.join(folder, hit)) if hit else None, 'label': k + ' portrait'})
    return items


def glob_items(folder, patterns, maximum, prefix=''):
    found = []
    for pat in patterns:
        sub, _, base = pat.rpartition('/')
        d = os.path.join(folder, sub) if sub else folder
        if os.path.isdir(d):
            found += [os.path.join(d, n) for n in sorted(os.listdir(d)) if fnmatch.fnmatch(n, base)]
    if not found:
        return [{'image': None, 'label': prefix or patterns[0]}]
    return [{'image': _open(p), 'label': os.path.splitext(os.path.basename(p))[0]} for p in sample(found, maximum)]


def build(spec):
    groups = {}
    order = []
    for s in spec['sources']:
        g = groups.setdefault(s['group'], {'title': s.get('title'), 'columns': s.get('columns', 4), 'aspect': s.get('aspect', 1.0), 'items': []})
        if s['group'] not in order:
            order.append(s['group'])
        if s['type'] == 'look':
            g['items'] += look_items(s['dir'], s['kinds'], s.get('view', 'battle'))
        elif s['type'] == 'portraits':
            g['items'] += portrait_items(s['dir'], s['kinds'])
        elif s['type'] == 'glob':
            g['items'] += glob_items(s['dir'], s['patterns'], s.get('max', 8), s.get('label'))
        elif s['type'] == 'missing':
            g['items'] += [{'image': None, 'label': s['label']}]
        else:
            raise SystemExit('release_page: unknown source type %r' % s['type'])
    header = 'exe %s  import %s' % (spec.get('exe_hash', 'unknown'), spec.get('import_id', 'unknown'))
    page = render_page(header, [groups[n] for n in order], spec.get('note'))
    missing = [i['label'] for n in order for i in groups[n]['items'] if i['image'] is None]
    return page, missing


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest='cmd', required=True)
    w = sub.add_parser('worklist')
    w.add_argument('--files', required=True)
    w.add_argument('--old')
    w.add_argument('--new')
    w.add_argument('--kinds', default='')
    w.add_argument('--screens', default='')
    w.add_argument('--max-kinds', type=int, default=24)
    sub.add_parser('screens')
    m = sub.add_parser('manifest-id')
    m.add_argument('--path', required=True)
    b = sub.add_parser('build')
    b.add_argument('--spec', required=True)
    b.add_argument('--out', required=True)
    t = sub.add_parser('montage')
    t.add_argument('--dir', required=True)
    t.add_argument('--out', required=True)
    t.add_argument('--header', default='exe unknown  import unknown')
    t.add_argument('--columns', type=int, default=4)
    t.add_argument('--aspect', type=float, default=1.0)
    a = ap.parse_args(argv)
    split = lambda s: [x.strip() for x in s.split(',') if x.strip()]
    if a.cmd == 'worklist':
        files = open(a.files, encoding='utf-8-sig').read().splitlines()
        print(json.dumps(worklist(files, a.old, a.new, split(a.kinds), split(a.screens), a.max_kinds)))
    elif a.cmd == 'screens':
        print(json.dumps(SCREENS))
    elif a.cmd == 'manifest-id':
        print(manifest_id(load_manifest(a.path)))
    elif a.cmd == 'build':
        page, missing = build(json.load(open(a.spec, encoding='utf-8')))
        page.save(a.out)
        print('%s: %dx%d, %d missing%s' % (a.out, page.width, page.height, len(missing), (' (' + ', '.join(missing) + ')') if missing else ''))
        return 1 if missing else 0
    elif a.cmd == 'montage':
        page = montage_dir(a.dir, a.header, a.columns, a.aspect)
        page.save(a.out)
        print('%s: %dx%d' % (a.out, page.width, page.height))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
