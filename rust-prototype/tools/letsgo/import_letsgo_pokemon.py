"""Build a Let's Go model for every Pokemon #1-151 from your own Let's Go RomFS (bin/archive/pokemon).

usage: python import_letsgo_pokemon.py <Let's Go RomFS root> [--only key,key,...]

Which kinds, their Pokedex numbers, heights and weights come from data/core.json (generated from the
pret/pokefirered decompilation), so the list is every species with a Pokedex number up to LAST_DEX.
Clips: Idle (battle wait), Walk/Run (field), Attack, Special, Hurt, Faint, FieldIdle. A kind with no
walking clip is recorded as "moves": "hop" (it gets around on its idle animation); none is skipped.
Prints "pokemon <n>/<total> <key>: imported | failed (why)" per kind (Setup shows that as progress),
then the totals. A kind that fails keeps its previous model, if any, and the game shows the marker.
"""
import functools, hashlib, json, math, os, re, shutil, struct, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, char2glb, anim_names, stride_speed, ride_rule, par, game_data, model_records
from world import flat

LAST_DEX = 151

# G1 (MEGA-evolution.md MG-2): the 15 Mega Evolutions Let's Go has. key, the kind it comes from, the pack's form number
# (pm<dex>_<form>.gfpak: 51 the first Mega form, 52 the second of a kind with two), the row of
# bin/pokelib/personal/personal_total.bin that holds its stats, types, height and weight, and the stone that makes it.
# Which pack and which row is which is checked by test_mega_import.py (a Mega's total is its kind's plus 100).
MEGAS = [
    ('venusaur_mega', 'venusaur', 3, 51, 850, 'VENUSAURITE'),
    ('charizard_mega_x', 'charizard', 6, 51, 851, 'CHARIZARDITE X'),
    ('charizard_mega_y', 'charizard', 6, 52, 852, 'CHARIZARDITE Y'),
    ('blastoise_mega', 'blastoise', 9, 51, 867, 'BLASTOISINITE'),
    ('beedrill_mega', 'beedrill', 15, 51, 909, 'BEEDRILLITE'),
    ('pidgeot_mega', 'pidgeot', 18, 51, 898, 'PIDGEOTITE'),
    ('alakazam_mega', 'alakazam', 65, 51, 871, 'ALAKAZITE'),
    ('slowbro_mega', 'slowbro', 80, 51, 896, 'SLOWBRONITE'),
    ('gengar_mega', 'gengar', 94, 51, 837, 'GENGARITE'),
    ('kangaskhan_mega', 'kangaskhan', 115, 51, 868, 'KANGASKHANITE'),
    ('pinsir_mega', 'pinsir', 127, 51, 862, 'PINSIRITE'),
    ('gyarados_mega', 'gyarados', 130, 51, 869, 'GYARADOSITE'),
    ('aerodactyl_mega', 'aerodactyl', 142, 51, 863, 'AERODACTYLITE'),
    ('mewtwo_mega_x', 'mewtwo', 150, 51, 853, 'MEWTWONITE X'),
    ('mewtwo_mega_y', 'mewtwo', 150, 52, 854, 'MEWTWONITE Y'),
]
# V1 (FORMS-regional-and-other-versions.md FV-1): the 18 Alolan forms (pack form 61). key = <kind>_alola; the manifest entry
# carries form_of (the kind's key) and form 'alola'. key, kind, dex, personal-table row. Checked by test_mega_import.py
# (the row is Let's Go's own: its types and stats are not the Kanto form's).
ALOLAN = [
    ('rattata_alola', 'rattata', 19, 916), ('raticate_alola', 'raticate', 20, 917), ('raichu_alola', 'raichu', 26, 919),
    ('sandshrew_alola', 'sandshrew', 27, 920), ('sandslash_alola', 'sandslash', 28, 921), ('vulpix_alola', 'vulpix', 37, 922),
    ('ninetales_alola', 'ninetales', 38, 923), ('diglett_alola', 'diglett', 50, 953), ('dugtrio_alola', 'dugtrio', 51, 954),
    ('meowth_alola', 'meowth', 52, 924), ('persian_alola', 'persian', 53, 925), ('geodude_alola', 'geodude', 74, 926),
    ('graveler_alola', 'graveler', 75, 927), ('golem_alola', 'golem', 76, 928), ('grimer_alola', 'grimer', 88, 929),
    ('muk_alola', 'muk', 89, 930), ('exeggutor_alola', 'exeggutor', 103, 931), ('marowak_alola', 'marowak', 105, 932),
]
# Let's Go's type numbers (the same order as the later games, not FireRed's, which has a "???" at 9).
LG_TYPES = ['NORMAL', 'FIGHTING', 'FLYING', 'POISON', 'GROUND', 'ROCK', 'BUG', 'GHOST', 'STEEL', 'FIRE', 'WATER', 'GRASS',
            'ELECTRIC', 'PSYCHIC', 'ICE', 'DRAGON', 'DARK', 'FAIRY']
