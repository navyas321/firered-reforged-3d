"""Brilliant Diamond importer, the stages 0.20.0 finishes it with (design BRILLIANT-DIAMOND-assets-and-fallback.md section 5, row 5).

Pure Python, standard library only, no game file: what each stage decides is a function of the game's own table rows, so the
tests run on made-up rows. bdsp_unity.py (the only layer that opens Unity bundles) fills the inputs; bdsp_import.py calls these.
Written against the formats the facts notes describe (research bdsp-m0-facts.md, bdsp-m0b-facts.md, bdsp-m1-m4-facts.md);
every field is read by its exact name, and a table with
none of them is refused by name (BD-19), so the real-file run (rule 19) fails loudly at the one place that needs a look.

Stages:
  S1  variants: which table rows make which files of a kind (normal, shiny, female, forms), and the key of each (BD-15, BD-16).
  S2  the shiny file is kept only when it differs from the normal one, as Let's Go's importer does (BD-17).
  S3  the per-kind table (scale, walk and run speed) and the hit-frame table, read by name (BD-18, BD-19).
  S4  the manifest entry of a kind, in the shape of Let's Go's (slice-models.json), merged in the kinds' order (BD-20).
"""
import hashlib
import json

import bdsp_reader as br

# ---- S1: variants ----

# BD-15. Forms the game plays with in FireRed's 386: Unown's 28 letters (201), Castform's four looks (351), Deoxys's four
# (386). Any other FormNo of kinds 152 to 386 (Burmy's cloaks, Shellos, Wormadam...) is Sinnoh's and is not made (FireRed has
# no such form); a kind whose table only names those has its plain look only.
FORM_KINDS = {201: 28, 351: 4, 386: 4}


def kind_key(kind, form=0):
    """The key of a model in the manifest and its folder: 'bd0152' (the plain look), 'bd0201_f05' (Unown's form 5)."""
    return 'bd%04d' % kind if not form else 'bd%04d_f%02d' % (kind, form)


def choose_variants(catalog, kinds=None):
    """Every file the table asks for, per kind: dict(key, kind, form, normal, shiny, female, female_shiny) where each look is the
    table row that makes it, or None. normal: FormNo f, Rare 0, the lowest Sex; shiny: the same with Rare 1; female: Sex 1 when the table
    holds a row of the same form and Rare whose AssetBundleName differs from the male's (188 such pairs, bdsp-m0-facts.md); a kind with
    only Sex 2 (genderless) or a single Sex has no female look. Returns the list in (kind, form) order."""
    by = {}
    for row in catalog:
        kind, form = int(row['MonsNo']), int(row['FormNo'])
        if not 1 <= kind <= 493:
            continue
        if kinds is not None and kind not in kinds:
            continue
        if form and form >= FORM_KINDS.get(kind, 1):
            continue
        by.setdefault((kind, form), []).append(row)
    out = []
    for (kind, form), rows in sorted(by.items()):
        def pick(rare, sex=None):
            c = [r for r in rows if int(r['Rare']) == rare and (sex is None or int(r['Sex']) == sex)]
            return min(c, key=lambda r: int(r['Sex'])) if c else None
        normal = pick(0)
        if normal is None:
            continue
        male_sex = int(normal['Sex'])
        female = pick(0, 1) if male_sex == 0 else None
        if female is not None and female['AssetBundleName'] == normal['AssetBundleName']:
            female = None
        shiny = pick(1, male_sex)
        female_shiny = pick(1, 1) if female is not None else None
        out.append(dict(key=kind_key(kind, form), kind=kind, form=form, normal=normal, shiny=shiny, female=female, female_shiny=female_shiny))
    return out


LOOKS = (('normal', ''), ('shiny', '_shiny'), ('female', '_female'), ('female_shiny', '_female_shiny'))


