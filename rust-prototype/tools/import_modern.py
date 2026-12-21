"""BL-3039, D-148/D-233: Modern's numbers from Pokemon Showdown's base data (the ninth generation's), at the pinned
commit 51d66c4096cbc62343fd76d075810e5bf269a8d1 (MIT). Reads data/moves.ts, pokedex.ts and typechart.ts from the
checkout given, checks each file's SHA-256 against the pinned list, and writes data/modern.json (generated, not
committed) and data/modern-provenance.json (committed).

For each of FireRed's 354 moves: power, accuracy, PP, type, category, priority. For each of the 386 kinds: base
stats. The type chart. The added moves (MA-1) with their names, and Let's Go's level-up list for each kind numbered 1
to 151 (MA-W, "letsgo_level_up" on the kind's row). Nothing is typed by hand; a FireRed move with no row stops the
import with its name.

usage: python -I tools/import_modern.py [showdown checkout] [battle_all.json] [out dir]
(defaults: reference/pokemon-showdown, data/battle_all.json, data; fetch-modern.ps1 fetches the first)
"""
import hashlib
import json
import re
import sys
from pathlib import Path

COMMIT = '51d66c4096cbc62343fd76d075810e5bf269a8d1'
PINNED = {
    'data/moves.ts': '7f7ca039190ebf3a86aa58f254e22d4b196857977781560d4c8d41a6c0ef6db2',
    'data/pokedex.ts': '5e572601f4700f99835845eee5cd3e53362e43d885e2753fcc32418f636b83ed',
    'data/typechart.ts': '9b4cd632118111e4f3154e2ad50e752e07463fbae655e85f44304101bd90b1ad',
    # The abilities the later slices' kinds bring (D-376 step 3; FireRed has none of them), by the simulator's own rows.
    'data/abilities.ts': 'e942ef6a75cdd50095f6b68c27e772ea91f2202714a30b04539ff17b7b93c065',
    # The moves Modern adds (MA-1, D-301): Let's Go's and Brilliant Diamond's learn lists, and the rule sets their
    # numbers inherit through (gen8bdsp from gen8; gen7letsgo from gen7, from gen8).
    'data/mods/gen7letsgo/learnsets.ts': 'ef2965eb8838794deb230c025323c8de4429f5ef5cd333e8cde07a7da4dcf8fc',
    'data/mods/gen7letsgo/moves.ts': 'b3355fc0c36ae170d37cfde9b81d5208b4647220637c9d98fd3f3f7debe3a3cc',
    'data/mods/gen8bdsp/learnsets.ts': '645ede52d10b77caf94d5bc46535c11599a6fb488e94e39b6786a3739f9fc4cf',
    'data/mods/gen8bdsp/moves.ts': '8c292719fa5d2ea310608f8c63831495821e74ae9871a54e114534c0917958f5',
    'data/mods/gen8/moves.ts': 'd75a2e25ce019c8619a71bd271ebb3521d8ed54b33540a0961f67320f5231f2e',
    'data/mods/gen7/moves.ts': 'd043fc23b4a812ba8734d3520c8f4d7ee629b42b24d005382a447b050db9f8bc',
    # D-457 (ST-1), D-1277: the newest main games' level-up entries ("9L12") for every kind 1 to 386.
    'data/learnsets.ts': 'cdab542e58b6d276122cce4ee2ff5597123f773cd1d053ecbfd4b81a54d1bafb',
}
# D-457 (ST-1, the owner: "Do 1 A"), D-1277: under MODERN every kind numbered 1 to 386 learns by the newest main games' list it has
# (`newest_level_up`); a move of it the game does not ship is left out and listed, never replaced by hand.
# D-457 (ST-2): one override on top, with its reason: the CHARMANDER line learns METAL CLAW at level 10 (FireRed gave it
# at 13, Radical Red at 10), so a level-13 CHARMANDER stands up to BROCK.
LEVEL_UP_OVERRIDES = {
    'SPECIES_CHARMANDER': [[10, 'MOVE_METAL_CLAW']],
    'SPECIES_CHARMELEON': [[10, 'MOVE_METAL_CLAW']],
    'SPECIES_CHARIZARD': [[10, 'MOVE_METAL_CLAW']],
}
# FireRed's last move (MOVE_PSYCHO_BOOST, include/constants/moves.h): the moves Modern adds are numbered above it.
FIRERED_LAST = 354
# The abilities the later slices need (planner's queue, 2026-11-30; D-376 step 3): the Mega kinds' eight and the Alolan
# forms' nine. Each takes the simulator's own number, as an added move does (all above FireRed's last, 77, CLOUD NINE's
# AIR LOCK); none is FireRed's.
ADDED_ABILITIES = ('toughclaws', 'megalauncher', 'adaptability', 'noguard', 'parentalbond', 'aerilate', 'moldbreaker',
                   'steadfast', 'gluttony', 'surgesurfer', 'snowcloak', 'tanglinghair', 'technician', 'furcoat',
                   'poisontouch', 'frisk', 'cursedbody',
                   # MELMETAL's (0.25.0, D-540): MELTAN's MAGNET PULL is FireRed's own.
                   'ironfist',
                   # SIMPLE (D-356, SB-1 as amended): the same rule, its own number; SIMPLE BEAM's ability, built apart.
                   'simple')
