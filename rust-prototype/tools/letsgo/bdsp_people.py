"""Brilliant Diamond's people for the trainer classes Let's Go has no person of (bd-trainer-classes, D-1322).

FireRed's classes AROMA LADY, CRUSH GIRL, LADY, POKeMON BREEDER, POKeMON RANGER (m and f), PSYCHIC (women), RUIN MANIAC, the boy of SIS AND BRO, TUBER (girl)
and TWINS have no person in Let's Go. Brilliant Diamond has a trainer of each class; this stage makes each as one model:

  - the BODY is the game's battle model (`trNNNN_VV`): real size, 1024 pixel pictures, its nine battle clips. One body for one person, on the map and in a battle
    (the field model, `fcNNNN_VV`, is one small generic body for everyone, children included, and is not drawn);
  - the MAP's motions are the field model's `wait_f` and `walk_f`, played on the battle body: the two skeletons name their bones alike, so each field track is
    moved to the battle bone of the same NAME (not the same path: the battle body has more levels), turned by the difference of the two bones' rest rotations,
    and the hips' travel is scaled by the ratio of the two legs' lengths (`leg_ratio`);
  - the battle motions are the battle model's own: wait_b is BattleIdle, wait02_b BattlePose, order_b Throw, lose01_b LoseStart.

The game's own table (`TrainerTable.TrainerType`) names each class's model; the stage refuses a class whose row names another model than CLASSES does. Nothing here
opens a game file by itself: bdsp_unity reads the bundles, bdsp_import.py calls `make_people`. The pure parts (the class table, the bone map, the retarget, the entry)
are what test_bdsp_people.py runs without the game.
"""
import hashlib
import json
import math
import sys
import os

import bdsp_clips as bc
import bdsp_reader as br

BD_PREFIX = 'bd_trainer_'

# (FireRed's trainer picture, the key the model is held under, the battle model, the class label of the game's TrainerType table)
CLASSES = (
    ('TRAINER_PIC_AROMA_LADY', 'bd_trainer_aroma_lady', 'tr1007_00', 'AROMA_01'),
    ('TRAINER_PIC_CRUSH_GIRL', 'bd_trainer_crush_girl', 'tr1010_00', 'BATTLEG_01'),
    ('TRAINER_PIC_LADY', 'bd_trainer_lady', 'tr0047_00', 'MADAM_01'),
    ('TRAINER_PIC_POKEMON_BREEDER', 'bd_trainer_breeder', 'tr0043_00', 'BREEDERW_01'),
    ('TRAINER_PIC_POKEMON_RANGER_F', 'bd_trainer_ranger_f', 'tr1040_00', 'RANGERW_01'),
    ('TRAINER_PIC_POKEMON_RANGER_M', 'bd_trainer_ranger_m', 'tr1039_00', 'RANGERM_01'),
    ('TRAINER_PIC_PSYCHIC_F', 'bd_trainer_psychic_f', 'tr1050_00', 'ESPW_01'),
    ('TRAINER_PIC_RUIN_MANIAC', 'bd_trainer_ruin_maniac', 'tr1048_00', 'ISEKI_01'),
    ('TRAINER_PIC_SIS_AND_BRO', 'bd_trainer_tuber_boy', 'tr1044_00', 'UKIWAB_01'),
    ('TRAINER_PIC_TUBER_F', 'bd_trainer_tuber_girl', 'tr1045_00', 'UKIWAG_01'),
    ('TRAINER_PIC_TWINS', 'bd_trainer_twins', 'tr1008_00', 'FUTAGO_01'),
)

# The battle model's own clips, by their names in its bundle: the roles models.rs plays.
BATTLE_ROLES = (('BattleIdle', 'wait_b'), ('BattlePose', 'wait02_b'), ('Throw', 'order_b'), ('LoseStart', 'lose01_b'))
# The field model's clips, played on the battle body.
FIELD_ROLES = (('Idle', 'wait_f'), ('Walk', 'walk_f'))
# The bones whose lengths give the leg (hip to foot), by name.
LEG = ('LLeg', 'LFoot')
MIN_SHARED = 50       # a body whose skeleton shares fewer bone names with its field model than this is not retargeted (the read: 56 to 69 of 58 to 70)


class PeopleError(ValueError):
    pass


def field_model(model):
    """`tr1010_00` -> `fc1010_00`: the field model of the same person."""
    if not model.startswith('tr'):
        raise PeopleError('%r is no battle model name' % model)
    return 'fc' + model[2:]


def persons_dir():
    return ('Data', 'StreamingAssets', 'AssetAssistant', 'Characters', 'persons')


