"""Writes the Master Trainers' people, scripts and texts into own-scenes.json (0.25.0 MT-2, MT-5..MT-8).

usage: python tools/gen_master_scenes.py        (after tools/place_masters.py; reads master-trainers.json, data/world.json, data/actors.json)

Every row it writes has an id or label of its own (MASTER_*, SHOWME_*, OwnScene_Master_*, OwnScene_ShowMe_*, OwnScene_Title_*, and the
texts OwnScene_Text_Master*, _ShowMe*, _Title*); running it again removes those rows and writes them anew, and touches no other. A trainer
whose map is `pending` (stretch 8's Route 23 and Victory Road) has no person yet: its row stays in master-trainers.json.
Each trainer's own script sets VAR_0x8004 to the kind, buffers the kind's name and says one of three hello templates (the kind mod 3),
then goes on in the shared scripts (the duel's check, the battle, the win and the loss).
"""
import json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
sys.path.insert(0, os.path.join(ROOT, 'tools', 'letsgo'))
import game_data  # noqa: E402
import place_masters as pm

FILE = os.path.join(ROOT, 'own-scenes.json')
GFX = {'COOLTRAINER': 'COOLTRAINER_M', 'LASS': 'LASS', 'SCIENTIST': 'SCIENTIST', 'HIKER': 'HIKER', 'BEAUTY': 'BEAUTY',
       'BUG CATCHER': 'BUG_CATCHER', 'PSYCHIC': 'PSYCHIC', 'BIRD KEEPER': 'BIRD_KEEPER', 'BLACK BELT': 'BLACK_BELT', 'YOUNGSTER': 'YOUNGSTER'}
SHOW_ME_GFX = {132: 'GENTLEMAN', 144: 'BIRD_KEEPER', 145: 'BIRD_KEEPER', 146: 'BIRD_KEEPER', 150: 'PSYCHIC', 151: 'PSYCHIC', 440: 'SCIENTIST', 441: 'SCIENTIST'}
WHEN = [{'flag': 'FLAG_SYS_GAME_CLEAR', 'set': True}, {'rule': 'master_trainers', 'set': True}]
RULE_ONLY = [{'rule': 'master_trainers', 'set': True}]
OURS = re.compile(r'^\s*\{"(id|label)": "(MASTER_|SHOWME_|OwnScene_Master_|OwnScene_ShowMe_|OwnScene_Title_|OwnScene_Text_Master|OwnScene_Text_ShowMe|OwnScene_Text_Title)')

# Each line keeps to one {STR_VAR_1} and a short rest, so the widest kind name still fits the dialogue box (ui_tokens test), two lines a page.
HELLO = [
    "I'm the {STR_VAR_1} MASTER!\\pMy {STR_VAR_1} is the best!\\nWant to find out?",
    "I raise only {STR_VAR_1}.\\nThey're the best there is!\\pDo you have one of your own?",
    "One {STR_VAR_1} is all I need.\\pBring yours, and we'll see\\nwhose is stronger!",
]
SHOW_HELLO = [
    "I'm looking for a strong\\n{STR_VAR_1}.\\pLevel 70 or higher, that is.",
    "Is there a mighty {STR_VAR_1}\\nin your team?\\pOnly level 70 and up.",
    "Show me a {STR_VAR_1}, level 70\\nor higher, for the title!",
]
TEXTS = {
    'OwnScene_Text_MasterAsk': "A duel: one {STR_VAR_1} each,\\nno items at all. Ready?",
    'OwnScene_Text_MasterDeclined': "Come back when you're ready.",
    'OwnScene_Text_MasterNoMon': "You have no POKéMON!\\nCome back with a {STR_VAR_1}.",
    'OwnScene_Text_MasterWrongKind': "You need your own {STR_VAR_1}.\\nNo other will do!",
    'OwnScene_Text_MasterWaiting': "You beat me today already!\\nCome back tomorrow.",
    'OwnScene_Text_MasterWon': "Amazing! Your {STR_VAR_1} wins!\\pYou're a {STR_VAR_1} MASTER now!",
    'OwnScene_Text_MasterGrand': "...You've beaten every MASTER!\\pYou are the GRAND MASTER!",
    'OwnScene_Text_MasterLost': "My {STR_VAR_1} wins!\\nTry again whenever you like.",
    'OwnScene_Text_ShowMeNo': "That's not enough.\\pShow me a {STR_VAR_1} at\\nlevel 70 or higher.",
    'OwnScene_Text_ShowMeAlready': "You're a {STR_VAR_1} MASTER\\nalready. Well done!",
    'OwnScene_Text_ShowMeYes': "Wow! That {STR_VAR_1} is superb!\\pYou're a {STR_VAR_1} MASTER now!",
    'OwnScene_Text_TitleHello': "Oh, you hold MASTER titles!\\pI can tell everyone which one\\nyou like best.",
    'OwnScene_Text_TitleNone': "Beat a MASTER, and come back.\\pI'll tell everyone your title!",
    'OwnScene_Text_TitleAsk': "{STR_VAR_1} MASTER...\\nShall I tell everyone this one?",
    'OwnScene_Text_TitleDone': "Wonderful! Now everyone knows\\nyou as {STR_VAR_1} MASTER.",
}
for i, t in enumerate(HELLO):
    TEXTS[f'OwnScene_Text_MasterHello{i}'] = t