def coverage_problems(kinds, catalog_kinds, variants):
    """What the table lacks of what was asked: a kind asked that the table does not hold, or that has no variant (no Rare 0 row), and a FORM_KINDS
    kind with fewer forms than the game plays with. Returns a list of sentences (empty when nothing is missing)."""
    problems = []
    made = {}
    for v in variants:
        made.setdefault(v['kind'], set()).add(v['form'])
    for k in sorted(kinds):
        if k not in catalog_kinds:
            problems.append('kind %d is not in the game table' % k)
        elif k not in made:
            problems.append('kind %d has no Rare 0 row, so no model can be made' % k)
        elif k in FORM_KINDS and len(made[k]) < FORM_KINDS[k]:
            problems.append('kind %d has %d of its %d forms in the table' % (k, len(made[k]), FORM_KINDS[k]))
    return problems


def shiny_problems(variant):
    """A look the table asks for by its normal row but holds no row for: the shiny of every kind (and the female shiny of a female look) is a table row."""
    out = []
    if variant['shiny'] is None:
        out.append('no Rare 1 row for the normal look')
    if variant['female'] is not None and variant['female_shiny'] is None:
        out.append('no Rare 1 row for the female look')
    return out


def files_of(variant):
    """[(look, row, file name)] of a variant that exist: 'bd0152.glb', 'bd0152_shiny.glb', 'bd0152_female.glb', ..."""
    return [(look, variant[look], variant['key'] + suffix + '.glb') for look, suffix in LOOKS if variant.get(look) is not None]


# ---- S2: a shiny that is the normal ----

def sha256(data):
    return hashlib.sha256(data).hexdigest()


def keep_looks(made):
    """made: {look: glb bytes}. A look equal to the normal one is dropped (a kind with no _rare picture writes the same bytes, SH-3 of
    Let's Go's importer); a female look equal to the normal is dropped too, and the female shiny is compared with the female.
    Returns {look: (bytes, sha256)} in LOOKS order, the normal first. Raises when there is no normal."""
    if 'normal' not in made:
        raise ValueError('no normal look')
    hashes = {look: sha256(made[look]) for look in made}
    base_of = {'shiny': 'normal', 'female': 'normal', 'female_shiny': 'female'}
    kept = {}
    for look, _ in LOOKS:
        if look not in made:
            continue
        base = base_of.get(look)
        if base is not None and base in made and hashes[look] == hashes[base]:
            continue
        kept[look] = (made[look], hashes[look])
    return kept


# ---- S3: the game's tables ----

# BD-19. The real run printed the real column names, so each is read by its exact name. PokemonInfo: BattleScale (the scale the battle draws the
# model at; FieldScale and the others are for the field), WalkSpeed, RunSpeed. MotionTimingData (1,008 rows): the hit frame of each attack
# motion per kind and form, in the columns Bite, BodyBlow, Buturi01-03 (physical), Dust, Kick, Peck, Punch, Radial, Shot, Tail and Tokusyu01-03
# (special); Cry (the cry motion), Guard (the guard motion), LandingFall and LandingFallEase (the fall onto the field) are the table's other
# columns and are not attack hits. A missing column, or a column the table did not hold when this was written, is an error naming the row's fields.
INFO_FIELDS = {'scale': 'BattleScale', 'walk': 'WalkSpeed', 'run': 'RunSpeed'}
TIMING_KEYS = ('MonsNo', 'FormNo', 'Sex')
TIMING_MOTIONS = ('Bite', 'BodyBlow', 'Buturi01', 'Buturi02', 'Buturi03', 'Dust', 'Kick', 'Peck', 'Punch', 'Radial', 'Shot', 'Tail',
                  'Tokusyu01', 'Tokusyu02', 'Tokusyu03')
TIMING_NOT_HITS = ('Cry', 'Guard', 'LandingFall', 'LandingFallEase')


class TableError(ValueError):
    pass


def field(row, name, what):
    if name not in row:
        raise TableError('%s: %s is not a field of the row (fields: %s)' % (what, name, ', '.join(sorted(row)[:40])))
    return row[name]


