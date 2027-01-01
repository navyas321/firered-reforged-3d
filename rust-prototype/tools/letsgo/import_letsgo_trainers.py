"""Import the people and things FireRed places, from Ben's local Let's Go RomFS (BL-3109, PM-2).

usage: python import_letsgo_trainers.py <Let's Go RomFS root>
Who is drawn by which Let's Go pack comes from the people table, rust-prototype/people-models.json, and nothing
else. Each pack it names (a person in bin/archive/chara/data/tr, a thing in .../ob) becomes one model in
assets/models/<key>/<key>.glb with the original skeleton (char2glb), people with their Idle/Walk/Run field
clips, things as they are; a row that names its standing clip (PM-9) gets that clip as its Idle. Kit pieces
(assets/letsgo/kit, made by import_letsgo_kit.py first) are listed by path, with the row's size. Each model is
an entry of assets/models/slice-models.json under the key the game looks up (src/people_models.rs, the same
rule as model_key below). Models use the same 0.01 scale as the Let's Go scenery so proportions match the
world. Each stands its usual lowest point in its standing clip on its origin, which the game stands on the ground
(char2glb.convert(stand=True), D-318; floor_check.py measures it). The previous GLB of a key is kept as
<key>/source/<key>_previous.glb.
"""
import os, sys, json, shutil, hashlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import char2glb, gfpak, anim_names, stride_speed, ride_rule, bike_rule, par, model_records

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TABLE = os.path.join(ROOT, 'people-models.json')


def model_key(row, player):
    """The catalog key of a row's model: the rule of src/people_models.rs (parse)."""
    if row.get('pack'):
        if row.get('clip'):
            key = '%s-%s' % (row['pack'], row['clip'])
        else:
            key = player['key'] if row['pack'] == player['pack'] else row['pack']
        # A size (PM-9) is a model of its own, as the kit's (Rust writes the f32 as Python's repr of it).
        return '%s@%s' % (key, repr(float(row['size']))) if row.get('size') is not None else key
    if row.get('object'):
        # A thing of Let's Go's field objects (import_letsgo_things.py makes it): the key of people_models.rs `object` rows.
        return 'thing_%s' % row['object']
    if row.get('kit'):
        size = row.get('size')
        # Rust writes an f32 with its shortest form (0.7, 1.25): Python's repr of the same value matches.
        return 'kit_%s@%s' % (row['kit'], repr(float(size))) if size is not None else 'kit_%s' % row['kit']
    return None


def wanted(table):
    """{key: (kind of source, row)} for every model the table names that this importer makes."""
    out = {}
    player = table['player']
    for _, row in sorted(table['kinds'].items()):
        key = model_key(row, player)
        if key and key not in out:
            out[key] = row
    # A trainer with no person on the map is drawn by its own picture (trainerPic): the pics table's packs are made too.
    for _, row in sorted(table.get('pics', {}).items()):
        key = model_key(row, player)
        if key and key not in out:
            out[key] = row
    # One who only sits in a gym's stands (`stands`) is no person of FireRed's: the pack is made for the seat alone.
    for _, row in sorted(table.get('stands', {}).items()):
        key = model_key(row, player)
        if key and key not in out:
            out[key] = row
    out.setdefault(player['key'], {'pack': player['pack']})
    her = table.get('girl')
    if her:
        out.setdefault(her['key'], {'pack': her['pack']})
    return out


def player_row(table, key):
    """The player block the model `key` is made by: the girl's for her own key, else the player's. Hers is `optional`: a failure in her
    riding motions is said and she is made without them, never stopping the step every player's people come from."""
    her = table.get('girl')
    return dict(her, optional=True) if her and key == her['key'] else table['player']


_NAMED = {}      # pack path -> its clips by name, in this process: a person's pack is asked for by the battle clips, the clips and the shared base


