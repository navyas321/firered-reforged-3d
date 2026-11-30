"""Read-only census of the eye materials in Let's Go Pokemon packs (design MODELS-import-faults-and-fixes.md, EY-9 c;
BL-2947). Run it again for any new source; it never writes into the packs' folder.

usage: eye_census.py <folder with pm*.gfpak> --out <census.json> [--only pm0001_00,...]

Per eye material of each pack's normal model (the one with the fewest `_rare` pictures, as char2glb.py takes):
the colour picture (Col0Tex, or L0ColTex) and the layer picture (LyCol0Tex), the switches Layer1Enable and
SwitchPriority, the colour picture's clear texels and the share of them that is white underneath, and whether the
layer picture has clear texels. Then the totals by pattern, per picture pair (one per pack and colour + layer
picture; a left and a right eye usually share one: the unit of the design's counts) and per material.

An eye row is a material whose name holds "eye" (any case), or any material with a real layer picture (a
LyCol0Tex that is named, is not a `dummy` picture, and is in the pack): body markings use the same layer switches.
A texel is clear when its alpha is below 128; white when red, green and blue are all 200 or more. The clear
counts (col_clear and the rest) are over the WHOLE picture, not only the texels the eye's triangles read (EY-9a
and test_alpha.py read the used texels).

This is not the clearness count of MR-0: it finds eye and marking materials by name and layer, so see-through
parts inside body materials (MF-13, PARAS) are not in it. The over-every-material check is
tools/letsgo/test_alpha.py (branch work/eyes).
"""
import argparse
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

CLEAR_BELOW = 128
WHITE_FROM = 200


def tex_name(model, mat, sampler):
    for s, i in mat.get('maps', []):
        if s == sampler and 0 <= i < len(model['textures']):
            return model['textures'][i]
    return None


def picture_stats(rgba):
    """From an iterable of (r, g, b, a): clear texels, white texels among them, and the lowest alpha."""
    clear = white = 0
    alpha_min = 255
    for r, g, b, a in rgba:
        alpha_min = min(alpha_min, a)
        if a < CLEAR_BELOW:
            clear += 1
            if r >= WHITE_FROM and g >= WHITE_FROM and b >= WHITE_FROM:
                white += 1
    return dict(clear=clear, white=white, alpha_min=alpha_min)


def eye_rows(pack, model, stats):
    """The eye rows of one model. `stats` maps a picture name to picture_stats() (a missing name: not in the pack)."""
    rows = []
    for mat in model['materials']:
        col = tex_name(model, mat, 'L0ColTex') or tex_name(model, mat, 'Col0Tex')
        layer = tex_name(model, mat, 'LyCol0Tex')
        real_layer = bool(layer) and not layer.startswith('dummy') and layer in stats
        if 'eye' not in mat['name'].lower() and not real_layer:
            continue
        sw = mat.get('switches', {})
        cs, ls = stats.get(col), stats.get(layer) if real_layer else None
        rows.append(dict(
            pack=pack, mat=mat['name'], col=col, layer=layer if real_layer else None,
            layer1=bool(sw.get('Layer1Enable', False)), priority=bool(sw.get('SwitchPriority', False)),
            col_clear=cs['clear'] if cs else None,
            col_white_under_clear=round(cs['white'] / cs['clear'], 3) if cs and cs['clear'] else None,
            layer_clear=(ls['alpha_min'] < CLEAR_BELOW) if ls else None,
        ))
    return rows


def pattern(row):
    """The row's pattern, in words, for the totals."""
    if not row['layer']:
        return 'no real layer'
    parts = ['layer', 'Layer1Enable' if row['layer1'] else 'no Layer1Enable',
             'SwitchPriority' if row['priority'] else 'no SwitchPriority',
             'colour has clear texels' if row['col_clear'] else 'colour solid',
             'layer has clear texels' if row['layer_clear'] else 'layer solid']
    return ', '.join(parts)


def iris_case(row):
    """Section 3's iris case: both switches, a colour picture with clear texels, a solid layer under it."""
    return bool(row['layer'] and row['layer1'] and row['priority'] and row['col_clear'] and row['layer_clear'] is False)


def counts(rows):
    return dict(rows=len(rows), packs=len({r['pack'] for r in rows}), real_layer=sum(1 for r in rows if r['layer']),
                iris_case=sum(1 for r in rows if iris_case(r)),
                by_pattern=dict(collections.Counter(pattern(r) for r in rows).most_common()))


def totals(rows):
    """Counted two ways. Per picture pair: one row per pack and (colour picture, layer picture), however many
    materials share it (a left and a right eye usually do); this is the unit of the design's counts. Per material:
    every eye material."""
    pairs = {}
    for r in rows:
        pairs.setdefault((r['pack'], r['col'], r['layer']), r)
    return dict(per_picture_pair=counts(list(pairs.values())), per_material=counts(rows))


def pack_rows(path):
    import bntx
    import gfbmdl
    import gfpak
    files = gfpak.read(path)
    models = [gfbmdl.load(d) for _, d in files if d[:4] == b'\x20\x00\x00\x00']
    if not models:
        return []
    model = min(models, key=lambda c: (sum('_rare' in n for n in c['textures']), -len(c['meshes'])))
    stats = {}
    for _, d in files:
        if d[:4] != b'BNTX':
            continue
        for t in bntx.textures(d):
            if t['name'] in model['textures'] and t['name'] not in stats:
                try:
                    data = bntx.to_image(t).convert('RGBA').tobytes()
                    stats[t['name']] = picture_stats(zip(data[0::4], data[1::4], data[2::4], data[3::4]))
                except ValueError:
                    pass
    return eye_rows(os.path.basename(path)[:-len('.gfpak')], model, stats)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('folder', help="a folder of Let's Go Pokemon packs (pm*.gfpak)")
    ap.add_argument('--out', required=True, help='the census file to write (JSON)')
    ap.add_argument('--only', help='comma-separated pack names, for a quick look')
    a = ap.parse_args(argv)
    only = set(a.only.split(',')) if a.only else None
    rows = []
    for name in sorted(os.listdir(a.folder)):
        if name.startswith('pm') and name.endswith('.gfpak') and (not only or name[:-6] in only):
            rows += pack_rows(os.path.join(a.folder, name))
    t = totals(rows)
    with open(a.out, 'w', encoding='utf-8') as f:
        json.dump(dict(totals=t, rows=rows), f, indent=1)
    for unit, c in (('picture pairs', t['per_picture_pair']), ('materials', t['per_material'])):
        print(f"{c['rows']} eye {unit} in {c['packs']} packs; {c['real_layer']} with a real layer; "
              f"{c['iris_case']} with both switches, a colour picture with clear texels and a solid layer")
        for p, n in c['by_pattern'].items():
            print(f'  {n:4d}  {p}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