PERSONAL = 'bin/pokelib/personal/personal_total.bin'
PERSONAL_SIZE = 84


def personal_row(romfs, row):
    """What Let's Go's personal table says of one row: base stats (HP, Attack, Defense, Speed, Sp. Atk, Sp. Def: the order
    FireRed's tables use), type names, height in metres (centimetres at 0x24) and weight in kg (hectograms at 0x26)."""
    d = open(os.path.join(romfs, *PERSONAL.split('/')), 'rb').read()
    x = d[row * PERSONAL_SIZE:(row + 1) * PERSONAL_SIZE]
    t = [LG_TYPES[x[6]], LG_TYPES[x[7]]]
    return dict(base=list(x[:6]), types=t if t[0] != t[1] else t[:1], height_m=int.from_bytes(x[0x24:0x26], 'little') / 100,
                weight_kg=int.from_bytes(x[0x26:0x28], 'little') / 10)


def form_kinds(romfs):
    """The Alolan forms as importer rows, like mega_kinds."""
    out = []
    for key, base, dex, row in ALOLAN:
        p = personal_row(romfs, row)
        out.append(dict(key=key, dex=dex, height_m=p['height_m'], weight_kg=p['weight_kg'], base_speed=p['base'][3],
                        pack='bin/archive/pokemon/pm%04d_61.gfpak' % dex, form_of=base, form='alola',
                        form_base=p['base'], form_types=p['types']))
    return out


def mega_kinds(romfs, base_kinds):
    """The Mega Evolutions as importer rows: the kind's own row (dex, speed from the Mega's own base stats) with the
    Mega's pack, key and the numbers Let's Go lists for it."""
    out = []
    for key, base, dex, form, row, stone in MEGAS:
        p = personal_row(romfs, row)
        out.append(dict(key=key, dex=dex, height_m=p['height_m'], weight_kg=p['weight_kg'], base_speed=p['base'][3],
                        pack='bin/archive/pokemon/pm%04d_%02d.gfpak' % (dex, form), mega_of=base, stone=stone,
                        mega_base=p['base'], mega_types=p['types']))
    return out
def drawn_height(native_m):
    """Drawn height in metres (decisions D-16 and D-33). The base is the model's own height as Let's Go
    authored it (first Idle frame, whole body, the same 0.01 scale as the people, so Red is 1.47 m):
    Let's Go's artists balanced those sizes against its people and doors. Below 0.7 m small kinds are
    lifted (0.7 x sqrt(h / 0.7): Pidgey 0.27 -> 0.43); everything is clamped to 0.35-2.2 m (Charizard
    2.36, Gyarados 2.33 and Onix 4.41 -> 2.2)."""
    h = 0.7 * math.sqrt(native_m / 0.7) if native_m < 0.7 else native_m
    return round(min(2.2, max(0.35, h)), 2)


def pack_heights(files):
    """A pack's three heights in centimetres, from its config: the three numbers after the whole numbers (3, x, x - 12). The second is
    the squeezed one the battle takes (small bodies count larger, large ones smaller). None where the pack holds no such config."""
    for _, b in files:
        if len(b) > 2000:
            continue
        for at in range(0, len(b) - 23, 4):
            head = struct.unpack_from('<3i', b, at)
            if head[0] == 3 and head[1] > 12 and head[2] == head[1] - 12:
                got = struct.unpack_from('<3f', b, at + 12)
                if all(0 < v < 2000 for v in got):
                    return got
    return None