def model_paths(romfs, model):
    """(battle bundle, field bundle) of a person, under the RomFS folder."""
    base = os.path.join(romfs, *persons_dir())
    return os.path.join(base, 'battle', model), os.path.join(base, 'field', field_model(model))


def needed_paths(game):
    """The RomFS-relative paths the stage reads (bdsp_import.needed_paths adds them): each class's two bundles that the game holds. One the game lacks is not asked for;
    the stage then lists that class as not made (make_person says the game holds no such file) and the game draws its Let's Go stand-in."""
    base = '/'.join(persons_dir()) + '/'
    out = []
    for _, _, model, _ in CLASSES:
        out += [base + 'battle/' + model, base + 'field/' + field_model(model)]
    return [p for p in out if p in game.files]


def check_table(rows):
    """The game's TrainerType rows against CLASSES: every class's label names the model CLASSES says. Raises PeopleError naming the class that differs."""
    by_label = {}
    for r in rows:
        by_label.setdefault(r['LabelTrType'].replace('DP_Trainers_Type_TR_', ''), set()).add(r['ModelID'])
    for pic, key, model, label in CLASSES:
        if label not in by_label:
            raise PeopleError('the trainer table has no class %s (for %s)' % (label, pic))
        if model not in by_label[label]:
            raise PeopleError('the trainer table gives class %s the models %s, not %s (for %s)' % (label, sorted(by_label[label]), model, pic))


# ---- the retarget (pure) ----

def names_of(trs):
    """{bone name: path id} of the bones whose name is unique in the prefab (a doubled name cannot be matched by name)."""
    seen, dup = {}, set()
    for pid, t in trs.items():
        n = t['name']
        if n in seen:
            dup.add(n)
        seen[n] = pid
    return {n: p for n, p in seen.items() if n not in dup}


def bone_map(src_trs, dst_trs):
    """{source path hash: destination path hash} for every bone whose name both skeletons hold once. The paths differ (the battle body has more levels), so the
    clip's own path hashes are of no use on the other body; the names are."""
    s, d = names_of(src_trs), names_of(dst_trs)
    out = {}
    for name in s.keys() & d.keys():
        sp, dp = br.tpath(src_trs, s[name]), br.tpath(dst_trs, d[name])
        if not sp or not dp:
            continue          # a prefab's root has no path
        out[bc.crc_path(sp)] = bc.crc_path(dp)
    return out


def leg_length(trs):
    """The length of the leg by the rest translations of the bones of LEG, in the prefab's units; None when a bone is missing."""
    by_name = names_of(trs)
    total = 0.0
    for n in LEG:
        if n not in by_name:
            return None
        total += math.sqrt(sum(c * c for c in trs[by_name[n]]['t']))
    return total


def leg_ratio(src_trs, dst_trs):
    """How much longer the destination's leg is than the source's: what the hips' travel is scaled by."""
    a, b = leg_length(src_trs), leg_length(dst_trs)
    if not a or not b or a <= 0 or b <= 0:
        raise PeopleError('a leg length cannot be read from the skeletons')
    return b / a


def conj(q):
    return (-q[0], -q[1], -q[2], q[3])


class Retargeted:
    """A clip of the source body, played on the destination body: the interface write_model and gltf_tracks read of a bdsp_clips.Clip (name, start, stop, rate,
    loop, times, sample, unresolved). Each key moves to the destination bone of the same name; a rotation is turned by (destination rest) x (source rest)^-1
    applied to the key's change from its rest, a translation is the destination's rest plus the key's change from the source's rest, scaled by `ratio`. A bone
    the destination lacks is left out; a bone the clip does not key stays at the destination's rest."""

    def __init__(self, clip, hash_map, src_rest, dst_rest, ratio):
        self.clip = clip
        self.name, self.start, self.stop, self.rate, self.loop = clip.name, clip.start, clip.stop, clip.rate, clip.loop
        self.map, self.ratio = hash_map, ratio
        self.src_rest, self.dst_rest = src_rest, dst_rest      # {destination hash: (q, t)} of each side's bone at rest, in Unity's own values

    def times(self):
        return self.clip.times()

    def unresolved(self, known_hashes):
        return []

    def sample(self, t):
        out = {}
        for h, ch in self.clip.sample(t).items():
            nh = self.map.get(h)
            if nh is None:
                continue
            sq, st_ = self.src_rest.get(nh, (None, None))
            dq, dt = self.dst_rest.get(nh, (None, None))
            new = {}
            if 'rot' in ch or 'euler' in ch:
                q = ch['rot'] if 'rot' in ch else bc.euler_quat(ch['euler'])
                if sq is not None and dq is not None:
                    q = bc.qmul(dq, bc.qmul(conj(sq), q))
                new['rot'] = q
            if 'pos' in ch:
                p = ch['pos']
                if st_ is not None and dt is not None:
                    p = tuple(dt[i] + (p[i] - st_[i]) * self.ratio for i in range(3))
                else:
                    p = tuple(c * self.ratio for c in p)
                new['pos'] = p
            if 'scale' in ch:
                new['scale'] = ch['scale']
            out[nh] = new
        return out


