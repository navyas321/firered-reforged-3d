"""Tests of tools/release_page.py with generated pictures: no game, no cargo. Plain asserts, exit code 1 on a failure.

    python -I tools/test_release_page.py

The page-making part and the work list are tested here. The part that drives the game (tools/release-page.ps1 starting
the hidden look sheet, portraits and screen smokes through run-smoke.ps1) is NOT: it needs the game.
"""
import json
import os
import shutil
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import release_page as rp  # noqa: E402
from PIL import Image  # noqa: E402

TMP = tempfile.mkdtemp(prefix='fr3d-release-page-test-')
failed = []


def check(name, ok, detail=''):
    print(('PASS  ' if ok else 'FAIL  ') + name, detail)
    if not ok:
        failed.append(name)


def picture(path, size, colour):
    Image.new('RGB', size, colour).save(path)


def inked(page, box):
    """Does the box hold any pixel that is not the page's background?"""
    crop = page.crop(box)
    pixels = crop.get_flattened_data() if hasattr(crop, 'get_flattened_data') else crop.getdata()
    return any(p != rp.BG for p in pixels)


def main():
    # A folder of generated pictures: squares and a wide one.
    pics = os.path.join(TMP, 'pics')
    os.makedirs(pics)
    names = ['abra', 'bulbasaur', 'caterpie', 'dratini', 'eevee', 'a-very-long-name-that-cannot-fit-one-line-at-all']
    for i, n in enumerate(names):
        picture(os.path.join(pics, n + '.png'), (300, 300) if i != 4 else (640, 360), (40 * i + 30, 200 - 25 * i, 90 + 20 * i))
    page = rp.montage_dir(pics, 'exe 0123456789ab  import fedcba987654', columns=4, aspect=1.0)
    check('the page is 400 px wide', page.width == 400, '(%dx%d)' % page.size)
    check('the first line names the exe and the import (ink in the top rows)', inked(page, (0, 6, 400, 20)))
    cell = 400 // 4
    check('six pictures in four columns make two rows', page.height < 30 + 2 * (cell + 40) + 10 and page.height > 30 + 2 * cell, '(height %d)' % page.height)
    # Sorted by name, the first picture is 'a-very-long-name...' (the sixth made: colour (230, 75, 190)).
    head = 8 + 13 + 6
    first = page.getpixel((cell // 2, head + 40))
    check('the first picture is drawn in the first cell', first == (230, 75, 190), str(first))
    check('a name is under each picture', inked(page, (0, head + cell - 6 + 4, cell, head + cell + 28)))
    row2 = head + (cell - 6) + 4 + 26 + 4
    check('the second row has pictures in its first two cells only', inked(page, (0, row2, 2 * cell, row2 + cell - 6)) and not inked(page, (2 * cell, row2, 400, row2 + cell - 6)))
    from PIL import ImageDraw
    d = ImageDraw.Draw(Image.new('RGB', (10, 10)))
    lines = rp._fit_text(d, names[-1], rp._font(), cell - 6, 2)
    check('a long name is cut to two lines that fit its cell', len(lines) == 2 and all(d.textlength(l, font=rp._font()) <= cell - 6 for l in lines) and lines[-1].endswith('..'), str(lines))
    wide = page.getpixel((cell * 0 + cell // 2, row2 + 5))
    check('a wide picture is fitted into the square (letterboxed, not stretched)', page.getpixel((cell + cell // 2, row2 + (cell - 6) // 2)) == (190, 100, 170) and page.getpixel((cell + cell // 2, row2 + 3)) == rp.BG, str(wide))
    out = os.path.join(TMP, 'page.png')
    rc = rp.main(['montage', '--dir', pics, '--out', out, '--header', 'exe aaaaaaaaaaaa  import bbbbbbbbbbbb', '--columns', '2', '--aspect', '1.78'])
    saved = Image.open(out)
    check('the montage command saves one page 400 px wide', rc == 0 and saved.width == 400, '(%dx%d)' % saved.size)

    # A spec: look-sheet kinds cut to their squares, portraits, screens, and a missing picture shown as such.
    look = os.path.join(TMP, 'look')
    os.makedirs(look)
    base = Image.new('RGB', (200, 200), (0, 0, 0))
    for x in range(100, 140):
        for y in range(60, 100):
            base.putpixel((x, y), (255, 0, 0))  # the kind is the red square
    base.save(os.path.join(look, 'pikachu-battle.png'))
    json.dump({'pictures': [{'key': 'pikachu', 'view': 'battle', 'file': 'pikachu-battle.png', 'x': 120, 'y': 80, 'half': 25}]}, open(os.path.join(look, 'look-sheet.json'), 'w'))
    items = rp.look_items(look, ['pikachu', 'muk'], 'battle')
    check('a look-sheet kind is cut to its square', items[0]['image'].size == (50, 50) and items[0]['image'].getpixel((25, 25)) == (255, 0, 0))
    check('a kind with no picture is missing, by name', items[1]['image'] is None and items[1]['label'] == 'muk')
    port = os.path.join(TMP, 'portraits')
    os.makedirs(port)
    picture(os.path.join(port, '025-pikachu.png'), (64, 64), (200, 200, 0))
    picture(os.path.join(port, '025-pikachu-first.png'), (64, 64), (0, 0, 0))
    got = rp.portrait_items(port, ['pikachu', 'mew'])
    check('a portrait is the kind\'s final picture, never its -first one', got[0]['image'].getpixel((1, 1)) == (200, 200, 0) and got[1]['image'] is None)
    run = os.path.join(TMP, 'run')
    os.makedirs(os.path.join(run, 'style-sheet'))
    for n in ('team-six', 'team-menu', 'team-actions', 'bag-items'):
        picture(os.path.join(run, n + '.png'), (320, 180), (10, 90, 160))
    picture(os.path.join(run, 'style-sheet', 'start-menu-720.png'), (320, 180), (90, 10, 160))
    check('screen pictures are found by pattern, in a sub folder too',
          [i['label'] for i in rp.glob_items(run, ['team-*.png'], 8)] == ['team-actions', 'team-menu', 'team-six']
          and [i['label'] for i in rp.glob_items(run, ['style-sheet/start-menu-720.png'], 2)] == ['start-menu-720'])
    check('at most N pictures of a screen, evenly spaced', len(rp.glob_items(run, ['team-*.png'], 2)) == 2)
    spec = {'exe_hash': '0123456789ab', 'import_id': 'fedcba987654', 'note': '2 kinds, 1 screen',
            'sources': [{'group': 'kinds', 'title': 'Pokemon and people', 'type': 'look', 'dir': look, 'kinds': ['pikachu', 'muk']},
                        {'group': 'kinds', 'type': 'portraits', 'dir': port, 'kinds': ['pikachu']},
                        {'group': 'screens', 'title': 'Screens', 'columns': 2, 'aspect': 1.78, 'type': 'glob', 'dir': run, 'patterns': ['team-*.png'], 'max': 8, 'label': 'team'}]}
    page, missing = rp.build(spec)
    check('one page for kinds and screens, 400 px wide', page.width == 400, '(%dx%d)' % page.size)
    check('what is missing is named', missing == ['muk'], str(missing))
    spec_path = os.path.join(TMP, 'spec.json')
    json.dump(spec, open(spec_path, 'w'))
    rc = rp.main(['build', '--spec', spec_path, '--out', os.path.join(TMP, 'built.png')])
    check('the build command exits 1 when a picture is missing, and still writes the page', rc == 1 and os.path.exists(os.path.join(TMP, 'built.png')))

    # The work list.
    old = {'models/pikachu/pikachu.glb': 'a1', 'models/muk/muk.glb': 'b1', 'models/mew/mew.glb': 'c1', 'letsgo/scenery.json': 's1'}
    new = {'models/pikachu/pikachu.glb': 'a2', 'models/muk/muk.glb': 'b1', 'models/mew/mew.glb': 'c1', 'models/eevee/eevee.glb': 'e1', 'letsgo/scenery.json': 's1'}
    check('kinds whose imported file hash differs (changed and added)', rp.changed_kinds(old, new) == ['eevee', 'pikachu'])
    check('a kind that only the old import has counts too', rp.changed_kinds(old, {k: v for k, v in old.items() if 'mew' not in k}) == ['mew'])
    mo, mn = os.path.join(TMP, 'old.json'), os.path.join(TMP, 'new.json')
    json.dump(old, open(mo, 'w'))
    json.dump({'files': {k: {'sha256': v} for k, v in new.items()}}, open(mn, 'w'))
    files = ['rust-prototype/tools/letsgo/gfbmdl.py', 'rust-prototype/src/bag_screen.rs', 'rust-prototype/tools/letsgo/test_floor.py', 'README.md']
    w = rp.worklist(files, mo, mn, kinds=['red'], screens=['pad'])
    check('an importer change gives the changed kinds, after the named ones', w['kinds'] == ['red', 'eevee', 'pikachu'], str(w['kinds']))
    check('screens: the named ones, then those whose files changed', w['screens'] == ['pad', 'bag'], str(w['screens']))
    check('the import id is the new manifest\'s, 12 hex', len(w['import_id']) == 12 and w['import_id'] == rp.manifest_id(rp.load_manifest(mn)))
    check('a test file of the importer is not an importer change', not rp.worklist(['rust-prototype/tools/letsgo/test_floor.py'])['importer_changed'])
    w = rp.worklist(['rust-prototype/tools/letsgo/gfbmdl.py'])
    check('an importer change with no manifests says kinds are not known and draws none', w['kinds'] == [] and any('not known' in n for n in w['notes']))
    w = rp.worklist(['rust-prototype/src/letsgo_material.rs'])
    check('a look code change is flagged and draws the look sheet default kinds', w['look_code_changed'] and w['kinds'] == rp.LOOK_DEFAULT and w['screens'] == [])
    check('nothing changed: nothing to draw', rp.worklist(['README.md', 'docs/x.md']) ['kinds'] == [] and rp.worklist(['README.md'])['screens'] == [])
    many = {'models/k%03d/k.glb' % i: str(i) for i in range(100)}
    big_old, big_new = os.path.join(TMP, 'bo.json'), os.path.join(TMP, 'bn.json')
    json.dump(many, open(big_old, 'w'))
    json.dump({k: 'x' + v for k, v in many.items()}, open(big_new, 'w'))
    wm = rp.worklist(['rust-prototype/tools/import_actors.py'], big_old, big_new, max_kinds=10)
    check('more kinds than the cap: evenly spaced, and the page says so', len(wm['kinds']) == 10 and wm['kinds'][0] == 'k000' and any('showing 10 of 100' in n for n in wm['notes']))
    # A folder is a manifest too (every file hashed); slice-models.json at its top means it is the models folder.
    folder = os.path.join(TMP, 'assets-models')
    os.makedirs(os.path.join(folder, 'pikachu'))
    open(os.path.join(folder, 'slice-models.json'), 'w').write('[]')
    open(os.path.join(folder, 'pikachu', 'pikachu.glb'), 'wb').write(b'glb1')
    m = rp.load_manifest(folder)
    check('a folder is hashed as a manifest', sorted(m) == ['models/pikachu/pikachu.glb', 'models/slice-models.json'] and rp.kind_of('models/pikachu/pikachu.glb') == 'pikachu')
    check('the screens table names a mode and pictures for each screen', all(s['mode'] and s['patterns'] and s['files'] for s in rp.SCREENS.values()))


try:
    main()
finally:
    shutil.rmtree(TMP, ignore_errors=True)
if failed:
    print('%d check(s) failed: %s' % (len(failed), ', '.join(failed)))
    sys.exit(1)
print('All release page checks passed')
