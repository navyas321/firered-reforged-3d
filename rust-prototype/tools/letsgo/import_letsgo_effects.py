"""Let's Go's move effects (bin/battle/waza) -> assets/letsgo_effects/ : what the game can take from Let's Go's own files for the
moves that have a Let's Go timeline (design 0.11.0 "a look for every move", ML-10, ML-11, ML-14).

usage: python import_letsgo_effects.py <Let's Go RomFS root> <out dir> [--report]
Writes into <out dir> (Setup's group `letsgo_effects`, assets/letsgo_effects):
  effects.json         the manifest: per move number, its timeline's parts (first and last frame, each particle file with its
                       start frame and place records, each effect model with its animation and frames, the hit part, the
                       counts of records skipped), per particle file its emitters' picture slots with their sheet layout,
                       per type the pictures its material uses, the pictures and models with their files
  pictures/<name>.png  the pictures (BNTX inside the .ptcl) the shipped moves' emitters name, each once, as the emitters show them:
                       a one-cell slot that draws its picture twice across or down (its repeat, by its wrap: lg_particle.py)
                       has the picture as drawn, <name>-<form>.png (`form_of`, `shown`)
  models/<name>.glb    the effect models those moves' timelines name, with their animation, by the existing model path
Only what the shipped moves' rows name is made (tools/letsgo/effects-moves.json lists the moves the game ships): nothing of the
997 MB of particle files is copied whole, and a file of the game is only read, never copied. Without Let's Go this stage is not
run and the game does not need its files. Not taken (ML-4): emitter behaviour, the cameras' curves (only which camera a timeline names, and when), Let's Go's sounds, any record of a
timeline not proved by its text (lg_timeline.py).

--report prints what the design asks to know (counts, the attach-number table, the frame-rate finding, the type materials).
"""
import collections
import hashlib
import json
import math
import mmap
import os
import re
import shutil
import struct
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stopped
import lg_particle
import lg_timeline
import goes_on
import model_records
import par

WAZA = os.path.join('bin', 'battle', 'waza')
MANIFEST_VERSION = 2   # 2: each part also lists the cameras its timeline names (O4)
TYPE_PICTURES = 4          # how many pictures a type's material names at most
TYPE_MIN_MOVES = 2         # a picture counts for a type only when at least this many of the type's moves use it
# Let's Go's own effects of the status conditions, each a sequence with a particle file, both named es00N: asleep, poisoned, burned,
# frozen, paralysed, confused, infatuated. No file of a curse or a nightmare was found.
STATUS_SEQUENCES = tuple('es%03d' % n for n in range(1, 8))
# Let's Go's own effects of a stat's change, one each for every stat: es008 a rise, es009 a fall (read and made as a status's).
STAT_SEQUENCES = ('es008', 'es009')
# The ball's light (moves/events.py): the two sides' send-outs, the one of mid battle, the recall and the faint. And the engine's
# own effect of a level up, `ee002`.
EVENT_SEQUENCES = ('ee410', 'ee420', 'ee630', 'ee610', 'ee620', 'ee002')
# Let's Go's own effect of HP coming back: its sound, a green dome and sparkles (`ee016` holds the sound alone).
HEAL_SEQUENCES = ('es010',)


def shipped_moves():
    """{move number: Modern's type} of the moves the game ships (tools/make_effects_moves.py makes the file)."""
    with open(os.path.join(HERE, 'effects-moves.json'), encoding='utf-8') as f:
        return {int(k): v for k, v in json.load(f)['moves'].items()}


def read_timelines(romfs):
    """({move number: {part: summary}}, [{file, reason}]): every move timeline of the game ('main' is ewNNN.bseq, any other part
    its suffix) that can be read, and the ones that cannot with the reason (no unique walk to the end marker, an opcode whose
    length is not proved, a damaged file): such a timeline is skipped and listed, it never stops the import. Timelines that are
    no move's (ee*, es*, em*) are not opened here."""
    seq = os.path.join(romfs, WAZA, 'sequence')
    out = collections.defaultdict(dict)
    not_read = []
    for name in sorted(os.listdir(seq)):
        if not name.endswith('.bseq'):
            continue
        mv = lg_timeline.move_of(name[:-5])
        if mv is None:
            continue
        number, suffix = mv
        with open(os.path.join(seq, name), 'rb') as f:
            data = f.read()
        try:
            out[number][suffix or 'main'] = lg_timeline.summarize(data)
        except (lg_timeline.TimelineError, struct.error, IndexError) as e:
            not_read.append(dict(file=name, move=number, reason=f'{type(e).__name__}: {e}'))
            print('  timeline not read:', name, not_read[-1]['reason'])
    return dict(out), not_read