def named_clips(pack_path, files=None):
    """The pack's clips by name (read once per process: `files` is the pack's own files when the caller has them already); a second look of a person (tr0031_02_karate) holds none of its own and moves
    with its first look's clips (tr0031_00_karate). The names are the pack config's own (anim_names, BL-3124)."""
    if pack_path in _NAMED:
        return _NAMED[pack_path]
    named = anim_names.resolve(gfpak.read(pack_path) if files is None else files, gfpak.name_hashes(pack_path))
    base = os.path.join(os.path.dirname(pack_path), os.path.basename(pack_path)[:7] + '00' + os.path.basename(pack_path)[9:])
    if not named and base != pack_path and os.path.exists(base):
        named = named_clips(base)      # the first look's names, resolved once for every second look of it
    _NAMED[pack_path] = named
    return named


def clips_for(pack_path, row, by_name=False, files=None):
    """None (char2glb finds a person's Idle/Walk/Run by how far each clip travels), {} for a thing (no clips), or
    clips by name: the row's standing clip as Idle (PM-9), else the field wait; the pack's walk and run where it
    has them (a person with no walk, Lance, stands)."""
    if row['pack'].startswith('ob'):
        return {}
    if not row.get('clip') and not by_name:
        return None
    named = named_clips(pack_path, files)
    if row.get('clip') and row['clip'] not in named:
        raise ValueError('no clip %s in %s' % (row['clip'], row['pack']))
    idle = named[row['clip']] if row.get('clip') else anim_names.pick(named, 'fi0001_wait01', 'wait01')
    if idle is None:
        raise ValueError('no standing clip in %s' % row['pack'])
    return {'Idle': idle, 'Walk': anim_names.pick(named, 'walk01'), 'Run': anim_names.pick(named, 'run01')}


# A person's battle clips and their talking move by Let's Go's own names (the pack config's), and the names the model
# file gives them. Talk is the pack's one speaking loop (speak01; the start and end clips beside it are not kept): the
# game plays it while the person's line is printing (0.10.4). Bow (the Pokemon Center's nurse has it) is kept for the
# healing scene and played nowhere yet. Sit is the chair loop (BUG-e08b971d): the game seats a person who is on a chair or a stool.
BATTLE_CLIPS = (('BattleIdle', 'ba0001_wait01_loop'), ('Throw', 'ba0030_ball01'), ('LoseStart', 'ba0060_lose01_start'),
                ('Lose', 'ba0061_lose01_loop'), ('BattlePose', 'ba0002_wait02'), ('Talk', 'fi0025_speak01_loop'),
                ('Bow', 'ev9999_bow01'), ('Sit', 'fi0032_chairwait01_loop'))


def battle_clips(pack_path, files=None):
    """{model clip name: clip} of the battle clips the pack has: the wait in a battle, the throw of a ball, the start of
    a defeat and its loop, and the pose the trainer first shows as a battle's picture comes in, and the talking loop. A pack without one has none."""
    named = named_clips(pack_path, files)
    return {name: named[label] for name, label in BATTLE_CLIPS if label in named}


def seat_donor(own, donors):
    """The name of the donor whose skeleton is nearest `own` (bone names): the most of own's body bones shared, the fewest
    bones of its own, then the name. `donors`: {name: bones}. None where none shares SAME_SKELETON of them."""
    def body(bones):
        return {b['name'] for b in bones if not b['name'].endswith('Skin') and not b['name'].startswith(('loc_', 'CamTgt'))}
    mine = body(own)
    rank = sorted((-len(mine & body(bones)), len(body(bones) - mine), name) for name, bones in donors.items())
    return rank[0][2] if rank and -rank[0][0] >= ride_rule.SAME_SKELETON * max(1, len(mine)) else None


_SITTERS = {}      # pack path -> (bones, seat depth, Sit clip), in this process; None for a pack with no chair clip (no model kept)


