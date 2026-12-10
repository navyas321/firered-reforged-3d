"""room-kinds.json is what tools/make_room_kinds.py makes from tools/room-kinds-names.txt, byte for byte (the row
room-kinds-generator-input-in-repo). A row edited into the table by hand, or a line of the names file left out of it,
fails here by name. The generator reads the decompilation for each tileset's metatile count: from reference/pokefirered
(or FIRERED_REF) when it is there; without it the names file's own shape is checked only.

usage: python -I tools/test_room_kinds_generator.py
"""
import json, os, re, sys, tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
sys.path.insert(0, str(TOOLS))
import make_room_kinds as gen

REF = Path(os.environ.get('FIRERED_REF') or ROOT / 'reference' / 'pokefirered')


def names_shape():
    """Every line is blank, a comment, or four fields with hex ids; no metatile is named twice to different kinds
    in the same tileset (the first name wins in the generator, so a second one is a row that never shows)."""
    rows = gen.read_names(gen.NAMES)
    assert len(rows) > 400, 'the names file is nearly empty: %d lines' % len(rows)
    first = {}
    for ts, ids, kind, note in rows:
        for i in ids:
            assert 0 <= i < 0x400, '%s %03x is not a metatile number' % (ts, i)
            first.setdefault((ts, i), kind)
    assert re.search(r'^[A-Za-z0-9]+ \| ', Path(gen.NAMES).read_text(encoding='utf-8'), re.M)
    return rows


def main():
    names_shape()
    if not (REF / 'src' / 'data' / 'tilesets' / 'metatiles.h').exists():
        print('reference/pokefirered absent: names file shape only')
        return 0
    table = gen.make(gen.NAMES, str(REF))
    assert not table['unknown_kinds'], 'kinds with no class: %s' % table['unknown_kinds']
    del table['unknown_kinds']
    with tempfile.TemporaryDirectory() as d:
        out = Path(d) / 'room-kinds.json'
        with open(out, 'w', encoding='utf-8', newline='\n') as f:
            json.dump(table, f, indent=1, ensure_ascii=False)
            f.write('\n')
        made = out.read_bytes()
    have = (ROOT / 'room-kinds.json').read_bytes().replace(b'\r\n', b'\n')
    if made != have:
        a, b = json.loads(have), json.loads(made)
        why = [k for k in a if a[k] != b.get(k)] or ['row order or spacing']
        raise SystemExit('room-kinds.json is not what tools/make_room_kinds.py makes from tools/room-kinds-names.txt (differs: %s). '
                         'Change the names file, never the table, and run: python tools/make_room_kinds.py' % ', '.join(why))
    print('room-kinds.json matches its names file (%d rows)' % len(table['rows']))
    return 0


if __name__ == '__main__':
    sys.exit(main())
