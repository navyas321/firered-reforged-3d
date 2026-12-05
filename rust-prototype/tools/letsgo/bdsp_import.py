"""Brilliant Diamond importer, the part 0.18.0 builds: models and the nine clips of kinds 152 to 386, one .glb each.

usage: python -I tools/letsgo/bdsp_import.py <Brilliant Diamond RomFS root> <output folder> [--kinds 152-386 | 152,163,248] [--dry-run]

The RomFS root is the folder holding Data/StreamingAssets/AssetAssistant, unpacked from your own copy of Pokemon Brilliant
Diamond (with its update 1.3.0, v393216). Needs Python 3.10+, UnityPy 1.24.2 and Pillow (bdsp_unity.py); nothing is downloaded.

It is OFF by default everywhere: Setup does not run it (the recipe `bdsp_pokemon` in installer/recipes.json is disabled), and nothing
else calls it. Writes <output>/pmNNNN.glb per kind and <output>/bdsp-report.json (per kind: the nine clips found, the roles
missing, the materials written and left out, the decoded counts). It writes no manifest row, no portrait and no measure
(size, floor, turn envelope): those are 0.20.0, with the eyes and the shading.

A kind that fails to read is listed in the report and skipped: one bad model never stops the rest (BD-10).
"""
import json
import os
import sys
import time
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bdsp_clips as bc
import bdsp_reader as br


def parse_kinds(text):
    """'152-386' or '152,163,248' or '152-160,248' -> a sorted list of kind numbers (1 to 493)."""
    out = set()
    for part in text.split(','):
        part = part.strip()
        if not part:
            continue
        lo, _, hi = part.partition('-')
        a, b = int(lo), int(hi or lo)
        if a > b or a < 1 or b > 493:
            raise ValueError('kinds must be inside 1-493: %r' % part)
        out.update(range(a, b + 1))
    return sorted(out)


def main(argv):
    args = [a for a in argv if not a.startswith('--')]
    flags = [a for a in argv if a.startswith('--')]
    kinds_text = next((f.split('=', 1)[1] for f in flags if f.startswith('--kinds=')), '%d-%d' % (br.FIRST_KIND, br.LAST_KIND))
    if len(args) != 2:
        print(__doc__)
        return 2
    romfs, out = args
    kinds = parse_kinds(kinds_text)
    import bdsp_unity as bu
    catalog = bu.read_catalog(romfs)
    rows = br.choose_rows(catalog, set(kinds))
    absent = [k for k in kinds if k not in rows]
    print('bdsp: %d kinds asked, %d in the game table%s' % (len(kinds), len(rows), (', absent: %s' % absent) if absent else ''))
    if '--dry-run' in flags:
        for k in sorted(rows):
            print('  %d -> %s' % (k, json.dumps(br.bundle_names(rows[k]['AssetBundleName']))))
        return 0
    os.makedirs(out, exist_ok=True)
    reports, failed, t0 = {}, {}, time.time()
    for k in sorted(rows):
        try:
            sk, meshes, materials, chosen, rep = bu.read_kind(romfs, rows[k])
            missing_required = [r for r in bc.REQUIRED if r not in chosen]
            if missing_required:
                raise ValueError('no clip for %s' % ', '.join(missing_required))
            if not meshes:
                raise ValueError('no mesh could be read')
            data, clips = br.write_model(sk, meshes, materials, chosen)
            j, _ = br.parse_glb(data)                    # what was written reads back
            with open(os.path.join(out, 'pm%04d.glb' % k), 'wb') as f:
                f.write(data)
            rep.update(clips=clips, bytes=len(data), nodes=len(j['nodes']), meshes=len(j['meshes']), skins=len(j.get('skins', [])))
            reports[str(k)] = rep
        except Exception as e:      # BD-10: one bad kind is listed, never fatal
            failed[str(k)] = '%s: %s' % (type(e).__name__, e)
            traceback.print_exc(limit=2)
    summary = dict(asked=len(kinds), written=len(reports), failed=failed, seconds=round(time.time() - t0, 1), kinds=reports)
    with open(os.path.join(out, 'bdsp-report.json'), 'w', encoding='utf-8') as f:
        json.dump(summary, f, indent=1)
    print('bdsp: %d of %d kinds written, %d failed, %.0f s' % (len(reports), len(kinds), len(failed), summary['seconds']))
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
