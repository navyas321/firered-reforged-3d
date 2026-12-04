"""The FAME CHECKER's tables, read from the pinned source (0.17.0): the sixteen people, their six facts each with the words
FireRed shows (data/text/fame_checker.inc), the order and the names of the list (src/fame_checker.c), and every script that
unlocks an entry (`famechecker` in data/maps/*/scripts.inc and data/scripts/fame_checker.inc) with the story flags that say
the script has run (the witnesses; see `witnesses` below).

Called by import_core.py (`fame_table`), which puts the result in data/core.json under "fame". Nothing here is typed in by
hand but the five graphics of the four people whose pictures are not trainer pictures (FireRed loads their own sprites in
CreatePersonPicSprite; the source names them by the sprite files, which the asserts below check).

Texts are kept as the source writes them ("\\n", "\\p", "{PLAYER}", the colour and font codes); the game reads them."""
import re

# CreatePersonPicSprite (fame_checker.c 1342-1378): the four people drawn from a sprite sheet of their own, not a trainer picture,
# and the object picture of the same person (the people table's key).
OWN_SPRITES = {
    'FAMECHECKER_OAK': ('prof_oak', 'OBJ_EVENT_GFX_PROF_OAK'),
    'FAMECHECKER_DAISY': ('daisy', 'OBJ_EVENT_GFX_DAISY'),
    'FAMECHECKER_BILL': ('bill', 'OBJ_EVENT_GFX_BILL'),
    'FAMECHECKER_MRFUJI': ('mr_fuji', 'OBJ_EVENT_GFX_MR_FUJI'),
}
# The story flags a script sets that say it has run (a name's start). A flag that hides or shows a thing, a temporary flag
# and a system flag of the engine say nothing of the story, so they are not witnesses.
WITNESS_FLAG = re.compile(r'^FLAG_(DEFEATED_|BADGE\d\d_GET$|GOT_|RESCUED_|SYS_POKEDEX_GET$)')
FLAVORS = 6


def defines(text):
    """Every `#define NAME value` of a header, the value as written."""
    return {k: v.strip() for k, v in re.findall(r'^#define[ \t]+(\w+)[ \t]+(.+?)[ \t]*(?://.*)?$', text, re.M)}


def evaluate(name, table, seen=()):
    """The number a header's define stands for (`(SYS_FLAGS + 0x20)`, `(FLAG_0x4FF + 1)`)."""
    assert name not in seen, f'{name} defined by itself'
    expr = table[name]
    expr = re.sub(r'[A-Za-z_]\w*', lambda m: str(evaluate(m[0], table, seen + (name,))) if m[0] in table else m[0], expr)
    assert re.fullmatch(r'[\s0-9a-fA-Fx+\-()]*', expr), f'{name}: {expr}'
    return eval(expr)


def labelled(text):
    """The `.string` text of each `label::` of an include file, joined, as the source writes it, without the closing `$`."""
    out = {}
    for label, body in re.findall(r'^(\w+)::[^\n]*\n((?:[ \t]+\.string[^\n]*\n)+)', text, re.M):
        joined = ''.join(re.findall(r'\.string\s+"(.*)"', body))
        assert joined.endswith('$'), label
        out[label] = joined[:-1]
    return out


def array(text, name, token):
    """The `token`s of a static array of the source, in order."""
    m = re.search(r'\b' + name + r'\[[^\]]*\]\s*=\s*\{(.*?)\};', text, re.S)
    assert m, name
    return re.findall(token, re.sub(r'//[^\n]*', '', m[1]))


def sites(read, files, trainer_ids, flag_table):
    """Every script of the source that unlocks an entry: the `famechecker person, index` (a fact) and `famechecker person,
    FCPICKSTATE_COLORED, UpdatePickStateFromSpecialVar8005` (the person is met) lines, each with its witnesses: the numbers of
    the flags that are set when the script has run, which is when an old save past it should have the entry.
    A witness is, in order of the script's own text: a story flag the script's label sets (WITNESS_FLAG); the trainer flag of
    the trainer its label starts a battle with; or, for a label that is the continuation of a trainer battle (the script that runs
    when the trainer has lost), that trainer's flag. A script with none of them (a sign, a person's talk) has no witness: the save
    cannot say it was read, so it is not guessed."""
    start = evaluate('TRAINER_FLAGS_START', flag_table)
    labels = {}
    for path in files:
        for label, body in re.findall(r'^(\w+)::[^\n]*\n(.*?)(?=^\w+::|\Z)', read(path), re.M | re.S):
            labels[label] = (path, body)
    continuation = {}
    for _, (path, body) in labels.items():
        for trainer, after in re.findall(r'trainerbattle_single\s+(TRAINER_\w+)\s*,\s*\w+\s*,\s*\w+\s*,\s*(\w+)', body):
            continuation[after] = trainer
    out = []
    for label, (path, body) in labels.items():
        found = re.findall(r'^\s*famechecker\s+(FAMECHECKER_\w+)\s*,\s*(\w+)(?:\s*,\s*(\w+))?\s*$', body, re.M)
        if not found:
            continue
        flags = [f for f in re.findall(r'^\s*setflag\s+(FLAG_\w+)', body, re.M) if WITNESS_FLAG.match(f)]
        trainers = re.findall(r'^\s*trainerbattle\w*\s+(TRAINER_\w+)', body, re.M)
        if label in continuation:
            trainers.append(continuation[label])
        witness = sorted({evaluate(f, flag_table) for f in flags} | {start + trainer_ids[t] for t in trainers})
        for person, what, function in found:
            if function:
                assert (what, function) == ('FCPICKSTATE_COLORED', 'UpdatePickStateFromSpecialVar8005'), (label, what, function)
                index = None
            else:
                index = int(what)
                assert 0 <= index < FLAVORS, (label, what)
            out.append(dict(label=label, file=path, person=person, index=index, witness=witness))
    return out