# The engine holds an ability's number in a byte (battle::Mon.ability: u8): a number the type cannot hold stops the
# import with this line, not a number that wraps in the game.
ABILITY_NUMBER_MAX = 255
FIRERED_ABILITIES_LAST = 77
# A move with code of its own in the simulator (design BATTLE-modern-added-moves.md section 1, the count tool's rule).
CODE = re.compile(r'\bon[A-Z]\w*\s*[(:]|\w*Callback\s*[(:]|\bcondition\s*:\s*\{')
NUMBERS = ('num', 'name', 'basePower', 'accuracy', 'pp', 'type', 'category', 'priority', 'isNonstandard')
CHAINS = {'gen8bdsp': ['gen8', 'gen8bdsp'], 'gen7letsgo': ['gen8', 'gen7', 'gen7letsgo']}
# FireRed's constant names whose Showdown id is not the name without underscores (the move was renamed later).
RENAMED = {
    'MOVE_FAINT_ATTACK': 'feintattack',
    'MOVE_HI_JUMP_KICK': 'highjumpkick',
    'MOVE_SMELLING_SALT': 'smellingsalts',
    'MOVE_VICE_GRIP': 'visegrip',
}
SPECIES_RENAMED = {
    'SPECIES_NIDORAN_F': 'nidoranf',
    'SPECIES_NIDORAN_M': 'nidoranm',
    'SPECIES_MR_MIME': 'mrmime',
    'SPECIES_FARFETCHD': 'farfetchd',
    'SPECIES_HO_OH': 'hooh',
}
# FireRed's type numbers, then FAIRY as 18 (MB-7, EM-15: Modern's eighteenth type; FireRed's own data never holds it).
TYPES = ['Normal', 'Fighting', 'Flying', 'Poison', 'Ground', 'Rock', 'Bug', 'Ghost', 'Steel', '???', 'Fire', 'Water',
         'Grass', 'Electric', 'Psychic', 'Ice', 'Dragon', 'Dark', 'Fairy']


def rows(text):
    """The top-level entries of a Showdown data file, by its fixed layout (one tab before an entry's `id: {` and
    its closing `},`, two before each of its own fields): id -> the entry's lines."""
    out, key, lines = {}, None, []
    for line in text.splitlines():
        m = re.match(r'\t"?(\w+)"?: \{$', line)
        if m and key is None:
            key, lines = m.group(1), []
        elif key is not None and line == '\t},':
            out[key] = '\n'.join(lines)
            key = None
        elif key is not None:
            lines.append(line)
    return out


def field(row, name):
    m = re.search(r'(?m)^\t\t' + name + r': (.+?),$', row)
    return m.group(1) if m else None


def flags_of(row):
    """A move row's flags object as text, written on one line (`flags: { protect: 1, mirror: 1 },`) or over several (FOCUS PUNCH's, MIMIC's,
    SKETCH's: `flags: {`, then lines, then `},`), which `field` reads only on one line."""
    m = re.search(r'(?ms)^\t\tflags: \{(.*?)\},?$', row)
    return m.group(1) if m else ''


def learnsets(text):
    """A learnsets.ts table: kind id -> {move id: [ways, e.g. "7L13" level 13, "8M" a machine]}."""
    out = {}
    for kind, row in rows(text).items():
        out[kind] = {m: re.findall(r'"([^"]+)"', ways) for m, ways in re.findall(r'(?m)^\t\t\t"?(\w+)"?: \[(.*?)\],$', row)}
    return out


def numbers(base, mods, mid, chain):
    """A move's numbers in a rule set: the base row's, each mod's row (inherit: true) laid over in chain order."""
    vals = {k: field(base[mid], k) for k in NUMBERS}
    for mod in chain:
        row = mods[mod].get(mid)
        if row is None:
            continue
        for k in NUMBERS:
            v = field(row, k)
            if v is not None:
                vals[k] = v
    return vals