def battle_table(romfs):
    """(node count, kids, number) of the battle's own table (bin/battle/data_table/poke_data.prmb), or None where the player's files have
    none: `kids(i)` are the nodes under node i, `number(i)` the number node i holds (None: none written, the table's zero)."""
    path = os.path.join(romfs, 'bin', 'battle', 'data_table', 'poke_data.prmb')
    if not os.path.isfile(path):
        return None
    with open(path, 'rb') as f:
        b = f.read()
    root = flat.table(b, flat.u32(b, 0))
    nodes, values = flat.vector(b, root[0]), flat.vector(b, root[1])

    def kids(i):
        t = flat.table(b, nodes[i])
        if 1 not in t:
            return []
        r = flat.ref(b, t[1])
        return [flat.u32(b, r + 4 + 4 * k) for k in range(flat.u32(b, r))]

    def number(i):
        t = flat.table(b, nodes[i])
        if 2 not in t or flat.u32(b, t[2]) == 0xffffffff:
            return None
        v = flat.table(b, values[flat.u32(b, t[2])])
        held = flat.table(b, flat.ref(b, v[1])) if 1 in v else {}
        if held.get(0) is None:
            return 0
        if (b[v[0]] if 0 in v else 0) == 2:
            return round(struct.unpack_from('<f', b, held[0])[0], 4)
        return struct.unpack_from('<i', b, held[0])[0]

    return len(nodes), kids, number


@functools.lru_cache(maxsize=None)
def battle_rows(romfs):
    """{(species, form): metres}: the battle's own table (bin/battle/data_table/poke_data.prmb), its list of rows that are each a
    species, a form and one number twice. {} where the player's files have no such table."""
    table = battle_table(romfs)
    if not table:
        return {}
    count, kids, number = table
    for i in range(count):
        listed = kids(i)
        if len(listed) != 4:
            continue
        rows = [[number(x) for x in kids(r)] for r in listed]
        if all(len(r) == 4 and type(r[0]) is int and isinstance(r[2], float) and r[2] == r[3] and 1 < r[0] <= 151 for r in rows):
            return {(r[0], r[1]): r[2] for r in rows}
    return {}


@functools.lru_cache(maxsize=None)
def motion_rows(romfs):
    """{(species, form): [13 clip slots]}: the same table's list of rows that are each a species, a form and, for the attack motion numbers
    30 to 42 a move's step asks (BUG-5e1a7c36), the clip this Pokemon plays for each: 0 to 3 its buturi01 to 04, 4 to 7 its tokusyu01
    to 04. That column i is number 30 + i is a reading: the plain two and the contact and shooting splits agree with the moves."""
    table = battle_table(romfs)
    if not table:
        return {}
    count, kids, number = table
    for i in range(count):
        listed = kids(i)
        if not listed or len(kids(listed[0])) != 5 or len(kids(kids(listed[0])[2])) != 13:
            continue
        out = {}
        for row in listed:
            cells = kids(row)
            out[(number(cells[0]), number(cells[1]) or 0)] = [number(x) or 0 for x in kids(cells[2])]
        return out
    return {}


def motions_of(rows, dex, form, held):
    """The 13 clip names of a model's row, one a number from 30: its form's row, else its kind's; a slot naming a clip not among `held`
    is left empty (the game's own split answers it). None where the table has neither row."""
    row = rows.get((dex, form)) or rows.get((dex, 0))
    if not row:
        return None
    names = ('ba20_buturi%02d' % (v + 1) if v < 4 else 'ba21_tokusyu%02d' % (v - 3) for v in row)
    return [n if n in held else '' for n in names]


def battle_m(heights, rows, dex, form):
    """What the battle takes a Pokemon's size from, metres: its row of the table where it has one, else the pack's second height."""
    if (dex, form) in rows:
        return rows[(dex, form)]
    return round(heights[1] / 100, 2) if heights else None


def battle_drawn_m(native_m, heights):
    """How tall Let's Go's battle draws a body, metres: its model's height times its pack's second height over its first (a reading
    held by pictures of five bodies, design/stat-fall-size-design-1230.md section 2); none without the heights."""
    return round(native_m * heights[1] / heights[0], 3) if heights and heights[0] > 0 else None


def battle_figures(heights, rows, dex, form, native_m):
    """The two battle figures of a model's row."""
    return dict(battle_m=battle_m(heights, rows, dex, form), battle_drawn_m=battle_drawn_m(native_m, heights))


def pack_form(rel):
    """The form a pack's name says, as the battle's table counts them: 00 the kind, 51 its first Mega form and 61 the Alolan one (1)."""
    return {'00': 0, '52': 2}.get(rel.rsplit('_', 1)[-1].split('.')[0], 1)


