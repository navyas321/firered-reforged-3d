"""What Setup makes for a move that is played as its own game made it: <letsgo_effects>/made/<number>.json (a two-turn move of Let's Go has <number>_charge.json beside it, its first turn) =
{format, move: the read move (FORM.md), files: {particle file: [emitter record with its picture]}}. The game reads it
(src/made_move.rs); a move without the file keeps our look."""
import contextlib
import copy
import hashlib
import io
import json
import multiprocessing
import math
import os
import pathlib
import re
import shutil
import time

import lg_particle
import par

from . import bd, events, lg, lg_particles, points, wwise

MOVES = (26, 53)            # the test moves (D-1522) that Let's Go has; the rest follow once these three read well
FORMAT = 1
SHARED = ('effect_common', 'fxparticle')      # Brilliant Diamond's bundles of pictures many moves wear
BD_MOVES = (172,)           # FLAME WHEEL, the third test move: Brilliant Diamond alone has it
SAME = (2, 3, 4, 5)         # a picture sampled as it is stored
# The moves neither real game plays (D-1871): each is written as the made file of the like Let's Go move named here, its look and its
# sounds together. SPIDER WEB from STRING SHOT, RETURN from BODY SLAM, MAGNITUDE from DIG's strike and so on.
BORROWED_MOVES = {169: 81, 185: 98, 193: 137, 216: 34, 218: 37, 222: 91, 228: 44, 265: 21, 274: 118, 287: 156, 289: 102,
                  290: 33, 293: 144, 300: 28, 301: 8, 302: 42, 316: 43, 318: 16, 320: 47, 324: 60, 327: 136, 346: 55}
LG_BANKS = 'bin/sound/NX64/wwise/bank'                              # where each game's sound banks and loose waves lie
BD_BANKS = 'Data/StreamingAssets/Audio/GeneratedSoundBanks/Switch'
SEQUENCES = 'Data/StreamingAssets/AssetAssistant/Battle/btlv/waza/sequence'  # Brilliant Diamond's moves, one file each


def shaper(slots):
    """The picture that gives a particle its shape where the first gives none: a first picture that repeats both ways is a sheet
    that tiles (a cloud's grain), and the second, clamped and of one cell, is laid over it (how the two meet is a reading)."""
    if len(slots) < 2 or slots[0].get('wrap') != ['repeat', 'repeat']:
        return None
    second = slots[1]
    one = (second.get('across') or 1, second.get('down') or 1) == (1, 1)
    return second['file'] if second.get('slot') == 1 and second.get('file') and second.get('wrap') == ['clamp', 'clamp'] and one else None


def doubled(s):
    """(across, down) of a slot's exported picture: 2 where it holds both copies the file draws (its name ends with its form)."""
    if not re.search(r'-[1mrc]{2}$', s.get('file') or ''):
        return [1, 1]
    return list(s.get('repeat') or [1, 1])


def wraps_of(s):
    """A slot's wraps on its exported picture: a doubled axis holds its mirror image already, so there mirrored repeats."""
    return ['repeat' if n == 2 and w == 'mirror' else w for n, w in zip(doubled(s), s['wrap'])]


def stretch(slide, slots):
    """Each picture of `slide` as often as its slot draws it; a doubled export takes the file's times as they stand."""
    for k, s in zip(slide, slots):
        if doubled(s) == [1, 1]:
            k[0] *= s.get('repeat', [1, 1])[0]
            k[1] *= s.get('repeat', [1, 1])[1]


def wear(e, slots):
    """A mesh that slides, whose first picture tiles, or whose pictures say a start or a chance of their own, wears its second
    picture over the first, each as it lies: the second goes into the emitter's `picture` with both wraps, and a slot drawn twice
    across or down lies twice as often. A picture's start goes into where it is read and its chance is kept (BUG-5e1a7ba6: the
    STAT RISE glow's start was dropped and lit its whole cone)."""
    picture = e['picture']
    middle = e.pop('middle', None)
    places = e.get('places') or []
    own = any(p.get(k) for p in places[:2] for k in ('at', 'chance')) or any(half_round(p) or start_angle(p) for p in places[:2])
    if 'mesh' not in e or not (e.get('slide') or picture.get('tiles') or own):
        return
    two = [s for s in slots[:2] if s.get('file')]
    if len(two) == 2:
        picture['second'] = {'file': 'pictures/%s.png' % two[1]['file'], 'across': two[1].get('across') or 1,
                             'down': two[1].get('down') or 1, 'frames': two[1].get('frames') or 1}
        picture.pop('mask', None)
    if all(s.get('wrap') and None not in s['wrap'] for s in two):
        picture['wrap'] = [wraps_of(s) for s in two]
    slide = [list(k) for k in e.get('slide') or [[1.0, 1.0, 0.0, 0.0]] * 2]
    stretch(slide, two)
    if slide != [[1.0, 1.0, 0.0, 0.0]] * 2:
        e['slide'] = slide
    laid(e, slide, two, places, middle)
    turn_places(e, [start_angle(places[i]) if i < len(places) else 0.0 for i in range(len(two))], len(slots) > len(two))


def start_angle(place):
    """The angle (radians) a picture's place (`places_of`) is turned by at its start, where `laid` does not say it as a half
    turn: 0 for none. A turn's speed and chance are not laid."""
    turn = place.get('turn') or ()
    return turn[1] if len(turn) == 3 and not half_round(place) else 0.0


def turn_places(e, angles, third):
    """The mesh's places turned about the picture's middle for each picture that says a start angle, as its vertex program turns
    them ahead of its times and slide (BUG-5e1a7cb9): u' = u cos a + v sin a, v' = v cos a - u sin a, from the middle. A mesh has
    two sets of places (`uv`, and `uv2` that `second_places` names the pictures of); a further picture reads `uv` as it is. Where
    the turns want a third set, none is turned."""
    if not any(angles):
        return
    mesh, second = e['mesh'], e.get('second_places') or []
    read = ['uv2' if i in second and 'uv2' in mesh else 'uv' for i in range(len(angles))]
    wanted = [(read[i], angles[i]) for i in range(len(angles))]
    sets = ([('uv', 0.0)] if third else []) + wanted
    distinct = list(dict.fromkeys(sets))
    if len(distinct) > 2:
        return

    def made_set(source, a):
        c, s = math.cos(a), math.sin(a)
        return [[round((u - 0.5) * c + (v - 0.5) * s + 0.5, 4) + 0.0, round((v - 0.5) * c - (u - 0.5) * s + 0.5, 4) + 0.0]
                for u, v in mesh[source]]

    # The mesh's own places stay first where a picture reads them unturned.
    distinct.sort(key=lambda key: key != ('uv', 0.0))
    turned = [made_set(*key) for key in distinct]
    e['mesh'] = {**mesh, 'uv': turned[0]}
    e['mesh'].pop('uv2', None)
    if len(turned) > 1:
        e['mesh']['uv2'] = turned[1]
    e['second_places'] = [i for i, key in enumerate(wanted) if distinct.index(key) == 1]
    if not e['second_places']:
        del e['second_places']


def half_round(place):
    """Whether a picture's place (`places_of`) turns it half round at its start and no more (no speed, no chance)."""
    turn = place.get('turn') or ()
    return len(turn) == 3 and turn[0] == 0 and turn[2] == 0 and abs(abs(turn[1]) - math.pi) < 0.01


def laid(e, slide, two, places, middle):
    """Where each of a mesh's two pictures (`two`, their slots) begins and how far by chance: `places` and `middle` in the same
    order as they are, `slide` their times and slides."""
    # About the middle: the reading starts half of what the times add before the corner, in the exported picture's own measure.
    at, chance = [[0.0, 0.0], [0.0, 0.0]], [[0.0, 0.0], [0.0, 0.0]]
    for i, (k, s) in enumerate(zip(slide, two)):
        copies = doubled(s)
        about = bool(middle) and i < len(middle) and middle[i]
        # (a sheet's too: the player takes its times and slide of the whole picture, and adds the cell)
        if about and (copies != [1, 1] or list(s.get('repeat') or [1, 1]) == [1, 1]):
            at[i] = [(1 - k[n]) / (2 * copies[n]) for n in range(2)]
        place = places[i] if i < len(places) else {}
        # the programs read `uv x times - (start + chance + slide x age)`
        at[i] = [round(at[i][n] - place.get('at', (0, 0))[n] / copies[n], 4) + 0.0 for n in range(2)]
        chance[i] = [round(place.get('chance', (0, 0))[n] / copies[n], 4) + 0.0 for n in range(2)]
        # The program turns the place about the picture's middle first, then lays it (BUG-5e1a7cb9, GLARE's rings): half round
        # is 1 - u, 1 - v, which is the times taken back from the start. Other angles are not laid.
        if half_round(place):
            at[i] = [round(at[i][n] + k[n], 4) + 0.0 for n in range(2)]
            k[0], k[1] = -k[0], -k[1]
            e['slide'] = slide
    if at != [[0.0, 0.0], [0.0, 0.0]]:
        e['slide_at'] = at
    if chance != [[0.0, 0.0], [0.0, 0.0]]:
        e['slide_chance'] = chance


def tables(data, r):
    """{emitter's number: the frame table of its first picture} where that table is not the sheet's cells one after another; a
    picture of another particle file has its table in this one's emitter (read with a stand-in for that file's picture)."""
    import lg_particle
    ids = {i for e in r['emitters'] for _k, i in e.get('unnamed', ())}
    if ids:
        r = lg_particle.read(data, {i: ('lent%d' % i, {'w': 1024, 'h': 128}) for i in ids})
    out = {}
    for n, e in enumerate(r['emitters']):
        slots = sorted(e.get('slots') or (), key=lambda s: s.get('slot', 0))[:2]
        found = {k: slot['table'] for k, slot in enumerate(slots) if 'table' in slot}
        if found:
            out[n] = found
    return out


def stepped(e, found):
    """`in_step` for the emitter's picture and, where its mesh wears a second apart, for that one by its own table (`tables`:
    {0 or 1: table})."""
    if 0 in found:
        in_step(e, found[0])
    if 1 in found and (e.get('picture') or {}).get('second'):
        in_step({'picture': e['picture']['second']}, found[1])


def worn_slots(data, r):
    """{emitter's number: {slot: how its sheet runs when worn}} (`lg_particle.worn_words`) of the particle file `data`, read as `r`;
    a picture of another file has its words in this one's emitter (as `tables`)."""
    import lg_particle
    ids = {i for e in r['emitters'] for _k, i in e.get('unnamed', ())}
    if ids:
        r = lg_particle.read(data, {i: ('lent%d' % i, {'w': 1024, 'h': 128}) for i in ids})
    return {n: {s['slot']: s['worn'] for s in e.get('slots') or () if 'worn' in s} for n, e in enumerate(r['emitters'])}


def worn_says(e, words):
    """A worn second sheet plays by its own words, as `rests` writes the first's (BUG-5e1a7c59, D-2360 A: WRAP's bands stood on
    the mask's one cell). `words` {slot: words}; a shifted card's second is its map, slot 0's (`shifted`)."""
    second = (e.get('picture') or {}).get('second')
    said = words.get(0 if 'shift' in e else 1)
    if not second or not said or (second.get('across') or 1) * (second.get('down') or 1) == 1:
        return
    for key in ('play', 'first', 'among', 'every', 'first_random', 'frames_at', 'fps'):
        second.pop(key, None)
    play, n, *chance = said
    if play == 'table':
        cells = second['across'] * second['down']
        keys, start = [], 0
        for end in range(1, len(n) + 1):
            if end == len(n) or n[end] != n[start]:
                at = round((n[start] + 0.5) / cells, 4)
                keys += [[round(start / len(n), 4), at], [round(end / len(n) - 0.001, 4), at]]
                start = end
        second['frames_at'] = keys
        return
    second['play'] = play
    if play in ('held', 'random'):
        second['first' if play == 'held' else 'among'] = n
    else:
        second['every'] = n
        if chance and chance[0]:
            second['first_random'] = [0.0, 1.0]


def in_step(e, table):
    """The emitter's sheet shows its cells as the file's table orders them over a particle's life (`frames_at`: a place in the
    sheet from 0 to 1 by the share of the life gone); the game would otherwise count one cell a step and start over."""
    picture = e.get('picture')
    cells = picture and (picture.get('across') or 1) * (picture.get('down') or 1)
    if not picture or cells != max(table) + 1 or picture.get('frames') != len(table) or any(k in picture for k in ('frames_at', 'play', 'fps')):
        return
    keys, start = [], 0
    for end in range(1, len(table) + 1):
        if end == len(table) or table[end] != table[start]:
            at = (table[start] + 0.5) / cells
            keys += [[round(start / len(table), 4), round(at, 4)], [round(end / len(table) - 0.001, 4), round(at, 4)]]
            start = end
    picture['frames_at'] = keys