def fame_table(read, files, trainer_ids, trainers):
    """The whole table. `read(path)` reads a file of the source (and records its hash); `files` the script files to search;
    `trainer_ids` the TRAINER_ numbers; `trainers` the importer's trainers by number (their names)."""
    consts = defines(read('include/constants/fame_checker.h'))
    people = sorted(((k, int(v)) for k, v in consts.items() if k.startswith('FAMECHECKER_') and k != 'NUM_FAMECHECKER_PERSONS'), key=lambda x: x[1])
    assert [n for _, n in people] == list(range(16)) and int(consts['NUM_FAMECHECKER_PERSONS']) == 16
    assert (int(consts['FCPICKSTATE_NO_DRAW']), int(consts['FCPICKSTATE_SILHOUETTE']), int(consts['FCPICKSTATE_COLORED'])) == (0, 1, 2)
    c = read('src/fame_checker.c')
    text = labelled(read('data/text/fame_checker.inc'))
    non_trainer = {k: v for k, v in re.findall(r'#define\s+(FAME_CHECKER_\w+)\s+\(FC_NONTRAINER_START \+ (\d+)\)', c)}
    assert len(non_trainer) == 4
    trainer_of = dict(re.findall(r'\[(FAMECHECKER_\w+)\]\s*=\s*(\w+)\s*,?', c.split('sTrainerIdxs[]')[1].split('};')[0]))
    pic_of = dict(re.findall(r'\[(FAMECHECKER_\w+)\]\s*=\s*(TRAINER_PIC_\w+)\s*,?', c.split('sFameCheckerTrainerPicIdxs[]')[1].split('};')[0]))
    assert len(trainer_of) == 16 and len(pic_of) == 16
    names = array(c, 'sNonTrainerNamePointers', r'g\w+')
    words = {m[0]: m[1] for m in re.findall(r'const u8 (g\w+)\[\]\s*=\s*_\("(.*?)"\);', read('src/strings.c'))}
    heads = array(c, 'sFameCheckerNameAndQuotesPointers', r'g\w+')
    assert len(heads) == 32
    flavor = array(c, 'sFameCheckerFlavorTextPointers', r'g\w+')
    where = array(c, 'sFlavorTextOriginLocationTexts', r'g\w+')
    who = array(c, 'sFlavorTextOriginObjectNameTexts', r'g\w+')
    graphics = array(c, 'sFameCheckerArrayNpcGraphicsIds', r'OBJ_EVENT_GFX_\w+')
    assert len(flavor) == len(where) == len(who) == len(graphics) == 16 * FLAVORS
    for sprite, _ in OWN_SPRITES.values():
        assert f'graphics/fame_checker/{sprite}.4bpp' in c, sprite
    persons = []
    for key, number in people:
        t = trainer_of[key]
        if t.startswith('FAME_CHECKER_'):
            own = int(non_trainer[t])
            label = words[names[own]]
            trainer = None
        else:
            trainer = trainer_ids[t]
            label = trainers[str(trainer)]['name']
        own_sprite = OWN_SPRITES.get(key)
        persons.append(dict(
            key=key[len('FAMECHECKER_'):], name=label, trainer=trainer,
            # What the person is drawn from: a trainer picture, or (four people) an object picture of the game's own.
            pic=pic_of[key], graphic=own_sprite[1] if own_sprite else None,
            heading=text[heads[number]], quote=text[heads[16 + number]],
            facts=[dict(text=text[flavor[number * FLAVORS + i]], place=text[where[number * FLAVORS + i]], who=text[who[number * FLAVORS + i]], graphic=graphics[number * FLAVORS + i])
                   for i in range(FLAVORS)]))
    # AdjustGiovanniIndexIfBeatenInGym (fame_checker.c 1062-1072): once the gym leader has been fought, GIOVANNI takes the list
    # place 9 (LORELEI's) and those after move up one.
    assert re.search(r'if \(HasTrainerBeenFought\(TRAINER_LEADER_GIOVANNI\) == TRUE\)\s*\{\s*if \(a0 == 9\)\s*return FAMECHECKER_GIOVANNI;\s*if \(a0 > 9\)\s*return a0 - 1;', c)
    flag_table = {**defines(read('include/constants/opponents.h')), **defines(read('include/constants/flags.h'))}
    found = sites(read, files, trainer_ids, flag_table)
    for s in found:
        s['person'] = int(consts[s['person']])
    assert {s['person'] for s in found} == set(range(16))
    # Every one of the 96 facts and the 16 people is unlocked by some script.
    assert {(s['person'], s['index']) for s in found if s['index'] is not None} == {(p, i) for p in range(16) for i in range(FLAVORS)}
    return dict(
        persons=persons, sites=found, giovanni_slot=9, giovanni_fought=trainer_ids['TRAINER_LEADER_GIOVANNI'] + evaluate('TRAINER_FLAGS_START', flag_table),
        cancel=words['gFameCheckerText_Cancel'], closed=words['gFameCheckerText_FameCheckerWillBeClosed'])