def rests(src_trs, dst_trs, hash_map):
    """({destination hash: (rotation, translation)} of the source bones, the same of the destination bones): each side's rest values for the mapped bones."""
    s_by, d_by = names_of(src_trs), names_of(dst_trs)
    src, dst = {}, {}
    for name in s_by.keys() & d_by.keys():
        sp, dp = br.tpath(src_trs, s_by[name]), br.tpath(dst_trs, d_by[name])
        if not sp or not dp:
            continue
        h = bc.crc_path(dp)
        src[h] = (tuple(src_trs[s_by[name]]['q']), tuple(src_trs[s_by[name]]['t']))
        dst[h] = (tuple(dst_trs[d_by[name]]['q']), tuple(dst_trs[d_by[name]]['t']))
    return src, dst


def retarget(clip, src_trs, dst_trs):
    """The field clip as the battle body plays it. Raises PeopleError when the skeletons share too few bone names to say the walk is the same walk."""
    hmap = bone_map(src_trs, dst_trs)
    if len(hmap) < MIN_SHARED:
        raise PeopleError('the field and battle skeletons share %d bone names, fewer than %d' % (len(hmap), MIN_SHARED))
    s_rest, d_rest = rests(src_trs, dst_trs, hmap)
    return Retargeted(clip, hmap, s_rest, d_rest, leg_ratio(src_trs, dst_trs))


# ---- the entry (pure) ----

def entry_of(key, model, clips_report, speed, own_m, sha256, measures=None):
    """The manifest entry of one person, in the shape of Let's Go's (key, file, sha256, clips, clip_speed, ...). `height` is the body's own height in metres (the
    file is in metres, not Let's Go's centimetres), `scale` 1."""
    if not (own_m and own_m > 0):
        raise PeopleError('%s: a height of %r is no size' % (key, own_m))
    e = dict(key=key, bd_key=key, file='models/%s/%s.glb' % (key, key), sha256=sha256, source='bdsp', bd_model=model, clips=sorted(clips_report),
             clip_speed=[round(speed.get(r, 0.0), 4) for r in ('Idle', 'Walk', 'Run')], idle_s=clips_report.get('Idle', {}).get('seconds'),
             height=round(own_m, 4), moves='walk' if 'Walk' in clips_report else 'static', lift_m=0.0)
    if measures:
        e.update(measures)
    return e


# ---- the colours (pictures only; PIL) ----

def bake(col, mask, skin, primary, secondary):
    """The body of a person's picture with its colours put in: the game's character shader tints the base picture by the mask picture's three channels.
    Read from the made pictures of eleven people (the tinted pictures show a believable skin, hair, outfit and shoes; the other readings do not): the mask's RED
    is the SKIN colour (the body and the face, and a piece of dress that is skin-coloured), GREEN the PRIMARY colour (hair, brows, trim), BLUE the SECONDARY
    colour, and where the mask is none of them the picture is kept as it is. col, mask: PIL images (any mode); skin, primary, secondary: (r, g, b) in 0..1.
    Returns an RGBA image the size of `col`, opaque as the pictures are."""
    from PIL import Image, ImageChops
    col = col.convert('RGBA')
    m = mask.convert('RGBA').resize(col.size, Image.BILINEAR) if mask.size != col.size else mask.convert('RGBA')
    r, g, b, _ = m.split()
    rest = ImageChops.subtract(ImageChops.subtract(ImageChops.subtract(Image.new('L', col.size, 255), r), g), b)
    out = []
    for c in range(3):
        parts = [r.point([int(round(i * skin[c])) for i in range(256)]), g.point([int(round(i * primary[c])) for i in range(256)]),
                 b.point([int(round(i * secondary[c])) for i in range(256)]), rest]
        mult = parts[0]
        for q in parts[1:]:
            mult = ImageChops.add(mult, q)
        out.append(ImageChops.multiply(col.getchannel(c), mult))
    return Image.merge('RGBA', out + [col.getchannel('A')])