def added_moves(src, dex, species):
    """MA-1 (EM-13a, MM-2): every move a kind numbered 1 to 151 learns in Let's Go (the partner PIKACHU and EEVEE
    included) or a kind numbered 152 to 386 learns in Brilliant Diamond, numbered above FireRed's 354. Its numbers are
    the newest generation's where it still exists there, else the rule set that last had it (Brilliant Diamond's, else
    Let's Go's): "from" says which. With the Modern learn lists (the kind's FireRed name, partner or not, the game, its
    ways) and whether the simulator gives it code of its own."""
    base = rows((src / 'data/moves.ts').read_text(encoding='utf-8'))
    mods = {m: rows((src / f'data/mods/{m}/moves.ts').read_text(encoding='utf-8')) for m in ('gen8', 'gen7', 'gen8bdsp', 'gen7letsgo')}
    by_sid = {v['showdown']: k for k, v in species.items()}
    learned = {}
    for game, folder, gen, lo, hi in (('letsgo', 'gen7letsgo', '7', 1, 151), ('bdsp', 'gen8bdsp', '8', 152, 386)):
        table = learnsets((src / f'data/mods/{folder}/learnsets.ts').read_text(encoding='utf-8'))
        for kid, row in dex.items():
            num = int(field(row, 'num') or 0)
            forme = (field(row, 'forme') or '').strip('"')
            if not lo <= num <= hi or (forme and not (game == 'letsgo' and forme == 'Starter')):
                continue
            base_kid = kid[:-len('starter')] if forme == 'Starter' else kid
            for mid, ways in table.get(kid, {}).items():
                own = [w for w in ways if w.startswith(gen)]
                if not own or mid not in base or int(field(base[mid], 'num')) <= FIRERED_LAST:
                    continue
                learned.setdefault(mid, []).append({'kind': by_sid[base_kid], 'partner': forme == 'Starter', 'game': game, 'ways': own})
    # D-1280 (the owner: "Add"): a move the newest level-up list gives a kind numbered 1 to 386 (`newest_level_up`'s lists: no forms) is added too,
    # numbered above FireRed's, though neither Let's Go nor Brilliant Diamond has it (a Gen 9 move: Scarlet/Violet's list gave it to 268 kinds).
    tables = {'main': learnsets((src / 'data/learnsets.ts').read_text(encoding='utf-8')),
              'bdsp': learnsets((src / 'data/mods/gen8bdsp/learnsets.ts').read_text(encoding='utf-8'))}
    already = set(learned)      # (a move Let's Go's or Brilliant Diamond's lists already give is added by them, with their learn rows)
    for kid, row in dex.items():
        num = int(field(row, 'num') or 0)
        if not 1 <= num <= 386 or field(row, 'forme') or kid not in by_sid:
            continue
        for name, table, gen in NEWEST_SOURCES:
            own_ways = {mid: [w for w in ways if re.fullmatch(gen + r'L\d+', w)] for mid, ways in tables[table].get(kid, {}).items()}
            own_ways = {mid: ways for mid, ways in own_ways.items() if ways}
            if own_ways:
                break
        for mid, ways in own_ways.items():
            if mid in base and int(field(base[mid], 'num')) > FIRERED_LAST and mid not in already:
                learned.setdefault(mid, []).append({'kind': by_sid[kid], 'partner': False, 'game': 'newest', 'ways': ways})
    out = {}
    for mid, who in learned.items():
        # D-355 (the owner: "You don't need let's go exclusive moves for partner pikachu / eevee"): a move only Let's
        # Go's partner PIKACHU or EEVEE learns (the pinned source's "Starter" forme learnsets) is not added: no row, no
        # learn list, no tutor.
        if all(w['partner'] for w in who):
            continue
        vals = {k: field(base[mid], k) for k in NUMBERS}
        frm = 'gen9'
        if vals['isNonstandard'] not in (None, 'null'):
            bd = numbers(base, mods, mid, CHAINS['gen8bdsp'])
            if bd['isNonstandard'] in (None, 'null'):
                frm, vals = 'gen8bdsp', bd
            else:
                frm, vals = 'gen7letsgo', numbers(base, mods, mid, CHAINS['gen7letsgo'])
        name = vals['name'].strip('"')
        tname = vals['type'].strip('"')
        acc = vals['accuracy']
        out[added_id(name)] = {
            'showdown': mid, 'num': int(vals['num']), 'from': frm,
            # MA-W (MM-11): the English name in FireRed's capitals ("U-TURN", "AIR SLASH").
            'name': name.upper(),
            'power': int(vals['basePower']), 'accuracy': None if acc == 'true' else int(acc), 'pp': int(vals['pp']),
            # The type by its name is what the game reads (FAIRY is Modern's, A-32, A-111, EM-15); the number is a
            # placeholder -1 until EM-15's type list gives FAIRY one (untyped() names those rows).
            'type': TYPES.index(tname) if tname in TYPES else -1, 'type_name': tname.upper(),
            'category': vals['category'].strip('"'), 'priority': int(vals['priority']),
            'code': bool(CODE.search(base[mid])),
            'learned_by': sorted(who, key=lambda w: (w['game'], w['kind'], w['partner'])),
        }
    return out