for i, t in enumerate(SHOW_HELLO):
    TEXTS[f'OwnScene_Text_ShowMeHello{i}'] = t

SHARED = {
    'OwnScene_Master_Duel': [
        'special MasterDuelCheck',
        'goto_if_eq VAR_RESULT, 3, OwnScene_Master_Waiting',
        'goto_if_eq VAR_RESULT, 2, OwnScene_Master_NoMon',
        'goto_if_eq VAR_RESULT, 1, OwnScene_Master_WrongKind',
        'goto_if_eq VAR_RESULT, 4, OwnScene_Master_Done',
        'msgbox OwnScene_Text_MasterAsk, MSGBOX_YESNO',
        'goto_if_eq VAR_RESULT, 0, OwnScene_Master_Declined',
        'closemessage',
        'masterbattle',
        'goto_if_eq VAR_RESULT, 2, OwnScene_Master_Grand',
        'goto_if_eq VAR_RESULT, 1, OwnScene_Master_Won',
        'msgbox OwnScene_Text_MasterLost, MSGBOX_DEFAULT',
        'release',
        'end'],
    'OwnScene_Master_Won': ['playfanfare MUS_LEVEL_UP', 'waitfanfare', 'msgbox OwnScene_Text_MasterWon, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Master_Grand': ['playfanfare MUS_LEVEL_UP', 'waitfanfare', 'msgbox OwnScene_Text_MasterWon, MSGBOX_DEFAULT',
                              'msgbox OwnScene_Text_MasterGrand, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Master_Waiting': ['msgbox OwnScene_Text_MasterWaiting, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Master_NoMon': ['msgbox OwnScene_Text_MasterNoMon, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Master_WrongKind': ['msgbox OwnScene_Text_MasterWrongKind, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Master_Declined': ['msgbox OwnScene_Text_MasterDeclined, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Master_Done': ['release', 'end'],
    'OwnScene_ShowMe_Check': [
        'special MasterShowMeCheck',
        'goto_if_eq VAR_RESULT, 2, OwnScene_ShowMe_Already',
        'goto_if_eq VAR_RESULT, 1, OwnScene_ShowMe_No',
        'special MasterGiveTitle',
        'goto_if_eq VAR_RESULT, 1, OwnScene_ShowMe_Grand',
        'playfanfare MUS_LEVEL_UP', 'waitfanfare',
        'msgbox OwnScene_Text_ShowMeYes, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_ShowMe_Grand': ['playfanfare MUS_LEVEL_UP', 'waitfanfare', 'msgbox OwnScene_Text_ShowMeYes, MSGBOX_DEFAULT',
                              'msgbox OwnScene_Text_MasterGrand, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_ShowMe_No': ['msgbox OwnScene_Text_ShowMeNo, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_ShowMe_Already': ['msgbox OwnScene_Text_ShowMeAlready, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Title_Woman': [
        'lock', 'faceplayer', 'special MasterTitleCount',
        'goto_if_eq VAR_RESULT, 0, OwnScene_Title_None',
        'msgbox OwnScene_Text_TitleHello, MSGBOX_DEFAULT',
        'goto OwnScene_Title_Loop'],
    'OwnScene_Title_Loop': [
        'special MasterNextTitle',
        'msgbox OwnScene_Text_TitleAsk, MSGBOX_YESNO',
        'goto_if_eq VAR_RESULT, 0, OwnScene_Title_Loop',
        'msgbox OwnScene_Text_TitleDone, MSGBOX_DEFAULT', 'release', 'end'],
    'OwnScene_Title_None': ['msgbox OwnScene_Text_TitleNone, MSGBOX_DEFAULT', 'release', 'end'],
}


def one(row):
    return '    ' + json.dumps(row, ensure_ascii=False, separators=(', ', ': '))


def rewrite(lines, name, rows):
    """Replaces our rows in the array `name`; the other rows are kept as they are."""
    start = next(i for i, l in enumerate(lines) if l.startswith(f'  "{name}": ['))
    end = next(i for i in range(start + 1, len(lines)) if lines[i].rstrip() in ('  ],', '  ]'))
    body = lines[start + 1:end]
    # whole-row removal: our rows are single lines
    body = [l for l in body if not OURS.match(l)]
    while body and not body[-1].strip():
        body.pop()
    body[-1] = body[-1].rstrip().rstrip(',') + ','
    body += [one(r) + ',' for r in rows]
    body[-1] = body[-1].rstrip(',')
    return lines[:start + 1] + body + lines[end:]


def main():
    master = json.load(open(os.path.join(ROOT, 'master-trainers.json'), encoding='utf-8'))
    people, scripts, texts = [], [], []
    for b in master['battlers']:
        if b['pending'] or not b.get('at'):
            continue
        k = b['kind']
        people.append({'id': f'MASTER_{k:03d}', 'map': b['map'], 'at': b['at'], 'facing': b['facing'], 'kind': 'OBJ_EVENT_GFX_' + GFX[b['class']],
                       'local_id': 300 + k, 'when': WHEN, 'script': f'OwnScene_Master_{k:03d}', 'built': True,
                       'why': f"0.25.0 MT-2: the Master Trainer of kind {k} ({b['place']}), after the Hall of Fame, while the MASTER TRAINERS rule is on; cell by tools/place_masters.py."})
        scripts.append({'label': f'OwnScene_Master_{k:03d}', 'commands': ['lock', 'faceplayer', f'setvar VAR_0x8004, {k}', f'bufferspeciesname STR_VAR_1, {k}',
                                                                         f'msgbox OwnScene_Text_MasterHello{k % 3}, MSGBOX_DEFAULT', 'goto OwnScene_Master_Duel']})
    for m in master['show_me']:
        if m['pending'] or not m.get('at'):
            continue
        k = m['kind']
        people.append({'id': f'SHOWME_{k:03d}', 'map': m['map'], 'at': m['at'], 'facing': m['facing'], 'kind': 'OBJ_EVENT_GFX_' + SHOW_ME_GFX[k],
                       'local_id': 300 + k, 'when': WHEN, 'script': f'OwnScene_ShowMe_{k:03d}', 'built': True,
                       'why': f"0.25.0 MT-5: the show-me trainer of kind {k} ({m['place']}): a Pokemon of the kind at level 70 or higher in the team gives the title."})
        scripts.append({'label': f'OwnScene_ShowMe_{k:03d}', 'commands': ['lock', 'faceplayer', f'setvar VAR_0x8004, {k}', f'bufferspeciesname STR_VAR_1, {k}',
                                                                         f'msgbox OwnScene_Text_ShowMeHello{k % 3}, MSGBOX_DEFAULT', 'goto OwnScene_ShowMe_Check']})
    # the title woman of the Celadon Condominiums: the first good cell near the middle of the 3F
    world = {m['id']: m for m in json.load(open(game_data.data_file('world.json', ROOT), encoding='utf-8'))['maps']}
    actors = json.load(open(game_data.data_file('actors.json', ROOT), encoding='utf-8'))['maps']
    own = [p for p in people if p['map'] == 'celadon_condo_3f']
    objects = list(actors.get('celadon_condo_3f', {}).get('objects', [])) + [{'at': p['at'], 'local_id': p['local_id']} for p in own]
    m = pm.Map(world['celadon_condo_3f'], objects)
    ground = m.flood(tuple(m.m['spawn']))
    choice = None
    for c in sorted(ground, key=lambda c: (abs(c[0] - m.w // 2) + abs(c[1] - m.h // 2), c)):
        for f in ('south', 'west', 'east', 'north'):
            if m.good(c, f, True):
                choice = (c, f)
                break
        if choice:
            break
    if not choice:
        raise SystemExit('no cell for the title woman')
    people.append({'id': 'MASTER_TITLE_WOMAN', 'map': 'celadon_condo_3f', 'at': list(choice[0]), 'facing': choice[1], 'kind': 'OBJ_EVENT_GFX_BEAUTY',
                   'local_id': 299, 'when': RULE_ONLY, 'script': 'OwnScene_Title_Woman', 'built': True,
                   'why': '0.25.0 MT-7: the woman who tells everyone which MASTER title the player likes best (the Trainer Card shows it).'})
    for label, commands in SHARED.items():
        scripts.append({'label': label, 'commands': commands})
    for label, line in TEXTS.items():
        texts.append({'label': label, 'line': line})
    lines = open(FILE, encoding='utf-8').read().split('\n')
    lines = rewrite(lines, 'people', people)
    lines = rewrite(lines, 'scripts', scripts)
    lines = rewrite(lines, 'texts', texts)
    with open(FILE, 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(lines))
    json.load(open(FILE, encoding='utf-8'))
    print('people', len(people), 'scripts', len(scripts), 'texts', len(texts))


if __name__ == '__main__':
    main()