def person_material(B, owner, ref, cache, report, renderer, ctx, raw_uv, raw_uv1, raw_tris):
    """bdsp_unity.read_meshes' material reader for a person: the Delphis character shader's base picture (_MainTex) with its mask (_MaskTex) and the
    material's _SkinColor, _PrimaryColor and _SecondaryColor baked in (`bake`), through the picture's own scale and offset, opaque (every colour picture of
    the people has alpha 255), no rim. Not carried: the bump, the specular and ambient (_ComplexTex), the hair's anisotropic light, the rim. Returns
    (material, uvs)."""
    import bdsp_unity as bu
    mo = B.ref(owner, ref)
    if mo is None:
        raise PeopleError('%s: its material is in a bundle that is not loaded' % renderer)
    mt = B.typetree(mo)
    name = mt['m_Name'].split('-', 1)[-1]
    key = (bu.cab_of(mo.assets_file.name), mo.path_id, renderer)
    if key in cache:
        return cache[key]
    shader = bu.shader_of(ctx['shaders'], mo, mt)
    colours = dict(shader.colours, **{k: (v['r'], v['g'], v['b'], v['a']) for k, v in mt['m_SavedProperties']['m_Colors']})
    for need in ('_SkinColor', '_PrimaryColor', '_SecondaryColor'):
        if need not in colours:
            raise PeopleError('%s: the material and its shader hold no %s' % (name, need))
    got = bu._read_tex(B, mo, mt, '_MainTex')
    if got is None:
        raise PeopleError('%s: it binds no _MainTex picture' % name)
    tex, img, te = got
    mask = bu._read_tex(B, mo, mt, '_MaskTex')
    if mask is not None:
        img = bake(img, mask[1], colours['_SkinColor'][:3], colours['_PrimaryColor'][:3], colours['_SecondaryColor'][:3])
    cs, ct = (te['m_Scale']['x'], te['m_Scale']['y']), (te['m_Offset']['x'], te['m_Offset']['y'])
    uvs = [(u * cs[0] + ct[0], 1.0 - (v * cs[1] + ct[1])) for u, v in raw_uv]
    report.append(dict(renderer=renderer, material=name, shader=shader.name, picture=tex.m_Name, size=list(img.size), uv_scale=list(cs), uv_offset=list(ct),
                       written='OPAQUE', baked=mask is not None))
    lg_colours = dict(colours, _ConstantColorSd0=(1.0, 1.0, 1.0, 1.0), _RimColor=(0.0, 0.0, 0.0, 1.0))
    out = dict(name=name, png=bu._png(img), wrap=bu._gl_wrap(tex), double=False, alpha='OPAQUE', blend=None, alpha_factor=1.0, shader=shader.name,
               colours=lg_colours, shade_pngs={})
    cache[key] = (out, uvs)
    return cache[key]


# ---- reading the game (needs UnityPy: bdsp_unity) ----

def read_person(romfs, model, bu):
    """(skeleton, meshes, materials, {role: (code, clip)}, report) of one person's body with all its clips: the battle model's roles and the field model's two,
    retargeted. `bu` is bdsp_unity (a test gives a stand-in)."""
    bpath, fpath = model_paths(romfs, model)
    for p in (bpath, fpath):
        if not os.path.exists(p):
            raise PeopleError('%s: the game holds no %s' % (model, os.path.basename(p)))
    assistant = os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant')
    files = [bpath]
    B = bu.Bundles(files)
    while True:      # the shared bundles the body's materials point into (the shaders), until none is missing
        more = bu.declared_dependency_files(assistant, B, files)
        if not more:
            break
        files += more
        B = bu.Bundles(files)
    animators = {bu.cab_of(o.assets_file.name) for o in B.of_type('Animator')} & bu.bundle_cabs(bpath)
    if len(animators) != 1:
        raise PeopleError('%s: the battle prefab holds %d Animators' % (model, len(animators)))
    cab = animators.pop()
    trs = bu.transforms(B, cab)
    battle = {}
    for o in B.of_type('AnimationClip'):
        if bu.cab_of(o.assets_file.name) == cab:
            c = bc.Clip(B.typetree(o))
            battle[c.name] = c
    FB = bu.Bundles([fpath])
    fcab = {bu.cab_of(o.assets_file.name) for o in FB.of_type('Animator')} & bu.bundle_cabs(fpath)
    if len(fcab) != 1:
        raise PeopleError('%s: the field prefab holds %d Animators' % (field_model(model), len(fcab)))
    ftrs = bu.transforms(FB, fcab.pop())
    field = {}
    for o in FB.of_type('AnimationClip'):
        c = bc.Clip(FB.typetree(o))
        field[c.name] = c
    for _, name in BATTLE_ROLES:
        if name not in battle:
            raise PeopleError('%s: no clip %s' % (model, name))
    for _, name in FIELD_ROLES:
        if name not in field:
            raise PeopleError('%s: no clip %s' % (field_model(model), name))
    idle = battle['wait_b']
    idle0 = idle.sample(idle.start)
    sk = br.Skeleton(trs, idle0.get(bc.crc_path(br.SKELETON_ROOT), {}).get('scale'))
    chosen = {role: (name, battle[name]) for role, name in BATTLE_ROLES}
    for role, name in FIELD_ROLES:
        chosen[role] = (name, retarget(field[name], ftrs, trs))
    ctx = bu.prefab_context(romfs, B, cab, trs, idle0)
    report = dict(model=model, materials=[], undrawn_submeshes=[])
    meshes, materials = bu.read_meshes(B, cab, sk, ctx, report, material_reader=person_material)
    if not meshes:
        raise PeopleError('%s: no mesh could be read' % model)
    return sk, meshes, materials, chosen, report