def read_status_timelines(romfs, not_read):
    return read_sequence_timelines(romfs, STATUS_SEQUENCES + STAT_SEQUENCES + HEAL_SEQUENCES, not_read)


def read_sequence_timelines(romfs, stems, not_read):
    """{sequence's name: {'main': summary}} of the statuses' own timelines that are there and read; one that does not read is added
    to `not_read` as a move's is."""
    out = {}
    for stem in stems:
        path = os.path.join(romfs, WAZA, 'sequence', stem + '.bseq')
        if not os.path.isfile(path):
            continue
        with open(path, 'rb') as f:
            data = f.read()
        try:
            out[stem] = {'main': lg_timeline.summarize(data)}
        except (lg_timeline.TimelineError, struct.error, IndexError) as e:
            not_read.append(dict(file=stem + '.bseq', move=None, reason=f'{type(e).__name__}: {e}'))
            print('  timeline not read:', stem + '.bseq', not_read[-1]['reason'])
    return out


def manifest_emitter(e, files):
    """An emitter of a particle file as the manifest holds it: its set and name, each picture slot with the made picture, and its
    fade by depth (`soft`, metres) where the file asks one."""
    return dict(set=e['set'], name=e['name'], **({'soft': e['soft']} if e.get('soft') else {}), **({'shifts': True} if e.get('shifts') else {}), slots=[dict(sl, file=files.get((sl['picture'], form_of(sl)))) for sl in e['slots']])


def read_particle(romfs, rel):
    """(the file's reading, an mmap of the file): the file is only read where it is walked, never copied whole."""
    f = open(os.path.join(romfs, WAZA, 'particle', rel), 'rb')
    m = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
    f.close()
    return lg_particle.read(m), m


def form_of(slot):
    """How a slot shows its picture (lg_particle.slot_of's `repeat` and `wrap`): '' as the picture is, else a letter across then a
    letter down, '1' for an axis drawn once and the wrap's first letter (m mirror, r repeat, c clamp) for one drawn twice. A sheet
    (more than one cell) keeps the picture as it is: how Let's Go repeats one cell of a sheet is not read; nor is an unknown wrap."""
    repeat, wrap = slot.get('repeat') or [1, 1], slot.get('wrap') or [None, None]
    if slot.get('cells', 1) != 1 or list(repeat) == [1, 1]:
        return ''
    letters = ''
    for n, w in zip(repeat, wrap):
        if n == 1:
            letters += '1'
        elif w is None:
            return ''
        else:
            letters += w[0]
    return letters


def shown(img, form):
    """The picture as a slot of `form` draws it, at the picture's own size. An axis drawn twice is the picture and then, by the
    wrap, its mirror image (m: a quarter of a round flash, light at its right and bottom edges, becomes the whole flash with its
    light in the middle), the picture again (r) or its last column or row drawn out (c); the result is brought back to the
    picture's width and height (each two pixels of a doubled axis averaged), so a slot's picture costs what it did."""
    from PIL import Image
    w, h = img.size
    if img.mode not in ('L', 'LA', 'RGB', 'RGBA'):
        img = img.convert('RGBA')
    for axis, letter in enumerate(form):
        if letter == '1':
            continue
        across = axis == 0
        if letter == 'm':
            more = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT if across else Image.Transpose.FLIP_TOP_BOTTOM)
        elif letter == 'r':
            more = img
        else:
            edge = img.crop((img.width - 1, 0, img.width, img.height) if across else (0, img.height - 1, img.width, img.height))
            more = edge.resize(img.size, Image.Resampling.NEAREST)
        both = Image.new(img.mode, (img.width * 2, img.height) if across else (img.width, img.height * 2))
        both.paste(img, (0, 0))
        both.paste(more, (img.width, 0) if across else (0, img.height))
        img = both
    return img.resize((w, h), Image.Resampling.BOX) if img.size != (w, h) else img


