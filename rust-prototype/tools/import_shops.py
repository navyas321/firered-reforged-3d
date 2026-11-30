"""Import FireRed's marts and the shop's words from the pinned source (0.10.0 S-6, BL-2964 E3, E-3), into
data/shops.json: every `pokemart <label>` the scripts use (data/maps/*/scripts.inc), the item list it names (the
`.2byte ITEM_x` lines up to ITEM_NONE, in FireRed's order), and the words the shop and the clerk say (src/strings.c,
data/text/poke_mart.inc, data/event_scripts.s). Prices are not copied here: the game reads each item's price from
core.json (ItemId_GetPrice), which the core importer made from the same source. Texts are kept as the source writes
them ("\\n", "\\p", "{STR_VAR_1}", "{PAUSE_UNTIL_PRESS}", the closing "$" of a script text); the game fills the
placeholders. Nothing is typed in by hand. The source's own typo is read as the game's table does: strings.c writes
"(S)" with the kana for 0x5C and 0x5D (charmap.txt: 'シ' and '(' are both 5C, 'ス' and ')' both 5D)."""
import hashlib
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
assert subprocess.check_output(['git', '-C', str(REF), 'rev-parse', 'HEAD'], text=True).strip() == REV
sources = {}


def read(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode('utf-8')


# The English table's 0x5C and 0x5D, which strings.c spells with the kana that share their bytes.
KANA = {'シ': '(', 'ス': ')'}


def english(text):
    for kana, ascii_ in KANA.items():
        text = text.replace(kana, ascii_)
    return text


# Every map's script file that holds a `pokemart` command (the decoration marts are another command).
marts, uses = {}, 0
for scripts in sorted((REF / 'data/maps').glob('*/scripts.inc')):
    rel = f'data/maps/{scripts.parent.name}/scripts.inc'
    text = read(rel)
    labels = re.findall(r'^\s*pokemart\s+(\w+)\s*$', text, re.M)
    if not labels:
        sources.pop(rel)
        continue
    uses += len(labels)
    for label in dict.fromkeys(labels):
        m = re.search(r'^' + label + r'::\s*\n((?:\s*\.2byte\s+\w+\s*\n)+)', text, re.M)
        assert m, f'{label}: no item list in {rel}'
        items = re.findall(r'\.2byte\s+(\w+)', m.group(1))
        assert items[-1] == 'ITEM_NONE' and 'ITEM_NONE' not in items[:-1], f'{label}: {items}'
        assert label not in marts, label
        marts[label] = dict(map=scripts.parent.name, items=items[:-1])

# Nothing the script reads past the list: the list's label is followed by .2byte lines only (asserted above), and a
# mart with no item would be a shop with nothing to sell.
assert marts and all(m['items'] for m in marts.values())

strings = read('src/strings.c')


def word(label):
    m = re.search(r'const u8 ' + label + r'\[\]\s*=\s*_\("(.*?)"\);', strings)
    assert m, label
    return english(m.group(1))


WORDS = [
    # The shop menu and the buy list (shop.c).
    'gText_ShopBuy', 'gText_ShopSell', 'gText_ShopQuit', 'gFameCheckerText_Cancel', 'gText_QuitShopping',
    'gText_AnythingElseICanHelp', 'gText_YouDontHaveMoney', 'gText_Var1CertainlyHowMany', 'gText_InBagVar1',
    'gText_Var1AndYouWantedVar2', 'gText_HereYouGoThankYou', 'gText_NoMoreRoomForThis', 'gText_TimesStrVar1',
    'gText_PokedollarVar1',
    # A TM mart's detail box (shop.c LoadTmHmNameInMart): "No." and the number, the move's name; and CANCEL's dashes.
    'gText_NumberClear01', 'gText_ThreeHyphens', 'gText_SevenHyphens',
    # Selling (item_menu.c Task_ItemContext_Sell and the sale's questions).
    'gText_OhNoICantBuyThat', 'gText_HowManyWouldYouLikeToSell', 'gText_ICanPayThisMuch_WouldThatBeOkay',
    'gText_TurnedOverItemsWorthYen',
    # The answers and the pockets' names, in the Bag's order (ITEMS, KEY ITEMS, POKé BALLS, TM CASE, BERRY POUCH).
    'gText_Yes', 'gText_No', 'gText_Items', 'gText_KeyItems', 'gText_PokeBalls', 'gText_TMCase', 'gText_BerryPouch',
]
words = {label: word(label) for label in WORDS}

# The clerk's own two lines: the greeting before the menu and the goodbye after it.
poke_mart = read('data/text/poke_mart.inc')
m = re.search(r'^Text_MayIHelpYou::\s*\n((?:\s*\.string\s+".*"\s*\n)+)', poke_mart, re.M)
assert m, 'Text_MayIHelpYou'
greeting = english(''.join(re.findall(r'\.string\s+"(.*)"', m.group(1))))
scripts_s = read('data/event_scripts.s')
m = re.search(r'^Text_PleaseComeAgain::\s*\n((?:\s*\.string\s+".*"\s*\n)+)', scripts_s, re.M)
assert m, 'Text_PleaseComeAgain'
goodbye = english(''.join(re.findall(r'\.string\s+"(.*)"', m.group(1))))
assert greeting == 'Hi, there!\\nMay I help you?$' and goodbye == 'Please come again!$', (greeting, goodbye)

# The shop's own limits, read from shop.c and item_menu.c so that the game's numbers are the source's.
shop_c = read('src/shop.c')
item_menu = read('src/item_menu.c')
regular_rows = int(re.search(r'if \(sShopData\.martType == MART_TYPE_TMHM\)\s*v = (\d+);\s*else\s*v = (\d+);', shop_c).group(2))
tm_rows = int(re.search(r'if \(sShopData\.martType == MART_TYPE_TMHM\)\s*v = (\d+);', shop_c).group(1))
assert (regular_rows, tm_rows) == (6, 5), (regular_rows, tm_rows)
assert re.search(r'if \(maxQuantity > 99\)\s*sShopData\.maxQuantity = 99;', shop_c)
assert re.search(r'if \(data\[2\] > 99\)\s*data\[2\] = 99;', item_menu)
assert re.search(r'ItemId_GetPrice\(\w+\) / 2 \* data\[8\]', item_menu)
# ItemIdToBattleMoveId (party_menu.c): the move of TM or HM n is sTMHMMoves[n]; LoadTmHmNameInMart numbers a machine
# item - ITEM_DEVON_SCOPE (shop.c), and the table starts at ITEM_TM01.
party_c = read('src/party_menu.c')
assert re.search(r'u16 tmNumber = item - ITEM_TM01_FOCUS_PUNCH;\s*return sTMHMMoves\[tmNumber\];', party_c)
assert re.search(r'ConvertIntToDecimalStringN\(gStringVar1, item - ITEM_DEVON_SCOPE, 2, 2\)', shop_c)
tm_table = re.search(r'static const u16 sTMHMMoves\[\] =\s*\{(.*?)\};', read('src/data/party_menu.h'), re.S).group(1)
tm_moves = re.findall(r'MOVE_\w+', tm_table)
assert len(tm_moves) == 58 and tm_moves[0] == 'MOVE_FOCUS_PUNCH', len(tm_moves)
limits = dict(max_quantity=99, step=10, sell_divisor=2, list_rows=regular_rows, tm_list_rows=tm_rows)

out = dict(revision=REV, marts=marts, words=words, greeting=greeting, goodbye=goodbye, limits=limits, tm_moves=tm_moves, tm_origin='ITEM_DEVON_SCOPE', tm_first='ITEM_TM01')
(ROOT / 'data/shops.json').write_text(json.dumps(out, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
(ROOT / 'data/shops-provenance.json').write_text(
    json.dumps(dict(revision=REV, sources=sources, marts=len(marts), pokemart_uses=uses,
                    items=sum(len(m['items']) for m in marts.values()), words=len(words)), indent=2) + '\n', encoding='utf-8')
print(f"Shops: {len(marts)} marts ({uses} pokemart uses), {sum(len(m['items']) for m in marts.values())} listed items, {len(words)} words")