# The 15 Mega Evolutions Let's Go has (MG-2); the pinned source holds newer ones (Z-A's) the game has no model for.
MEGA_KEYS = ('venusaur_mega', 'charizard_mega_x', 'charizard_mega_y', 'blastoise_mega', 'beedrill_mega', 'pidgeot_mega',
             'alakazam_mega', 'slowbro_mega', 'gengar_mega', 'kangaskhan_mega', 'pinsir_mega', 'gyarados_mega',
             'aerodactyl_mega', 'mewtwo_mega_x', 'mewtwo_mega_y')


def mega_forms(dex, species):
    """MG-2, MG-6, MG-7 (design MEGA-evolution.md): the 15 Mega Evolutions of the kinds numbered 1 to 151 by the simulator's own
    rows: the form's key as the game keys models (venusaur_mega, charizard_mega_x), the kind it comes from, the stone that
    makes it (requiredItem, as an ITEM_ constant), types (TYPES numbers, one written twice), base stats in FireRed's order,
    its ability's name (the number is the game's: Battle data's abilities table), height in metres and weight in kilograms."""
    by_sid = {v['showdown']: k for k, v in species.items()}
    out = {}
    for sid, row in dex.items():
        forme = (field(row, 'forme') or '').strip('"')
        if not forme.startswith('Mega') or not 1 <= int(field(row, 'num') or 0) <= 151:
            continue
        base = field(row, 'baseSpecies').strip('"').lower().replace(' ', '').replace('.', '').replace("'", '')
        kind = by_sid[base]
        stats = re.search(r'baseStats: \{ hp: (\d+), atk: (\d+), def: (\d+), spa: (\d+), spd: (\d+), spe: (\d+) \}', row)
        hp, atk, de, spa, spd, spe = map(int, stats.groups())
        tnames = re.search(r'types: \[([^\]]*)\]', row).group(1).replace('"', '').replace(' ', '').split(',')
        types = [TYPES.index(t) for t in tnames]
        ability = re.search(r'abilities: \{ 0: "([^"]+)" \}', row).group(1)
        item = field(row, 'requiredItem').strip('"')
        key = kind[8:].lower() + '_' + forme.lower().replace('-', '_')
        out[key] = {'showdown': sid, 'kind': kind, 'forme': forme, 'name': field(row, 'name').strip('"'),
                    'stone': 'ITEM_' + re.sub(r'[^A-Z0-9]+', '_', item.upper()), 'stone_name': item.upper(),
                    'types': (types * 2)[:2], 'base_stats': [hp, atk, de, spe, spa, spd], 'ability': ability,
                    'height_m': float(field(row, 'heightm')), 'weight_kg': float(field(row, 'weightkg'))}
    assert sorted(out) == sorted(MEGA_KEYS) or set(MEGA_KEYS) <= set(out), sorted(out)
    return {k: out[k] for k in MEGA_KEYS}


def added_abilities(src):
    """The added abilities (ADDED_ABILITIES) by the simulator's rows: id -> its number and name."""
    rows_ = rows((src / 'data/abilities.ts').read_text(encoding='utf-8'))
    out = {}
    for sid in ADDED_ABILITIES:
        row = rows_[sid]
        num, name = int(field(row, 'num')), field(row, 'name').strip('"')
        if num <= FIRERED_ABILITIES_LAST:
            sys.exit(f'{sid}: number {num} is one of FireRed\'s')
        if num > ABILITY_NUMBER_MAX:
            sys.exit(f'{sid}: number {num} does not fit the engine\'s ability number (a byte, at most {ABILITY_NUMBER_MAX})')
        out[sid] = {'num': num, 'name': name}
    return out


def added_id(name):
    """An added move's constant name, as FireRed names its own: MOVE_ and the name's words ("U-turn" -> MOVE_U_TURN)."""
    return 'MOVE_' + re.sub(r'[^A-Z0-9]+', '_', name.upper()).strip('_')


def fire_move_id(sid, fire_moves):
    """FireRed's constant name for a Showdown move id, or None (the inverse of main's RENAMED rule)."""
    for name in fire_moves:
        if name != 'MOVE_NONE' and RENAMED.get(name, name[5:].lower().replace('_', '')) == sid:
            return name
    return None