# Kinds that roam on their idle although they have a walk clip, with the reason (Fable's decisions).
HOP = {}

# The look report's walk check measures the single lowest vertex. A kind that hides parts under the
# floor while walking gets a named entry here instead: the percentile its walk is measured at, and why.
WALK_FLOOR = {
    # D-38: the field walk moves its slime-drip bones FeelerI and FeelerD2 about 1 m down, putting 1-3%
    # of its vertices under the floor (Let's Go hides the drips there); 97% stay on the ground.
    'grimer': (3, 'D-38: drips hidden under the floor while walking (bones FeelerI, FeelerD2)'),
}


# A kind raised onto the floor by more than the usual 10 cm (char2glb.convert, max_raise_m), with the reason. Mega Gengar's
# own animation sinks its whole lower body 48 cm into the plane its floor shadow pool (the pack's "Yuka" material, left out of
# the model: char2glb.is_floor_pool) lies on; with the pool gone it is raised to stand on the floor like every kind (D-318).
MAX_RAISE_M = {
    'gengar_mega': 0.60,
}


def field_idle_choice(info):
    """True: roam with Let's Go's field idle; False: with the battle idle (see the manifest entry)."""
    walk, field, battle = info['walk_low_m'], info['field_low_m'], info['float_m'] or 0.0
    if field is None:
        return False
    if walk is None:
        return True
    return abs(field - walk) <= abs(battle - walk)


def roam_speed(base_speed):
    """Tiles per second a roaming Pokemon walks, from its base Speed stat (decision D-17): Geodude
    (20) plods at 1.2, Pidgey (56) 1.56, Rattata (72) 1.72, Abra (90) 1.9; at most 2.2, always well
    under the player's 3.7, so even the fastest can be walked around."""
    return round(min(2.2, max(1.2, 1.2 + (base_speed - 20) / 100)), 2)


def kinds(root):
    core = json.load(open(game_data.data_file('core.json', root), encoding='utf-8'))
    names = {}
    for name, value in core['ids'].items():
        if name.startswith('SPECIES_'):
            names.setdefault(str(value), name[len('SPECIES_'):].lower())
    out = []
    for sid, s in core['species'].items():
        if 1 <= s.get('dex', 0) <= LAST_DEX:
            out.append(dict(key=names[sid], dex=s['dex'], height_m=s['height_dm'] / 10, weight_kg=s['weight_hg'] / 10,
                            base_speed=s['base'][3]))
    out.sort(key=lambda k: k['dex'])
    assert [k['dex'] for k in out] == list(range(1, LAST_DEX + 1)), 'core.json is missing Pokedex numbers'
    return out


def clips_for(pack, ride=True, files=None):
    """The clips the game plays, found by the names the pack's own animation config gives its files (BL-3124), and the
    Pokemon's riding motions where its config has a ride state (RideIdle, RideWalk, RideJump: ride_rule)."""
    files = gfpak.read(pack) if files is None else files
    named = anim_names.resolve(files, gfpak.name_hashes(pack))
    clips = clips_from_named(named)
    if ride:  # a Mega Evolution is a state of a battle: it is never ridden
        clips.update(ride_rule.pokemon_ride_clips(files, named, int(os.path.basename(pack)[2:6])))
    return clips


def clips_from_named(named):
    """{clip key: motion} from {Let's Go clip name: motion}: today's eight keys first, in this order (the game relies on
    their places), then every attack motion under its own name."""
    p = lambda *k: anim_names.pick(named, *k)
    clips = {
        'Idle': p('ba10_waitA', 'ba10_wait', 'fi01_wait'),
        'Walk': p('fi20_walk', 'fi21_run'),
        'Run': p('fi21_run', 'fi20_walk'),
        'Attack': p('ba20_buturi'),
        'Special': p('ba21_tokusyu', 'ba20_buturi'),
        'Hurt': p('ba30_damage'),
        'Faint': p('ba41_down'),
        'FieldIdle': p('fi01_wait', 'kw01_wait'),
    }
    # ML-16 (BL-3241): every attack motion the pack has comes after those, under Let's Go's own name (ba20_buturi01 a
    # physical one, ba21_tokusyu02 a special one), so the game can ask for the one a move needs by name.
    for name in sorted(named):
        if ATTACK_NAME.match(name):
            clips[name] = named[name]
    # The sleep look: the pack's own sleeping motion (kw21_sleepA, 19 kinds), under its own short name after everything above; the game
    # looks it up by name and a kind without it idles slowly. (kw20_drowseA, 79 kinds, keeps the eyes open: not used.)
    # (SNORLAX has none: the sleep it lies in on the road is its event's own loop, ev9999_sleep01_loop.)
    if p('kw21_sleepA', 'ev9999_sleep01_loop') is not None:
        clips['Sleep'] = p('kw21_sleepA', 'ev9999_sleep01_loop')
    # Out of the ball it lands (from the air to its waiting pose): the jumping kinds' full landing, the flying kinds' one.
    if p('ba01_landC01', 'ba01_land01') is not None:
        clips['Land'] = p('ba01_landC01', 'ba01_land01')
    # The moods (happy, puzzled, lonely, cross), under their own short names after all of that.
    for mood in MOOD_CLIPS:
        if p(mood) is not None:
            clips[mood] = p(mood)
    return clips