def merge(move, records, manifest):
    """`records` {file name: emitter records}, `manifest` effects.json's `particles` (by path under the particle folder)."""
    by_name = {rel.replace('\\', '/').rsplit('/', 1)[-1]: entry['emitters'] for rel, entry in manifest.items()}
    files = {}
    for name, emitters in records.items():
        told = by_name.get(name, [])
        out = []
        for i, e in enumerate(emitters):
            e = dict(e)
            named = i < len(told) and told[i]['name'] == e['name']
            if named and told[i].get('soft'):      # the game fades this card by the scene behind it
                e['soft'] = told[i]['soft']
            slots = told[i]['slots'] if named else []
            first = next((s for s in slots if s.get('file')), None)
            seen = next((s for s in slots if s.get('slot') == 1 and s.get('file')), None) if 'shift' in e else None
            if 'shift' in e and not (first and seen and first is not seen):
                del e['shift'], e['bend_over']      # one picture alone: drawn as before
            if first and 'shift' in e:
                shifted(e, seen, first, slots, told[i].get('unnamed', ()))
            elif first and 'bend' in e:
                bent(e, first, slots)
            elif first:
                # the manifest holds a picture's stem
                e['picture'] = {'file': 'pictures/%s.png' % first['file'], 'across': first.get('across') or 1, 'down': first.get('down') or 1,
                                'frames': first.get('frames') or 1}
                # A sheet the slot draws more than once along an axis may hold that many fewer cells there (`open_cards`).
                (rx, ry), (across, down) = first.get('repeat') or (1, 1), (e['picture']['across'], e['picture']['down'])
                if (rx, ry) != (1, 1) and first.get('cells', 1) > 1 and e['picture']['frames'] == 1 and not across % rx and not down % ry:
                    e['picture']['drawn'] = [across // rx, down // ry]
                # A sheet that repeats both ways is a grain: what shapes a mesh that wears it is in its further pictures.
                if first.get('wrap') == ['repeat', 'repeat'] and sum(1 for s in slots if s.get('file')) > 1:
                    e['picture']['tiles'] = True
                mask = shaper(slots)
                if mask:
                    e['picture']['mask'] = mask
                wear(e, slots)
                if 'said' in e:      # every picture by its slot, for `lay` to join as the block says
                    e['pictures'] = {s['slot']: {'file': 'pictures/%s.png' % s['file'], 'across': s.get('across') or 1, 'down': s.get('down') or 1,
                                                 **({'wrap': wraps_of(s)} if s.get('wrap') and None not in s['wrap'] else {})}
                                     for s in slots if s.get('file') and s['slot'] in (1, 2)}
                # Further pictures that may be the card's shape (`lay` takes one where the first picture shows at its border).
                others = [s['file'] for s in slots[1:] if s.get('file') and s.get('wrap') == ['clamp', 'clamp']
                          and (s.get('across') or 1, s.get('down') or 1) == (1, 1)]
                if others and not mask and 'mesh' not in e and 'trail' not in e:
                    e['picture']['shapes'] = others
            e.pop('middle', None)    # a mesh drawn any other way is laid from its corner, as before
            rests(e, slots)
            out.append(e)
        files[name] = out
    return {'format': FORMAT, 'move': move, 'files': files}


def rests(e, slots):
    """A sheet that plays no table shows the cell its file says (`lg_particle.rest_cell`), never any of them (BUG-5e1a7c42:
    the punches' flying fist showed its bare outline as often as not)."""
    picture = e.get('picture')
    if not picture:
        return
    slot = next((s for s in slots if s.get('file') and 'pictures/%s.png' % s['file'] == picture['file']), {})
    if picture.get('frames') != 1:      # a table: how it runs (`lg_particle.table_play`)
        if 'anim' in slot:
            play, every, *chance = slot['anim']
            picture['play'], picture['every'] = play, every
            if chance and chance[0]:
                picture['first_random'] = [0.0, 1.0]
    elif 'rest' in slot:
        play, cell = slot['rest']
        picture['play'] = play
        picture['first' if play == 'held' else 'among'] = cell


def bent(e, first, slots):
    """The pictures of an emitter that bends what is behind it: the first is its map, the second its mask (worn as `second`), each
    laid as its slot says; no rule that makes a picture to paint touches them."""
    named = lambda s: {'file': 'pictures/%s.png' % s['file'], 'across': s.get('across') or 1, 'down': s.get('down') or 1, 'frames': s.get('frames') or 1}
    e['picture'] = named(first)
    mask = next((s for s in slots if s.get('slot') == 1), None)
    if mask and not mask.get('file'):
        e['unread'] = sorted({*e.get('unread', ()), 'distortion mask'})
    two = [first] + ([mask] if mask and mask.get('file') else [])
    if len(two) == 2:
        e['picture']['second'] = named(mask)
    if 'said' in e:     # the further pictures, joined by the block's words (`bend_join`)
        e['pictures'] = {s['slot']: named(s) for s in slots if s.get('file') and s.get('slot') in (1, 2)}
    if all(s.get('wrap') and None not in s['wrap'] for s in two):
        e['picture']['wrap'] = [wraps_of(s) for s in two]
    slide = [list(k) for k in e.get('slide') or [[1.0, 1.0, 0.0, 0.0]] * 2]
    stretch(slide, two)
    if slide != [[1.0, 1.0, 0.0, 0.0]] * 2:
        e['slide'] = slide


def shifted(e, seen, map_, slots=(), unnamed=()):
    """The pictures of an emitter whose first picture only shifts where the second is read: the second is the card's picture, the
    first is worn as `second` (its map), and the lies and wraps change places with them. A third picture (a mask) is worn as `third`,
    joined by its words and laid by its own numbers (`mask`); one that is there and cannot be read leaves the card to the open
    check (`unmasked`)."""
    named = lambda s: {'file': 'pictures/%s.png' % s['file'], 'across': s.get('across') or 1, 'down': s.get('down') or 1, 'frames': s.get('frames') or 1}
    e['picture'] = named(seen)
    e['picture']['second'] = named(map_)
    if e.get('second_places'):      # its program numbers its own slots, and the card's two pictures have just changed places
        e['second_places'] = sorted(1 - k for k in e['second_places'])
    if all(s.get('wrap') and None not in s['wrap'] for s in (seen, map_)):
        e['picture']['wrap'] = [wraps_of(seen), wraps_of(map_)]
    slide = [list(k) for k in e.get('slide') or [[1.0, 1.0, 0.0, 0.0]] * 2][::-1]
    stretch(slide, (seen, map_))
    e['slide'] = slide
    if 'mesh' in e:
        # (a picture's start, chance and middle go with it as the two change places: BUG-5e1a7bfe, D-2360 B)
        turned = lambda pair, none: [*pair, none, none][:2][::-1]
        laid(e, slide, (seen, map_), turned(e.get('places') or [], {}), turned(e.get('middle') or [], False))
    third = next((s for s in slots if s.get('slot') == 2), None)
    if third is None and not any(k == 2 for k, _id in unnamed):
        return
    words, place = e.get('said') or {}, dict((e.get('places') or [{}, {}, {}])[2])
    joins = [words.get(word, 0) for word in ('_AlphaTexture2BlendType', '_ColorTexture2BlendType')]
    moves = any(key in place for key in ('slide', 'at', 'chance'))
    whole = (third or {}).get('cells', 1) == 1
    repeat = (third or {}).get('repeat') or [1, 1]
    if (not third or not third.get('file') or 'wrap' not in e['picture'] or not third.get('wrap') or None in third['wrap']
            or (third.get('across') or 1, third.get('down') or 1) != (1, 1) or max(joins) > 2 or (list(repeat) != [1, 1] and not whole and moves)):
        e['unmasked'] = True
        return
    worn = named(third)
    for key, blend in zip(('join', 'colour_join'), joins):
        if blend:
            worn[key] = ('add', 'subtract')[blend - 1]
    e['picture']['third'] = worn
    # (a picture drawn twice is exported doubled, as `_apart_one` takes it)
    e['picture']['wrap'].append(['repeat' if whole and n == 2 and w == 'mirror' else w for n, w in zip(repeat, third['wrap'])])
    if place:
        e['mask'] = place


def models_of(move, held):
    """{name a `model` step gives: the model's .glb} for the move's models that are whole; `held` is effects.json's `models`
    (by stem), made from the game's model and the pictures beside it. One that lacks a picture is left out."""
    out = {}
    for step in move['steps']:
        if step['do'] != 'model':
            continue
        model = held.get(step['file'].rsplit('/', 1)[-1].rsplit('.', 1)[0])
        if model and model['complete']:
            out[step['file']] = model['file']
    return out


def borrowed(own, again, export):
    """{(emitter's number, name): the picture} for the emitters of a particle file whose first picture lies in another file.
    `own` is lg_particle.read of the file, `again` the same with those pictures named; `export(slot)` saves the slot's picture
    and gives its stem, or None."""
    out = {}
    for i, (e, told) in enumerate(zip(own['emitters'], again['emitters'])):
        away = {k for k, _id in e.get('unnamed', ())}
        first = told['slots'][0] if told['slots'] else None
        if not first or first['slot'] not in away:
            continue
        stem = export(first)
        if stem:
            out[(i, told['name'])] = {'file': 'pictures/%s.png' % stem, 'across': first.get('across') or 1,
                                      'down': first.get('down') or 1, 'frames': first.get('frames') or 1}
    return out


def borrowed_further(own, again, export):
    """{(emitter's number, name): [its second and third slots whose pictures lie in another file, each with its file's stem]}:
    what gives a card its shape may be one of these (`shaper`, `wear`). `own`, `again` and `export` as for `borrowed`."""
    out = {}
    for i, (e, told) in enumerate(zip(own['emitters'], again['emitters'])):
        away = {k for k, _id in e.get('unnamed', ()) if k}
        for slot in told['slots']:
            stem = export(slot) if slot['slot'] in away else None
            if stem:
                out.setdefault((i, told['name']), []).append(dict(slot, file=stem))
    return out


def with_further(particles, further):
    """Setup's list of particle files with the slots of `further` {file name: `borrowed_further`} put among each emitter's own, in
    their places; the list given is left as it was."""
    out = dict(particles)
    for rel, entry in particles.items():
        extra = further.get(rel.replace('\\', '/').rsplit('/', 1)[-1])
        if not extra:
            continue
        emitters = list(entry['emitters'])
        for (i, name), slots in extra.items():
            if i < len(emitters) and emitters[i]['name'] == name:
                emitters[i] = dict(emitters[i], slots=sorted(list(emitters[i]['slots']) + slots, key=lambda s: s['slot']))
        out[rel] = dict(entry, emitters=emitters)
    return out


def with_lent(particles, lent):
    """Setup's list with the first slot of `lent` {file name: {(emitter's number, name): the slot}} put on each of those emitters
    that the list names no slot for: a picture another file holds lies by its own wrap like any other."""
    own = {}
    for rel, entry in particles.items():
        name = rel.replace('\\', '/').rsplit('/', 1)[-1]
        for (i, emitter), slot in lent.get(name, {}).items():
            if i < len(entry['emitters']) and not entry['emitters'][i].get('slots'):
                own.setdefault(name, {})[(i, emitter)] = [slot]
    return with_further(particles, own)


def holders(folder, ids, elsewhere=None):
    """{picture id: the particle file under `folder` (the first by its path) whose table names it}; what none of them names is
    looked for under `elsewhere` in the same way."""
    if elsewhere:
        found = holders(folder, ids)
        missing = set(ids) - set(found)
        if missing:
            found.update(holders(elsewhere, missing))
        return found
    found = {}
    for root, folders, files in os.walk(folder):
        folders.sort()
        for name in sorted(files):
            if not name.endswith('.ptcl'):
                continue
            path = os.path.join(root, name)
            with open(path, 'rb') as f:
                data = f.read()
            table = next((s for s in lg_particle.flatten(lg_particle.walk(data, 0x40)) if s['tag'] == 'GTNT'), None)
            if table:
                for i, picture in lg_particle.texture_names(data, table).items():
                    if i in ids and i not in found:
                        found[i] = (path, picture)
            if len(found) == len(ids):
                return found
    return found


def own_unnamed(missing, named, pictures):
    """{id: name} for the one picture id of `missing` that no particle file's table names, where the file that asks for it holds
    just one picture its own table does not name (`named`), of the `pictures` it holds; else nothing, never a guess."""
    spare = [name for name in pictures if name not in named]
    return {next(iter(missing)): spare[0]} if len(missing) == 1 and len(spare) == 1 else {}


def give_borrowed(waza, data, out_dir, infos, folder=None, further=None, first=None):
    """`borrowed` for the particle file of bytes `data`, its pictures saved under `out_dir`/pictures; what `lay` needs of
    them is added to `infos` {picture name: its row}. `folder`: where the other files lie, else the moves' own."""
    import import_letsgo_effects as effects
    own = lg_particle.read(data)
    ids = {i for e in own['emitters'] for _k, i in e.get('unnamed', ())}
    if not ids:
        return {}
    held, rows = {}, {}
    # A move's picture that lies with a scene's effects (HYPER BEAM's mask: with Bill's scene).
    scenes = None if folder else os.path.normpath(os.path.join(waza, '..', '..', 'demo', 'res', 'effect'))
    found = holders(folder or os.path.join(waza, 'particle'), ids, scenes)
    table = next((t for t in lg_particle.flatten(lg_particle.walk(data, 0x40)) if t['tag'] == 'GTNT'), None) if ids - set(found) else None
    if table and own['bntx']:
        for i, picture in own_unnamed(ids - set(found), list(lg_particle.texture_names(data, table).values()), own['pictures']).items():
            held[picture] = (data, own)
            rows[i] = (picture, own['pictures'][picture])
    for i, (path, picture) in found.items():
        with open(path, 'rb') as f:
            other = f.read()
        reading = lg_particle.read(other)
        if picture in reading['pictures'] and reading['bntx']:
            held[picture] = (other, reading)
            rows[i] = (picture, reading['pictures'][picture])

    def export(slot):
        other, reading = held[slot['picture']]
        form = effects.form_of(slot)
        os.makedirs(os.path.join(out_dir, 'pictures'), exist_ok=True)
        files = effects.export_pictures(other, reading, {(slot['picture'], form)}, os.path.join(out_dir, 'pictures'), {}, {})
        stem = files.get((slot['picture'], form))
        if not stem or not os.path.exists(os.path.join(out_dir, 'pictures', stem + '.png')):
            return None
        infos[slot['picture']] = reading['pictures'][slot['picture']]
        return stem

    again = lg_particle.read(data, rows)
    if further is not None:
        further.update(borrowed_further(own, again, export))
    out = borrowed(own, again, export)
    if first is not None:       # the lent first pictures' own slots, for `with_lent`
        for (i, name), picture in out.items():
            first[(i, name)] = dict(again['emitters'][i]['slots'][0], file=picture['file'])
    return out


def take_lent(files, lent, lies, further, records):
    """Puts each lent first picture (`give_borrowed`) on its emitter, and wears it as one of the file's own is worn (`wear`): on a mesh
    that slides it lies by its slot's wrap, without which the game draws its edge out over the whole mesh. `lies` the lent slots,
    `further` the emitters' other lent slots, `records` the emitters as read, whose own slide is taken again."""
    for file, pictures in lent.items():
        for (i, name), picture in pictures.items():
            emitters = files.get(file, [])
            if i >= len(emitters) or emitters[i]['name'] != name:
                continue
            e = emitters[i]
            e['picture'] = dict(picture)
            if 'mesh' not in e:
                continue
            slide = records.get(file, [])[i].get('slide')
            if slide:
                e['slide'] = [list(k) for k in slide]
            wear(e, [lies[file][(i, name)]] + list(further.get(file, {}).get((i, name), ())))


def materials_of(waza, source):
    """The materials of the effect model `source`, a path under the game's battle effects' `model` folder."""
    import gfbmdl
    with open(os.path.join(waza, 'model', source), 'rb') as f:
        model = gfbmdl.load(f.read())
    for m in model['materials']:
        m['textures'] = model['textures']            # a map names its picture by its place in this list
    return model['materials']


def highlight_tables(m):
    """(the highlight table's picture name, the shade table's or None) of an effect material drawn with a highlight table, else None."""
    maps = {slot: i for slot, i, *_ in m.get('maps', ())}
    switches = m.get('switches', {})
    if not (m.get('shader') or '').startswith('Fx') or 'HighLightTableTex' not in maps or switches.get('HighLightTableEnable') is False:
        return None
    shade = 'LightTableTex' in maps and switches.get('LightTableEnable') is not False
    return m['textures'][maps['HighLightTableTex']], m['textures'][maps['LightTableTex']] if shade else None


def gloss_picture(m):
    """The picture's name of a material's gloss (`SpecularEnable`, `SpecularTexture`), else None."""
    at = next((i for slot, i, *_ in m.get('maps', ()) if slot == 'SpecularTexture'), None)
    return m['textures'][at] if m.get('switches', {}).get('SpecularEnable') and at is not None else None


def table_picture(waza, source, name, out_dir):
    """The table picture `name` beside the effect model `source`, written under `out_dir`/pictures as its values are stored; its
    path there, or None where the model's folder holds no such picture that reads."""
    import struct
    import bntx
    path = os.path.join(waza, 'model', os.path.dirname(source), name + '.bntx')
    out = os.path.join('pictures', 'lit_%s.png' % name)
    try:
        with open(path, 'rb') as f:
            found = list(bntx.textures(f.read()))
        picture = next((t for t in found if t['name'] == name), found[0])
        os.makedirs(os.path.join(out_dir, 'pictures'), exist_ok=True)
        bntx.written(picture).convert('RGBA').save(os.path.join(out_dir, out))
    except (OSError, ValueError, AssertionError, IndexError, struct.error):
        return None
    return out.replace(os.sep, '/')


def shade_table_alone(m):
    """The shade table's picture name of an effect material that switches one on with no highlight table beside it and a shadow
    colour that darkens, else None."""
    maps = {slot: i for slot, i, *_ in m.get('maps', ())}
    switches = m.get('switches', {})
    if not (m.get('shader') or '').startswith('Fx') or 'LightTableTex' not in maps or switches.get('LightTableEnable') is False:
        return None
    if 'HighLightTableTex' in maps and switches.get('HighLightTableEnable') is not False:
        return None
    if min(m.get('colors', {}).get('Shadow_Color', (1, 1, 1))[:3]) >= 0.99:
        return None
    return m['textures'][maps['LightTableTex']]


def stored_format(waza, source, name):
    """The format word of the picture `name` beside the effect model `source`; 0 where it does not read."""
    import struct
    import bntx
    try:
        with open(os.path.join(waza, 'model', os.path.dirname(source), name + '.bntx'), 'rb') as f:
            found = list(bntx.textures(f.read()))
        return next((t for t in found if t['name'] == name), found[0])['fmt']
    except (OSError, ValueError, AssertionError, IndexError, struct.error):
        return 0


def program_of(waza, source, material, out_dir, picture=None, stored=stored_format):
    """The program of a part of `material` of the effect model `source` (`model_program.program_of`, its pictures written beside the
    move as their values are stored, each with how it wraps), or None: it has none that reads, or a picture of it does not."""
    from moves import model_program as mp
    got, handles = mp.of_folder(os.path.join(waza, 'model', os.path.dirname(source)), material, material['textures'])
    if not got:
        return None
    files = [(picture or table_picture)(waza, source, name, out_dir) for name in got['pictures']]
    if not all(files):
        return None
    wraps = material.get('wraps', {})
    # (a picture stored as screen values is read by the program as light: the format word's low byte 6, the game's own)
    screen = [at for at, name in enumerate(got['pictures']) if stored(waza, source, name) & 0xff == 6]
    if screen:
        got['screen'] = screen
    got['pictures'], got['wraps'] = files, [list(wraps.get(sampler, (0, 0))) for sampler in (handles or [])[:len(files)]]
    return got


def look_of(materials, table=lambda name: None, program=lambda material: None):
    """{material name: how it is drawn} for the materials of an effect model (gfbmdl.load's `materials`) that are drawn unshaded or
    by their own tables. A white shadow colour: nothing darkens them, and `FresnelColor` times `FresnelStrengthCol` lights their edge
    (`rim`, `power`; that the edge is one minus the facing of the surface to the eye, to `FresnelPowerCol`, is read from the values'
    names; `inner` is the material that says `Def0_OneMin1_FreCol` 1, lit towards the middle instead). A highlight table
    (`HighLightTableTex`, whose picture `table(name)` writes): `lit` says the shade and the highlight as the game's program reads
    them, and the edge's strength stands apart (`rim_gain`) so that the player holds it under one as the program does."""
    import char2glb
    out = {}
    for m in materials:
        # A stripe down the middle: the picture is half white at 0.22 and 0.78 of its width, as 0.83 to the fourth is a half.
        facing = None
        if char2glb.by_facing(m):
            one, two = m['colors'].get('ConstantColor01', (1, 1, 1)), m['colors']['ConstantColor02']
            facing = {'rim': [round(a - b, 4) for a, b in zip(one[:3], two[:3])], 'power': 4.0, 'inner': True}
        tables = highlight_tables(m)
        shading = shade_table_alone(m)
        lit = None
        if shading:
            # A shade table and no highlight table: the same shade, and a black glint.
            file = table(shading)
            if file:
                lit = {'shade': [round(c, 4) for c in m['colors']['Shadow_Color'][:3]], 'shade_range': round(m['values'].get('ShadowRange', 1.0), 4),
                       'glint': [0.0, 0.0, 0.0], 'glint_range': 1.0, 'glint_table': file, 'shade_table': file}
        if tables:
            glint, shade = tables
            files = table(glint), table(shade) if shade else None
            if files[0] and (files[1] or not shade):
                colour = lambda name, none: [round(c, 4) for c in m['colors'].get(name, none)[:3]]
                lit = {'shade': colour('Shadow_Color', (0, 0, 0)), 'shade_range': round(m['values'].get('ShadowRange', 1.0), 4),
                       'glint': colour('HighLight_Color', (1, 1, 1)), 'glint_range': round(m['values'].get('HighLightRange', 1.0), 4),
                       'glint_table': files[0]}
                if shade:
                    lit['shade_table'] = files[1]
                gloss = gloss_picture(m)
                if gloss and table(gloss):
                    lit['gloss'], lit['gloss_power'] = table(gloss), round(m['values'].get('SpecularPhongPow', 1.0), 4)
                if m['switches'].get('Last_ConstantColor_Enable'):
                    lit['last'] = colour('LastConstantColor', (0, 0, 0))
        if facing:
            out[m['name']] = dict(facing, lit=lit) if lit else facing
            continue
        if not lit and (not (m.get('shader') or '').startswith('Fx') or min(m['colors'].get('Shadow_Color', (1, 1, 1))[:3]) < 0.99):
            continue
        look = {'rim': [0.0, 0.0, 0.0], 'power': 1.0}
        colour = m['colors'].get('FresnelColor')
        if m['switches'].get('FresnelEnable') and colour:
            strength = m['values'].get('FresnelStrengthCol', 1.0)
            look = {'rim': [round(c * (1 if lit else strength), 4) for c in colour[:3]], 'power': float(m['values'].get('FresnelPowerCol', 1.0))}
            if lit:
                look['rim_gain'] = strength
            if m['values'].get('Def0_OneMin1_FreCol') == 1:
                look['inner'] = True
        if lit:
            look['lit'] = lit
        out[m['name']] = look
    if 'model_program' in lg_particles.ON:
        for m in materials:
            own = program(m)
            if own:
                out.setdefault(m['name'], {'rim': [0.0, 0.0, 0.0], 'power': 1.0})['program'] = own
    return out


def animation_of(waza, animation):
    """The material tracks of an effect model's own animation (`material_anim.decode`), named by its `.gfbanmcfg`; None where the
    model has none or its animation moves no material."""
    import material_anim
    if not animation:
        return None
    path = os.path.join(waza, 'model', animation[:-len('cfg')] if animation.endswith('cfg') else animation)
    if not os.path.exists(path):
        return None
    with open(path, 'rb') as f:
        try:
            return material_anim.decode(f.read())
        except material_anim.MaterialAnimError:
            return None


def looks_of(models, held, materials, animation=lambda name: None, table=lambda source, name: None, program=lambda source, material: None):
    """{a model's .glb: look_of its materials} for the models of `models` (models_of's) that have any; `materials(source)` reads
    the materials of the game's model `held` (effects.json's `models`) names as that one's source."""
    out = {}
    for name, file in models.items():
        model = held[name.rsplit('/', 1)[-1].rsplit('.', 1)[0]]
        read = materials(model['source'])
        look = look_of(read, lambda name: table(model['source'], name), lambda m: program(model['source'], m))
        moving = animation(model.get('animation')) if look else None
        for m in read:
            if m['name'] not in look:
                continue
            if m.get('switches', {}).get('DepthTest') is False:
                look[m['name']]['through'] = True
            tracks = (moving or {}).get('materials', {}).get(m['name'], {})
            if 'program' in look[m['name']]:
                # Its own numbers that the animation moves, by their place among them.
                moved = {str(at): [[round(f / moving['fps'], 3), round(v, 4)] for f, v in tracks[value]['keys']]
                         for at, value in enumerate(m.get('values', {})) if at < 64 and value in tracks and not isinstance(tracks[value]['keys'][0][1], list)}
                if moved:
                    look[m['name']]['program'] = dict(look[m['name']]['program'], tracks=moved)
                # And its colours, by their place among the first eight (`model_program.program_of` keeps as many).
                coloured = {str(at): [[round(f / moving['fps'], 3), *[round(v, 4) for v in value[:3]]] for f, value in tracks[name]['keys']]
                            for at, name in enumerate(list(m.get('colors', {}))[:8]) if name in tracks and isinstance(tracks[name]['keys'][0][1], list)}
                if coloured:
                    look[m['name']]['program'] = dict(look[m['name']]['program'], colour_tracks=coloured)
            track = tracks.get('Alpha_Multiply')
            if track:
                look[m['name']]['alpha'] = [[round(f / moving['fps'], 3), round(v, 4)] for f, v in track['keys']]
        if look:
            out[file] = look
    return out


def states_of(models, held):
    """{name a `model` step gives: the motions its .glb holds, in its order} for the models of `models` that hold more than one."""
    clips = {m['file']: m['clips'] for m in held.values() if m.get('clips')}
    return {name: clips[file] for name, file in models.items() if file in clips}


def has_state(step, steps, states):
    """Whether a `model_state` step names a motion its model holds."""
    model = next((m for m in steps if m['do'] == 'model' and m.get('handle') == step.get('handle')), None)
    return step['do'] == 'model_state' and bool(model) and step.get('state') in (states or {}).get(model['file'], ())


def animated_of(models, held):
    """The .glb files of `models` (models_of's) that carry an animation of their own."""
    moving = {m['file'] for m in held.values() if m.get('animation')}
    return sorted(set(models.values()) & moving)


def mapped(img, channels):
    """The picture as the game samples it: each of red, green, blue and alpha from where the picture's header says (0 nothing,
    1 full, 2 to 5 the stored red, green, blue, alpha)."""
    from PIL import Image
    stored = img.convert('RGBA').split()
    return Image.merge('RGBA', [Image.new('L', img.size, 255 * c) if c < 2 else stored[c - 2] for c in channels])


def _at(keys, t, channel):
    """A colour table's channel at `t` of the life, as the game reads its keys [t, r, g, b]: straight lines between them, the first
    key's value ahead of it and the last one's after it; a missing table is white."""
    if not keys:
        return 1.0
    for a, b in zip(keys, keys[1:]):
        if a[0] <= t <= b[0]:
            return a[channel] + (b[channel] - a[channel]) * ((t - a[0]) / (b[0] - a[0]) if b[0] > a[0] else 0.0)
    return keys[0][channel] if t < keys[0][0] else keys[-1][channel]


_SAID = set()       # the pictures Setup's log has said it of


def two_colours(e):
    """Whether a Let's Go emitter mixes its two colours by its picture: it has a picture, no word of its own, and a second
    colour that differs from the first somewhere in its life (a reading: moves/FORM.md, `combine`)."""
    if not e.get('picture') or e.get('combine') or e.get('mix') or not e.get('colour_2'):
        return False
    return any(abs(_at(e.get('colour'), k / 10, c) - _at(e['colour_2'], k / 10, c)) > 0.02 for k in range(11) for c in (1, 2, 3))


def wear_read(e, further):
    """A third picture the emitter's program reads none of (`lg_particles.as_program`) is not worn, nor joined on."""
    if not e.pop('no_third', False):
        return
    further.pop(2, None)
    picture = e.get('picture') or {}
    if picture.pop('third', None) and len(picture.get('wrap') or ()) == 3:
        del picture['wrap'][2]


def lay(files, infos, out_dir):
    """The pictures of `files` that the game samples other than as stored (one channel as colour and alpha, two as colour and
    alpha) get their own copy under made/pictures; `infos` {particle file: {texture: {map, fmt}}}."""
    for name, emitters in files.items():
        for e in emitters:
            wear_read(e, e.get('pictures') or {})
            if not e.get('picture'):
                e.pop('lit', None)
                continue
            words, further = e.pop('said', None), e.pop('pictures', {})
            squared = e.pop('squared', False)
            slots = e.pop('squared_slots', ())
            rgb = e.pop('colour_squared', ())
            if 'shift' in e:
                sampled(e['picture'], infos.get(name, {}), out_dir)
                sampled(e['picture']['second'], infos.get(name, {}), out_dir)
                e['picture']['second']['linear'] = True
                third = e['picture'].get('third')
                if third:
                    sampled(third, infos.get(name, {}), out_dir)
                    _shaped(third, words or {}, 2, infos.get(name, {}), out_dir)
                # What its program takes times itself, slot by slot: the shifted picture (DARK PULSE's haze) is slot 1, the
                # card's picture by now (`shifted`), and its map, slot 0, is the card's second.
                for k, worn in ((1, e['picture']), (0, e['picture']['second']), (2, third)):
                    whole = k in slots or squared and k == 0
                    if worn and (whole or k in rgb):
                        _squared(worn, out_dir, colour_only=not whole)
                continue
            if 'bend' in e:
                # A map and a mask: nothing of theirs is shaped or painted.
                e.pop('combine', None)
                if words and two_colours(e):
                    e['combine'] = 'mix'
                for one in (e['picture'], e['picture'].get('second')):
                    if one:
                        sampled(one, infos.get(name, {}), out_dir)
                        one['linear'] = True
                if words:
                    bend_join(e, words, further, infos.get(name, {}), out_dir)
                continue
            apart = {k: v for k, v in (words or {}).items() if 'BlendType' not in k}
            if apart == (words or {}):
                draw_picture(name, e, words, further, infos.get(name, {}), out_dir, squared, slots, rgb)
                continue
            # A card the joined pictures would leave with a straight edge (D-1713), where its own picture alone would not: the join
            # is held within that picture.
            alone = copy.deepcopy(e)
            draw_picture(name, e, words, further, infos.get(name, {}), out_dir, squared, slots, rgb)
            if card(e) and shows_at_border(name, e, out_dir):
                draw_picture(name, alone, apart, further, infos.get(name, {}), out_dir, squared, slots, rgb)
                if not shows_at_border(name, alone, out_dir):
                    held_within(e, alone, out_dir)


def held_within(e, alone, out_dir):
    """The joined picture of `e` with its alpha held to twice that of `alone` (the same card without the join): the further picture
    breaks the edge, and nothing shows where the first picture is clear."""
    from PIL import Image, ImageChops
    with Image.open(os.path.join(out_dir, e['picture']['file'])) as img:
        joined = img.convert('RGBA')
    with Image.open(os.path.join(out_dir, alone['picture']['file'])) as img:
        first = img.convert('RGBA').getchannel('A').resize(joined.size)
    joined.putalpha(ImageChops.darker(joined.getchannel('A'), ImageChops.add(first, first)))
    rel = 'made/pictures/%s-held.png' % e['picture']['file'].rsplit('/', 1)[-1][:-len('.png')]
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    joined.save(os.path.join(out_dir, rel))
    e['picture']['file'] = rel


def bend_join(e, words, further, infos, out_dir):
    """A distortion emitter is a plain one with picture 0 taken out: the scene stands where its colour was and 1 where its alpha
    was. Pictures 1 and 2 join that 1 by their alpha words (cut to 1 only at the end) into the mask's alpha, the mask keeps picture
    1's colour (the two colours are mixed over the scene by it), and where the shift is masked their alphas' product is `scale`. A
    map whose alpha channel says whole (2) does not scale the shift by its alpha."""
    from PIL import Image
    from . import bd_particles
    picture = e['picture']
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)

    def held(one, k):
        with Image.open(os.path.join(out_dir, one['file'])) as img:
            image = img.convert('RGBA')
        info = infos.get(one['file'].rsplit('/', 1)[-1][:-len('.png')])
        if info and info['map'] != SAME and one['file'].startswith('pictures/'):
            image = mapped(image, info['map'])
        return bd_particles.picture_of(image, words, k)[1].convert('RGBA')

    def saved(image, stem):
        rel = 'made/pictures/%s.png' % stem
        image.save(os.path.join(out_dir, rel))
        return {'file': rel, 'across': 1, 'down': 1, 'frames': 1, 'linear': True}

    stem = lambda one: one['file'].rsplit('/', 1)[-1][:-len('.png')]
    if int(words.get('_AlphaTexture0Channel', 0)) == 2:
        with Image.open(os.path.join(out_dir, picture['file'])) as img:
            whole = img.convert('RGBA')
        whole.putalpha(255)
        picture['file'] = saved(whole, stem(picture) + '-whole')['file']
    if not further or not any('BlendType' in word for word in words):
        return
    ones = [(k, further[k], held(further[k], k)) for k in (1, 2) if k in further]
    size = ones[0][2].size
    alphas = [[v / 255 for v in image.getchannel('A').resize(size).getdata()] for _k, _one, image in ones]
    joined, product = [1.0] * len(alphas[0]), [1.0] * len(alphas[0])
    for (k, _one, _image), alpha in zip(ones, alphas):
        blend = min(words.get('_AlphaTexture%dBlendType' % k, 0), 2)
        joined = [(a * b, a + b, a - b)[blend] for a, b in zip(joined, alpha)]
        product = [a * b for a, b in zip(product, alpha)]

    def grey(values):
        out = Image.new('L', size)
        out.putdata([round(min(1.0, max(0.0, v)) * 255) for v in values])
        return out

    told = ' '.join('%s:%d' % (stem(one), words.get('_AlphaTexture%dBlendType' % k, 0)) for k, one, _image in ones)
    name = stem(ones[0][1]) + '-bend' + hashlib.md5((told + str(sorted(words.items()))).encode()).hexdigest()[:8]
    mask = Image.merge('RGBA', (*ones[0][2].convert('RGB').split(), grey(joined))) if ones[0][0] == 1 else \
        Image.merge('RGBA', (*[grey(joined)] * 3, grey(joined)))
    picture['second'] = {**(picture.get('second') or {}), 'file': saved(mask, name)['file'], 'linear': True}
    if e.get('bend_masked'):
        picture['scale'] = saved(Image.merge('RGBA', (*[grey(product)] * 3, grey(product))), name + '-scale')