def letsgo_level_up(src, dex, species, fire_moves, added):
    """MA-W (MM-13): each kind numbered 1 to 151's level-up list in Let's Go, from the pinned learn list ("7L13": level
    13), as [[level, move constant], ...] by level, then by the source's order. A move learned on evolving ("7L0") is a
    level 1 move (Let's Go lists each of those at level 1 too). A move that is neither FireRed's nor an added one (none
    at the pinned commit; only the partner PIKACHU's and EEVEE's own moves would be, and those kinds' plain lists are
    read) stops the import with its name."""
    table = learnsets((src / 'data/mods/gen7letsgo/learnsets.ts').read_text(encoding='utf-8'))
    by_sid = {v['showdown']: k for k, v in species.items()}
    to_id = {a['showdown']: k for k, a in added.items()}
    out, missing = {}, []
    for kid, row in dex.items():
        num = int(field(row, 'num') or 0)
        if not 1 <= num <= 151 or field(row, 'forme') or kid not in by_sid:
            continue
        rows_ = []
        for mid, ways in table.get(kid, {}).items():
            levels = sorted({max(1, int(w[2:])) for w in ways if re.fullmatch(r'7L\d+', w)})
            if not levels:
                continue
            const = to_id.get(mid) or fire_move_id(mid, fire_moves)
            if const is None:
                missing.append(f'{kid}:{mid}')
                continue
            rows_ += [[lv, const] for lv in levels]
        out[by_sid[kid]] = sorted(rows_, key=lambda r: r[0])
    if missing:
        sys.exit(f"Let's Go level-up moves with no constant: {missing}")
    return out


# D-1277: the newest list a kind has, in this order: Scarlet and Violet's ("9L" in the pinned main learn list), else Sword and Shield's
# ("8L" there), else Brilliant Diamond and Shining Pearl's ("8L" in mods/gen8bdsp), else Gen 7's ("7L" in the main list). The name is
# kept per kind in the provenance.
NEWEST_SOURCES = (('Scarlet/Violet', 'main', '9'), ('Sword/Shield', 'main', '8'), ('Brilliant Diamond/Shining Pearl', 'bdsp', '8'), ('Gen 7', 'main', '7'))


def newest_level_up(src, dex, species, fire_moves, added):
    """D-457 (ST-1, ST-2), D-1277: the level-up list of every kind numbered 1 to 386 (no forms) from the pinned learn lists, the newest games'
    that the kind has (`NEWEST_SOURCES`; "9L12": level 12; "9L0" on evolving is level 1, as Let's Go's), as [[level, move constant], ...] by
    level, then by the source's order, then LEVEL_UP_OVERRIDES laid over. A move the game does not ship (neither FireRed's nor an added
    one) is left out: returned second as [kind, move id] pairs, never replaced by hand. Third: the games' name each kind's list is from."""
    tables = {'main': learnsets((src / 'data/learnsets.ts').read_text(encoding='utf-8')),
              'bdsp': learnsets((src / 'data/mods/gen8bdsp/learnsets.ts').read_text(encoding='utf-8'))}
    to_id = {a['showdown']: k for k, a in added.items()}
    out, left_out, sources = {}, [], {}
    for kind, row in species.items():
        drow = dex[row['showdown']]
        if not 1 <= int(field(drow, 'num') or 0) <= 386 or field(drow, 'forme'):
            continue
        for name, table, gen in NEWEST_SOURCES:
            levels_of = {mid: sorted({max(1, int(w[2:])) for w in ways if re.fullmatch(gen + r'L\d+', w)})
                         for mid, ways in tables[table].get(row['showdown'], {}).items()}
            levels_of = {mid: lv for mid, lv in levels_of.items() if lv}
            if levels_of:
                break
        else:
            sys.exit(f'{kind}: no level-up list in any of the newest games')
        rows_ = []
        for mid, levels in levels_of.items():
            const = to_id.get(mid) or fire_move_id(mid, fire_moves)
            if const is None:
                left_out.append([kind, mid])
                continue
            rows_ += [[lv, const] for lv in levels]
        rows_ += LEVEL_UP_OVERRIDES.get(kind, [])
        out[kind] = sorted(rows_, key=lambda r: r[0])
        sources[kind] = name
    return out, left_out, sources