def export_pictures(m, r, wanted, out_dir, seen, saved, later=None):
    """Saves the pictures `wanted` ((name, form) pairs: `form_of`) of the BNTX of the particle file read as `r` (m its mmap) that
    were not saved before; returns {(name, form): file stem}. A picture is identified by its name and its header (size, format,
    byte count): one of the same name and header is saved once (the game's own files never differ for a name: 312 names, one
    content each); a different header under a name saved already gets the first eight hex digits of its content in its file name.
    A form other than '' is the picture as that form shows it (`shown`), saved once under the stem with '-<form>' added. Only the
    pictures to be saved are copied out of the file. `later` (a list): the decoding is left to `save_later`, which takes the list;
    the names are given here, in order, either way."""
    span = r['bntx']
    files = {}
    for name, form in sorted(wanted):
        info = r['pictures'].get(name)
        if info is None:
            continue
        key = (info['w'], info['h'], info['fmt'], info['size'])
        have = seen.setdefault(name, {})
        data = None
        if key not in have:
            data = bytes(m[span[0] + info['mip0']:span[0] + info['mip0'] + info['size']])
            have[key] = name if not have else f'{name}-{hashlib.sha1(data).hexdigest()[:8]}'
        stem = have[key] + (f'-{form}' if form else '')
        files[(name, form)] = stem
        if stem in saved:
            continue
        held = model_records.kept(os.path.dirname(out_dir), 'lg-picture-' + stem)
        if held:
            saved[stem] = held
            continue
        if data is None:
            data = bytes(m[span[0] + info['mip0']:span[0] + info['mip0'] + info['size']])
        job = (os.path.join(out_dir, stem + '.png'), form, dict(name=name, fmt=info['fmt'], w=info['w'], h=info['h'], block_h=info['block_h'], data=data))
        saved[stem] = dict(w=info['w'], h=info['h'])
        if later is None:
            _kept_picture(out_dir, stem, saved, job, model_records.alone('effect picture ' + stem, _picture, job))
        else:
            later.append((stem, job))
    return files


def _picture(job):
    """None when the picture of `job` (where, the form it is shown in, what the decoder takes) is saved, else why not."""
    import bntx  # the decoder needs texture2ddecoder and Pillow: only when pictures are made
    path, form, what = job
    try:
        img = bntx.to_image(what)
    except MemoryError:
        raise
    except Exception as e:  # a format the decoder lacks: the picture is listed as not made, never guessed
        return str(e)
    if form:
        img = shown(img, form)
    img.save(path, compress_level=3)
    return None


def _kept_picture(out_dir, stem, saved, job, why):
    if why is not None:
        saved[stem] = None
        print('  picture not made:', job[2]['name'], hex(job[2]['fmt']), why)
        return
    model_records.keep(os.path.dirname(out_dir), 'lg-picture-' + stem, saved[stem], [os.path.basename(out_dir) + '/' + stem + '.png'])


def save_later(out_dir, later, saved):
    """Decodes and saves the pictures `later` ([(stem, job)], export_pictures) side by side; what could not be made is said in
    their order."""
    whys = [None] * len(later)

    def took(i, _job, why):
        whys[i] = why
        if why is None:
            _kept_picture(out_dir, later[i][0], saved, later[i][1], None)
    par.run_ordered(_picture, [job for _stem, job in later], memory=True, gate='pictures', finished=took, again_alone=True,
                    again_name=lambda job: 'effect picture ' + os.path.basename(job[0])[:-len('.png')])
    for (stem, job), why in zip(later, whys):
        if why is not None:
            _kept_picture(out_dir, stem, saved, job, why)


def state_anims(names, stem, main):
    """The motion files of `names` a model has besides its own (`main`, a file name or none): those named after it. A move asks
    for one by its name (`model_state`)."""
    return sorted(n[:-len('.gfbanm')] for n in names if n.startswith(stem) and n.endswith('.gfbanm') and n != main)


def named_motions(clips):
    """The motions of a model's .glb a `model_state` can name: all, unless the one it holds is the model's own (`Play`)."""
    return [] if list(clips) == ['Play'] else list(clips)