def borrowed_sit(pack_path, packs):
    """A seated person whose pack has no chair clip takes the one of the nearest model with the same skeleton (the nurse's
    pack, tr0069_00_pc, stood in a gym's seat): carried onto this skeleton by bone name. None where no pack serves.
    `packs`: the person packs to look among."""
    for other in packs:
        if other not in _SITTERS and os.path.isfile(other):
            clip = named_clips(other).get(dict(BATTLE_CLIPS)['Sit'])
            model = ride_rule.player_model(other)[1] if clip else None
            _SITTERS[other] = (model['bones'], ride_rule.seat_depth(model), clip) if clip else None
    donors = {k: v[0] for k, v in _SITTERS.items() if v and k in packs and k != pack_path}
    if not donors:
        return None     # nothing to borrow from: his own pack is not read for it
    own = ride_rule.player_model(pack_path)[1]
    donor = seat_donor(own['bones'], donors)
    if donor is None:
        return None
    bones, depth, clip = _SITTERS[donor]
    return ride_rule.retarget(clip, bones, own['bones'], ride_rule.seat_depth(own) - depth)


def make_person(job):
    """One person's (or thing's) model, in a process of its own when several run at once: its file, and what it does to its manifest
    entry. It touches no file and no entry another row has, so the rows can be made in any order and the manifest built after, in the
    rows' order, is the one a single core makes. job = (romfs, models, key, row, entry or None, player row, dev checkout).
    Returns dict(key, entry, info, lines, error): `error` is why it was not made ("drawn as the stand-in"), else `entry` is the new entry."""
    romfs, models, key, row, entry, player, dev = job
    lines = []
    entry = json.loads(json.dumps(entry)) if entry else {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
    folder = 'ob' if row['pack'].startswith('ob') else 'tr'
    src = os.path.join(romfs, 'bin', 'archive', 'chara', 'data', folder, row['pack'] + '.gfpak')
    dst = os.path.join(models, entry['file'].split('/', 1)[1])
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    tmp = dst + '.new'
    try:
        files = gfpak.read(src)      # once per person: the battle clips, the clips and the model read it from here
        battle = {} if folder == 'ob' else battle_clips(src, files)
        # A swimmer is also lent the player's floating motion as `Float` (ride_rule.float_clips).
        if folder == 'tr' and player.get('rider'):
            battle.update(ride_rule.float_clips(os.path.join(romfs, 'bin', 'archive', 'chara', 'data', 'tr', player['rider'] + '.gfpak'), src, lines))
        if folder == 'tr' and 'Sit' not in battle:
            rows = wanted(json.load(open(TABLE, encoding='utf8'))).values()
            packs = sorted({os.path.join(os.path.dirname(src), r['pack'] + '.gfpak') for r in rows if r.get('pack', '').startswith('tr')})
            sit = borrowed_sit(src, packs)
            if sit is not None:
                battle['Sit'] = sit
                lines.append('%s sits by a clip borrowed from a model of its skeleton' % key)
        # The player's own model also gets the rider's motions of every kind the rider's pack holds (RD-6, ride_rule).
        # A failure here stops this step in plain words: without them no kind is rideable, and that must not pass quietly.
        sea = bike = None
        if key == player['key'] and player.get('rider'):
            motions = None
            try:
                rider_pack = os.path.join(romfs, 'bin', 'archive', 'chara', 'data', 'tr', player['rider'] + '.gfpak')
                motions, sea = ride_rule.rider(rider_pack, src)
            except MemoryError:
                raise
            except Exception as e:
                why = str(e) or type(e).__name__
                if not player.get('optional'):
                    raise SystemExit("people: RED's riding motions could not be made (%s): %s" % (player['rider'], why))
                lines.append("people: the girl's riding motions could not be made (%s): %s" % (player['rider'], why))
            if motions is not None:
                battle.update(motions)
                # RD-7: and on Let's Go's bicycle (bike_rule.py), baked into two more motions, Ride0000Idle and Ride0000Walk
                # (species 0 is the bicycle). Without it the BICYCLE keeps FireRed's refusal line, and this says why.
                try:
                    bike_motions, bike = bike_rule.rider_clips(romfs, ROOT, motions, sea, src)
                    battle.update(bike_motions)
                except MemoryError:
                    raise
                except Exception as e:
                    lines.append("people: no bicycle look for %s (%s): the BICYCLE keeps FireRed's refusal line" % (key, str(e) or type(e).__name__))
        try:
            info = char2glb.convert(src, tmp, clips=clips_for(src, row, files=files), stand=True, battle_clips=battle, files=files)
        except ValueError as e:
            if 'no walk/run loops' not in str(e):
                raise
            info = char2glb.convert(src, tmp, clips=clips_for(src, row, by_name=True, files=files), stand=True, battle_clips=battle, files=files)
            lines.append('%s clips by name: %s' % (key, info['clips']))
    except MemoryError:
        if os.path.exists(tmp): os.remove(tmp)
        raise
    except Exception as e:
        if os.path.exists(tmp): os.remove(tmp)
        return dict(key=key, entry=None, lines=lines, error=e)
    # The model this one replaces is kept beside it once, for a developer to compare with: only in a developers'
    # checkout (the repository's root holds .git). Setup's import keeps none: when Setup runs this stage alone
    # over the game's own folder (import_all.py --only), the copy would double every person's model in the
    # player's install.
    if dev:
        keep = os.path.join(os.path.dirname(dst), 'source', key + '_previous.glb')
        os.makedirs(os.path.dirname(keep), exist_ok=True)
        if os.path.exists(dst) and not os.path.exists(keep):
            shutil.copy2(dst, keep)
    os.replace(tmp, dst)
    entry.update(letsgo_pack='bin/archive/chara/data/%s/%s.gfpak' % (folder, row['pack']), clips=info['clips'], lift_m=info['lift_m'],
                 clip_speed=[info['native_speed'].get(c, 0) for c in ('Idle', 'Walk', 'Run')],
                 sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())
    # BL-3183: the speed the ground must pass for a planted foot to stand still, and where a walk starts, measured
    # from the made clips (stride_speed.py); the game plays a walk at its pace over this.
    entry.pop('stride_speed', None)
    entry.pop('plant_start_s', None)
    entry.pop('clip_warp', None)   # a curve made by an older stance rule is never kept
    entry.pop('clip_rate', None)
    entry.pop('hop_over', None)
    entry.update(stride_speed.import_fields(dst, key, recorded=entry.get('clip_speed')))
    entry.pop('height', None)
    # Where the floating motion holds the waist (metres): the game sets a swimmer in the water by it.
    entry.pop('float_waist_m', None)
    if 'Float' in battle:
        entry['float_waist_m'] = ride_rule.float_waist(battle['Float'], info['lift_m'])
    # And where the chair loop holds it: the game raises or lowers a sitter whose own loop sits higher or lower than the common one.
    entry.pop('sit_waist_m', None)
    entry.pop('sit_waist_aside_m', None)
    if ride_rule.SEAT_BONE in battle.get('Sit', {}).get('bones', {}):
        entry['sit_waist_m'] = ride_rule.float_waist(battle['Sit'], info['lift_m'])
        # and how far aside and behind it holds it, for a loop that does (LORELEI's)
        aside = ride_rule.waist_aside(battle['Sit'])
        if aside:
            entry['sit_waist_aside_m'] = aside
    # Where the throw lets the ball go (seconds into the Throw clip): the model file's own data, one rule for every pack.
    entry.pop('throw_release', None)
    if info.get('throw_release') is not None:
        entry['throw_release'] = info['throw_release']
    # The row's size (PM-9): the game draws the model at that factor (models.rs spawn); its floor lift, made at
    # the file's own size, scales with it, so it still stands on the floor.
    entry.pop('scale', None)
    if row.get('size') is not None:
        entry['scale'] = row['size']
    # The kinds the files make water riders (a sea-jump state in the rider's config), for ride_rule.mark_rideable.
    entry.pop('ride_sea', None)
    if sea is not None:
        entry['ride_sea'] = sorted(sea)
    # What the bicycle's look made (the things importer reads it to make the bicycle's own model and entry).
    entry.pop('bicycle', None)
    if key == player['key'] and player.get('rider') and bike:
        entry['bicycle'] = bike
    if folder == 'ob':
        entry['moves'] = 'static'
    lines.append('%s %s' % (key, info))
    got = dict(key=key, entry=entry, lines=lines, error=None)
    model_records.keep(models, 'lg-' + key, got, [os.path.relpath(dst, models)])
    return got


def main(romfs):
    table = json.load(open(TABLE, encoding='utf8'))
    models = os.path.join(ROOT, 'assets', 'models')
    kit = os.path.join(ROOT, 'assets', 'letsgo', 'kit')
    manifest_path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(manifest_path, encoding='utf8'))
    entries = {e['key']: e for e in manifest}
    made, failed = 0, []
    dev = os.path.exists(os.path.join(os.path.dirname(ROOT), '.git'))
    # The models are made by every core but one (FR3D_IMPORT_WORKERS=1: by this one, in order): each row is its own file and its own
    # entry, and what each does to the manifest is applied after, in the rows' own order, so the manifest is the one a single core makes.
    rows = [(key, row) for key, row in wanted(table).items() if not row.get('object') and not row.get('kit')]
    jobs = [(romfs, models, key, row, entries.get(key), player_row(table, key), dev) for key, row in rows]

    def said(i, job, result):
        for line in result['lines']:
            print(line, flush=True)

    made_now = model_records.run(make_person, jobs, ['lg-' + k for k, _ in rows], models, said, memory=True)
    results = dict(zip((k for k, _ in rows), made_now))
    for key, row in wanted(table).items():
        if row.get('object'):
            continue  # made after the people by import_letsgo_things.py
        if row.get('kit'):
            glb = os.path.join(kit, row['kit'] + '.glb')
            if not os.path.exists(glb):
                failed.append((key, 'no kit piece %s (import_letsgo_kit.py makes it)' % row['kit']))
                continue
            entry = entries.setdefault(key, {'key': key})
            entry.update(file='letsgo/kit/%s.glb' % row['kit'], moves='static', clip_speed=[0, 0, 0],
                         sha256=hashlib.sha256(open(glb, 'rb').read()).hexdigest())
            entry.pop('scale', None)
            if row.get('size') is not None:
                entry['scale'] = row['size']
            made += 1
            print(key, 'kit piece', row['kit'], 'size', row.get('size', 1))
            continue
        got = results[key]
        if got['error'] is not None:
            failed.append((key, got['error']))
            continue
        entries[key] = got['entry']
        made += 1
    # People keys of the older import (before the table) are dropped: nothing looks them up any more.
    old = {'blue', 'brock', 'youngster', 'camper', 'woman', 'fat_man', 'scientist', 'clerk', 'girl', 'old_man'}
    manifest = [e for e in entries.values() if e['key'] not in old or e['key'] in wanted(table)]
    ride_rule.mark_rideable(manifest, table['player']['key'])
    with open(manifest_path + '.tmp', 'w', encoding='utf8') as f:
        json.dump(manifest, f, indent=2)
    os.replace(manifest_path + '.tmp', manifest_path)
    for key, why in failed:
        print(key, 'not imported (drawn as the stand-in):', why)
    print('people: %d of %d models made' % (made, len(wanted(table))))
    # The real Poke Ball (0.11.0 W-2): the people's step also makes the balls, as things of the same folder.
    import import_letsgo_balls
    import_letsgo_balls.main(romfs)
    # The fossil and the amber (0.10.5, BL-3184): things of Let's Go's field objects, made in the same folder.
    import import_letsgo_things
    import_letsgo_things.main(romfs)


if __name__ == '__main__':
    main(sys.argv[1])