def _squared(picture, out_dir, colour_only=False):
    """The picture `picture` with every channel times itself (`colour_only`: its alpha left as it is), in its own copy under
    made/pictures."""
    from PIL import Image
    stem = picture['file'].rsplit('/', 1)[-1][:-len('.png')]
    rel = 'made/pictures/%s-squared%s.png' % (stem, '-rgb' if colour_only else '')
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    with Image.open(os.path.join(out_dir, picture['file'])) as img:
        channels = img.convert('RGBA').split()
    table = [round(v * v / 255) for v in range(256)]
    Image.merge('RGBA', [c if colour_only and i == 3 else c.point(table) for i, c in enumerate(channels)]).save(os.path.join(out_dir, rel))
    picture.update(file=rel, linear=True)


def draw_picture(name, e, words, further, infos, out_dir, squared=False, slots=(), rgb=()):
    """The picture of one emitter `e` of the particle file `name`, as its block's `words` say (`lay`)."""
    picture = e['picture']
    if two_colours(e):      # a record with no word of its own
        e['combine'] = 'mix'
    mixed = e.get('combine') in ('mix', 'add')
    mask = picture.pop('mask', None)
    shapes = picture.pop('shapes', ())
    for one in (picture, picture.get('second')):
        if one:
            sampled(one, infos, out_dir, mixed)
    if squared or 0 in slots:      # its program takes the picture times itself (lg_program.squares, squared_slots)
        _squared(picture, out_dir)
    elif 0 in rgb:
        _squared(picture, out_dir, colour_only=True)
    if words:
        if any('BlendType' in k for k in words):      # the file says how its pictures join: none is picked for it
            mask, shapes = None, ()
        bake(e, words, further, infos, out_dir, squared, slots, rgb)
    if mask:
        shape(picture, mask, infos.get(mask.split('-')[0]), out_dir)
    elif shapes and shows_at_border(name, e, out_dir):
        for later in shapes:
            info = infos.get(later.split('-')[0])
            if not shows_at_border(name, {**e, 'picture': {'file': 'pictures/%s.png' % later}}, out_dir, info):
                shape(picture, later, info, out_dir)
                break


def light_table(one):
    """A picture the game's lighting reads, by its name (`fxpt_cmn_lt...`, `..._lta`): not one to lay on the surface (a reading)."""
    stem = one['file'].rsplit('/', 1)[-1]
    return stem.startswith('fxpt_cmn_lt') or stem.split('-')[0].split('.')[0].endswith('_lta')


def is_ramp(one):
    """A shared ramp the light is read across (`fxpt_cmn_lt...`); any other highlight table is the mesh's own, laid on its skin."""
    return one['file'].rsplit('/', 1)[-1].startswith('fxpt_cmn_lt')


def bd_light(tables, lit, out_dir):
    """`light_picture` of Brilliant Diamond's two tables (`bd_particles.tables_of`), an unbound one white."""
    from PIL import Image
    ones = []
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    for i, one in enumerate(tables):
        name = one['name'] if one else 'white'
        if i == 1 and one and one['image'].size == (4, 4):      # `light_third`: its middle row, as a ramp
            one, name = dict(one, image=one['image'].crop((0, 2, 4, 3)).resize((256, 1))), name + '_row'
        rel = 'made/pictures/bd-lt_%d_%s.png' % (i, name)
        (one['image'] if one else Image.new('RGBA', (256, 1), (255, 255, 255, 255))).save(os.path.join(out_dir, rel))
        # (the second's name says whether it is a shared ramp: a bound one is added as it is)
        ones.append({'file': rel, 'wrap': [one['wrap'] if one else 'clamp']})
    second = dict(ones[1], file=ones[1]['file'])
    return light_picture(ones[0], second, lit, out_dir, added_as_ramp=True)


def shine_picture(own, strength, out_dir):
    """A mesh's own highlight picture as grey, its red times `strength`: added where the mesh's places say."""
    from PIL import Image
    with Image.open(os.path.join(out_dir, own['file'])) as img:
        red = img.convert('RGBA').getchannel('R').point([min(round(v * strength), 255) for v in range(256)])
    stem = own['file'].rsplit('/', 1)[-1][:-len('.png')]
    rel = 'made/pictures/%s-shine%d.png' % (stem, round(strength * 100))
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    Image.merge('RGB', (red, red, red)).save(os.path.join(out_dir, rel))
    return dict(file=rel, across=1, down=1, frames=1, linear=True)


def light_picture(first, second, lit, out_dir, added_as_ramp=False):
    """One 256 x 1 picture of a mesh's light tables, read across by how the face stands to the light: red, how much of the first
    colour (the first table, read `lit[0]` further on); green, what is added (the second table times `lit[1]`)."""
    from PIL import Image

    def row(one, channel='R'):
        with Image.open(os.path.join(out_dir, one['file'])) as img:
            held = img.convert('RGBA').getchannel(channel).resize((256, img.size[1]))
        return [held.getpixel((x, 0)) for x in range(256)]

    shift, strength = lit
    # Past its end the first table is read as its slot wraps it (the program adds the shift and samples): mirrored or repeated,
    # else held at the end.
    wrap = (first.get('wrap') or ['clamp'])[0]
    at = lambda i: 510 - i if i > 255 and wrap == 'mirror' else i - 256 if i > 255 and wrap == 'repeat' else min(i, 255)
    mix = row(first)
    added = row(second) if second and (added_as_ramp or is_ramp(second)) else [0] * 256
    # A ramp with colour of its own (its green or blue lit and not its red's twin) is three mixes, read channel by channel
    # (BUG-5e1a7c35): those, and what is added in alpha. One of red alone is a number.
    others = [row(first, c) for c in 'GB']
    coloured = any(max(other) > 8 and max(abs(a - b) for a, b in zip(mix, other)) > 8 for other in others)
    places = [at(round(x + shift * 255)) for x in range(256)]
    adds = [min(round(added[x] * strength), 255) for x in range(256)]
    out = Image.new('RGBA' if coloured else 'RGB', (256, 1))
    out.putdata([(mix[p], others[0][p], others[1][p], add) if coloured else (mix[p], add, 0) for p, add in zip(places, adds)])
    told = '%s %s %g %g' % (first['file'], second and second['file'], shift, strength) + ('' if wrap == 'clamp' else ' ' + wrap)
    told += ' coloured' if coloured else ''
    rel = 'made/pictures/light-%s.png' % hashlib.md5(told.encode()).hexdigest()[:8]
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    out.save(os.path.join(out_dir, rel))
    return dict(file=rel, across=1, down=1, frames=1, linear=True, **({'coloured': True} if coloured else {}))