MOOD_CLIPS = ('kw32_happyA', 'kw32_happyB', 'kw31_question', 'kw34_lonely', 'kw30_hate')


ATTACK_NAME = re.compile(r'^ba2[01]_(buturi|tokusyu)\d+$')


def attacks_of(clips):
    """The manifest's list of a kind's attack motions: for each, Let's Go's name, whether it is a physical or a special
    one, its length in frames and seconds, and each timed mark of its file in seconds ('hit_s': where the contact lands,
    the physical mark ButuriStart, else the special's EffectStart, else absent)."""
    out = []
    for name, a in clips.items():
        if not ATTACK_NAME.match(name) or a is None:
            continue
        fps = float(a['fps'] or 30)
        marks = {}
        for n, first, _ in a.get('events', []):
            marks.setdefault(n.split('/')[-1], round(first / fps, 4))
        row = dict(clip=name, kind='physical' if 'buturi' in name else 'special', frames=int(a['frames']),
                   seconds=round(max(1, a['frames'] - 1) / fps, 4), marks=marks)
        hit = marks.get('ButuriStart', marks.get('EffectStart'))
        if hit is not None:
            row['hit_s'] = hit
        out.append(row)
    return out


def make_kind(job):
    """One kind's import, in a process of its own when several run at once: its files (the model, the shiny model beside it) and what
    it does to its manifest entry, as the list of operations in the order the one-core loop did them. It touches no manifest and no
    file another kind writes, so the kinds can be made in any order and the manifest built afterwards, in the kinds' order, is the same.
    Returns dict(key, ops, size, moves, height, error): `ops` are applied up to the point of an error, as the loop did."""
    romfs, models, k = job
    key = k['key']
    mega = 'mega_of' in k
    other = mega or 'form_of' in k   # a Mega or an Alolan form: a model beside its kind's
    rel = k.get('pack') or 'bin/archive/pokemon/pm%04d_00.gfpak' % k['dex']
    pack = os.path.join(romfs, *rel.split('/'))
    ops, sizes = [], 0
    moves = height = None
    try:
        files = gfpak.read(pack)      # once per kind: the clips and both conversions (the model and the shiny one) read it from here
        clips = clips_for(pack, ride=not other, files=files)
        # A pack whose config names no battle or field wait: let the converter find Idle / Walk / Run by their
        # motion instead (battle clips then use Idle).
        by_motion = clips['Idle'] is None
        dst = os.path.join(models, key, key + '.glb')
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        tmp = dst + '.new'
        sdst = os.path.join(models, key, key + '_shiny.glb')
        stmp = sdst + '.new'
        # SH-3: one conversion writes the model and the shiny one (the pack's _rare textures) beside it.
        info = char2glb.convert(pack, tmp, clips=None if by_motion else clips, size_rule=drawn_height,
                                walk_floor_pct=WALK_FLOOR.get(key, (None,))[0], max_raise_m=MAX_RAISE_M.get(key, 0.10), files=files,
                                shiny_out=stmp)
        height = info['height']
        if 'Idle' not in info['clips']:
            os.remove(tmp)
            if os.path.exists(stmp):
                os.remove(stmp)
            raise ValueError('no idle animation')
        moves = 'walk' if 'Walk' in info['clips'] and key not in HOP else 'hop'
        os.replace(tmp, dst)
        sha256 = hashlib.sha256(open(dst, 'rb').read()).hexdigest()
        ops.append(('create', {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}))
        ops.append(('update', dict(height=height, native_m=round(info['native_m'], 3), pokedex_m=k['height_m'], source='letsgo',
                     **battle_figures(pack_heights(files), battle_rows(romfs), k['dex'], pack_form(rel), info['native_m']),
                     idle_s=info['idle_s'], lift_m=info['lift_m'], float_m=info['float_m'], check_m=info['check_m'],
                     hidden_meshes=info['hidden'], unraised_m=info['unraised_m'], walk_low_m=info['walk_low_m'],
                     field_low_m=info['field_low_m'], walk_touch_m=info['walk_touch_m'],
                     walk_floor=WALK_FLOOR[key][1] if key in WALK_FLOOR else None,
                     # Roaming idles with whichever idle stands closest to the walk (D-36): the field
                     # idle for fliers that hover in it, the battle idle for kinds whose field idle sits
                     # on the ground while they float to walk (Gastly, Koffing...).
                     field_idle=field_idle_choice(info),
                     # FT-8: the moment of the idle a portrait holds (seconds), where the face is most level.
                     portrait_s=(info['portrait'] or {}).get('t', 0.0),
                     # FT-9: the cylinder the model stays inside while it turns and plays its idle on the POKeDEX
                     # page (metres: distance from its turn axis, lowest and highest point).
                     turn_radius_m=(info['envelope'] or {}).get('radius_m'),
                     turn_low_m=(info['envelope'] or {}).get('low_m'),
                     turn_high_m=(info['envelope'] or {}).get('high_m'),
                     letsgo_pack=rel, moves=moves, dex=k['dex'],
                     attacks=attacks_of(clips),
                     motions=motions_of(motion_rows(romfs), k['dex'], pack_form(rel), info['clips']),
                     roam_speed=roam_speed(k['base_speed']),
                     weight_kg=k['weight_kg'], clips=info['clips'],
                     clip_speed=[info['native_speed'].get(c, 0) for c in ('Idle', 'Walk', 'Run')],
                     sha256=sha256)))
        if other:
            # The Mega's (or Alolan form's) own numbers from Let's Go's personal table (stats in FireRed's order, type names), the stone that
            # makes it, and the shiny model the pack holds (the same mesh and clips, the _rare textures): the file beside
            # the model, for the shiny look to use.
            if mega:
                ops.append(('update', dict(mega_of=k['mega_of'], stone=k['stone'], mega_base=k['mega_base'], mega_types=k['mega_types'])))
            else:
                ops.append(('update', dict(form_of=k['form_of'], form=k['form'], form_base=k['form_base'], form_types=k['form_types'])))
        # SH-3: every kind's shiny model (the pack's _rare textures on the same mesh and clips), a file beside the model: a
        # Pokemon whose personality passes FireRed's shiny test is drawn with it. A pack with no _rare textures makes a file
        # equal to the normal one: it is dropped, and that kind has no shiny look to draw.
        if info.get('shiny_error'):
            raise info['shiny_error']
        sha = hashlib.sha256(open(stmp, 'rb').read()).hexdigest()
        if sha == sha256:
            os.remove(stmp)
            if os.path.exists(sdst):
                os.remove(sdst)
            ops.append(('pop', 'shiny_file'))
            ops.append(('pop', 'shiny_sha256'))
        else:
            os.replace(stmp, sdst)
            ops.append(('update', dict(shiny_file='models/%s/%s_shiny.glb' % (key, key), shiny_sha256=sha)))
            sizes += os.path.getsize(sdst)
        # BL-3183: the speed the ground must pass for a planted foot to stand still, and where a walk starts,
        # measured from the made clips (stride_speed.py); a flier or a crawler has none and keeps clip_speed.
        ops.append(('pop', 'stride_speed'))
        ops.append(('pop', 'clip_warp'))   # a curve made by an older stance rule is never kept
        ops.append(('pop', 'clip_rate'))
        ops.append(('pop', 'hop_over'))
        ops.append(('pop', 'plant_start_s'))
        ops.append(('pop', 'clip_s'))
        ops.append(('pop', 'clip_air'))
        ops.append(('update', stride_speed.import_fields(dst, key, recorded=[info['native_speed'].get(c, 0) for c in ('Idle', 'Walk', 'Run')])))
        # Riding (RD-1, RD-4, RD-6): the speed the ride walk goes at (metres a second at the size drawn: the Origin's travel
        # in the clip, Let's Go's own) and the size factor a rider is drawn at beside it (the model's own scale over the
        # people's 0.01, so a rider of a Pokemon drawn smaller than it was made is smaller by as much).
        for name in ('ride_speed', 'ride_scale', 'ride_s', 'ride_low_m', 'ride_top_m'):
            ops.append(('pop', name))
        if 'RideWalk' in info['clips']:
            ops.append(('update', dict(ride_speed=info['native_speed'].get('RideWalk'), ride_scale=round(info['scale'] / 0.01, 4),
                                       ride_low_m=info['ride_low_m'], ride_top_m=info['ride_top_m'])))
            ops.append(('update', dict(ride_s={c: round(max(1, a['frames'] - 1) / float(a['fps'] or 30), 4) for c, a in clips.items() if c.startswith('Ride') and a is not None})))
        sizes += os.path.getsize(dst)
        got = dict(key=key, ops=ops, size=sizes, moves=moves, height=height, error=None)
        model_records.keep(models, 'lg-' + key, got, ['%s/%s.glb' % (key, key)] + (['%s/%s_shiny.glb' % (key, key)] if os.path.exists(sdst) else []))
        return got
    except MemoryError:
        raise
    except Exception as e:  # one bad pack must not stop the other 150
        return dict(key=key, ops=ops, size=sizes, moves=moves, height=height, error=str(e)[:120] or type(e).__name__)