def convert_model(romfs, model_rel, anim_rel, out_path):
    """One effect model (+ its animation) to .glb through the Pokemon/people path (char2glb.convert): a pack of the model and the
    pictures of its folder stands in for the .gfpak the path reads. Returns (the convert's info dict, the model's pictures that
    were not made: [{name, format}], the ones the model names whose format the decoder lacks, which the .glb then lacks)."""
    import bntx
    import gfbanm
    import gfbmdl
    import gfpak
    import char2glb
    from moves import lg_particles, model_program
    folder = os.path.join(romfs, WAZA, 'model', os.path.dirname(model_rel))
    parts = [(os.path.basename(model_rel), open(os.path.join(romfs, WAZA, 'model', model_rel), 'rb').read())]
    for f in sorted(os.listdir(folder)):
        if f.endswith('.bntx'):
            with open(os.path.join(folder, f), 'rb') as fh:
                parts.append((f, fh.read()))
    clips, main = {}, None
    if anim_rel:
        p = os.path.join(romfs, WAZA, 'model', re.sub(r'\.gfbanmcfg$', '.gfbanm', anim_rel))
        if os.path.exists(p):
            main = os.path.basename(p)
            with open(p, 'rb') as fh:
                clips['Play'] = gfbanm.load(fh.read())
    stem = os.path.splitext(os.path.basename(model_rel))[0]
    motions = os.path.join(romfs, WAZA, 'model', 'anm')
    for name in state_anims(os.listdir(motions) if os.path.isdir(motions) else [], stem, main):
        with open(os.path.join(motions, name + '.gfbanm'), 'rb') as fh:
            clips[name] = gfbanm.load(fh.read())
    read = gfbmdl.load(parts[0][1])
    named = set(read['textures'])
    # A part whose material's program the player can play keeps its mesh's colours and second coordinates, and nothing is baked.
    programs = {}
    if 'model_program' in lg_particles.ON:
        for m in read['materials']:
            got, _ = model_program.of_folder(folder, m, read['textures'])
            if got:
                programs[m['name']] = got['blend']
    gaps = []
    for _n, blob in parts[1:]:
        for t in bntx.textures(blob):
            if t['name'] in named and (t['fmt'] >> 8) not in bntx.FMTS:
                gaps.append(dict(name=t['name'], format=hex(t['fmt'])))
    gaps.sort(key=lambda g: g['name'])
    original = gfpak.read
    gfpak.read = lambda path: [(i, d) for i, (_n, d) in enumerate(parts)]
    try:
        with tempfile.TemporaryDirectory() as tex:
            return char2glb.convert(f'effects/{stem}.gfpak', out_path, texdir=os.path.join(tex, stem), clips=clips, ride=True, programs=programs, hand_down=True), gaps
    finally:
        gfpak.read = original


def _model(job):
    """(the motions, the pictures not made, None) of one effect model made by `job` (convert_model's arguments), or
    (None, None, why) where it does not read."""
    try:
        info, gaps = convert_model(*job)
    except MemoryError:
        raise
    except Exception as e:
        return None, None, '%s %s' % (type(e).__name__, e)
    return info.get('clips', ()), gaps, None


def make_models(romfs, out_dir, wanted):
    """({stem: its entry of the manifest}, {stem: why it was not made}) of the effect models `wanted` ({stem: the timeline's
    record of it}), made side by side; one a stopped run finished is taken as it is."""
    models, failed, jobs = {}, {}, []
    for stem, md in wanted.items():
        held = model_records.kept(out_dir, 'lg-' + stem)
        if held:
            models[stem] = held
        else:
            jobs.append((stem, md))

    def took(i, _job, result):
        stem, md = jobs[i]
        clips, gaps, why = result
        if why:
            failed[stem] = why
            return
        # `textures_not_made` lists the pictures the model names that the .glb lacks: a model with any is
        # incomplete (`complete` false) and the game must not draw it as if it were whole.
        models[stem] = dict(file=f'models/{stem}.glb', source=md['file'], animation=md['animation'],
                            complete=not gaps, textures_not_made=gaps)
        # The motions the .glb holds, in its order: a move's `model_state` names one.
        if named_motions(clips):
            models[stem]['clips'] = clips
        model_records.keep(out_dir, 'lg-' + stem, models[stem], [models[stem]['file']])
    par.run_ordered(_model, [(romfs, md['file'], md['animation'], os.path.join(out_dir, 'models', stem + '.glb')) for stem, md in jobs],
                    memory=True, gate='models', finished=took, again_alone=True, again_name=lambda job: 'effect model ' + os.path.basename(job[1]))
    return models, failed