def bake(e, words, further, infos, out_dir, squared=False, slots=(), rgb=()):
    """The emitter's picture by its block's words, as Brilliant Diamond's: each picture's channels (`bd_particles.picture_of`), the further
    ones joined to the first (`combined`). A mesh whose pictures slide apart cannot be joined: it is marked (`lacks`)."""
    from PIL import Image
    from . import bd_particles

    def held(one, k):
        stem = one['file'].rsplit('/', 1)[-1][:-len('.png')]
        info = infos.get(stem.split('-')[0])
        with Image.open(os.path.join(out_dir, one['file'])) as img:
            image = mapped(img, info['map']) if info and info['map'] != SAME and one['file'].startswith('pictures/') else img.convert('RGBA')
        if k and k in rgb:      # a further picture whose colour the program squares (the first is squared before this)
            table = [round(v * v / 255) for v in range(256)]
            image = Image.merge('RGBA', [c if i == 3 else c.point(table) for i, c in enumerate(image.split())])
        return (stem, *bd_particles.picture_of(image, words, k))

    picture = e['picture']
    lit, ramp = e.pop('lit', None), further.get(1)
    if lit and 'mesh' in e and ramp and light_table(ramp):
        e['light'] = light_picture(ramp, further.get(2), lit, out_dir)
        own = further.get(2)
        if own and light_table(own) and not is_ramp(own):
            e['shine'] = shine_picture(own, lit[1], out_dir)
    stem, ends, image = held(picture, 0)
    layers, told = [], []
    sliding = 'mesh' in e and 'second' in picture
    for k in (1, 2):
        one, blends = further.get(k), (words.get('_ColorTexture%dBlendType' % k, 0), words.get('_AlphaTexture%dBlendType' % k, 0))
        if not one or 'mesh' in e and light_table(one) or not any('BlendType' in name for name in words):
            continue
        if sliding:     # the player joins the two it wears, by their words, and a third after them (where its wraps are read)
            worn = picture['second']
            if k == 2:
                if not one.get('wrap') or len(picture.get('wrap') or ()) != 2 or max(blends) > 2:
                    continue
                # (a sheet of cells plays them over the particle's life: SWORDS DANCE's tongues are eight crowns)
                worn = picture['third'] = {'file': one['file'], 'across': one['across'], 'down': one['down'], 'frames': one['across'] * one['down']}
                picture['wrap'] = picture['wrap'] + [one['wrap']]
            else:
                if 1 in slots or 1 in rgb:      # its program takes this picture times itself, ahead of the picture's own word
                    _squared(worn, out_dir, colour_only=1 not in slots)
                _shaped(worn, words, 1, infos, out_dir)      # (JUMP KICK's crown: its second picture's alpha counts as one)
            for key, blend in (('colour_join', blends[0]), ('join', blends[1])):
                if blend:
                    worn[key] = ('add', 'subtract')[min(blend, 2) - 1]
            if worn.get('colour_join') == 'add' and e.get('combine') == 'add':
                worn['colour_join'] = 'sum'      # its program adds the pictures' colours with no clip, then times the particle's
            if k == 2:
                sampled(worn, infos, out_dir)
                if 2 in slots or 2 in rgb:
                    _squared(worn, out_dir, colour_only=2 not in slots)
                _shaped(worn, words, 2, infos, out_dir)
                continue
            continue
        other, more, layer = held(one, k)
        # once on each card: a card shows one cell of the first sheet, so the further picture lies as many times as that sheet has cells
        times = (picture.get('across', 1) / one['across'], picture.get('down', 1) / one['down'])
        layers.append((layer, times, *(min(b, 2) for b in blends)))
        told.append('%s%s:%d%d' % (other, more, *blends) + ('@%g,%g' % times if times != (1, 1) else ''))
    if not ends and not layers:
        return
    if layers:
        # An added card whose program adds its second colour after the pictures: what the last picture takes away is not held at
        # nothing there, it comes off that colour and off what is behind (PSYCHIC's ring: deep blue and magenta).
        signed = e.get('blend') == 'add' and e.get('combine') == 'add' and layers[-1][2] == 2
        image = bd_particles.combined(image, layers, signed)
        if signed:
            e['signed'] = True
            told.append('signed')
        ends += '-x' + hashlib.md5(' '.join(told).encode()).hexdigest()[:8]
    rel = 'made/pictures/%s%s.png' % (stem, ends)
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    image.save(os.path.join(out_dir, rel))
    picture['file'] = rel


def sampled(one, infos, out_dir, mixed=False):
    """The picture `one` as the game samples it: its own copy under made/pictures where that is not as stored, and where two
    colours are mixed by it and its values are not sRGB ones (a copy, not a mark: the game loads a file once, with its first
    asker's setting, and other emitters wear the shared one)."""
    from PIL import Image
    stem = one['file'].rsplit('/', 1)[-1][:-len('.png')]
    info = infos.get(stem.split('-')[0])      # a stem is the texture's name, then '-' and what was done to it
    data = mixed and info and info['map'] == SAME and info['fmt'] & 0xff != 6
    if mixed and info and info['map'] == SAME and stem not in _SAID:
        _SAID.add(stem)
        print('  two colours by a picture stored as is: %s format 0x%04x map %s -> %s' % (stem, info['fmt'], info['map'], 'copied linear' if data else 'left as stored'))
    if info and (info['map'] != SAME or data):
        os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
        with Image.open(os.path.join(out_dir, one['file'])) as img:
            mapped(img, info['map']).save(os.path.join(out_dir, 'made', 'pictures', stem + '.png'))
        one['file'] = 'made/pictures/%s.png' % stem
        if info['fmt'] & 0xff != 6:                             # its values are not sRGB ones
            one['linear'] = True


def shape(picture, mask, info, out_dir):
    """`picture` with its alpha multiplied by the picture `mask`'s (as the game samples that one), stretched to its size."""
    from PIL import Image, ImageChops
    with Image.open(os.path.join(out_dir, picture['file'])) as img:
        out = img.convert('RGBA')
    with Image.open(os.path.join(out_dir, 'pictures', mask + '.png')) as img:
        over = mapped(img, info['map']) if info and info['map'] != SAME else img.convert('RGBA')
        out.putalpha(ImageChops.multiply(out.getchannel('A'), over.getchannel('A').resize(out.size)))
    stem = picture['file'].rsplit('/', 1)[-1][:-len('.png')]
    rel = 'made/pictures/%s-by-%s.png' % (stem, mask)
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    out.save(os.path.join(out_dir, rel))
    picture['file'] = rel


def square_ends(files, out_dir, unity=False):
    """Marks each trail of `files` whose picture still shows at its border (over half): the player lays the picture along the whole
    strip and cuts nothing, so the streak ends square (seen: Karate Chop). `unity`: Brilliant Diamond's, which its game lays the same
    way at one width: marked only where something of the picture is left unapplied."""
    from PIL import Image, ImageChops
    for emitters in files.values():
        for e in emitters:
            if 'trail' not in e or not e.get('picture') or unity and not e.get('unapplied'):
                continue
            with Image.open(os.path.join(out_dir, e['picture']['file'])) as img:
                red, green, blue, alpha = img.convert('RGBA').split()
            if e.get('blend') == 'add':                         # added light: black shows nothing
                alpha = ImageChops.multiply(alpha, ImageChops.lighter(ImageChops.lighter(red, green), blue))
            width, height = alpha.size
            # the picture's left end lies at the strip's head and its right end at its tail (lying across: its top and its bottom):
            # an end the strip fades to nothing is not seen
            keys = e['trail'].get('alpha') or [[0.0, 1.0]]
            top, bottom = (0, 0, width, 1), (0, height - 1, width, height)
            left, right = (0, 0, 1, height), (width - 1, 0, width, height)
            sides, ends = ([left, right], [top, bottom]) if e['trail'].get('lay') == 'across' else ([top, bottom], [left, right])
            if e['trail'].get('first') == 'tail':               # the picture's start lies at the tail
                ends = ends[::-1]
            sides += [end for end, key in zip(ends, (keys[0], keys[-1])) if key[1] > 0]
            if any(alpha.crop(side).getextrema()[1] > 127 for side in sides):
                e['trail'] = {**e['trail'], 'solid_edge': True}


def shows_at_border(name, e, out_dir, info=None, lens=False):
    """Whether the picture of the emitter `e` of the particle file `name` still shows at the border of a cell (as the game samples
    it, where `info` says how it is stored)."""
    from PIL import Image, ImageChops
    picture = e['picture']
    with Image.open(os.path.join(out_dir, picture['file'])) as img:
        red, green, blue, alpha = (mapped(img, info['map']) if info and info['map'] != SAME else img.convert('RGBA')).split()
    alpha = _drawn(red, green, blue, alpha, e)
    across, down = picture.get('across', 1), picture.get('down', 1)
    # A camera file's solid card is a tint the game lays before the lens: it covers the view, so no edge of it is seen.
    if ('_cam' in name or lens) and alpha.getextrema()[0] >= 250:
        return False
    if picture.get('quarter'):                  # its cells are the picture's own, turned
        across, down = down, across
    width, height = alpha.width // across, alpha.height // down
    return _shown(alpha, across, down, e) > 0


def borders(name, e, out_dir):
    """How many of the four borders the emitter's picture shows at, in the cell that shows at most."""
    from PIL import Image
    with Image.open(os.path.join(out_dir, e['picture']['file'])) as img:
        red, green, blue, alpha = img.convert('RGBA').split()
    alpha = _drawn(red, green, blue, alpha, e)
    across, down = e['picture'].get('across', 1), e['picture'].get('down', 1)
    if e['picture'].get('quarter'):
        across, down = down, across
    return _shown(alpha, across, down, e)


def _drawn(red, green, blue, alpha, e):
    """How much each point of a card shows, as it is drawn: its alpha (under the cut word twice what the particle's and the picture's
    alpha pass one), and where it is added, taken away or multiplied, the colour that is drawn there: the picture times the
    first colour, or the two colours mixed by it, or that plus the second (the largest of each colour over its life)."""
    from PIL import ImageChops
    most = lambda keys, none: [min(max((k[c] for k in keys), default=none), 1.0) if keys else none for c in (1, 2, 3)]
    if e.get('alpha_cut'):
        first = max((k[1] for k in e.get('alpha') or ()), default=1.0)
        alpha = alpha.point(lambda v: max(0, min(255, round((first * 255 + v - 255) * 2))))
    blend = e.get('blend')
    if blend not in ('add', 'screen', 'subtract', 'multiply'):
        return alpha
    if e.get('signed'):       # half the colour about 128: it shows by how far it is from nothing, either way
        red, green, blue = (c.point(lambda v: min(255, abs(2 * v - 256))) for c in (red, green, blue))
    mixed = 'mix' if e.get('mix') or e.get('combine') == 'mix' else e.get('combine')
    one, two = most(e.get('colour'), 1.0), most(e.get('colour_2'), 0.0)
    drawn = []
    for channel, c0, c2 in zip((red, green, blue), one, two):
        if mixed == 'mix':
            drawn.append(channel.point(lambda v: round(max(0.0, min(255.0, c2 * 255 + (c0 - c2) * v)))))
        elif mixed == 'add':
            drawn.append(channel.point(lambda v: round(min(255.0, c0 * v + c2 * 255))))
        else:
            drawn.append(channel.point(lambda v: round(c0 * v)))
    r, g, b = drawn
    if blend == 'multiply':             # white changes nothing behind it
        return ImageChops.multiply(alpha, ImageChops.invert(ImageChops.darker(ImageChops.darker(r, g), b)))
    return ImageChops.multiply(alpha, ImageChops.lighter(ImageChops.lighter(r, g), b))


def _shown(alpha, across, down, e):
    width, height = alpha.width // across, alpha.height // down
    shows = 32
    sides = ((0, 0, 1, height), (width - 1, 0, width, height), (0, 0, width, 1), (0, height - 1, width, height))
    cells = (alpha.crop((x * width, y * height, (x + 1) * width, (y + 1) * height)) for x in range(across) for y in range(down))
    return max(sum(cell.crop(side).getextrema()[1] > shows for side in sides) if _edge(cell) >= WISP else 0 for cell in cells)


# The share of a cell's border (its points over 32, their alpha summed, against every point full) under which it shows a wisp and
# no edge: between the largest wisp read (0.0123) and the smallest real edge (0.08); the figure is ours.
WISP = 0.03


def _edge(cell):
    width, height = cell.size
    strips = [(0, 0, width, 1), (0, height - 1, width, height), (0, 1, 1, height - 1), (width - 1, 1, width, height - 1)]
    points = [v for box in strips if box[2] > box[0] and box[3] > box[1] for v in cell.crop(box).tobytes()]
    return sum(v for v in points if v > 32) / (255 * len(points)) if points else 0.0


def own_sheet(told):
    """Whether a further picture of the emitter whose slots are `told` is a sheet with a cell of its own: another size, table or
    pace than the first's, or a start by chance (BUG-5e1a7bf6: SUPERPOWER's lightning)."""
    slots = {s['slot']: s for s in told.get('slots', ()) if s.get('file')}
    play = lambda s: [s.get(k) for k in ('across', 'down', 'frames', 'rest', 'anim', 'table')]
    for k in (1, 2):
        s = slots.get(k)
        if not s or 0 not in slots or (s.get('across') or 1) * (s.get('down') or 1) == 1:
            continue
        anim = s.get('anim') or ()
        if play(s) != play(slots[0]) or len(anim) > 2 and anim[2]:
            return True
    return False


def _apart_one(name, e, told, infos, out_dir):
    """The record of the card `e` (as it was before `lay`) with its two or three pictures kept apart, as the game draws it, or None
    where anything of it is not read or not drawn: a shift, a second or third sheet of cells, a blend the player's material cannot
    lay, a slot or a wrap not found."""
    from PIL import Image
    from . import bd_particles
    slots = {s['slot']: s for s in told.get('slots', ())}
    words, places = e.get('said'), e.get('places') or [{}, {}, {}]
    sheets = own_sheet(told)      # such a sheet is worn apart on a strip too: baked onto the first it showed the first's cell
    if not e.get('picture') or 'mesh' in e or 'trail' in e and not sheets or not words or e.get('shifted') or any(bd_particles.holds(n) for n in e.get('unread', ())):
        return None
    # The program samples the slots that hold a picture, each by its own slot's words and place (the waterfall's spray: 0 and 2).
    ks = [k for k in (0, 1, 2) if slots.get(k, {}).get('file')]
    if len(ks) < 2 or ks[0] != 0:
        return None
    worn = [slots[k] for k in ks]
    places = [places[k] if k < len(places) else {} for k in ks]
    if any(k not in slots for k, _picture in told.get('unnamed', ())):
        return None
    if e.get('blend', 'over') not in ('over', 'add', 'screen') or e['picture'].get('drawn'):
        return None
    if not sheets and any((s.get('across') or 1, s.get('down') or 1) != (1, 1) for s in worn[1:]):
        return None
    wraps = []
    for s, one in zip(worn, places):
        if not s.get('wrap') or None in s['wrap']:
            return None
        # A picture drawn twice is exported doubled and squeezed to its size, so the file's numbers lie on it as they stand (a
        # reading: the game's program multiplies the place by the times drawn); what mirrored then repeats. A sheet is not doubled.
        repeat, whole = list(s.get('repeat') or [1, 1]), s.get('cells', 1) == 1
        if repeat != [1, 1] and not whole and any(key in one for key in ('slide', 'at', 'chance')):
            return None
        wraps.append(['repeat' if whole and n == 2 and w == 'mirror' else w for n, w in zip(repeat, s['wrap'])])
    r = copy.deepcopy(e)
    r.pop('said'), r.pop('pictures', None)
    # What its program squares (`lay` takes these from a record; this one is `before` it).
    squared, slots_squared, rgb = r.pop('squared', False), r.pop('squared_slots', ()), r.pop('colour_squared', ())
    picture = r['picture']
    for key in ('mask', 'shapes', 'tiles'):
        picture.pop(key, None)
    picture['wrap'] = wraps
    further = list(zip(ks[1:], ('second', 'third'), worn[1:]))
    for k, key, slot in further:
        picture[key] = {'file': 'pictures/%s.png' % slot['file'], 'across': slot.get('across') or 1, 'down': slot.get('down') or 1,
                        'frames': slot.get('frames') or 1}
        rests({'picture': picture[key]}, [slot])      # its own cell and play, as the first's
        if 'table' in slot:
            in_step({'picture': picture[key]}, slot['table'])
        for join, word in (('colour_join', '_ColorTexture%dBlendType' % k), ('join', '_AlphaTexture%dBlendType' % k)):
            blend = words.get(word, 0)
            if blend > 2:
                return None
            if blend:
                picture[key][join] = ('add', 'subtract')[blend - 1]
    if 'places' in r:
        r['places'] = places = counted(places, worn)
    draw_picture(name, r, {k: v for k, v in words.items() if 'BlendType' not in k}, {}, infos, out_dir, squared, slots_squared, rgb)
    for k, key, _slot in further:
        one = picture[key]
        if key == 'third':      # (`draw_picture` samples the first two)
            sampled(one, infos, out_dir)
        _shaped(one, words, k, infos, out_dir)
        if k in slots_squared or k in rgb:
            _squared(one, out_dir, colour_only=k not in slots_squared)
        if one.get('colour_join') == 'add' and r.get('combine') == 'add':
            one['colour_join'] = 'sum'      # no clip (`bake`)
    return r


def _shaped(one, words, k, infos, out_dir):
    """The further picture `one`, the `k`th, by its own channel words: its own copy under made/pictures where they change it."""
    from PIL import Image
    from . import bd_particles
    stem = one['file'].rsplit('/', 1)[-1][:-len('.png')]
    info = infos.get(stem.split('-')[0])
    with Image.open(os.path.join(out_dir, one['file'])) as img:
        image = mapped(img, info['map']) if info and info['map'] != SAME and one['file'].startswith('pictures/') else img.convert('RGBA')
    ends, image = bd_particles.picture_of(image, words, k)
    if ends:
        one['file'] = 'made/pictures/%s%s.png' % (stem, ends)
        os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
        image.save(os.path.join(out_dir, one['file']))