def kind_numbers(catalog):
    """{(kind, form): dict(scale, walk, run)} from the PokemonInfo rows of Rare 0 and the lowest Sex, by name (BD-19)."""
    best = {}
    for row in catalog:
        if int(row['Rare']) != 0:
            continue
        k = (int(row['MonsNo']), int(row['FormNo']))
        if k not in best or int(row['Sex']) < int(best[k]['Sex']):
            best[k] = row
    return {k: {n: float(field(r, c, 'PokemonInfo %s' % n)) for n, c in INFO_FIELDS.items()} for k, r in best.items()}


def hit_frames(rows):
    """{(kind, form, sex): {motion: frame}} from MotionTimingData rows (one row per sex, so the key holds it): each attack column (TIMING_MOTIONS) with a number (>= 0) is the frame the hit
    lands on in that motion (keyed by the column name in lower case); a negative value is no hit frame in that motion. A column the row lacks,
    or one that is none of TIMING_KEYS, TIMING_MOTIONS and TIMING_NOT_HITS, is an error."""
    out = {}
    for r in rows:
        for name in TIMING_KEYS:
            if name not in r:
                raise TableError('MotionTimingData: no %s (fields: %s)' % (name, ', '.join(sorted(r)[:40])))
        other = sorted(set(r) - set(TIMING_KEYS) - set(TIMING_MOTIONS) - set(TIMING_NOT_HITS))
        if other:
            raise TableError('MotionTimingData: columns %s are not read (fields: %s)' % (', '.join(other), ', '.join(sorted(r)[:40])))
        frames = {}
        for col in TIMING_MOTIONS:
            v = field(r, col, 'MotionTimingData')      # a renamed or absent column is an error, not a motion without a hit
            if isinstance(v, (int, float)) and not isinstance(v, bool) and v >= 0:
                frames[col.lower()] = int(v)
        if frames:
            out[(int(r['MonsNo']), int(r['FormNo']), int(r['Sex']))] = frames
    return out


# ---- S4: the manifest entry ----

def manifest_entry(variant, kept, clips, numbers=None, hits=None, speed=None, female_hits=None, dex_height_m=None):
    """The entry of one variant in the manifest, in the shape of Let's Go's (key, file, sha256, shiny_file, shiny_sha256, source, clips, clip_speed,
    ...) so the game reads it the same way. kept: keep_looks' answer; clips: write_model's report ({role: dict(seconds, frames, ...)});
    speed: {role: metres a second} from bdsp_clips.travel_speed for Idle, Walk and Run; numbers/hits: S3's rows of this (kind, form).
    Female looks are listed beside it as `female_file` and `female_shiny_file`. It holds no measures the importer cannot make yet (floor, turn
    envelope); the game's own fallbacks apply to those."""
    key = variant['key']
    e = dict(key=key, file='models/%s/%s.glb' % (key, key), sha256=kept['normal'][1], source='bdsp', dex=variant['kind'], form=variant['form'],
             clips=sorted(clips), clip_speed=[round(speed[r], 4) for r in ('Idle', 'Walk', 'Run')],
             idle_s=clips.get('Idle', {}).get('seconds'), pokedex_m=dex_height_m)
    for look, field in (('shiny', 'shiny'), ('female', 'female'), ('female_shiny', 'female_shiny')):
        if look in kept:
            suffix = dict(LOOKS)[look]
            e[field + '_file'] = 'models/%s/%s%s.glb' % (key, key, suffix)
            e[field + '_sha256'] = kept[look][1]
    if numbers:
        e['bd_scale'], e['bd_walk'], e['bd_run'] = numbers['scale'], numbers['walk'], numbers['run']
    if hits:
        e['hit_frames'] = hits   # the normal look's own row (its Sex); the female look's row, where it differs, is `female_hit_frames`
    if female_hits and female_hits != hits:
        e['female_hit_frames'] = female_hits
    return e


def merge_manifest(manifest, entries):
    """Adds or replaces the entries of the BD keys in the manifest list, leaving every other entry (Let's Go's) as it was and putting the new
    ones after them in key order, so two runs make the same file. Returns the new list."""
    keys = {e['key'] for e in entries}
    kept = [e for e in manifest if e['key'] not in keys]
    return kept + sorted(entries, key=lambda e: e['key'])


def dumps(manifest):
    return json.dumps(manifest, indent=2)