def make_person(romfs, models, cls, bu, own_height, measured):
    """One person's folder and entry. own_height(path) and measured(glb bytes, key, recorded, path) are bdsp_measure.own_height and bdsp_stages.measured_fields
    (a test gives stand-ins). Returns the entry; raises on a failure of this person."""
    import tempfile
    _, key, model, _ = cls
    sk, meshes, materials, chosen, rep = read_person(romfs, model, bu)
    data, report = br.write_model(sk, meshes, materials, chosen)
    br.parse_glb(data)
    origin = bc.crc_path(br.SKELETON_ROOT)
    speed = {r: bc.travel_speed(chosen[r][1], origin) for r in ('Idle', 'Walk') if r in chosen}
    with tempfile.TemporaryDirectory() as scratch:
        probe = os.path.join(scratch, key + '.glb')
        with open(probe, 'wb') as f:
            f.write(data)
        own = own_height(probe)
        recorded = [round(speed.get(r, 0.0), 4) for r in ('Idle', 'Walk', 'Run')]
        e = entry_of(key, model, report, speed, own, hashlib.sha256(data).hexdigest(), measured(data, key, recorded, probe))
    folder = os.path.join(models, key)
    os.makedirs(folder, exist_ok=True)
    tmp = os.path.join(folder, key + '.glb.new')
    with open(tmp, 'wb') as f:
        f.write(data)
    os.replace(tmp, os.path.join(folder, key + '.glb'))
    return e


def _one_person(romfs, models, cls, reader):
    import importlib
    import bdsp_measure as bm
    import bdsp_stages as st
    bu = importlib.import_module(reader) if isinstance(reader, str) else reader
    return make_person(romfs, models, cls, bu, bm.own_height, st.measured_fields)


def make_people(romfs, out, bu, log=print):
    """Every class's person into <out>/models, and their entries merged into slice-models.json. A person that cannot be made is listed and the others go on
    (the game draws that class's Let's Go stand-in). Returns {key: why} of the failures."""
    import bdsp_stages as st
    import model_records
    models = os.path.join(out, 'models')
    path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else []
    entries, failed = [], {}
    for cls in CLASSES:
        try:
            of = st.stamp_of(list(cls))
            stood = st.kept(models, cls[1], of)
            if stood:
                entries.append(stood['entry'])
                continue
            # (the reader by its name: a person short of memory is made again in a process of its own, which imports it; a test's stand-in stays here)
            reader = bu.__name__ if sys.modules.get(getattr(bu, '__name__', None)) is bu and bu is not None else bu
            entries.append(model_records.alone('Brilliant Diamond person %s' % cls[1], _one_person, romfs, models, cls, reader))
            st.keep(models, cls[1], of, dict(entry=entries[-1]))
            log('bdsp: person %s made' % cls[1])
        except MemoryError:
            raise      # BUG-aa84dea0: twice short of memory ends the stage, named
        except Exception as ex:      # one person is listed, never fatal
            failed[cls[1]] = '%s: %s' % (type(ex).__name__, ex)
            log('bdsp: person %s failed: %s' % (cls[1], failed[cls[1]]))
    os.makedirs(models, exist_ok=True)
    with open(path + '.tmp', 'w', encoding='utf-8') as f:
        f.write(st.dumps(st.merge_manifest(manifest, entries)))
    os.replace(path + '.tmp', path)
    return failed