def alolan_forms(src, dex, species, fire_moves, added):
    """FV-1, FV-5 (design FORMS-regional-and-other-versions.md): the 18 Alolan forms Let's Go has, by the pinned data: every
    pokedex row whose forme is Alola and whose number is 1 to 151, that Let's Go's learn list has (the partner PIKACHU's
    cap is a look, not a kind). For each: the kind it is a form of, its base stats in FireRed's order, its types (the
    newest games' by number, FAIRY 18; `types_firered` with FAIRY left out, for FireRed's own rules), its two regular
    abilities by name (FV-6a: no hidden ability, FV-6c), height in decimetres, weight in hectograms, and Let's Go's
    level-up list as [[level, move constant], ...] (a move that is neither FireRed's nor an added one is left out and
    listed, as a newest-games list's is: FV-5). Nothing typed by hand."""
    table = learnsets((src / 'data/mods/gen7letsgo/learnsets.ts').read_text(encoding='utf-8'))
    by_sid = {v['showdown']: k for k, v in species.items()}
    to_id = {a['showdown']: k for k, a in added.items()}
    out, left_out = {}, []
    for kid, row in dex.items():
        num = int(field(row, 'num') or 0)
        if (field(row, 'forme') or '').strip('"') != 'Alola' or not 1 <= num <= 151 or kid not in table:
            continue
        base = (field(row, 'baseSpecies') or '').strip('"').lower().replace(' ', '').replace('-', '').replace("'", '').replace('.', '')
        base_kind = by_sid.get(base)
        if base_kind is None or base == 'pikachu':  # PIKACHU's Alola cap is a look, not a kind
            continue
        stats = re.search(r'baseStats: \{ hp: (\d+), atk: (\d+), def: (\d+), spa: (\d+), spd: (\d+), spe: (\d+) \}', row)
        hp, atk, de, spa, spd, spe = map(int, stats.groups())
        tnames = re.search(r'types: \[([^\]]*)\]', row).group(1).replace('"', '').replace(' ', '').split(',')
        types = [TYPES.index(t) for t in tnames]
        old = [TYPES.index(t) for t in tnames if t != 'Fairy'] or types
        abil = re.search(r'abilities: \{([^}]*)\}', row).group(1)
        regular = [m.group(2) for m in re.finditer(r'\b([01]): "([^"]+)"', abil)]
        rows_ = []
        for mid, ways in table.get(kid, {}).items():
            levels = sorted({max(1, int(w[2:])) for w in ways if re.fullmatch(r'7L\d+', w)})
            if not levels:
                continue
            const = to_id.get(mid) or fire_move_id(mid, fire_moves)
            if const is None:
                left_out.append([kid, mid])
                continue
            rows_ += [[lv, const] for lv in levels]
        const_name = base_kind + '_ALOLA'
        out[const_name] = {
            'showdown': kid, 'base_species': base_kind, 'num': num,
            'base_stats': [hp, atk, de, spe, spa, spd],
            'types': (types * 2)[:2], 'types_firered': (old * 2)[:2],
            'abilities': regular,
            'height_dm': round(float(field(row, 'heightm')) * 10), 'weight_hg': round(float(field(row, 'weightkg')) * 10),
            'letsgo_level_up': sorted(rows_, key=lambda r: r[0]),
        }
    return out, left_out


# 0.25.0 (D-540, design RESEARCH-meltan-in-rom-hacks.md): the two kinds Let's Go and HOME have past the 386, MELTAN and its
# MELMETAL. Each is a kind of its own (no form of another), numbered by the game's table past FireRed's last (added_species.rs).
ADDED_SPECIES = ('meltan', 'melmetal')


def added_species(src, dex, fire_moves, added):
    """MELTAN and MELMETAL by the pinned data: the national number, base stats in FireRed's order, types, abilities by
    name, height in decimetres, weight in hectograms, and Let's Go's level-up list as [[level, move constant], ...]
    (a move that is neither FireRed's nor an added one is left out and listed, as an Alolan list's is). Nothing typed
    by hand."""
    table = learnsets((src / 'data/mods/gen7letsgo/learnsets.ts').read_text(encoding='utf-8'))
    to_id = {a['showdown']: k for k, a in added.items()}
    out, left_out = {}, []
    for kid in ADDED_SPECIES:
        row = dex[kid]
        num = int(field(row, 'num'))
        stats = re.search(r'baseStats: \{ hp: (\d+), atk: (\d+), def: (\d+), spa: (\d+), spd: (\d+), spe: (\d+) \}', row)
        hp, atk, de, spa, spd, spe = map(int, stats.groups())
        tnames = re.search(r'types: \[([^\]]*)\]', row).group(1).replace('"', '').replace(' ', '').split(',')
        types = [TYPES.index(t) for t in tnames]
        abil = re.search(r'abilities: \{([^}]*)\}', row).group(1)
        regular = [m.group(2) for m in re.finditer(r'\b([01]): "([^"]+)"', abil)]
        rows_ = []
        for mid, ways in table[kid].items():
            levels = sorted({max(1, int(w[2:])) for w in ways if re.fullmatch(r'7L\d+', w)})
            if not levels:
                continue
            const = to_id.get(mid) or fire_move_id(mid, fire_moves)
            if const is None:
                left_out.append([kid, mid])
                continue
            rows_ += [[lv, const] for lv in levels]
        out['SPECIES_' + kid.upper()] = {
            'showdown': kid, 'num': num, 'name': field(row, 'name').strip('"').upper(),
            'base_stats': [hp, atk, de, spe, spa, spd], 'types': (types * 2)[:2],
            'abilities': regular, 'gender': field(row, 'gender').strip('"'),
            'height_dm': round(float(field(row, 'heightm')) * 10), 'weight_hg': round(float(field(row, 'weightkg')) * 10),
            'letsgo_level_up': sorted(rows_, key=lambda r: (r[0], r[1])),
        }
    return out, left_out