def edges(e, out_dir):
    """The largest alpha a card laid apart shows at its [left, right, top, bottom] border, drawn as the player lays it (FORM.md,
    `places`): over the card's life and its particles' chance, in the first picture's cell that shows most. What is added to the
    scene counts by its brightness too, as the open check counts it. A line for Setup's log: it gates nothing."""
    import math
    from PIL import Image
    picture = e['picture']
    worn = [picture] + [picture[key] for key in ('second', 'third') if key in picture]
    images = []
    for one in worn:
        with Image.open(os.path.join(out_dir, one['file'])) as img:
            images.append(img.convert('RGBA'))
    pixels = [img.load() for img in images]
    across, down = picture.get('across', 1), picture.get('down', 1)
    places, wraps = e.get('places') or [], picture.get('wrap') or []
    lit = e.get('blend') in ('add', 'screen') and not e.get('mix') and e.get('combine') not in ('mix', 'add')

    def wrapped(x, mode):
        if mode == 'repeat':
            x %= 1.0
        elif mode == 'mirror':
            x = 1.0 - abs((x * 0.5 % 1.0) * 2.0 - 1.0)
        return min(max(x, 0.0), 1.0)

    def lie(k, age, r):
        p = places[k] if k < len(places) else {}
        times = [p.get('times', [1, 1])[a] + p.get('times_chance', [0, 0])[a] * (1 + r) + p.get('times_step', [0, 0])[a] * age
                 for a in (0, 1)]
        at = [((1 - times[a]) / 2 - (p.get('at', [0, 0])[a] + p.get('chance', [0, 0])[a] * (1 - 2 * r) + p.get('slide', [0, 0])[a] * age))
              / p.get('copies', [1, 1])[a] for a in (0, 1)]
        frame, start, chance = p.get('turn', [0, 0, 0])
        return times, at, frame * age + start + chance * (1 + r)

    def read(k, uv, lay, cell):
        times, at, turn = lay
        c, s = math.cos(turn), math.sin(turn)
        x, y = uv[0] - 0.5, 0.5 - uv[1]
        u, v = 0.5 + c * x + s * y, 0.5 - (c * y - s * x)
        mode = wraps[k] if k < len(wraps) else ('clamp', 'clamp')
        u, v = wrapped(u * times[0] + at[0], mode[0]), wrapped(v * times[1] + at[1], mode[1])
        width, height = images[k].size
        if k == 0:
            width, height = width // across, height // down
        px, py = min(int(u * width), width - 1), min(int(v * height), height - 1)
        if k == 0:
            px, py = px + cell[0] * width, py + cell[1] * height
        return [n / 255.0 for n in pixels[k][px, py]]

    steps = [n / 63.0 for n in range(64)]
    sides = ([(0.0, t) for t in steps], [(1.0, t) for t in steps], [(t, 0.0) for t in steps], [(t, 1.0) for t in steps])
    out = [0.0] * 4
    life = e.get('life') or 0
    for age in sorted({0, life // 4, life // 2, life * 3 // 4}):
        for r in (0.0, 0.25, 0.5, 0.75, 1.0):
            lays = [lie(k, age, r) for k in range(len(worn))]
            for cell in ((x, y) for x in range(across) for y in range(down)):
                for n, side in enumerate(sides):
                    for uv in side:
                        t = read(0, uv, lays[0], cell)
                        for k in range(1, len(worn)):
                            with_, joins = read(k, uv, lays[k], cell), (worn[k].get('colour_join'), worn[k].get('join'))
                            colour = [min(a + b, 1.0) if joins[0] in ('add', 'sum') else max(a - b, 0.0) if joins[0] == 'subtract' else a * b
                                      for a, b in zip(t[:3], with_[:3])]
                            a, b = t[3], with_[3]
                            t = colour + [min(a + b, 1.0) if joins[1] == 'add' else max(a - b, 0.0) if joins[1] == 'subtract' else a * b]
                        out[n] = max(out[n], t[3] * max(t[:3]) if lit else t[3])
    return out


# A move the two pictures laid apart would free, held until a frame of the real game stands for what it then shows.
AWAITS_A_FRAME = ()


def apart(files, before, manifest, infos, out_dir, stood=()):
    """A held move's cards of two pictures, laid again with each picture by its own numbers (moves/FORM.md, `places`). Only where a
    card of the move is marked open and no `open` stand-in draws it as nothing: a move that passes keeps its records as they are.
    `files` are the move's as made, `before` the same before `lay`, `manifest` Setup's list of particle files with their slots."""
    by_name = {rel.replace('\\', '/').rsplit('/', 1)[-1]: entry['emitters'] for rel, entry in manifest.items()}
    held = 'open' not in stood and any(e.get('open_card') for emitters in files.values() for e in emitters)
    for name, emitters in files.items():
        told = by_name.get(name, [])
        for i, e in enumerate(emitters):
            r = None
            # (a card whose pictures the file gives their own places is laid so in any move: baked into one they were lost)
            placed = 'places' in lg_particles.ON and any(e.get('places') or ())
            named = i < len(told) and told[i]['name'] == e.get('name')
            if named and (held or placed or own_sheet(told[i])):
                r = _apart_one(name, before[name][i], told[i], infos.get(name, {}), out_dir)
                if r is not None and e.get('trail', {}).get('solid_edge'):     # read of the baked picture by `square_ends`
                    r['trail']['solid_edge'] = True
            if r is not None:
                emitters[i] = e = r
                print('  card laid apart: %s %s; largest alpha at its left %.2f, right %.2f, top %.2f, bottom %.2f'
                      % (name, e['name'], *edges(e, out_dir)))
            elif not (i < len(told) and told[i]['name'] == e.get('name') and (_lay_one(e, told[i]) or _close_sheet(name, e, told[i], out_dir))):
                e.pop('places', None)
            e.pop('shifted', None)
            e.pop('unmasked', None)


def counted(places, worn):
    """`places` with each picture's copies as its export holds them (`doubled`), one set for each slot of `worn`."""
    out = []
    for one, s in zip(places, list(worn) + [{}] * len(places)):
        one = {k: v for k, v in one.items() if k != 'copies'}
        if one and doubled(s) != [1, 1]:
            one['copies'] = doubled(s)
        out.append(one)
    return out


def _lay_one(e, told):
    """A card with one picture whose own set says its size, its start, how it slides, grows or turns: its record takes that set as
    `places` and its slot's wraps, as the game reads the picture (CRUNCH's five teeth lie twice across, mirrored: ten). Whether it did.
    A sheet of cells is left as it was: how a set lies on one is not read."""
    places, picture = e.get('places') or [], e.get('picture') or {}
    slots = [s for s in told.get('slots', ()) if s.get('file')]
    if 'lay' not in lg_particles.ON or not places or not places[0] or not card(e) or 'second' in picture or picture.get('drawn'):
        return False
    if len(slots) != 1 or slots[0]['slot'] != 0 or e.get('blend', 'over') not in ('over', 'add', 'screen'):
        return False
    s = slots[0]
    repeat = list(s.get('repeat') or [1, 1])
    if (s.get('across') or 1, s.get('down') or 1) != (1, 1) or not s.get('wrap') or None in s['wrap']:
        return False
    if repeat != [1, 1] and (s.get('cells', 1) != 1 or set(places[0]) - {'times'}):
        return False
    # (a picture drawn twice is exported doubled, as `_apart_one` takes it)
    picture['wrap'] = [['repeat' if n == 2 and w == 'mirror' else w for n, w in zip(repeat, s['wrap'])]]
    e['places'] = counted(places[:1], slots)
    return True


def _close_sheet(name, e, told, out_dir):
    """A 2x2 sheet drawn twice each way, mirrored, from an offset of (-0.5, 0.5) holds in each cell a quarter about the cell's own
    outer corner: each cell is mirrored about that corner into the whole shape at the card's middle, and the particle draws one of the
    four by its own chance, as before (TAIL WHIP's thin circles; which cell a particle takes is our reading). Whether it did."""
    from PIL import Image
    places, picture = e.get('places') or [], e.get('picture') or {}
    slots = [s for s in told.get('slots', ()) if s.get('file')]
    if 'lay' not in lg_particles.ON or not places or places[0].get('at') != [-0.5, 0.5] or places[0].get('copies') != [2, 2] or not card(e):
        return False
    if len(slots) != 1 or (slots[0].get('across'), slots[0].get('down')) != (2, 2) or (picture.get('across'), picture.get('down')) != (2, 2):
        return False
    if list(slots[0].get('repeat') or [1, 1]) != [2, 2] or slots[0].get('wrap') != ['mirror', 'mirror']:
        return False
    with Image.open(os.path.join(out_dir, picture['file'])) as img:
        sheet = img.convert('RGBA')
    wide, high = sheet.width // 2, sheet.height // 2
    closed = Image.new('RGBA', (sheet.width * 2, sheet.height * 2))
    flip_x, flip_y = Image.Transpose.FLIP_LEFT_RIGHT, Image.Transpose.FLIP_TOP_BOTTOM
    for cx in (0, 1):
        for cy in (0, 1):
            cell = sheet.crop((cx * wide, cy * high, (cx + 1) * wide, (cy + 1) * high))
            if cx:                                  # (its outer corner brought to the upper left)
                cell = cell.transpose(flip_x)
            if cy:
                cell = cell.transpose(flip_y)
            x, y = 2 * cx * wide, 2 * cy * high
            closed.paste(cell, (x + wide, y + high))
            closed.paste(cell.transpose(flip_x), (x, y + high))
            closed.paste(cell.transpose(flip_y), (x + wide, y))
            closed.paste(cell.transpose(flip_x).transpose(flip_y), (x, y))
    picture['file'] = picture['file'][:-len('.png')] + '-closed.png'
    closed.save(os.path.join(out_dir, picture['file']))
    picture.pop('wrap', None)
    e.pop('places')
    if e.get('open_card') and not shows_at_border(name, e, out_dir):
        del e['open_card']
    return True


def card(e):
    """Whether the emitter `e` is drawn as a flat card with a picture: a mesh has its own shape, a trail its own rule (`square_ends`), and
    a streak's ends are its own shape."""
    return bool(e.get('picture')) and 'mesh' not in e and 'trail' not in e and e.get('draw') != 'stretched' and 'bend' not in e \
        and ('shift' not in e or 'unmasked' in e)


def sides_shown(name, e, out_dir):
    """Which borders (0 left, 1 right, 2 upper, 3 lower) the emitter's picture shows at, in any cell."""
    from PIL import Image
    with Image.open(os.path.join(out_dir, e['picture']['file'])) as img:
        alpha = _drawn(*img.convert('RGBA').split(), e)
    across, down = e['picture'].get('across', 1), e['picture'].get('down', 1)
    width, height = alpha.width // across, alpha.height // down
    sides = ((0, 0, 1, height), (width - 1, 0, width, height), (0, 0, width, 1), (0, height - 1, width, height))
    return {i for x in range(across) for y in range(down) for i, side in enumerate(sides)
            if alpha.crop((x * width, y * height, (x + 1) * width, (y + 1) * height)).crop(side).getextrema()[1] > 32}


def rooted(name, e, out_dir):
    """Whether the card is rooted at a border (its pivot lies on it) and its picture shows at that one border alone: a half shape
    that stands there (a reading of what a root is)."""
    up = (e.get('pivot') or (0, 0, 0))[1]
    return abs(up) >= 0.45 and not e['picture'].get('quarter') and sides_shown(name, e, out_dir) == {3 if up > 0 else 2}


# The view of a screen card, metres at the card (made_play `in_view`): half of its 16:9 width and half of its height about the middle.
VIEW_HALF = (16.0 / 9.0, 1.0)


def stand_edges(files):
    """The 'edges' stand-in: cards marked open and trails on a picture solid to its edge are drawn as the file has them."""
    for emitters in files.values():
        for e in emitters:
            e.pop('open_card', None)
            e.get('trail', {}).pop('solid_edge', None)


def screen_cards(move):
    """{particle file: [(place, scale)]}: the screen particles of `move` (draw type 1, or 2 with nothing placing it) and how they can
    stand in the view: every size a scale step gives (x, y) and every place a move step gives (x, y, centimetres)."""
    placing = ('particle_place', 'particle_to_model', 'particle_follow_model', 'particle_follow', 'particle_to_point')
    placed = {s.get('handle') for s in move['steps'] if s['do'] in placing}
    out = {}
    for s in move['steps']:
        if s['do'] != 'particle' or not (s.get('draw_type') == 1 or s.get('draw_type') == 2 and s.get('handle') not in placed):
            continue
        own = [t for t in move['steps'] if t.get('handle') == s.get('handle') and s['at'] <= t['at'] <= s['to']]
        sizes = [tuple(t['scale'][:2]) for t in own if t['do'] == 'particle_scale'] or [(1, 1)]
        places = [tuple(t['pos'][:2]) for t in own if t['do'] == 'particle_move'] or [(0, 0)]
        out.setdefault(s['file'], []).extend((place, size) for place in places for size in sizes)
    return out


def screens_of(move):
    """`open_cards`'s word of the move's screen particles; nothing where it has none."""
    screens = screen_cards(move)
    return {'screens': screens} if screens else {}


def turns(figures):
    """Whether any figure of a card's turn words is not nought."""
    return any(map(turns, figures)) if isinstance(figures, (list, tuple)) else bool(figures)


def seen_edge(name, e, out_dir, poses):
    """Whether a border the picture of the screen card `e` shows at lies inside the view in any of `poses`. A card that turns, or
    has no size said, is taken to show it (nothing is read of where its borders then lie)."""
    size = e.get('size')
    if not size or turns(e.get('turn')) or turns(e.get('turn3')) or e['picture'].get('quarter'):
        return True
    pivot = e.get('pivot') or (0, 0, 0)
    shown = sides_shown(name, e, out_dir)
    for (x, y), (sx, sy) in poses:
        wide, high = abs(size[0] * sx), abs(size[1] * sy)
        cx, cy = x / 100 + pivot[0] * wide, y / 100 + pivot[1] * high
        across, up = (cx - wide / 2, cx + wide / 2), (cy - high / 2, cy + high / 2)
        for side in shown:
            if side < 2:    # left, right: a line up the card
                seen = abs(across[side]) < VIEW_HALF[0] - 1e-3 and up[0] < VIEW_HALF[1] and up[1] > -VIEW_HALF[1]
            else:           # upper, lower
                seen = abs(up[3 - side]) < VIEW_HALF[1] - 1e-3 and across[0] < VIEW_HALF[0] and across[1] > -VIEW_HALF[0]
            if seen:
                return True
    return False


def open_cards(files, out_dir, stretched=(), grids=None, lens=(), screens=None, unity=False):
    """Marks each flat particle of `files` whose picture still shows at the border of a cell: its card's straight edges are seen
    (the shape is another picture's, not read). A mesh has its own shape and a trail its own rule (`square_ends`).
    A sheet drawn twice along an axis is taken to hold half as many cells there where that closes the card (a reading from the
    pictures: four told and drawn twice is a sheet of two whole puffs). So for a streak too (two told and drawn twice is one
    whole burst, not its two halves), which is otherwise not marked: its ends are its own shape.
    A file of `stretched` is a card drawn out from its root by a length step: it is meant to touch that one border; so is a card
    whose pivot is on the border it shows at. A card still open whose sheet other emitters of the game say another way (`grids`
    {(picture, cells): {(across, down)}}, its `sheet_of`), and closed that way, takes it. A solid card of a file of `lens` is carried
    before the camera: a tint over the view, whose edges are not seen. A card of a file of `screens` (`screen_cards`) is open only
    where a border it shows at lies inside the view. `unity`: Brilliant Diamond's files, whose cards are drawn whole (no hidden
    mask): open only where something of the picture's own component is left unapplied (`unapplied`)."""
    for name, emitters in files.items():
        for e in emitters:
            drawn = e.get('picture', {}).pop('drawn', None)
            streak = bool(e.get('picture')) and e.get('draw') == 'stretched' and 'mesh' not in e and 'trail' not in e
            if drawn and (card(e) or streak) and shows_at_border(name, e, out_dir):
                told = e['picture']['across'], e['picture']['down']
                e['picture']['across'], e['picture']['down'] = drawn
                if shows_at_border(name, e, out_dir):
                    e['picture']['across'], e['picture']['down'] = told
            # A bending card's picture is how far it bends, no colour (the player lets it fall to nothing at its rim); a card whose
            # alpha is nothing its whole life is never drawn.
            unseen = e.get('distorts') or (e.get('alpha') and not any(k[1] > 0 for k in e['alpha']))
            sheet = e.pop('sheet_of', None)
            left = e.pop('unapplied', False)
            if unity and not left:          # its screen cards are drawn as its world cards are
                continue
            if screens and name in screens:
                if card(e) and not unseen and shows_at_border(name, e, out_dir) and seen_edge(name, e, out_dir, screens[name]):
                    e['open_card'] = True
                continue
            if not (card(e) and not unseen and shows_at_border(name, e, out_dir, lens=name in lens)):
                continue
            told = e['picture'].get('across', 1), e['picture'].get('down', 1)
            for way in sorted((grids or {}).get((sheet, told[0] * told[1]), set()) - {told}):
                e['picture']['across'], e['picture']['down'] = way
                if not shows_at_border(name, e, out_dir, lens=name in lens):
                    break
                e['picture']['across'], e['picture']['down'] = told
            else:
                if not (name in stretched and borders(name, e, out_dir) == 1) and not rooted(name, e, out_dir):
                    e['open_card'] = True


def split(numbers, lets_go_has, diamond_has):
    """(Let's Go's, Brilliant Diamond's, ours) of the game's move `numbers`: a move Let's Go made is Let's Go's, any other that
    Brilliant Diamond made is its, the rest keep our look (the owner's rule)."""
    lg_list, bd_list, ours = [], [], []
    for n in numbers:
        (lg_list if lets_go_has(n) else bd_list if diamond_has(n) else ours).append(n)
    return lg_list, bd_list, ours


# What the game's player does with a step (src/made_move.rs, src/made_play.rs), and what the battle's own stands in for.
PLAYED = frozenset('camera_look_at camera_spot camera_pan camera_orbit particle_lens particle_length particle_to_point away model_turn_to model_follow model_speed camera_to camera_reset camera_pos camera_shake camera_twist particle particle_place particle_move particle_scale particle_turn particle_turn_offset '
                   'particle_turn_to particle_spot particle_follow particle_drift particle_shake particle_stop particle_auto_turn particle_to_model particle_follow_model model model_follow_model model_to_model model_place model_move model_scale model_shake model_spot model_delete particle_colour field_fog screen_correct screen_correct_on trainers_other trainer_seen model_turn clip_slot '
                   'model_visible screen_colour screen_colour_on fade_in fade_out visible visible_others visible_all turn scale tint move_to move_pos feedback feedback_on '
                   'move_back move_back_all shake attack_motion motion_speed trainers gauge gauges knock_back turn_to cry float blur blur_on background model_light tint_particles shadow_visible glare stencil weather'.split())
STOOD_IN = frozenset(('damage',))
# What the game's player draws of an emitter's further keys (moves/FORM.md, "Particle files"): the words of `draw`, `combine` and a
# sheet's `play`, and the keys themselves. A piece of the player that learns one adds its word here.
DRAWN = frozenset(('slide', 'slide_chance', 'erode_points', 'points_added', 'mesh', 'colour', 'picture', 'mix', 'add', 'tint', 'tint_alpha', 'tint_low', 'tint_alpha_low', 'colour_low', 'alpha_low',
                   'colour_2_low', 'alpha_2_low', 'colour_pick', 'alpha_gain', 'alpha_cut', 'alpha_erode', 'through',
                   'stretched', 'flat', 'upright', 'own', 'heading', 'none', 'pivot', 'quarter', 'reversed', 'turn3', 'velocity', 'radial', 'orbit', 'speed_share', 'held', 'random', 'loop', 'clamp', 'spin_keys', 'spin_keys_low', 'spin_across_keys', 'spin_across_keys_low', 'solid', 'premultiplied', 'frames_at', 'first_random', 'fps', 'trail', 'view_fade', 'places', 'light', 'shine', 'points', 'bend', 'bend_over', 'bend_reach', 'bend_masked', 'shift', 'sphere', 'ice', 'order', 'picture_power', 'alpha_ref', 'cover', 'tone', 'normal', 'rim', 'lit_rim', 'fade_out',
                   'plus_alpha', 'plus_alpha_low', 'plus_colour', 'plus_colour_low', 'signed', 'converge', 'dissolve', 'sphere_parts', 'line', 'line_parts', 'scatter', 'way_out', 'way_random', 'ground', 'spread'))
DRAWN |= {'carry', 'orbit_out'}      # (made_move.rs: `flight`, `free`)
DRAWN |= {'whole', 'one_alpha'}      # (a tested solid part: made_move.rs, made_play.rs)
DRAWN |= {'along'}      # stand byte 6: the game lays the card along its flight (made_play.rs)
ASKS = ('tint', 'tint_alpha', 'tint_low', 'tint_alpha_low', 'colour_low', 'alpha_low', 'colour_2_low', 'alpha_2_low', 'colour_pick', 'pivot',
        'velocity', 'radial', 'orbit', 'turn3', 'speed_share', 'solid', 'cover', 'tone', 'premultiplied', 'alpha_gain', 'alpha_cut', 'alpha_erode',
        'plus_alpha', 'plus_alpha_low', 'plus_colour', 'plus_colour_low', 'signed', 'converge', 'dissolve', 'sphere_parts', 'scatter', 'way_out', 'way_random', 'spin_keys', 'spin_keys_low', 'spin_across_keys', 'spin_across_keys_low', 'lit_rim', 'spread')
# Whether the player bears a child emitter's particles from its parent's (moves/FORM.md, `born_of`).
PLAYS_CHILDREN = True
# Whether Let's Go's trail parts (`trail_part`, moves/lg_particles.py TRAILS) are read for certain. Their emitters' own names say
# tail, line and stripe; the length is the part's float of frames (a reading of which word); no word is known for the width or the colours,
# which are the particle's own (a reading too). Settled by that; off again if a look at the game says wrong.
TRAIL_PARTS_SETTLED = True
# Records with nothing to show.
# (0x58, on EARTHQUAKE's floor model alone: no word for what it does; read as showing nothing, a reading)
NOTHING = frozenset(('0x58', '0x78', '0xa4', '0xba', '0xcc', 'DprCameraGroundCheckFlg', 'SpecialDynamicResolution'))
# Records read as showing nothing, each under a kind of `lg_particles.ON` so it can be switched off. 0x79 stands only beside a
# sound's cue, on its frame and track; no file names what it does to the sound.
NOTHING_READ = {'0x79': 'sound_companion',
                # (a coloured light on the arena: what the real game shows at RETALIATE's cut is the file's black veil, a reading)
                'EffBackGroundLightColor': 'stage_light_unseen',
                # (beside a sound's cue too, on its frame and track, the same words each time: a reading)
                '0x77': 'sound_companion',
                # (the scene's own field and ground effects hidden for a move, by the command's names: we have none to hide)
                'SpecialObjectRenderVisible': 'scene_hidden',
                # (the camera told to mind the ground, or not: ours stands where its step puts it; a reading, as
                # Brilliant Diamond's other word for it is taken in NOTHING)
                'CameraCheckGroundFlg': 'camera_ground',
                # (a blur we do not draw: how much of the camera's background blur there is, scaled during a move)
                'DprSetDOFSensorScale': 'blur_not_drawn',
                # (beside a camera file, TELEPORT and SELF-DESTRUCT, as beside the returns': no file names them; read as
                # showing nothing, the event maker's reading)
                '0x31': 'camera_file', '0x33': 'camera_file', '0x34': 'camera_file',
                # It names a motion table and a pack that neither game holds.
                'PokemonSetAnimationConfig': 'animation_config'}


# THE ONE SWITCH for Setup's list: 'three', the test moves above (D-1522); 'gated', every move of each game's own that the gate passes
# (`lacks`), written by that rule and by no list (the player plays whatever made file is there). It is 'gated': the gate holds
# every move with a kind of effect the player does not draw as its file says, and such a move keeps our look whole.
SETUP_MOVES = 'gated'


# The numbers the game has a move for: FireRed's 1 to 354 and the moves Modern adds above them (not every number).
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'effects-moves.json'), encoding='utf-8') as _f:
    GAMES_MOVES = frozenset(int(k) for k in json.load(_f)['moves'])


