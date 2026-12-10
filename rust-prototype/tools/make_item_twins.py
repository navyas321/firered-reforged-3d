"""Write tools/letsgo/item_twins.json: which of the game's items is which Let's Go item (D-592; reviewer on #705: match items by id or a
recorded rename table, never by the English name at run time).

usage: python tools/make_item_twins.py <Let's Go RomFS root>      (run by hand when the game gains items; the table is committed and read by
                                                                   import_letsgo_items.py and the game's src/item_picture.rs test)

The game's items are FireRed's (data/core.json, by constant: ITEM_POTION) and the ones it adds (the KEY STONE and the Mega Stones of data/modern.json
`mega_forms`, the items src/added_items.rs declares). A Let's Go
item is a line of bin/message/English/common/itemname.dat, its number the line. An item is the Let's Go item whose English name, letters and
digits only, is its constant's (ITEM_HYPER_POTION and "Hyper Potion"), or the Let's Go name RENAMED records for it: the items Let's Go renamed.
A TM or HM is never matched (the same number teaches another move). Every row is checked against the file it was read from; a RENAMED item
that finds no line stops the run. The file each picture is written to, and looked up by, is the constant's lowercase without ITEM_ (`file`).
"""
import json
import os
import re
import sys
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(HERE, 'letsgo'))
import game_data  # noqa: E402

# The items Let's Go calls by another name (FireRed's english name -> Let's Go's).
RENAMED = {
    'ITEM_X_SPECIAL': 'X Sp. Atk',      # X SPECIAL
    'ITEM_X_DEFEND': 'X Defense',       # X DEFEND
    'ITEM_OAKS_PARCEL': 'Parcel',       # OAK'S PARCEL
    'ITEM_LIFT_KEY': 'Elevator Key',    # LIFT KEY
    'ITEM_ITEMFINDER': 'Dowsing Machine',   # ITEMFINDER
    'ITEM_ROOM_1_KEY': 'Key to Room 1',     # ROOM 1 KEY (Ruby and Sapphire's, in FireRed's table)
    'ITEM_ROOM_2_KEY': 'Key to Room 2',
    'ITEM_ROOM_4_KEY': 'Key to Room 4',
    'ITEM_ROOM_6_KEY': 'Key to Room 6',
}


def plain(s):
    """Letters and digits, lowercase, an accented letter its plain one."""
    s = ''.join(c for c in unicodedata.normalize('NFKD', s) if not unicodedata.combining(c))
    return re.sub(r'[^a-z0-9]+', '', s.lower())


def constants():
    """Every item constant of the game: FireRed's (data/core.json `items`), the KEY STONE and the 15 Mega Stones (data/modern.json `mega_forms`,
    each form's `stone`; the KEY STONE is mega.rs `KEY_STONE`), and the items src/added_items.rs declares (its `pub const NAME: &str = "ITEM_..."`
    lines: the game's own data, never a test's strings)."""
    items = json.load(open(game_data.data_file('core.json', ROOT), encoding='utf-8'))['items']
    out = [v['itemId'] for k, v in sorted(items.items(), key=lambda kv: int(kv[0])) if v['itemId'] != 'ITEM_NONE']
    declared = re.compile(r'^pub const [A-Z0-9_]+: &str = "(ITEM_[A-Z0-9_]+)";', re.M)
    added = declared.findall(open(os.path.join(ROOT, 'src', 'mega.rs'), encoding='utf-8').read())
    forms = json.load(open(os.path.join(ROOT, 'data', 'modern.json'), encoding='utf-8'))['mega_forms']
    added += sorted({f['stone'] for f in forms.values()})
    added += declared.findall(open(os.path.join(ROOT, 'src', 'added_items.rs'), encoding='utf-8').read())
    for c in added:
        if c not in out:
            out.append(c)
    return out


def twins(names, consts, drawn):
    """[{firered, letsgo, letsgo_name, file}] for every constant with a Let's Go line. `drawn`: the numbers Let's Go has a picture of
    (its icon textures). A name on more than one line (Let's Go repeats some key items: S.S. Ticket is lines 456, 736 and 873) is the
    one of those lines Let's Go has a picture of; with none, the item has no Let's Go picture and no row; with two or more, the run
    stops."""
    by = {}
    for n, name in enumerate(names):
        k = plain(name)
        if k and not re.fullmatch(r'(tm|hm)\d+', k):
            by.setdefault(k, []).append(n)
    rows = []
    for c in consts:
        lines = by.get(plain(RENAMED.get(c, c[len('ITEM_'):])), [])
        if len(lines) > 1:
            lines = [n for n in lines if n in drawn]
            if len(lines) > 1:
                raise SystemExit("make_item_twins: %s is Let's Go lines %r, each with a picture" % (c, lines))
        if lines:
            n = lines[0]
            rows.append(dict(firered=c, letsgo=n, letsgo_name=names[n], file=c[len('ITEM_'):].lower()))
    for c in RENAMED:
        if not any(r['firered'] == c for r in rows):
            raise SystemExit('make_item_twins: Let\'s Go has no line named %r for %s' % (RENAMED[c], c))
    return rows


def main():
    from import_letsgo_masters import messages
    import bntx
    import import_letsgo_items as I
    names = messages(os.path.join(sys.argv[1], 'bin', 'message', 'English', 'common', 'itemname.dat'))
    files = I.sarc_files(open(os.path.join(sys.argv[1], 'bin', 'app', 'icon_item', 'itemdummy.arc'), 'rb').read())
    drawn = {I.item_number(t['name']) for t in bntx.textures(next(v for k, v in files.items() if k.endswith('.bntx')))}
    consts = constants()
    rows = twins(names, consts, drawn)
    # The game's items with no Let's Go line or picture (TMs and HMs aside: never matched), recorded so the game's test can tell a forgotten
    # item from one Let's Go does not have.
    paired = {r['firered'] for r in rows}
    none = [c for c in consts if c not in paired and not re.fullmatch(r'ITEM_(TM|HM)\d+', c)]
    head = dict(source="Let's Go bin/message/English/common/itemname.dat; written by tools/make_item_twins.py", renamed=RENAMED, none=none)
    text = json.dumps(head, indent=1, ensure_ascii=False)[:-2] + ',\n "items": [\n' + ',\n'.join(
        '  ' + json.dumps(r, ensure_ascii=False) for r in rows) + '\n ]\n}\n'
    assert json.loads(text) == dict(head, items=rows)
    with open(os.path.join(HERE, 'letsgo', 'item_twins.json'), 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)
    print('item twins: %d of %d items; %d with no Let\'s Go line or picture' % (len(rows), len(consts), len(none)))


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main()