def fire_move_row(sid, row):
    """One of FireRed's moves in Modern's table: its newest power, accuracy (None: never misses), PP, category and
    priority, and its type by name with the number of TYPES. A move the newest games made FAIRY (CHARM, SWEET KISS,
    MOONLIGHT) is FAIRY under Modern by the owner's word (A-111, D-308 1): type_name FAIRY and the placeholder -1, as
    the added moves have, until EM-15 gives FAIRY its number (untyped() names it)."""
    acc = field(row, 'accuracy')
    tname = field(row, 'type').strip('"')
    # D-374 (design 2b): through a SUBSTITUTE by the simulator's own bypasssub flag (the sound moves), read under Modern.
    through = {'bypass_substitute': True} if 'bypasssub' in flags_of(row) else {}
    # The pulse flag (WATER PULSE among FireRed's moves): MEGA LAUNCHER reads it under Modern.
    if 'pulse' in flags_of(row):
        through['pulse'] = True
    # The punch flag (FIRE PUNCH, MACH PUNCH, ... among FireRed's moves): IRON FIST reads it under Modern.
    if 'punch' in flags_of(row):
        through['punch'] = True
    # The sound flag (FireRed's SOUNDPROOF ten, and PERISH SONG, HEAL BELL, HOWL): THROAT CHOP reads it under Modern.
    if re.search(r'\bsound: 1', flags_of(row)):
        through['sound'] = True
    # The failcopycat flag (COUNTER, PROTECT, METRONOME, ... among FireRed's moves): COPYCAT reads it under Modern (moves.ts copycat onHit).
    if re.search(r'\bfailcopycat: 1', flags_of(row)):
        through['fails_copycat'] = True
    # The metronome flag (moves.ts metronome onHit: `move.flags['metronome']` with isNonstandard empty or 'Unobtainable'): METRONOME draws only these under Modern.
    if re.search(r'\bmetronome: 1', flags_of(row)) and (field(row, 'isNonstandard') or 'null').strip('"') in ('null', 'Unobtainable'):
        through['metronome'] = True
    return {
        **through,
        'showdown': sid,
        'power': int(field(row, 'basePower')),
        'accuracy': None if acc == 'true' else int(acc),
        'pp': int(field(row, 'pp')),
        'type': TYPES.index(tname) if tname in TYPES else -1, 'type_name': tname.upper(),
        'category': field(row, 'category').strip('"'),
        'priority': int(field(row, 'priority')),
    }


def untyped(rows):
    """The rows whose type has no number in TYPES yet (FAIRY's: three FireRed moves and ten added ones until EM-15
    adds the type)."""
    return sorted(name for name, row in rows.items() if row['type'] == -1)


def write(path, text):
    """LF endings on every system, so the committed provenance reads the same in CI. A file that already holds this text (whatever its line
    endings: a checkout makes CRLF ones) is left alone: rewriting it as LF made git list a tracked file as changed after a run that changed nothing."""
    path = Path(path)
    if path.is_file() and path.read_bytes().replace(b'\r\n', b'\n') == (text + '\n').encode('utf-8'):
        return
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text + '\n')