def of_the_game(numbers):
    return [n for n in numbers if n in GAMES_MOVES]


def bd_numbers(names, lets_go):
    """Brilliant Diamond's moves for Setup, of the sequence files `names` of its listing: the test move, or once widened every move it
    has a sequence for that Let's Go (`lets_go`: its moves' numbers) does not."""
    if SETUP_MOVES == 'three':
        return BD_MOVES
    has = {int(m.group(1)) for m in (re.fullmatch(r'ew(\d{3})', n) for n in names) if m}
    return tuple(of_the_game(sorted(has - set(lets_go))))


def prune(out_dir, game, kept):
    """Takes away the made files of `game`'s moves that are not in `kept` (an older run's list leaves no move playing), then the
    game's sounds that no made file left names: a held move's waves are written while it is read."""
    folder = os.path.join(out_dir, 'made')
    for name in os.listdir(folder) if os.path.isdir(folder) else ():
        stem, kind = os.path.splitext(name)
        number = stem.removesuffix('_charge')              # a two-turn move's first turn goes with its strike
        move, status = number.isdigit(), stem[:2] == 'es' and stem[2:].isdigit()
        if kind == '.json' and (move and int(number) not in kept or status and stem not in kept):
            with open(os.path.join(folder, name), encoding='utf-8') as f:
                mine = json.load(f).get('move', {}).get('game') == game
            if mine:
                os.remove(os.path.join(folder, name))
    sounds = os.path.join(folder, 'sounds')
    if not os.path.isdir(sounds):
        return
    played = set()
    for name in os.listdir(folder):
        if name.endswith('.json'):
            with open(os.path.join(folder, name), encoding='utf-8') as f:
                for step in json.load(f).get('move', {}).get('steps', ()):
                    played.update(wave.rsplit('/', 1)[-1] for wave in step.get('waves', ()))
    prefix = {'letsgo': 'lg-', 'bdsp': 'bd-'}[game]
    for name in os.listdir(sounds):
        if name.startswith(prefix) and name not in played:
            os.remove(os.path.join(sounds, name))


def own_clip(step, steps, states=None):
    """Whether a `model_clip` or `model_state` step asks for what the player does anyway: the model's one animation, its own by
    name (Let's Go) or the first (Brilliant Diamond), from the frame the model starts. A state of the model's own name is
    done at any frame: the player starts its motion over there. So is a settings file sent with such a state. So is a late clip of
    the model's own settings file that comes with a state the model holds (GUILLOTINE): the player starts that state there."""
    held = [m for m in steps if m['do'] == 'model' and m.get('handle') == step.get('handle')]
    model = next((m for m in held if m['at'] == step['at']), None) or next((m for m in reversed(held) if m['at'] <= step['at']), None)
    if not model:
        return False
    own = model['file'].rsplit('/', 1)[-1].rsplit('.', 1)[0]
    if step['do'] == 'model_state':
        return step.get('state') == own
    started = step['do'] in ('model_config', 'model_clip') and any(s['do'] == 'model_state' and s.get('handle') == step.get('handle') and s['at'] == step['at']
                                                   and s.get('state') == own for s in steps)
    started = started or step['do'] == 'model_clip' and 'file' in step and any(
        s['do'] == 'model_state' and s.get('handle') == step.get('handle') and s['at'] == step['at'] and has_state(s, steps, states) for s in steps)
    # (a settings file sent with such a state is only the table that state is looked up in, whatever its name: the model holds one
    # animation, GRASS's aura model its `ew692_aura_fol`)
    if started and step['do'] == 'model_config':
        return True
    if model['at'] != step['at'] and not started:
        return False
    return step['file'].rsplit('/', 1)[-1].rsplit('.', 1)[0] == own if 'file' in step else step.get('index') == 0


def names_its_one_motion(step, steps, states):
    """Whether a `model_state` step of another name is the model's one motion all the same (a reading: 480 STORM THROW, 501 QUICK
    GUARD): the model holds one clip and no file holds the name, and in the frame the model starts the move asks, beside the state,
    for that clip by its number or for the model's own settings file. A state named alone, or later, or of a model with more motions,
    stays held."""
    model = next((m for m in steps if m['do'] == 'model' and m.get('handle') == step.get('handle') and m['at'] == step['at']), None)
    if step['do'] != 'model_state' or not model or (states or {}).get(model['file']):
        return False
    own = model['file'].rsplit('/', 1)[-1].rsplit('.', 1)[0]
    return any(s.get('handle') == step.get('handle') and s['at'] == step['at']
               and (s['do'] == 'model_clip' and s.get('index') == 0 and 'file' not in s
                    or s['do'] == 'model_config' and s.get('file', '').rsplit('/', 1)[-1].rsplit('.', 1)[0] == own)
               for s in steps)


def black_part(models, held, materials, looks=()):
    """Whether one of the move's `models` has a part that names a black colour, no picture and no edge light: the game can only be
    adding it or mixing it by a way not read, and drawn as it stands it is a solid black shape. A part drawn by its own program
    (`looks`, by the .glb) is no such part: the program says what it adds."""
    for name, file in models.items():
        for m in materials(held[name.rsplit('/', 1)[-1].rsplit('.', 1)[0]]['source']):
            if looks and 'program' in looks.get(file, {}).get(m['name'], {}):
                continue
            if ((m.get('shader') or '').startswith('Fx') and not m['switches'].get('Tex01Enable') and not m['switches'].get('FresnelEnable')
                    and max(m['colors'].get('ConstantColor01', (1, 1, 1))[:3]) < 0.01):
                return True
    return False


def unshaded_part(models, held, materials, out_dir=None):
    """Whether one of the move's `models` has a part shaded by a table of its own (`ShadowToonTable`) that is not read: its
    picture is drawn flat, and a white one is lost in the light the move puts behind it. A part with no picture of its own is
    read: the made model under `out_dir` then carries the table's bands."""
    for name, file in models.items():
        shaded = [m for m in materials(held[name.rsplit('/', 1)[-1].rsplit('.', 1)[0]]['source'])
                  if (m.get('shader') or '').startswith('Fx') and any(slot == 'ShadowToonTable' for slot, *_ in m.get('maps', ()))]
        if shaded and not all(drawn_by_table(out_dir, file, m) for m in shaded):
            return True
    return False


def drawn_by_table(out_dir, file, material):
    """Whether the made model `file` draws `material` by its shade table: the table's bands are among its pictures and the
    material wears no picture of its own."""
    import struct
    if out_dir is None or not os.path.isfile(os.path.join(out_dir, file)):
        return False
    with open(os.path.join(out_dir, file), 'rb') as f:
        made = json.loads(f.read(struct.unpack_from('<I', f.read(20), 12)[0]))
    table = next(material['textures'][i] for slot, i, *_ in material['maps'] if slot == 'ShadowToonTable')
    if not any(table + '-bands' in (i.get('uri') or i.get('name') or '') for i in made.get('images', [])):
        return False
    worn = [m for m in made.get('materials', []) if m.get('name') == material.get('name')]
    return bool(worn) and not any('baseColorTexture' in m.get('pbrMetallicRoughness', {}) for m in worn)


def glint_part(models, held, materials, table=lambda source, name: None):
    """Whether one of the move's `models` has a part with a highlight table that is not carried whole: a table picture of it does
    not export (`table`), its gloss picture among them."""
    for name in models:
        source = held[name.rsplit('/', 1)[-1].rsplit('.', 1)[0]]['source']
        for m in materials(source):
            tables = highlight_tables(m)
            if not tables:
                continue
            gloss = gloss_picture(m)
            if m.get('switches', {}).get('SpecularEnable') and not gloss or not all(table(source, t) for t in (*tables, gloss) if t):
                return True
    return False


# Moves drawn with a stand-in though a part of theirs is not read (the owner's yes); the rest is the game's own file. A move's words:
# 'black', a model part no program draws that names a black colour and no picture is left out; 'glint', a model part with a highlight table is drawn
# without it (its picture, colour and edge light); 'open', the flat particles whose cards would show straight edges are left out;
# 'edges', the cards marked open are drawn as they are: a screen card wider than the screen shows no edge;
# '0x..', that timeline command, which has no name, is left out.
STAND_INS = {86: ('0x1b',),             # THUNDER WAVE
             87: ('open',),             # THUNDER: its background clouds
             57: ('0x3b', '0x77'),      # SURF: two commands with no name (a reading that the move shows without them)
             153: ('edges',),           # EXPLOSION: its screen glow's card spans the screen (a reading)
             # Frames of the real game (reference/lookup-1228) show what these three were held for:
             2: ('edges',),             # KARATE CHOP: the streak's far end is cut straight in its first picture
             19: ('edges',),            # FLY: no cut end is seen; its screen lines run off the view
             115: ('edges',),           # REFLECT: square glass tiles with straight edges
             # One command nothing names, left out (a reading, D-2032; its arguments in the row moves-unnamed-command-left-out).
             58: ('0xa6',), 65: ('0x42',), 90: ('0xa3',), 105: ('0xa3',), 417: ('0x0b',),
             # Held by open cards alone; each keeps most of its parts without them (reports/held-moves-causes-1225).
             **{n: ('open',) for n in (16, 18, 59, 97, 104, 114, 137, 142, 151, 227, 247, 257, 483)}}


# A command nothing names that a frame of the real game shows the sense of (a reading): number -> (command, times, frames a hop,
# height in game units). SPLASH's 0x0b (0, 3, 0): its user flops up off the dry floor three times.
HOPS = {150: ('0x0b', 3, 32, 80)}