def apply_made(manifest, by_key, made):
    """What a kind's import (make_kind) does to the manifest, in the order it did it: its entry is made (and added to the list) when it
    first has a model, then given its fields; a field the import no longer makes is dropped. An error leaves what was done before it."""
    key = made['key']
    entry = by_key.get(key)
    for op in made['ops']:
        if op[0] == 'create':
            if entry is None:
                entry = by_key[key] = op[1]
                manifest.append(entry)
        elif op[0] == 'update':
            entry.update(op[1])
        else:
            entry.pop(op[1], None)


SLEEP_Z = os.path.join('bin', 'battle', 'waza', 'particle', 'es001', 'es001_nemuri.ptcl')


def sleep_z(romfs, models):
    """Let's Go's own Z for a sleeping Pokemon (the picture its status effect es001_nemuri draws, `fxpt_0_mark008_m`: the letter in
    the red channel): written as models/sleep_z.png, white with the letter as its clearness, for the game's rising Zzz. False when
    the file is not there."""
    path = os.path.join(romfs, SLEEP_Z)
    if not os.path.exists(path):
        return False
    import tempfile
    import bntx, lg_particle
    from PIL import Image
    d = open(path, 'rb').read()
    span = lg_particle.read(d)['bntx']
    with tempfile.TemporaryDirectory() as tmp:
        bntx.export(bytes(d[span[0]:span[1]]), tmp)
        red = Image.open(os.path.join(tmp, 'fxpt_0_mark008_m.png')).convert('RGBA').split()[0]
    out = Image.new('RGBA', red.size, (255, 255, 255, 0))
    out.putalpha(red)
    out.resize((128, 128), Image.LANCZOS).save(os.path.join(models, 'sleep_z.png'), compress_level=9)
    return True