def main():
    here = Path(__file__).resolve().parent.parent
    args = sys.argv[1:] + [None] * 3
    src = Path(args[0] or here / 'reference/pokemon-showdown')
    battle_all = Path(args[1] or here / 'data/battle_all.json')
    out = Path(args[2] or here / 'data')
    hashes = {}
    for rel in PINNED:
        hashes[rel] = hashlib.sha256((src / rel).read_bytes()).hexdigest()
    for rel, h in hashes.items():
        if PINNED[rel] != h:
            sys.exit(f'{rel}: hash {h} is not the pinned one')
    fr = json.loads(battle_all.read_text(encoding='utf-8'))
    moves_ts = rows((src / 'data/moves.ts').read_text(encoding='utf-8'))
    moves, missing = {}, []
    for name in fr['moves']:
        if name == 'MOVE_NONE':
            continue
        sid = RENAMED.get(name, name[5:].lower().replace('_', ''))
        row = moves_ts.get(sid)
        if row is None:
            missing.append(name)
            continue
        moves[name] = fire_move_row(sid, row)
    if missing:
        sys.exit(f'no Showdown row: {missing}')
    dex = rows((src / 'data/pokedex.ts').read_text(encoding='utf-8'))
    species, missing = {}, []
    for name in fr['species']:
        if name in ('SPECIES_NONE', 'SPECIES_EGG') or name.startswith('SPECIES_OLD_UNOWN') or name.startswith('SPECIES_UNOWN_'):
            continue
        sid = SPECIES_RENAMED.get(name, name[8:].lower().replace('_', ''))
        row = dex.get(sid)
        if row is None:
            missing.append(name)
            continue
        stats = re.search(r'baseStats: \{ hp: (\d+), atk: (\d+), def: (\d+), spa: (\d+), spd: (\d+), spe: (\d+) \}', row)
        if not stats:
            sys.exit(f'{sid}: no baseStats')
        hp, atk, de, spa, spd, spe = map(int, stats.groups())
        # FireRed's order: HP, Attack, Defense, Speed, Sp. Atk, Sp. Def.
        # The kind's newest types (MB-7, EM-15: CLEFAIRY FAIRY, JIGGLYPUFF NORMAL and FAIRY, ...), by number; one type
        # is written twice, as FireRed's gSpeciesInfo does.
        tnames = re.search(r'types: \[([^\]]*)\]', row).group(1).replace('"', '').replace(' ', '').split(',')
        types = [TYPES.index(t) for t in tnames]
        species[name] = {'showdown': sid, 'base_stats': [hp, atk, de, spe, spa, spd], 'types': (types * 2)[:2]}
    if missing:
        sys.exit(f'no Showdown row: {missing}')
    chart_ts = rows((src / 'data/typechart.ts').read_text(encoding='utf-8'))
    # damageTaken: 0 normal, 1 super effective, 2 not very effective, 3 no effect (attacker -> this defender).
    to_mult = {0: 10, 1: 20, 2: 5, 3: 0}
    chart = []
    for d, dname in enumerate(TYPES):
        if dname == '???':
            continue
        row = chart_ts[dname.lower()]
        for a, aname in enumerate(TYPES):
            if aname == '???':
                continue
            m = re.search(r'\b' + aname + r': (\d)', row)
            v = to_mult[int(m.group(1))]
            if v != 10:
                chart.append([a, d, v])
    added = added_moves(src, dex, species)
    for kind, level_up in letsgo_level_up(src, dex, species, fr['moves'], added).items():
        species[kind]['letsgo_level_up'] = level_up
    newest, left_out, newest_from = newest_level_up(src, dex, species, fr['moves'], added)
    for kind, level_up in newest.items():
        species[kind]['newest_level_up'] = level_up
    # MA-2: the added moves that are FireRed effects with numbers, as rows of FireRed's move table (Modern only).
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from modern_class_a import class_a, document
    class_rows, class_left = class_a(src, added, fr['moves'])
    out.mkdir(parents=True, exist_ok=True)
    write(out / 'modern-class-a.json', document(class_rows, class_left).rstrip('\n'))
    abilities = added_abilities(src)
    megas = mega_forms(dex, species)
    forms, forms_left_out = alolan_forms(src, dex, species, fr['moves'], added)
    new_kinds, new_kinds_left_out = added_species(src, dex, fr['moves'], added)
    write(out / 'modern.json', json.dumps({'commit': COMMIT, 'moves': moves, 'species': species, 'type_chart': chart, 'added_moves': added,
                                           'added_abilities': abilities, 'alolan_forms': forms, 'mega_forms': megas, 'added_species': new_kinds}, indent=1, sort_keys=True))
    write(out / 'modern-provenance.json', json.dumps({
        'source': 'https://github.com/smogon/pokemon-showdown', 'commit': COMMIT, 'licence': 'MIT', 'files': hashes,
        'counts': {'moves': len(moves), 'species': len(species), 'type_chart_rows': len(chart), 'added_moves': len(added),
                   'added_abilities': len(abilities), 'mega_forms': len(megas),
                   'added_with_code': sum(1 for a in added.values() if a['code']),
                   'letsgo_level_up_kinds': sum(1 for s in species.values() if 'letsgo_level_up' in s),
                   'newest_level_up_kinds': len(newest), 'newest_level_up_left_out': left_out, 'newest_level_up_from': newest_from,
                   'alolan_forms': len(forms), 'alolan_level_up_left_out': forms_left_out,
                   'added_species': len(new_kinds), 'added_species_level_up_left_out': new_kinds_left_out,
                   'class_a_rows': len(class_rows), 'class_a_left': len(class_left)},
    }, indent=1, sort_keys=True))
    print(f'newest level-up lists: {len(newest)} kinds; left out (not in the game): {left_out}')
    print(f'{len(moves)} moves, {len(species)} kinds, {len(chart)} type-chart rows, {len(added)} added moves')
    if untyped(moves) or untyped(added):
        print(f'type with no number yet (EM-15): {", ".join(untyped(moves) + untyped(added))}')


if __name__ == '__main__':
    main()