def type_materials(move_pictures, types):
    """ML-10, by a written rule from the timelines' own file names: the pictures a type's material uses are the ones its moves'
    particle files use more than moves in general do. For a type T and a picture p: n_T(p) the moves of type T that use p, N_T the
    moves of type T that use any picture, n(p) and N the same over all moves; lift = (n_T / N_T) / (n / N). The pictures with
    n_T >= TYPE_MIN_MOVES and lift > 1, by lift (then n_T, then name), at most TYPE_PICTURES of them. A type with none has none
    listed (the game then uses its plain pictures)."""
    total = sum(1 for pics in move_pictures.values() if pics)
    uses = collections.Counter(p for pics in move_pictures.values() for p in pics)
    out = {}
    for t in sorted(set(types.values())):
        mine = [n for n, pics in move_pictures.items() if pics and types.get(n) == t]
        count = collections.Counter(p for n in mine for p in move_pictures[n])
        ranked = []
        for p, n_t in count.items():
            lift = (n_t / len(mine)) / (uses[p] / total)
            if n_t >= TYPE_MIN_MOVES and lift > 1:
                ranked.append((-lift, -n_t, p))
        out[t] = dict(moves=len(mine), pictures=[p for _l, _n, p in sorted(ranked)[:TYPE_PICTURES]])
    return out