def people_written():
    """Waits until the people stage running beside this one has written its list (import_all.PEOPLE_DONE_ENV names the file it makes
    then); at once when this stage runs alone. A people stage that fails ends this one (import_all.py ends every stage)."""
    done = os.environ.get('FR3D_IMPORT_PEOPLE_DONE')
    if done and not os.path.exists(done):
        print('pokemon: the models are made; their list waits for the people\'s', flush=True)
        while not os.path.exists(done):
            time.sleep(0.5)


def main(romfs, only=None):
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    models = os.path.join(root, 'assets', 'models')
    os.makedirs(models, exist_ok=True)
    # A missing or unreadable file only leaves the sleep Z out; it never stops the Pokemon import.
    try:
        made_z = model_records.alone('sleep-z', sleep_z, romfs, models)
    except MemoryError:
        raise
    except Exception as e:
        print('pokemon: sleep Z failed (%s: %s)' % (type(e).__name__, e), flush=True)
        made_z = False
    print('pokemon: sleep Z %s' % ('made' if made_z else 'not made (no es001_nemuri.ptcl)'), flush=True)
    try:
        player_key = json.load(open(os.path.join(root, 'people-models.json'), encoding='utf-8'))['player']['key']
    except (OSError, KeyError, ValueError):
        player_key = 'red'
    base = kinds(root)
    named = os.environ.get('FR3D_LETSGO_POKEMON_KINDS')      # an update's rows name the kinds they change (Setup): those alone
    only = only or (set(named.split(',')) if named else None)
    todo = [k for k in base + mega_kinds(romfs, base) + form_kinds(romfs) if not only or k['key'] in only]
    started, failed, sizes = time.time(), [], 0
    done = [0]

    def progress(i, job, made):
        """The kind's progress line, as it comes back: how many are made so far, of all (the order they finish in is no matter)."""
        done[0] += 1
        if made['error'] is None:
            print('pokemon %d/%d %s: imported (%s, %.2f m)' % (done[0], len(todo), made['key'], made['moves'], made['height']), flush=True)
        else:
            print('pokemon %d/%d %s: failed (%s)' % (done[0], len(todo), made['key'], made['error']), flush=True)

    # The kinds are made by every core but one (FR3D_IMPORT_WORKERS=1: by this one, in order). What each does to the manifest is applied
    # after, in the kinds' own order, so the list and each entry's keys come out as they did one after another: the manifest is the one a
    # single core makes.
    # A kind a stopped Setup finished (one record for the model and its shiny one) is taken as it is.
    results = model_records.run(make_kind, [(romfs, models, k) for k in todo], ['lg-' + k['key'] for k in todo], models, progress, memory=True)
    # the list is read only now, after the people's stage has written its part of it (import_all.py runs the two at once)
    people_written()
    path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else []
    by_key = {e['key']: e for e in manifest}
    for made in results:
        apply_made(manifest, by_key, made)
        sizes += made['size']
        if made['error'] is not None:
            failed.append(made['key'])
    ride_rule.mark_rideable(manifest, player_key)
    for e in manifest:   # never rideable, whatever the pack holds
        if e.get('mega_of') or e.get('form_of'):
            e['rideable'] = False
            e.pop('ride_medium', None)
    tmp = path + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(manifest, f, indent=2)
    os.replace(tmp, path)
    # The line Setup shows at the end (D-21): the count in plain words; failures by name.
    # The Mega Evolutions are counted on a line of their own (Setup's line above counts the kinds only).
    megas = [k for k in todo if 'mega_of' in k]
    failed_megas = [x for x in failed if x in {k['key'] for k in megas}]
    if megas:
        print('pokemon: %d of %d Mega Evolutions added%s' % (len(megas) - len(failed_megas), len(megas),
              (' (not added: ' + ', '.join(failed_megas) + ')') if failed_megas else ''), flush=True)
    forms = [k for k in todo if 'form_of' in k]
    failed_forms = [x for x in failed if x in {k['key'] for k in forms}]
    if forms:
        print('pokemon: %d of %d Alolan forms added%s' % (len(forms) - len(failed_forms), len(forms),
              (' (not added: ' + ', '.join(failed_forms) + ')') if failed_forms else ''), flush=True)
    kinds_todo = [k for k in todo if 'mega_of' not in k and 'form_of' not in k]
    kinds_failed = [x for x in failed if x not in {k['key'] for k in megas} | {k['key'] for k in forms}]
    print('pokemon: %d of %d Pokemon added%s; %.1f MB of models; %.0f s' % (
        len(kinds_todo) - len(kinds_failed), len(kinds_todo), (' (not added: ' + ', '.join(kinds_failed) + ')') if kinds_failed else '',
        sizes / 1e6, time.time() - started), flush=True)
    # The fine-tune step's rows, by kind of correction (D-278, FT-5).
    import model_tuning
    print('pokemon: fine-tune rows %s (table %s)' % (model_tuning.report() or '{}', model_tuning.checksum()), flush=True)
    # The unpacked Pokemon textures are inside the models now; the other importers' textures stay.
    work = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work', 'tex')
    for k in todo:
        shutil.rmtree(os.path.join(work, os.path.basename(k.get('pack') or 'pm%04d_00.gfpak' % k['dex'])[:-6]), ignore_errors=True)


if __name__ == '__main__':
    args = sys.argv[1:]
    only = None
    if '--only' in args:
        i = args.index('--only')
        only = set(args[i + 1].split(','))
        del args[i:i + 2]
    if len(args) != 1:
        raise SystemExit(__doc__)
    main(args[0], only)