def hops(move, number):
    """Writes a move's HOPS as steps of its user, from the frame its command stands on; the command is then read."""
    code, times, each, height = HOPS.get(number, (None, 0, 0, 0))
    held = [u for u in move['unread'] if u['code'] == code]
    if not held:
        return
    move['unread'] = [u for u in move['unread'] if u['code'] != code]
    at = held[0]['frames'][0]
    step = lambda do, start, end, **more: dict({'at': start, 'to': end, 'do': do, 'who': 0}, **more)
    move['steps'].append(step('float', at, at, on=1))
    for n in range(times):
        start = at + n * each
        move['steps'].append(step('move_pos', start, start + each // 2, pos=[0.0, float(height), 0.0], ease=0))
        move['steps'].append(step('move_back', start + each // 2, start + each, ease=0))
    move['steps'].append(step('float', at + times * each, at + times * each, on=0))
    move['steps'].sort(key=lambda s: s['at'])


# Held whatever the gate says, until what they lack is drawn. None now: SKY ATTACK's tail card wears its mask.
HELD = ()


def leave_out(move, models, names):
    """Takes the models `names` out of `models` and out of the move: their `model` steps and every step on their handles."""
    handles = {s.get('handle') for s in move['steps'] if s['do'] == 'model' and s['file'] in names}
    for name in names:
        models.pop(name, None)
    move['steps'] = [s for s in move['steps'] if not (s['do'].startswith('model') and s.get('handle') in handles)]


def bare_models(models, out_dir, held, materials, looks=()):
    """The names of `models` with a material that lays several pictures (FxMulti01) while the made .glb holds none: the pictures
    are its shape and cover, so drawn like that it is a flat sheet of one colour, and it is left undrawn until they are read. A
    lookup table of its shading is no picture. (A plain body, FxDefault01, has had its picture read: its colour is the one it names.)
    A material drawn by its own program (`looks`, by the .glb) reads its pictures there and holds none in the .glb."""
    import struct
    bare = []
    for name, file in models.items():
        if not os.path.isfile(os.path.join(out_dir, file)):
            continue
        with open(os.path.join(out_dir, file), 'rb') as f:
            size = struct.unpack_from('<I', f.read(20), 12)[0]
            if json.loads(f.read(size)).get('images'):
                continue
        if any('program' in one for one in (looks.get(file, {}) if looks else {}).values()):
            continue
        source = held[name.rsplit('/', 1)[-1].rsplit('.', 1)[0]]['source']
        if any('Table' not in slot for m in materials(source) if m.get('shader') == 'FxMulti01' for slot, *_ in m.get('maps', ())):
            bare.append(name)
    return bare


def points_only(name):
    """A model the game names a locator or a null is one flat piece that carries points particles go with: nothing of it is
    drawn, so it need not be made, and one that does not convert is no model lost."""
    return 'locator' in name or '_null' in name


def lacks(move, files, models, states=None, black=False, unshaded=False, glinting=False):
    """What the player would leave out of a read `move` with its particle `files` and made `models`; empty: the move is whole."""
    out = {'unread ' + u['code'] for u in move['unread'] if u['code'] not in NOTHING and NOTHING_READ.get(u['code']) not in lg_particles.ON}
    # The order a body's turns are applied in says nothing where all of them are about one axis.
    if 'one_axis_order' in lg_particles.ON and len({i for s in move['steps'] if s['do'] == 'turn' for i, v in enumerate(s.get('rot', ())) if v}) <= 1:
        out.discard('unread PokemonRotateOrder')
    # A camera file's view is baked into the made file and played by the battle (`view`), under its switch.
    if 'camera_file' not in lg_particles.ON and any(s['do'] == 'camera_file' for s in move['steps']):
        out.add('step camera_file')
    if 'particle_spot' not in lg_particles.ON and any(s['do'] == 'particle_spot' for s in move['steps']):
        out.add('step particle_spot')
    if 'model_spot' not in lg_particles.ON and any(s['do'] == 'model_spot' for s in move['steps']):
        out.add('step model_spot')
    if 'model_delete' not in lg_particles.ON and any(s['do'] == 'model_delete' for s in move['steps']):
        out.add('step model_delete')
    if 'particle_colour' not in lg_particles.ON and any(s['do'] == 'particle_colour' for s in move['steps']):
        out.add('step particle_colour')
    if 'field_fog' not in lg_particles.ON and any(s['do'] == 'field_fog' for s in move['steps']):
        out.add('step field_fog')
    if 'trainers_other' not in lg_particles.ON and any(s['do'] == 'trainers_other' for s in move['steps']):
        out.add('step trainers_other')
    if 'trainer_seen' not in lg_particles.ON and any(s['do'] == 'trainer_seen' for s in move['steps']):
        out.add('step trainer_seen')
    # A clip by its slot: the two slots the player has a clip for, played whole from their start.
    if any(s['do'] == 'clip_slot' and ('clip_slot' not in lg_particles.ON or s.get('index') not in (5, 8) or s.get('clip_start') or s.get('clip_frames'))
           for s in move['steps']):
        out.add('step clip_slot')
    attacks = [s.get('at') for s in move['steps'] if s['do'] == 'attack_motion']
    if black:
        out.add('a black part with no picture')
    if unshaded:
        out.add('a lit part whose shade table is not read')
    if glinting:
        out.add('a part whose highlight table is not read')
    for step in move['steps']:
        do = step['do']
        if do == 'sound':
            if not step.get('waves'):
                out.add('a sound not made')
        elif do in ('model_clip', 'model_state', 'model_config') and (own_clip(step, move['steps'], states) or has_state(step, move['steps'], states)
                                                                    or names_its_one_motion(step, move['steps'], states)):
            pass
        elif do != 'camera_file' and do not in PLAYED and do not in STOOD_IN and not (do == 'motion' and step.get('motion') in (0, 16)) and not (
                do == 'motion' and step.get('motion') == 12 and 'motion_12' in lg_particles.ON) and not (     # the special attack clip
                do == 'motion' and step.get('who') == 0 and step.get('motion') == 8) and not (     # the user's run (a reading)
                do == 'turn_special' and step.get('spot') in (1, 2)) and not (
                do == 'motion' and 30 <= step.get('motion', 0) <= 42 and (step.get('who') == 1 or not attacks
                                                        or step.get('at') not in attacks)):     # (made_move.rs `again_clip`)
            out.add('step ' + do)
        # A model the game names a locator or a null is one flat piece that carries points particles go with: nothing of it
        # is drawn, so it need not be made. Its place is in the steps, its points' on the steps that follow them.
        if do == 'model' and step['file'] not in models and not points_only(step['file']):
            out.add('a model not made')
        if do == 'particle_follow_model':
            if 'model' not in step:
                out.add("a follower's model is not read")
            elif step.get('point_of') and 'point' not in step:
                out.add("a follower's point on its model is not followed")
        if do != 'particle':
            continue
        if step['file'] not in files:
            out.add('a particle system does not read')
        for e in files.get(step['file'], ()):
            if e.get('travels') and not e.get('per_unit'):
                out.add('fires as it travels, spacing unknown')
            if e.get('shape') == 'mesh':
                out.add('born on a ' + e['shape'])
            if e.get('open_card'):
                out.add('a card open at its edge')
            if 'mesh' in e and e.get('picture', {}).get('tiles') and 'second' not in e['picture']:
                out.add('a mesh whose picture tiles')
            out |= not_drawn(e)
            if 'born_of' in e and not PLAYS_CHILDREN:
                out.add('a child emitter is not played')
            if 'trail_part' in e and not TRAIL_PARTS_SETTLED:
                out.add('a trail\'s length and width are not settled')
    shown = [files[s['file']] for s in move['steps'] if s['do'] == 'particle' and s['file'] in files]
    if shown and not any(shown) and not models:
        out.add('none of its effects are in the game')
    return sorted(out)


def not_drawn(e):
    """What the player would leave out of one emitter."""
    from . import bd_particles
    out = {"an emitter's %s is not read" % name for name in e.get('unread', ()) if bd_particles.holds(name)}
    if e.get('draw') and e['draw'] not in DRAWN:
        out.add('an emitter drawn %s is not drawn' % e['draw'])
    if e.get('combine') and e['combine'] not in DRAWN:
        out.add('combined %s is not drawn' % e['combine'])
    picture = e.get('picture') or e                     # the made file's picture, or the reader's own record
    out.update('%s is not played' % key for key in ASKS if key in e and key not in DRAWN)
    if picture.get('quarter') and 'quarter' not in DRAWN:
        out.add('quarter is not played')
    out.update('a sheet\'s %s is not played' % key for key in ('reversed', 'frames_at', 'first_random', 'fps') if key in picture and key not in DRAWN)
    if 'trail' in e and 'trail' not in DRAWN:
        out.add('a drawn trail is not played')
    if e.get('trail', {}).get('solid_edge'):
        out.add('a trail on a picture solid to its edge')
    if picture.get('play') and picture['play'] not in DRAWN:
        out.add('a sheet %s is not played' % picture['play'])
    return out


def lend_moves(out_dir, done):
    """Writes each of `BORROWED_MOVES` as the made file of its like move, where that one is among `done`; returns the numbers so
    written. A move whose like move is not made keeps our look."""
    folder, lent = os.path.join(out_dir, 'made'), []
    for number, like in BORROWED_MOVES.items():
        if like in done and number not in done:
            shutil.copyfile(os.path.join(folder, '%d.json' % like), os.path.join(folder, '%d.json' % number))
            lent.append(number)
    return lent


def whole_list(numbers, lets_go_has, diamond_has, read):
    """(Let's Go's, Brilliant Diamond's) moves Setup's list takes once it is widened: each game's own (`split`) that are whole.
    `read(number, game)` gives (move, files, models) and, of a model with more motions than one, `states_of`'s; game 'lgpe' or 'bdsp'; one that does not read keeps our look."""
    lists = split(numbers, lets_go_has, diamond_has)
    out = []
    for game, own in zip(('lgpe', 'bdsp'), lists):
        whole = []
        for n in own:
            try:
                if not lacks(*read(n, game)):
                    whole.append(n)
            except Exception as e:
                print('  move not read:', n, type(e).__name__, e)
        out.append(whole)
    return tuple(out)


def bd_pictures(files, images, out_dir):
    """Saves the pictures Brilliant Diamond's emitters of `files` name (`images`, by name) under `out_dir` and hands each emitter
    the player's own form of them and of its light tables."""
    for emitters in files.values():
        for i, e in enumerate(emitters):
            e = emitters[i] = dict(e)
            name, (across, down) = e.pop('texture', None), e.pop('sheet', (1, 1))
            linear = e.pop('linear', False)
            lit, tables = e.pop('lit', None), e.pop('light_tables', None)
            if lit and tables:
                own, strength = tables[1], lit[1]
                if own and own['image'].width != 256 and own['image'].size != (4, 4):      # a picture of its own
                    if strength:        # `light_shine`: as a Let's Go mesh's own highlight, not read across
                        rel = 'made/pictures/bd-own_%s.png' % own['name']
                        os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
                        own['image'].save(os.path.join(out_dir, rel))
                        e['shine'] = shine_picture({'file': rel}, strength, out_dir)
                    tables, lit = (tables[0], None), [lit[0], 0.0]
                e['light'] = bd_light(tables, lit, out_dir)
            apart, further = e.pop('apart', None), e.pop('further', None)
            under, third, wraps = (e.pop(k, None) for k in ('map', 'third', 'wraps'))
            cells = {k: e.pop(k) for k in ('quarter', 'reversed', 'play', 'first', 'frames_at', 'first_random', 'fps') if k in e}
            if name:
                rel = 'made/pictures/bd-%s.png' % name
                images[name].save(os.path.join(out_dir, rel))
                e['picture'] = {'file': rel, 'across': across, 'down': down, 'frames': across * down, **cells}
                if linear:
                    e['picture']['linear'] = True
                if under:            # a pushed part's map, its values as they are, and its mask (`bd_particles.pushed`)
                    images[under[0]].save(os.path.join(out_dir, 'made/pictures/bd-%s.png' % under[0]))
                    e['picture']['second'] = {'file': 'made/pictures/bd-%s.png' % under[0], 'across': 1, 'down': 1, 'frames': 1, 'linear': True}
                    if third:
                        other, colour, alpha, linear_too = third
                        images[other].save(os.path.join(out_dir, 'made/pictures/bd-%s.png' % other))
                        e['picture']['third'] = bd_second('made/pictures/bd-%s.png' % other, colour, alpha)
                        if linear_too:
                            e['picture']['third']['linear'] = True
                    e['picture']['wrap'] = wraps
                elif wraps:          # a dissolving part's three (`bd_particles.dissolve_pictures`)
                    e['picture']['wrap'] = wraps
                if apart:
                    other, colour, alpha, linear_too = apart
                    images[other].save(os.path.join(out_dir, 'made/pictures/bd-%s.png' % other))
                    e['picture']['second'] = bd_second('made/pictures/bd-%s.png' % other, colour, alpha)
                    if linear_too:
                        e['picture']['second']['linear'] = True
                if further:
                    other, colour, alpha, linear_too = further
                    images[other].save(os.path.join(out_dir, 'made/pictures/bd-%s.png' % other))
                    e['picture']['third'] = bd_second('made/pictures/bd-%s.png' % other, colour, alpha)
                    if linear_too:
                        e['picture']['third']['linear'] = True


# The moves whose strike comes turns later by a script of its own (FUTURE SIGHT, DOOM DESIRE): their `_attack` sequence is no second
# turn of the move.
DELAYED_STRIKES = (248, 353)


def bd_strikes(names):
    """The two-turn moves of Brilliant Diamond's sequence files `names`: those with an `ew<number>_attack`, their strike (the file
    without is their first turn), as Let's Go's."""
    return {int(m.group(1)) for m in (re.fullmatch(r'ew(\d{3})_attack', n) for n in names) if m} - set(DELAYED_STRIKES)


def make_bd(sequence, system, out_dir, moves=BD_MOVES, model=None, sounds=None, gated=False, grids=None, strikes=()):
    """Writes made/<number>.json for Brilliant Diamond's `moves`: `sequence(number)` gives a move's commands (bd.load),
    `system(stem, images)` a particle system's emitters and, into `images`, their pictures by name. Returns the numbers made; a
    move that does not read keeps our look and is said. `model(name)` gives a move's effect model as (.glb bytes, has a clip, looks),
    None for one that draws nothing. `sounds` is (wwise.Banks, decoder) where the move's own sounds are made. A move of `strikes`
    (`bd_strikes`) has two files: `ew<number>_attack` makes <number>.json, `ew<number>` its first turn, <number>_charge.json."""
    done, absent, read, left = [], set(), [], {}      # `left` {number: why} of the moves not made, said last
    wanted = []
    for number in moves:
        if number in strikes:
            wanted += [(number, str(number), 'ew%03d_attack' % number), (number, '%d_charge' % number, number)]
        else:
            wanted.append((number, str(number), number))
    for number, into, name in wanted:
        try:
            commands = sequence(name)
            if gated and bd.empty(commands):               # a label alone: the game has no such move
                continue
            move = bd.convert(commands, number)
            files, images = {}, {}
            models, animated, glbs, looks = {}, [], {}, {}
            for step in move['steps']:
                if step['do'] != 'model' or not model or step['file'] in models:
                    continue
                stem = step['file'].rsplit('.', 1)[0]
                try:
                    made = model(stem)
                except Exception as e:                  # the move is made without this model
                    if not points_only(stem):
                        print('  model not made:', stem, type(e).__name__, e)
                    continue
                if not made:
                    continue
                rel = 'made/models/bd-%s.glb' % stem
                os.makedirs(os.path.join(out_dir, 'made', 'models'), exist_ok=True)
                with open(os.path.join(out_dir, rel), 'wb') as f:
                    f.write(made[0])
                models[step['file']] = rel
                glbs[step['file']] = made[0]
                if made[1]:
                    animated.append(rel)
                if len(made) > 2 and made[2]:
                    looks[rel] = made[2]
                    from . import bd_model
                    bd_model.lit_tables(out_dir, made[2])
            points.bake_glb(move, glbs)
            if sounds:
                wwise.give_waves(move, *sounds, out_dir, 'bd')
            for step in move['steps']:
                if step['do'] == 'particle' and step['file'] not in files:
                    stem = step['file'].rsplit('.', 1)[0]
                    try:
                        files[step['file']] = system(stem, images)
                    except FileNotFoundError:       # the move names a system the game does not hold: the game shows nothing for it
                        absent.add(stem)
                        files[step['file']] = []
            os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
            bd_pictures(files, images, out_dir)
        except Exception as e:                          # the move keeps our look; Setup goes on
            left[number] = '%s %s' % (type(e).__name__, e)
            continue
        read.append((number, into, move, files, models, animated, looks))
    # Written when every move is read: what one move's system says of a picture settles another's stretched sheet.
    for number, into, move, files, models, animated, looks in read:
        if number in strikes and number in left:       # one turn alone would play the charge as the hit
            continue
        if grids is not None:
            from . import bd_particles
            bd_particles.settle(files, grids)
        square_ends(files, out_dir, unity=True)
        carried = {s.get('handle') for s in move['steps'] if s['do'] == 'particle_lens'}
        open_cards(files, out_dir, grids=grids, lens={s['file'] for s in move['steps'] if s['do'] == 'particle' and s.get('handle') in carried},
                   screens=screen_cards(move), unity=True)
        why = gated and lacks(move, files, models)
        if why:
            left[number] = '; '.join(sorted(why))
            continue
        with open(os.path.join(out_dir, 'made', into + '.json'), 'w', encoding='utf-8', newline='\n') as f:
            json.dump({'format': FORMAT, 'move': move, 'files': files, 'models': models, 'animated': animated,
                       **({'looks': looks} if looks else {})}, f, separators=(',', ':'))
        if number not in done:
            done.append(number)
    for number in [n for n in strikes if n in left and n in moves]:      # a turn left out takes the other with it
        for name in ('%d.json' % number, '%d_charge.json' % number):
            if os.path.isfile(os.path.join(out_dir, 'made', name)):
                os.remove(os.path.join(out_dir, 'made', name))
        done = [n for n in done if n != number]
    if absent:
        print('  named by moves and not in the game, so nothing is shown for them (%d): %s' % (len(absent), ', '.join(sorted(absent))))
    if left:
        print('  moves left out and keeping our look: %d' % len(left))
        for number, why in sorted(left.items()):
            print('    move %d: %s' % (number, why))
    return done


def bd_second(file, colour, alpha):
    """The player's second picture of a material's further one held apart, joined by its blends (0 multiplied, 1 added, 2 taken
    away)."""
    words = {1: 'add', 2: 'subtract'}
    out = {'file': file, 'across': 1, 'down': 1, 'frames': 1}
    for key, blend in (('colour_join', colour), ('join', alpha)):
        if blend in words:
            out[key] = words[blend]
    return out


# Brilliant Diamond's looping effect of each weather, by the name the player asks by (design: the field's middle, until it ends).
WEATHERS = (('rain', 'et001_rain01'), ('sun', 'et004_sunny01'), ('hail', 'et002_hail01'), ('sand', 'et003_sandstorm01'))
# The sequences that start a weather, show it and end it; Setup's lists name these and the effects above.
WEATHER_SEQUENCES = ('et000', 'et001', 'et002', 'et003', 'et004')


def make_weather(system, out_dir):
    """Writes weather.json: the standing effect of each weather in effects.json's form. An emitter with something we do not draw
    bears nothing (it keeps its place: others are born of emitters by it). Returns the weathers written."""
    from . import bd_particles
    os.makedirs(os.path.join(out_dir, 'made', 'pictures'), exist_ok=True)
    effects = {}
    for weather, stem in WEATHERS:
        images = {}
        try:
            emitters = system(stem, images)
        except FileNotFoundError:
            print('  weather %s not made: the game holds no %s' % (weather, stem))
            continue
        files = {weather: [dict(e) for e in emitters]}
        for e in files[weather]:
            # A stretched sheet square neither way, which no other emitter of the file says: Unity's tiles are the picture's own
            # (a reading of which way they run along the streak; the cells of the sun's sheet are much alike).
            if e.pop('grid_of', None) and 'own_grid' in lg_particles.ON:
                e['unread'] = [n for n in e['unread'] if n != 'sheet grid']
            if any(bd_particles.holds(n) for n in e.get('unread', ())):
                print('  weather %s: %s is not drawn (%s)' % (weather, e.get('name'), ', '.join(e['unread'])))
                for key in ('count', 'rate', 'per_unit'):
                    e.pop(key, None)
        bd_pictures(files, images, out_dir)
        square_ends(files, out_dir, unity=True)
        open_cards(files, out_dir, unity=True)
        effects[weather] = {'emitters': files[weather]}
    with open(os.path.join(out_dir, 'weather.json'), 'w', encoding='utf-8', newline='\n') as f:
        # (its frames are the reader's own count of a second)
        json.dump({'effects': effects, 'rate': bd_particles.RATE}, f, separators=(',', ':'))
    return list(effects)


def make_weather_moves(sequence, out_dir, sounds=None):
    """Writes made/et00N.json from Brilliant Diamond's weather sequences: `sequence(stem)` gives one's commands. Returns the
    stems written."""
    os.makedirs(os.path.join(out_dir, 'made'), exist_ok=True)
    done = []
    for stem in WEATHER_SEQUENCES:
        try:
            commands = sequence(stem)
        except FileNotFoundError:
            print('  sequence %s not made: the game holds no file of that name' % stem)
            continue
        move = bd.convert(commands, stem)
        if sounds:
            wwise.give_waves(move, *sounds, out_dir, 'bd')
        with open(os.path.join(out_dir, 'made', stem + '.json'), 'w', encoding='utf-8', newline='\n') as f:
            json.dump({'format': FORMAT, 'move': move, 'files': {}, 'models': {}, 'animated': []}, f, separators=(',', ':'))
        done.append(stem)
    return done


def make_bd_from(romfs, out_dir, moves=None):
    """make_bd on Brilliant Diamond's own files under `romfs`."""
    from . import bd_particles
    assets = os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant')

    def held(*parts):
        with open(os.path.join(assets, *parts), 'rb') as f:
            return f.read()

    sequence = sequence_of(romfs)
    folder = os.path.join(romfs, *SEQUENCES.split('/'))
    there = os.listdir(folder) if os.path.isdir(folder) else ()

    grids = {}

    def system(stem, images, standing=False):
        shared = [held('Effects', name) for name in SHARED if os.path.exists(os.path.join(assets, 'Effects', name))]
        return bd_particles.read(held('Effects', 'effect', 'prefab', 'battle', stem), shared, images, grids, standing=standing)

    def model(stem):
        from . import bd_model
        if not os.path.exists(os.path.join(assets, 'Effects', 'effmodel', stem)):
            return None
        shared = [held('Effects', name) for name in SHARED if os.path.exists(os.path.join(assets, 'Effects', name))]
        return bd_model.read(held('Effects', 'effmodel', stem), shared)

    setups = moves is None                              # `moves` given: others, to look at by hand
    if setups:
        lets_go = set()
        if SETUP_MOVES == 'gated':                       # the Let's Go stage wrote which moves it has, before this one runs
            if not os.path.isfile(os.path.join(out_dir, 'effects.json')):   # the run beside Let's Go: Setup asks for the moves once that list is in
                print("bdsp: moves left for later: Let's Go's list of its moves is not in this folder")
                return []
            with open(os.path.join(out_dir, 'effects.json'), encoding='utf-8') as f:
                lets_go = {int(k) for k in json.load(f)['moves']}
            lets_go |= set(BORROWED_MOVES)               # written from Let's Go's own, not Brilliant Diamond's to make
        moves = bd_numbers(there, lets_go)
    done = make_bd(sequence, system, out_dir, moves, model=model, gated=setups and SETUP_MOVES == 'gated', strikes=bd_strikes(there),
                   sounds=wwise.of_game(os.path.join(romfs, *BD_BANKS.split('/')), "Brilliant Diamond's"), grids=grids)
    if setups:
        prune(out_dir, 'bdsp', set(done))
        make_weather(lambda stem, images: system(stem, images, standing=True), out_dir)

        def weather_sequence(stem):
            with open(os.path.join(romfs, *SEQUENCES.split('/'), stem), 'rb') as f:
                return bd.load(f.read())

        make_weather_moves(weather_sequence, out_dir,
                           sounds=wwise.of_game(os.path.join(romfs, *BD_BANKS.split('/')), "Brilliant Diamond's"))
    return done


def listed(game):
    """Brilliant Diamond's moves whose files Setup reads from `game` (`bd_numbers`, before Let's Go's are known)."""
    return bd_numbers([p.rsplit('/', 1)[-1] for p in game.list(SEQUENCES + '/')], ()) if SETUP_MOVES == 'gated' else BD_MOVES


def needed_bd(game):
    """The RomFS files make_bd_from opens, of a game listed by `game.list` and `game.files`."""
    assets = 'Data/StreamingAssets/AssetAssistant/'
    want = [assets + 'Effects/' + name for name in SHARED if assets + 'Effects/' + name in game.files]
    # Once widened, every sequence's files: which of them Let's Go has is not known where this is asked.
    for number in listed(game):
        stem = 'ew%03d' % number
        want += [p for p in game.list(SEQUENCES + '/' + stem) if p.endswith((stem, stem + '_attack'))]
        want += [p for p in game.list(assets + 'Effects/effect/prefab/battle/') if p.rsplit('/', 1)[-1].startswith(stem + '_')]
    want += [p for stem in WEATHER_SEQUENCES for p in game.list(SEQUENCES + '/' + stem) if p.endswith(stem)]
    standing = {stem for _, stem in WEATHERS}
    want += [p for p in game.list(assets + 'Effects/effect/prefab/battle/') if p.rsplit('/', 1)[-1] in standing]
    want += game.list(assets + 'Effects/effmodel/')     # a move may wear another's model or a common one, and the folder is small
    if wwise.program():                                 # the sound banks; their waves follow once the banks say which
        want += [p for p in game.list(BD_BANKS + '/') if p.endswith('.bnk')]
    return want


def sequence_of(romfs):
    """Reads a sequence under `romfs`: a move's by its number, a weather's by its name."""
    def commands(number):
        path = SEQUENCES + '/' + number if isinstance(number, str) else bd.path(number)
        with open(os.path.join(romfs, *path.split('/')), 'rb') as f:
            return bd.load(f.read())
    return commands


def sequences_of(game):
    """The sequences Setup converts: every move's by its number, its strike's by name where it has two turns, and the weathers'."""
    numbers = list(listed(game))
    strikes = bd_strikes([p.rsplit('/', 1)[-1] for p in game.list(SEQUENCES + '/')])
    return numbers + ['ew%03d_attack' % n for n in sorted(strikes.intersection(numbers))] + [n for n in WEATHER_SEQUENCES
                                                                                           if SEQUENCES + '/' + n in game.files]


def needed_bd_worn(game, romfs, commands=None):
    """The particle systems the moves name beyond their own (another move's, a common one), to be read once `needed_bd`'s files lie
    under `romfs`. A name is matched whatever its letters' case, as the game's files spell them."""
    folder = 'Data/StreamingAssets/AssetAssistant/Effects/effect/prefab/battle/'
    there = {p.rsplit('/', 1)[-1].lower(): p for p in game.list(folder)}
    if commands is None:
        commands = sequence_of(romfs)
    want = set()
    for number in sequences_of(game):
        try:
            steps = bd.convert(commands(number), number)['steps']
        except Exception:                               # the move is said and left when it is made
            continue
        for step in steps:
            if step['do'] == 'particle':
                stem = step['file'].rsplit('.', 1)[0].lower()
                if isinstance(number, str) or not stem.startswith('ew%03d_' % number):     # a move's own are read by `needed_bd`
                    want.add(there.get(stem))
    return sorted(want - {None})


def needed_bd_waves(game, romfs, commands=None):
    """The wave files the moves' sound events play, to be read once `needed_bd`'s files lie under `romfs`; none without the
    decoder. `commands(number)` gives a move's sequence (default: read from `romfs`)."""
    sounds = wwise.of_game(os.path.join(romfs, *BD_BANKS.split('/')))
    if not sounds:
        return []
    if commands is None:
        commands = sequence_of(romfs)
    there = {p.rsplit('/', 1)[-1]: p for p in game.list(BD_BANKS + '/')}
    want = set()
    for number in sequences_of(game):
        try:
            steps = bd.convert(commands(number), number)['steps']
        except Exception:                               # the move is said and left when it is made
            continue
        for step in steps:
            if step['do'] == 'sound':
                want.update(there.get('%d.wem' % wid) for wid in sounds[0].waves(step['cue']) or ())
    return sorted(want - {None})


def far_cameras(move):
    """The file gives many moves two whole tracks, numbered 110 and 111 or 112 and 113, and the game plays one. Of each pair the move
    holds both numbers of, the lower number's records stay, every kind and every frame, and the higher's go: the "far camera" of
    D-2062 and D-2063 was the lower track in each film, and where the two differ (SOLAR BEAM's sky shot, frame 92) the lower is what
    the game shows (design solar-beam-sky-design-1228.md, rule A: a reading). The player then finds no pair.

    A move that holds a track numbered 10 (one target; 13 and 113 are its farther standing places, 112 and 114 more of the same
    choice) plays that track whole: every record numbered 13, 112, 113 or 114 goes (design surf-foam-shot-design-1230.md, rule T:
    SURF's cut to the foe is given three times and Let's Go's frames show 10; a reading of the numbers)."""
    numbers = {s.get('variant') for s in move['steps']}
    gone = {low + 1 for low in (110, 112) if {low, low + 1} <= numbers}
    if 10 in numbers:
        gone |= {13, 112, 113, 114}
    move['steps'] = [s for s in move['steps'] if s.get('variant') not in gone]


# A model the game sizes by the Pokemon it comes at, which no word of its file says (D-2060, a reading of frames): JUMP KICK's foot
# covers 0.70 of the picture's height on POLIWAG. It is tipped and seen shortened, so it is told more than it shows: told 2.18 of the
# foe's height it showed 1.8 (0.60), and 2.6 shows 2.2 (BUG-5e1a7c64). `tall`: the length in metres the file's own scale draws it.
FITTED = {'ew026_foot_u.gfbmdl': {'of_body': 2.6, 'tall': 1.66}}


# A line's particle file whose bursts are left as they were: GUILLOTINE's smoke rings, five to a burst on a line of two parts, which
# one at each part would thin (D-2342, not settled).
LINES_AS_THEY_WERE = ('ew012_smoke.ptcl',)


def fitted(move):
    """`move` with each model step of a file the game sizes by its foe told so (`FITTED`)."""
    for step in move['steps']:
        if step['do'] == 'model':
            step.update(FITTED.get(step['file'], {}))
    return move


def _one(waza, out_dir, manifest, sounds, gated, number, sequence, into):
    """Reads the move of `sequence` and writes made/<into>.json; False where it keeps our look."""
    stem = number if isinstance(number, str) else None
    try:
        with open(os.path.join(waza, 'sequence', sequence + '.bseq'), 'rb') as f:
            script = f.read()
        move = lg.read(script, int(stem[2:]) if stem else number)
        if not stem:
            hops(move, number)
        fitted(move)
        far_cameras(move)
        event = stem if stem in events.EVENTS else None
        if event:
            move, marks = events.shape(event, move, script)
        # (a place or a camera the file sizes by the body it stands on: the player's `body_measure`)
        if 'by_size' not in lg_particles.ON:
            for step in move['steps']:
                step.pop('by_size', None)
        records, infos, lent, further, steps, lies, worn = {}, {}, {}, {}, {}, {}, {}
        for step in move['steps']:
            if step['do'] == 'particle' and step['file'] not in records:
                rel = next(r for r in manifest['particles'] if r.replace('\\', '/').rsplit('/', 1)[-1] == step['file'])
                with open(os.path.join(waza, 'particle', rel), 'rb') as f:
                    data = f.read()
                records[step['file']] = lg_particles.read(data, spins=True, places=True, goes_on=True, every=step['file'] not in LINES_AS_THEY_WERE)
                reading = lg_particle.read(data)
                infos[step['file']] = dict(reading['pictures'])
                steps[step['file']] = tables(data, reading)
                worn[step['file']] = worn_slots(data, reading)
                further[step['file']] = {}
                lies[step['file']] = {}
                lent[step['file']] = give_borrowed(waza, data, out_dir, infos[step['file']], further=further[step['file']], first=lies[step['file']])
        points.bake(move, waza)
        made = merge(move, records, with_further(manifest['particles'], further))
        take_lent(made['files'], lent, lies, further, records)
        for file, ordered in steps.items():
            for i, table in ordered.items():
                if i < len(made['files'].get(file, [])):
                    stepped(made['files'][file][i], table)
        made['models'] = models_of(move, manifest.get('models', {}))
        made['animated'] = animated_of(made['models'], manifest.get('models', {}))
        made['looks'] = looks_of(made['models'], manifest.get('models', {}), lambda source: materials_of(waza, source),
                                 lambda animation: animation_of(waza, animation), lambda source, name: table_picture(waza, source, name, out_dir),
                                 lambda source, material: program_of(waza, source, material, out_dir))
        made['states'] = states_of(made['models'], manifest.get('models', {}))
        points.turns(made['move'], {name: path.read_bytes() for name, rel in made['models'].items() if (path := pathlib.Path(out_dir, rel)).is_file()}, made['states'])
        before, told = copy.deepcopy(made['files']), with_further(manifest['particles'], further)
        lay(made['files'], infos, out_dir)
        square_ends(made['files'], out_dir)
        stretched = {s['handle'] for s in move['steps'] if s['do'] == 'particle_length'}
        open_cards(made['files'], out_dir, {s['file'] for s in move['steps'] if s['do'] == 'particle' and s['handle'] in stretched},
                   **screens_of(move))
        apart(made['files'], before, with_lent(told, lies), infos, out_dir, events.STAND_INS.get(number, ()) if stem else STAND_INS.get(number, ()) + (('open',) if number in AWAITS_A_FRAME else ()))
        for file, by_emitter in worn.items():
            for i, words in by_emitter.items():
                if i < len(made['files'].get(file, [])):
                    worn_says(made['files'][file][i], words)
        if event:
            made['marks'] = marks
            if event in events.RETURNS:
                import import_letsgo_trade
                made['view'] = events.view(event, script, waza, import_letsgo_trade.camera)
        elif any(s['do'] == 'camera_file' for s in move['steps']):
            import import_letsgo_trade
            made['view'] = events.view(sequence[:5], script, waza, import_letsgo_trade.camera)
        if sounds:
            wwise.give_waves(move, *sounds, out_dir, 'lg')
    except MemoryError:                             # made again alone (make)
        raise
    except Exception as e:                          # the move keeps our look; Setup goes on
        print('  move not made:', sequence, type(e).__name__, e)
        return False
    stood = events.STAND_INS.get(number, ()) if stem else STAND_INS.get(number, ())
    made['move']['unread'] = [u for u in made['move']['unread'] if u['code'] not in stood]
    if 'open' in stood:         # drawn as nothing, its place kept: a child names its parent by place
        for emitters in made['files'].values():
            for e in emitters:
                if e.pop('open_card', False):
                    e['draw'] = 'none'
    if 'edges' in stood:
        stand_edges(made['files'])
    if 'black' in stood:
        leave_out(made['move'], made['models'], [n for n in made['models']
                                                 if black_part({n: made['models'][n]}, manifest.get('models', {}), lambda source: materials_of(waza, source), made['looks'])])
    why = [] if not gated else ['held by name'] if number in HELD else lacks(made['move'], made['files'], made['models'], made['states'],
                       black_part(made['models'], manifest.get('models', {}), lambda source: materials_of(waza, source), made['looks']),
                       unshaded_part(made['models'], manifest.get('models', {}), lambda source: materials_of(waza, source), out_dir),
                       'glint' not in stood and glint_part(made['models'], manifest.get('models', {}), lambda source: materials_of(waza, source),
                                                           lambda source, name: table_picture(waza, source, name, out_dir)))
    if why:      # named: a move left out in silence is a step that looks whole and is not
        print('  move held by its gate: %s: %s' % (sequence, ', '.join(why)))
        return False
    # The rest of the move plays without them.
    bare = bare_models(made['models'], out_dir, manifest.get('models', {}), lambda source: materials_of(waza, source), made['looks'])
    if bare:
        print('  models left undrawn (no pictures):', number, ', '.join(bare))
        files = [made['models'][n] for n in bare]
        leave_out(made['move'], made['models'], bare)
        made['animated'] = [f for f in made['animated'] if f not in files]
        made['looks'] = {f: look for f, look in made['looks'].items() if f not in files}
        made['states'] = {n: s for n, s in made['states'].items() if n not in bare}
    os.makedirs(os.path.join(out_dir, 'made'), exist_ok=True)
    with open(os.path.join(out_dir, 'made', into + '.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump(made, f, separators=(',', ':'))
    return True


_GIVEN = None      # what every unit of a worker needs (`_start`)


def _start(waza, out_dir, manifest, sounds, gated, sounds_in):
    """A unit's setting. In a worker process the decoder is made again from the banks' folder, and every picture and sound is
    written whole under a name of its own first: moves share them, and another worker may be reading."""
    global _GIVEN
    worker = multiprocessing.parent_process() is not None
    if worker:
        sounds = wwise.of_game(sounds_in) if sounds_in else None
        if sounds:
            sounds = (sounds[0], _whole_wave(sounds[1]))
        _save_whole()
    _GIVEN = (waza, out_dir, manifest, sounds, gated)


_WROTE = {}        # {a picture this worker saved in the unit at hand: its SHA-1}


def _save_whole():
    from PIL import Image
    save = Image.Image.save

    def whole(image, fp, format=None, **params):
        if not isinstance(fp, (str, os.PathLike)):
            return save(image, fp, format, **params)
        path = os.fspath(fp)
        part = '%s.%d.part' % (path, os.getpid())
        save(image, part, format or Image.registered_extensions()[os.path.splitext(path)[1].lower()], **params)
        with open(part, 'rb') as f:
            _WROTE[os.path.abspath(path)] = hashlib.sha1(f.read()).hexdigest()
        _place(part, path)
    Image.init()
    Image.Image.save = whole


def _place(part, path):
    """`part` becomes `path`, once and whole: moves share pictures, and another worker may be reading one or putting it in place.
    A picture that stands with the same bytes is left alone. Windows denies a read or a replace of a file another process holds, and
    a rename onto one that has just come to stand: each is asked again. A picture that stands and still cannot be written over is
    kept, so that the move is not lost for it (the pool makes such moves again, one after another)."""
    for _again in range(100):
        try:
            if not os.path.isfile(path):
                return os.rename(part, path)
            with open(part, 'rb') as a, open(path, 'rb') as b:
                same = a.read() == b.read()
            if same:
                return os.remove(part)
            return os.replace(part, path)
        except (PermissionError, FileExistsError):
            time.sleep(0.05)
    if os.path.isfile(path):
        return os.remove(part)
    os.replace(part, path)


def _whole_wave(decode):
    def whole(data, out):
        part = '%s.%d.part.wav' % (out, os.getpid())
        if not decode(data, part):
            return False
        _place(part, out)
        return True
    return whole


def _unit(unit):
    """(number, whether a file of it was made, whether one keeps our look, the lines it said, the pictures it saved) of one move:
    both turns of a two-turn move."""
    number, parts = unit
    _WROTE.clear()
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        got = [_one(*_GIVEN, number, sequence, into) for sequence, into in parts]
    return number, any(got), not all(got), said.getvalue(), dict(_WROTE)


def _side_by_side(given, units, workers):
    """[(number, made, keeps our look)] of `units`, in their order, by `workers` processes (None: as `par` sets them by the PC's
    cores and free memory). One process is the plain loop. Where two moves saved different pictures under one name, those moves
    are made once more here, one after another, so that the name holds what the last of them saved."""
    if not units:
        return []
    n = par.workers(len(units)) if workers is None else min(workers, len(units))
    if given[3] and not given[5]:      # a decoder handed in with no folder to make it again from stays in this process
        n = 1
    if n <= 1:
        _start(*given)
        return [(number, any(got), not all(got)) for number, got in
                ((number, [_one(*_GIVEN, number, sequence, into) for sequence, into in parts]) for number, parts in units)]
    told = set()

    def say(_i, _unit_, result):
        for line in result[3].splitlines():
            if line not in told:
                told.add(line)
                print(line, flush=True)
    handed = given[:3] + (None,) + given[4:]      # no decoder crosses to a worker (functions made inside wwise.of_game): `_start` makes it again
    results = par.run_ordered(_unit, units, n=n, memory=True, gate='moves', initializer=_start, initargs=handed, finished=say, again_alone=True,
                              again_name=lambda unit: 'move %s' % unit[0])
    names = {}
    for result in results:
        for path, sha in result[4].items():
            names.setdefault(path, set()).add(sha)
    twice = {path for path, shas in names.items() if len(shas) > 1}
    if twice:
        _start(*given)
        for unit, result in zip(units, results):
            if twice & set(result[4]):
                with contextlib.redirect_stdout(io.StringIO()):      # said once already
                    for sequence, into in unit[1]:
                        _one(*_GIVEN, unit[0], sequence, into)
    return [result[:3] for result in results]


def make(waza, out_dir, manifest, moves=None, sounds=None, sounds_in=None, workers=1):     # `moves`: others, to look at by hand
    """Writes made/<number>.json from the game's files under `waza` for Setup's list (`SETUP_MOVES`; `moves` None) or for `moves`;
    returns the numbers made. A move whose files do not read is left out (it keeps our look) and said."""
    setups, gated = moves is None, moves is None and SETUP_MOVES == 'gated'
    if setups:
        moves = of_the_game(sorted(int(k) for k in manifest['moves'])) if gated else list(MOVES)
        moves += sorted(manifest.get('statuses', {}))                   # a status's own, named by its sequence (es001)
        moves += sorted(manifest.get('events', {}))                     # the ball's light (events.py), named so too
    # A two-turn move has two files: `_attack` is its strike (made/<number>.json), the other its first turn (<number>_charge.json).
    wanted, halved, held = [], set(), set()
    for number in moves:
        name = number if isinstance(number, str) else 'ew%03d' % number
        if not isinstance(number, str) and os.path.isfile(os.path.join(waza, 'sequence', name + '_attack.bseq')):
            halved.add(number)
            wanted += [(number, name + '_attack', str(number)), (number, name, '%d_charge' % number)]
        else:
            wanted.append((number, name, str(number)))
    done = []
    by_number = {}
    for number, sequence, into in wanted:
        by_number.setdefault(number, []).append((sequence, into))
    units = list(by_number.items())
    given = (waza, out_dir, manifest, sounds, gated, sounds_in)
    seen = set()
    for number, made_ones, unmade in _side_by_side(given, units, workers):
        seen.add(number)
        if made_ones:
            done.append(number)
        if unmade:
            held.add(number)
    for number in halved & held:                 # one turn alone would play the charge as the hit: neither is kept
        for name in ('%d.json' % number, '%d_charge.json' % number):
            if os.path.isfile(os.path.join(out_dir, 'made', name)):
                os.remove(os.path.join(out_dir, 'made', name))
    done = [n for n in done if not (n in halved and n in held)]
    given_count = len(units)
    lost = [n for n, parts in units if n not in seen or n not in done and n not in held
            or n in done and not all(os.path.isfile(os.path.join(out_dir, 'made', into + '.json')) for _s, into in parts)]
    for n in lost:      # named, never a stop (R14): a move the step dropped itself keeps our look
        print('  move %s lost: no gate names it' % n)
    done = [n for n in done if n not in lost]
    if setups:
        lent = lend_moves(out_dir, done)
        done += lent
        prune(out_dir, 'letsgo', set(done))
        print('  moves: %d made of %d given (%d lent from a like move), %d held by name, %d lost'
              % (len(done), given_count, len(lent), len(held - set(lent) - set(lost)), len(lost)))
    return done