def build(romfs, out_dir):
    started = time.time()
    shipped = shipped_moves()
    timelines, not_read = read_timelines(romfs)
    os.makedirs(os.path.join(out_dir, 'pictures'), exist_ok=True)
    os.makedirs(os.path.join(out_dir, 'models'), exist_ok=True)
    moves, statuses, particles, pictures, models = {}, {}, {}, {}, {}
    seen, saved, move_pictures, failed_models = {}, {}, {}, []
    skipped_total = collections.Counter()
    later = []      # the pictures to decode, after every one has its name
    wanted_moves = [(number, shipped[number], timelines[number]) for number in sorted(shipped) if timelines.get(number)]
    wanted_statuses = [(stem, None, parts) for stem, parts in read_status_timelines(romfs, not_read).items()]
    events = read_sequence_timelines(romfs, EVENT_SEQUENCES, not_read)
    wanted_statuses += [(stem, None, parts) for stem, parts in events.items()]
    wanted_models = {}
    for _number, _kind, parts in wanted_moves + wanted_statuses:
        for _part, s in sorted(parts.items()):
            for md in s['models']:
                wanted_models.setdefault(os.path.splitext(os.path.basename(md['file']))[0], md)
    made_models, not_made = make_models(romfs, out_dir, wanted_models)
    from moves import made
    for number, kind, parts in wanted_moves + wanted_statuses:
        entry = dict(type=kind, parts={}) if kind else dict(parts={})
        pics = set()
        for part, s in sorted(parts.items()):
            for p in s['particles']:
                if p['file'] not in particles:
                    r, m = read_particle(romfs, p['file'])
                    try:
                        wanted = {(sl['picture'], form_of(sl)) for e in r['emitters'] for sl in e['slots']}
                        files = export_pictures(m, r, wanted, os.path.join(out_dir, 'pictures'), seen, saved, later) if wanted and r['bntx'] else {}
                    finally:
                        m.close()
                    particles[p['file']] = dict(emitters=[manifest_emitter(e, files) for e in r['emitters']])
                for e in particles[p['file']]['emitters']:
                    pics.update(sl['picture'] for sl in e['slots'])
            for md in s['models']:
                stem = os.path.splitext(os.path.basename(md['file']))[0]
                if stem in made_models:
                    models.setdefault(stem, made_models[stem])
                elif stem not in failed_models and not made.points_only(stem):
                    failed_models.append(stem)
                    print('  model not made:', stem, not_made[stem])
            for k, v in s['skipped'].items():
                skipped_total[k] += v
            entry['parts'][part] = {k: s[k] for k in ('first', 'last', 'hit', 'particles', 'models', 'cameras', 'skipped')}
        if kind:
            move_pictures[number] = pics
            moves[str(number)] = entry
        else:
            statuses[number] = entry
    save_later(os.path.join(out_dir, 'pictures'), later, saved)
    for stem, info in saved.items():
        if info:
            pictures[stem] = dict(file=f'pictures/{stem}.png', **info)
    material = type_materials(move_pictures, {n: shipped[n] for n in move_pictures})
    manifest = dict(version=MANIFEST_VERSION, source='Let\'s Go bin/battle/waza (sequence, particle, model)', moves=moves,
                    statuses={n: s for n, s in statuses.items() if n not in events}, events={n: s for n, s in statuses.items() if n in events}, particles=particles, pictures=pictures, pictures_not_made=sorted(s for s, i in saved.items() if i is None),
                    models=models, models_not_made=sorted(failed_models),
                    timelines_not_read=not_read,
                    type_materials=material, skipped_records=dict(sorted(skipped_total.items())))
    with open(os.path.join(out_dir, 'effects.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump(manifest, f, separators=(',', ':'))
    return manifest, time.time() - started, timelines


def clear(out):
    """The pictures and models of an earlier run go before a build, but for a run that goes on from a stopped one (their records)."""
    if not goes_on.on():
        for stale in ('pictures', 'models'):
            shutil.rmtree(os.path.join(out, stale), ignore_errors=True)
    os.makedirs(out, exist_ok=True)


def folder_size(path):
    return sum(os.path.getsize(os.path.join(dp, f)) for dp, _d, fs in os.walk(path) for f in fs)


# ------------------------------------------------------------------------------------------------ the report (--report)
def attach_table(timelines):
    """Every (side, attach number) seen in a place record of a move timeline, with how often and the words of the file names of
    the particle files placed there."""
    rows = collections.defaultdict(lambda: dict(n=0, words=collections.Counter(), moves=set()))
    for number, parts in timelines.items():
        for s in parts.values():
            for p in s['particles']:
                words = {w for w in re.split(r'[_\d]+', lg_timeline.stem(p['file'])) if w and not re.fullmatch(r'ew|ee|es|em', w)}
                for pl in p['places']:
                    r = rows[(pl['side'], pl['attach'])]
                    r['n'] += 1
                    r['moves'].add(number)
                    r['words'].update(words)
    return {k: dict(places=v['n'], moves=len(v['moves']), words=sorted(v['words'].items(), key=lambda kv: (-kv[1], kv[0]))[:6]) for k, v in sorted(rows.items())}


def frame_rate_finding(romfs, timelines):
    """What the files themselves show of the timeline's frame rate: for every move timeline model with an animation, the
    length of its record on the timeline (frames) against the animation's own frame count and rate."""
    import gfbanm
    ratios, rates = [], collections.Counter()
    for parts in timelines.values():
        for s in parts.values():
            for md in s['models']:
                if not md['animation']:
                    continue
                p = os.path.join(romfs, WAZA, 'model', re.sub(r'\.gfbanmcfg$', '.gfbanm', md['animation']))
                if not os.path.exists(p):
                    continue
                with open(p, 'rb') as f:
                    a = gfbanm.load(f.read())
                rates[a['fps']] += 1
                if md['end'] > md['start'] and a['frames'] > 0:
                    ratios.append((md['end'] - md['start']) / a['frames'])
    ratios.sort()
    return dict(animation_rates=dict(rates), models=len(ratios), median_record_over_animation=ratios[len(ratios) // 2] if ratios else None)


def report(romfs, out_dir):
    manifest, seconds, timelines = build(romfs, out_dir)
    shipped = shipped_moves()
    print('timelines not read:', manifest['timelines_not_read'])
    print('models incomplete (a picture not made):', sorted(k for k, v in manifest['models'].items() if not v['complete']))
    with_tl = [n for n in shipped if n in timelines]
    with_pic = [n for n in with_tl if any(sl['picture'] for part in manifest['moves'][str(n)]['parts'].values() for p in part['particles'] for e in manifest['particles'][p['file']]['emitters'] for sl in e['slots'])]
    with_model = [n for n in with_tl if any(part['models'] for part in manifest['moves'][str(n)]['parts'].values())]
    with_glb = [n for n in with_tl if any(os.path.splitext(os.path.basename(m['file']))[0] in manifest['models'] for part in manifest['moves'][str(n)]['parts'].values() for m in part['models'])]
    print(f'moves shipped {len(shipped)}; with a Let\'s Go timeline {len(with_tl)}; with at least one picture {len(with_pic)}; '
          f'with an effect model named {len(with_model)} (made as .glb: {len(with_glb)}); with a hit part {sum(1 for n in with_tl if any(p["hit"] for p in manifest["moves"][str(n)]["parts"].values()))}')
    print(f'pictures {len(manifest["pictures"])} (not made, format not decoded: {manifest["pictures_not_made"]}), models {len(manifest["models"])} (not made: {manifest["models_not_made"]})')
    print('records skipped (opcode: count):', manifest['skipped_records'])
    print('records skipped in all:', sum(manifest['skipped_records'].values()))
    print(f'seconds {seconds:.1f}; output {folder_size(out_dir) / 1e6:.1f} MB (manifest {os.path.getsize(os.path.join(out_dir, "effects.json")) / 1e3:.0f} KB)')
    print('attach table (side, attach): places, moves, file-name words')
    for k, v in attach_table(timelines).items():
        print(' ', k, v['places'], v['moves'], v['words'])
    print('frame rate:', frame_rate_finding(romfs, timelines))
    print('type materials:')
    for t, v in manifest['type_materials'].items():
        print(' ', t, v['moves'], v['pictures'])


# The kinds FireRed's 388 cries have none for: (National number, the cry's number as the game asks it, src/sound.rs cry_id).
ADDED_CRIES = ((808, 388), (809, 389))


def added_cries(banks, decode, out_dir):
    """Writes cries/cry-<number>.wav from Let's Go's own voice of each added kind; returns the numbers written."""
    written = []
    for dex, number in ADDED_CRIES:
        wid = banks.voice('Play_PV%04d_00' % dex)
        data = None if wid is None else banks.wave(wid)
        os.makedirs(os.path.join(out_dir, 'cries'), exist_ok=True)
        if data is not None and decode(data, os.path.join(out_dir, 'cries', 'cry-%d.wav' % number)):
            written.append(number)
    stopped.left_out('letsgo_effects cries', [number for _dex, number in ADDED_CRIES], written)
    return written


if __name__ == '__main__':
    args = [a for a in sys.argv[1:] if a != '--report']
    if len(args) != 2:
        raise SystemExit(__doc__)
    romfs, out = args
    if not os.path.isdir(os.path.join(romfs, WAZA)):
        raise SystemExit(f'{romfs} has no {WAZA}: not a Let\'s Go RomFS root')
    clear(out)
    if '--report' in sys.argv:
        report(romfs, out)
    else:
        manifest, seconds, _ = build(romfs, out)
        # The in-game trade's scene (recipe 2, D-567): bin/demo's sd9130_trade into assets/letsgo_effects/trade. A Let's Go file without it leaves the
        # moves as they are made and the game plays the plain scene.
        shutil.rmtree(os.path.join(out, 'trade'), ignore_errors=True)
        # A file without the scene is the plain scene; a scene that is there and fails stops the stage (the exception ends the run non-zero), so
        # Setup does not record the recipe and tries again.
        import import_letsgo_trade
        trade = import_letsgo_trade.build_if_present(romfs, os.path.join(out, 'trade'))
        if trade is None:
            print("letsgo_effects trade scene: not in this Let's Go file, the plain scene is played")
        else:
            print(f'letsgo_effects trade scene: {len(trade["models"])} models, {len(trade["cameras"])} cameras')
        from moves import made
        banks = os.path.join(romfs, *made.LG_BANKS.split('/'))
        sounds = made.wwise.of_game(banks, "Let's Go's")
        done = made.make(os.path.join(romfs, WAZA), out, manifest, sounds=sounds, sounds_in=banks, workers=None)
        print(f'letsgo_effects cries of the added kinds: {len(added_cries(*sounds, out)) if sounds else 0}')
        print(f'letsgo_effects moves played as the game made them: {len(done)}')
        print(f'letsgo_effects: {len(manifest["moves"])} moves, {len(manifest["pictures"])} pictures, {len(manifest["models"])} models; '
              f'{folder_size(out) / 1e6:.1f} MB; {seconds:.0f} s')
