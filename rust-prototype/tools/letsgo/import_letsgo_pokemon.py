"""Build a Let's Go model for every Pokemon #1-151 from your own Let's Go RomFS (bin/archive/pokemon).

usage: python import_letsgo_pokemon.py <Let's Go RomFS root> [--only key,key,...]

Which kinds, their Pokedex numbers, heights and weights come from data/core.json (generated from the
pret/pokefirered decompilation), so the list is every species with a Pokedex number up to LAST_DEX.
Clips: Idle (battle wait), Walk/Run (field), Attack, Special, Hurt, Faint, FieldIdle. A kind with no
walking clip is recorded as "moves": "hop" (it gets around on its idle animation); none is skipped.
Prints "pokemon <n>/<total> <key>: imported | failed (why)" per kind (Setup shows that as progress),
then the totals. A kind that fails keeps its previous model, if any, and the game shows the marker.
"""
import hashlib, json, math, os, shutil, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, char2glb, anim_names, lg_motion

LAST_DEX = 151
def drawn_height(native_m):
    """Drawn height in metres (decisions D-16 and D-33). The base is the model's own height as Let's Go
    authored it (first Idle frame, whole body, the same 0.01 scale as the people, so Red is 1.47 m):
    Let's Go's artists balanced those sizes against its people and doors. Below 0.7 m small kinds are
    lifted (0.7 x sqrt(h / 0.7): Pidgey 0.27 -> 0.43); everything is clamped to 0.35-2.2 m (Charizard
    2.36, Gyarados 2.33 and Onix 4.41 -> 2.2)."""
    h = 0.7 * math.sqrt(native_m / 0.7) if native_m < 0.7 else native_m
    return round(min(2.2, max(0.35, h)), 2)


# Kinds that roam on their idle although they have a walk clip, with the reason (Fable's decisions).
HOP = {}

# The look report's walk check measures the single lowest vertex. A kind that hides parts under the
# floor while walking gets a named entry here instead: the percentile its walk is measured at, and why.
WALK_FLOOR = {
    # D-38: the field walk moves its slime-drip bones FeelerI and FeelerD2 about 1 m down, putting 1-3%
    # of its vertices under the floor (Let's Go hides the drips there); 97% stay on the ground.
    'grimer': (3, 'D-38: drips hidden under the floor while walking (bones FeelerI, FeelerD2)'),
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
    core = json.load(open(os.path.join(root, 'data', 'core.json'), encoding='utf-8'))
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


# The clips the game plays: glTF name -> the pack's clip names to look for, in order.
FAMILIES = (('Idle', ('ba10_waitA', 'ba10_wait', 'fi01_wait')), ('Walk', ('fi20_walk', 'fi21_run')), ('Run', ('fi21_run', 'fi20_walk')),
            ('Attack', ('ba20_buturi',)), ('Special', ('ba21_tokusyu', 'ba20_buturi')), ('Hurt', ('ba30_damage',)),
            ('Faint', ('ba41_down',)), ('FieldIdle', ('fi01_wait', 'kw01_wait')))


def clip_names_for(pack):
    """{glTF name: the pack's clip name} for the clips the game plays, by the names the pack's own animation config
    gives its files (BL-3124); None where the pack has none."""
    named = anim_names.resolve(gfpak.read(pack), gfpak.name_hashes(pack))
    def name(pats):
        for p in pats:
            for n in sorted(named):
                if p in n:
                    return n
        return None
    return {gl: name(pats) for gl, pats in FAMILIES}, named


def clips_for(pack):
    """The clips the game plays, found by the names the pack's own animation config gives its files (BL-3124)."""
    names, named = clip_names_for(pack)
    return {gl: (named[n] if n else None) for gl, n in names.items()}


def main(romfs, only=None):
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    models = os.path.join(root, 'assets', 'models')
    path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else []
    by_key = {e['key']: e for e in manifest}
    todo = [k for k in kinds(root) if not only or k['key'] in only]
    started, failed, sizes = time.time(), [], 0
    for n, k in enumerate(todo, 1):
        key = k['key']
        rel = 'bin/archive/pokemon/pm%04d_00.gfpak' % k['dex']
        pack = os.path.join(romfs, *rel.split('/'))
        try:
            names, named = clip_names_for(pack)
            clips = {gl: (named[n] if n else None) for gl, n in names.items()}
            # A pack whose config names no battle or field wait: let the converter find Idle / Walk / Run by their
            # motion instead (battle clips then use Idle).
            by_motion = clips['Idle'] is None
            dst = os.path.join(models, key, key + '.glb')
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            tmp = dst + '.new'
            # The eyes' and the gas's animated values, as data in the glb (D-310 E1, D-309); the look does not change.
            motion = lg_motion.collect(pack, {gl: n for gl, n in names.items() if n and not by_motion})
            info = char2glb.convert(pack, tmp, clips=None if by_motion else clips, size_rule=drawn_height,
                                    walk_floor_pct=WALK_FLOOR.get(key, (None,))[0], motion=motion)
            height = info['height']
            if 'Idle' not in info['clips']:
                os.remove(tmp)
                raise ValueError('no idle animation')
            moves = 'walk' if 'Walk' in info['clips'] and key not in HOP else 'hop'
            os.replace(tmp, dst)
            entry = by_key.get(key)
            if entry is None:
                entry = by_key[key] = {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
                manifest.append(entry)
            entry.update(height=height, native_m=round(info['native_m'], 3), pokedex_m=k['height_m'], source='letsgo',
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
                         roam_speed=roam_speed(k['base_speed']),
                         weight_kg=k['weight_kg'], clips=info['clips'],
                         clip_speed=[info['native_speed'].get(c, 0) for c in ('Idle', 'Walk', 'Run')],
                         sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())
            sizes += os.path.getsize(dst)
            print('pokemon %d/%d %s: imported (%s, %.2f m)' % (n, len(todo), key, moves, height), flush=True)
        except Exception as e:  # one bad pack must not stop the other 150
            failed.append(key)
            print('pokemon %d/%d %s: failed (%s)' % (n, len(todo), key, str(e)[:120] or type(e).__name__), flush=True)
    tmp = path + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(manifest, f, indent=2)
    os.replace(tmp, path)
    # The line Setup shows at the end (D-21): the count in plain words; failures by name.
    print('pokemon: %d of %d Pokemon added%s; %.1f MB of models; %.0f s' % (
        len(todo) - len(failed), len(todo), (' (not added: ' + ', '.join(failed) + ')') if failed else '',
        sizes / 1e6, time.time() - started), flush=True)
    # The fine-tune step's rows, by kind of correction (D-278, FT-5).
    import model_tuning
    print('pokemon: fine-tune rows %s (table %s)' % (model_tuning.report() or '{}', model_tuning.checksum()), flush=True)
    # The unpacked Pokemon textures are inside the models now; the other importers' textures stay.
    work = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work', 'tex')
    for k in todo:
        shutil.rmtree(os.path.join(work, 'pm%04d_00' % k['dex']), ignore_errors=True)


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
