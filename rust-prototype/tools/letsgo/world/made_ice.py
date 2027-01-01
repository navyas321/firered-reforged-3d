"""The ice of an added place (FORM.md, "The made ground"), made by rule: Let's Go has no such place. One ice for both dresses: a sheet whose
picture runs on over four cells, a frost strip where it meets what is not ice, and the cracks of a thin cell stepped on. Every number is fixed,
so the pictures are the same every run. No file of the game's is read."""
import os
import random

import numpy as np
import tempfile

from PIL import Image, ImageChops, ImageDraw

REPEAT = 0.25      # the sheet's picture over a cell: one picture over four
FROST = 0.14       # cells: how wide the strip along the ice's edge
SIZE = 256
GROWTH = 0.4       # cells: how wide the strip the growth's blobs reach into (FireRed's edge wanders by about half a tile)
SNOWED = 'icefall_cave_'      # the places FireRed draws icy: snow on their high ground, a pale ice floor below (BUG-5e1a7c4b)
# Let's Go's own numbers for the rim light of Lorelei's room's pillars, and the emission its cave crystals are drawn with
RIM = dict(RimLight_Min=0.37, RimLight_Max=0.67, RimLight_Strength=0.4)
RIM_COLOUR = (0.89, 0.89, 0.89, 1.0)


def _around(draw, points, colour, width):
    """A line drawn so that the picture meets itself at its edges."""
    for dx in (-SIZE, 0, SIZE):
        for dy in (-SIZE, 0, SIZE):
            draw.line([(x + dx, y + dy) for x, y in points], fill=colour, width=width)


def _streaks():
    """(the mask of the light streaks, of the darker veins)."""
    rng = random.Random(7)
    light, veins = Image.new('L', (SIZE, SIZE), 0), Image.new('L', (SIZE, SIZE), 0)
    draw = ImageDraw.Draw(light)
    for _ in range(14):
        x, y, long = rng.randrange(SIZE), rng.randrange(SIZE), rng.randrange(40, 110)
        _around(draw, [(x, y), (x + long, y - long // 2)], rng.randrange(90, 200), rng.randrange(1, 5))
    draw = ImageDraw.Draw(veins)
    for _ in range(6):
        points = [(rng.randrange(SIZE), rng.randrange(SIZE))]
        for _ in range(3):
            points.append((points[-1][0] + rng.randrange(-40, 41), points[-1][1] + rng.randrange(-40, 41)))
        _around(draw, points, 255, 2)
    return light, veins


def sheet_picture():
    light, veins = _streaks()
    sheet = Image.new('RGB', (SIZE, SIZE), (178, 212, 240))
    sheet = Image.composite(Image.new('RGB', sheet.size, (240, 250, 255)), sheet, light)
    return Image.composite(Image.new('RGB', sheet.size, (160, 196, 228)), sheet, veins).convert('RGBA')


def glow_picture():
    """What the ice gives of itself, so it stays pale in a dim cave: a third of the sheet, its streaks in full."""
    sheet = sheet_picture().convert('RGB')
    return Image.composite(sheet, sheet.point(lambda v: v // 3), _streaks()[0]).convert('RGBA')


def snow_picture():
    """The floor of an ice cave that is no ice to walk on: white with pale blue drifts, no streak, so the bluer sheet is seen on it."""
    rng = random.Random(13)
    drifts, grain = Image.new('L', (SIZE, SIZE), 0), Image.new('L', (SIZE, SIZE), 0)
    draw = ImageDraw.Draw(drifts)
    for _ in range(26):
        x, y, wide = rng.randrange(SIZE), rng.randrange(SIZE), rng.randrange(14, 44)
        _around(draw, [(x, y), (x + wide, y + rng.randrange(-8, 9))], rng.randrange(60, 150), rng.randrange(6, 16))
    draw = ImageDraw.Draw(grain)
    for _ in range(700):
        draw.point((rng.randrange(SIZE), rng.randrange(SIZE)), fill=rng.randrange(120, 256))
    out = Image.composite(Image.new('RGB', drifts.size, (196, 216, 236)), Image.new('RGB', drifts.size, (232, 240, 248)), drifts)
    return Image.composite(Image.new('RGB', out.size, (255, 255, 255)), out, grain).convert('RGBA')


def floor_picture():
    """The floor of an ice cave as FireRed draws it: a pale grey-blue ice with a breath of lilac, small flecks, no streak, darker than the snow
    above it and less blue than the thin sheet (BUG-5e1a7c4b: a lavender read violet under the cave's light)."""
    rng = random.Random(19)
    out = Image.new('RGB', (SIZE, SIZE), (184, 198, 214))
    draw = ImageDraw.Draw(out)
    for _ in range(520):
        x, y, wide = rng.randrange(SIZE), rng.randrange(SIZE), rng.randrange(2, 5)
        draw.ellipse((x, y, x + wide, y + wide), fill=rng.choice(((170, 184, 202), (176, 190, 208), (200, 212, 226))))
    return out.convert('RGBA')


def growth_picture():
    """The growth FireRed draws on an icy cave's floor, in the pale greens of Let's Go's Seafoam grass: small leaf strokes, no streak."""
    rng = random.Random(23)
    out = Image.new('RGB', (SIZE, SIZE), (178, 214, 160))
    draw = ImageDraw.Draw(out)
    for _ in range(1100):
        x, y, long = rng.randrange(SIZE), rng.randrange(SIZE), rng.randrange(3, 9)
        _around(draw, [(x, y), (x + long, y - rng.randrange(-long, long + 1))], rng.choice(((150, 196, 140), (164, 206, 148), (204, 232, 186))), 2)
    return out.convert('RGBA')


def growth_edge_picture():
    """A cell's frame in the growth's own picture, round blobs toward the middle and clear inside: the strip the growth throws onto the
    floor beside it, each side reading its own edge (BUG-5e1a7cbe)."""
    out = growth_picture()
    rng = random.Random(31)
    t = (np.arange(SIZE) + 0.5) / SIZE
    # how far each side's growth reaches at each place along it: a large and a small round blob to the cell, which run on past its end
    reach = []
    for side in range(4):
        deep = np.full(SIZE, 0.09)
        for middle, half, most in ((0.3, 0.24, GROWTH - 0.03), (0.74, 0.2, 0.25)):
            middle += rng.uniform(-0.04, 0.04)
            away = (t - middle + 0.5) % 1 - 0.5
            deep = np.maximum(deep, most * np.sqrt(np.clip(1 - (away / half) ** 2, 0, 1)))
        reach.append(deep)
    y, x = np.mgrid[0:SIZE, 0:SIZE]
    from_edge = np.stack([t[y], 1 - t[y], t[x], 1 - t[x]])      # top, bottom, left, right
    near = from_edge.argmin(0)      # a corner is shared along its diagonal: each side reads its own blobs
    deep = np.stack([reach[0][x], reach[1][x], reach[2][y], reach[3][y]])
    alpha = Image.fromarray(((from_edge.min(0) < np.take_along_axis(deep, near[None], 0)[0]) * 255).astype(np.uint8), 'L')
    out.putalpha(alpha)
    return out


def frost_picture():
    """A cell's frame, white along every side with a ragged inner edge and clear inside: the strip on any side reads its own edge of it."""
    rng = random.Random(11)
    alpha = Image.new('L', (SIZE, SIZE), 0)
    draw = ImageDraw.Draw(alpha)
    wide, step = int(SIZE * FROST), 8
    for at in range(0, SIZE, step):
        for side in range(4):
            deep = rng.randrange(wide // 2, wide)
            box = [(at, 0, at + step, deep), (at, SIZE - deep, at + step, SIZE), (0, at, deep, at + step), (SIZE - deep, at, SIZE, at + step)][side]
            draw.rectangle(box, fill=255)
    out = Image.new('RGBA', (SIZE, SIZE), (246, 251, 255, 0))
    out.putalpha(alpha)
    return out


def cracks_picture():
    """Lines that start off the middle, branch and run out to the cell's edges: dark blue with a white flank."""
    rng = random.Random(5)
    start = (int(SIZE * 0.42), int(SIZE * 0.56))
    lines = []

    def run(a, b, branch):
        points = [a]
        for n in range(1, 5):
            t = n / 4
            jitter = 0 if n == 4 else 14
            points.append((a[0] + (b[0] - a[0]) * t + rng.randrange(-jitter, jitter + 1), a[1] + (b[1] - a[1]) * t + rng.randrange(-jitter, jitter + 1)))
        lines.append((points, 4 if branch else 2))
        if branch:
            run(points[2], (min(SIZE, max(0, points[2][0] + rng.randrange(-90, 91))), min(SIZE, max(0, points[2][1] + rng.randrange(-90, 91)))), False)
    for end in ((SIZE * 0.3, 0), (SIZE, SIZE * 0.35), (SIZE * 0.68, SIZE), (0, SIZE * 0.7)):
        run(start, end, True)
    dark, flank = Image.new('L', (SIZE, SIZE), 0), Image.new('L', (SIZE, SIZE), 0)
    for points, width in lines:
        ImageDraw.Draw(flank).line([(x + width, y + width) for x, y in points], fill=255, width=width)
        ImageDraw.Draw(dark).line(points, fill=255, width=width)
    out = Image.composite(Image.new('RGBA', (SIZE, SIZE), (44, 84, 136, 255)), Image.composite(
        Image.new('RGBA', (SIZE, SIZE), (248, 252, 255, 255)), Image.new('RGBA', (SIZE, SIZE), (248, 252, 255, 0)), flank), dark)
    out.putalpha(ImageChops.lighter(dark, flank).point(lambda v: 255 if v > 127 else 0))
    return out


def _entry(name, maps, glow=False, cut=False):
    """(the model's material, its settings) of one of the ice's materials over the pictures `maps` [(slot, picture)]."""
    shader = 'FieldObjectShader_Emission' if glow else 'FieldObjectShader'
    switches = dict(RimLight=True) if glow else {}
    values = dict(RIM, Emissive_Intensity=1.0) if glow else {}
    if cut:
        switches, values = dict(DiscardEnable=True), dict(DiscardValuie=0.5)
    colours = dict(RimColor=RIM_COLOUR, EmissionColor=(1.0, 1.0, 1.0, 1.0)) if glow else {}
    said = dict(name=name, shader=shader, switches=switches, values=values, colors=colours)
    return maps, said


def _model(entries):
    """(model materials, settings, picture names) of `entries` [_entry]'s returns."""
    names = [picture for maps, _ in entries for _, picture in maps]
    materials = [dict(said, maps=[(slot, names.index(picture)) for slot, picture in maps]) for maps, said in entries]
    settings = [dict(said, render={}, maps=[dict(slot=slot, picture=picture, sampler={}) for slot, picture in maps]) for maps, said in entries]
    return dict(textures=names, materials=materials), settings


BAND = (0.744, 0.744, 0.721)      # FireRed's darker band of a pale floor (tile 0x281) over that floor (0x2FC), a channel each


def pale_picture(tone=(1, 1, 1)):
    """The paler stone of a cave's floor (the ring round a gem's stone, the Dotted Hole's platform): flat pale stone, small flecks."""
    rng = random.Random(17)
    out = Image.new('RGB', (SIZE, SIZE), (222, 222, 212))
    draw = ImageDraw.Draw(out)
    for _ in range(420):
        x, y, wide = rng.randrange(SIZE), rng.randrange(SIZE), rng.randrange(2, 6)
        draw.ellipse((x, y, x + wide, y + wide), fill=rng.choice(((204, 204, 194), (212, 212, 202), (234, 234, 226))))
    return out.point([round(v * t) for t in tone for v in range(256)]).convert('RGBA')


def band_picture():
    """FireRed's band of a pale floor is mottled (tile 0x281): the pale stone at BAND, its flecks darker and lighter than its own ground."""
    picture = pale_picture(BAND).convert('RGB')
    rng = random.Random(29)
    draw = ImageDraw.Draw(picture)
    for _ in range(900):
        x, y, wide = rng.randrange(SIZE), rng.randrange(SIZE), rng.randrange(2, 5)
        draw.ellipse((x, y, x + wide, y + wide), fill=rng.choice(((132, 132, 122), (146, 146, 134), (188, 188, 174), (200, 200, 186))))
    return picture.convert('RGBA')


def pale_material(tone=(1, 1, 1)):
    """(model of the material `stone_pale`, its settings, {name: picture})."""
    model, settings = _model([_entry('stone_pale', [('Texture01', 'stone_pale')])])
    return model, settings, dict(stone_pale=pale_picture(tone))


def material(snow=False):
    """(model of the materials `ice_made` and `ice_frost`, their settings, {name: picture})."""
    entries = [_entry('ice_made', [('Texture01', 'ice_made'), ('EmissionMap', 'ice_glow')], glow=True),
               _entry('ice_frost', [('Texture01', 'ice_frost')], cut=True)]
    pictures = dict(ice_made=sheet_picture(), ice_glow=glow_picture(), ice_frost=frost_picture())
    if snow:
        entries += [_entry(name, [('Texture01', name)]) for name in ('ice_snow', 'ice_floor', 'ice_growth')]
        entries += [_entry('ice_growth_edge', [('Texture01', 'ice_growth_edge')], cut=True)]
        pictures.update(ice_snow=snow_picture(), ice_floor=floor_picture(), ice_growth=growth_picture(), ice_growth_edge=growth_edge_picture())
    model, settings = _model(entries)
    return model, settings, pictures


def saved(pictures, folder=None):
    folder = folder or tempfile.mkdtemp()
    for name, picture in pictures.items():
        picture.save(os.path.join(folder, name + '.png'))
    return folder


def step_edge():
    """(model, settings, texture folder) of the dark edge of a flight's steps (made_ground's `nose`): one dark brown picture."""
    model, settings = _model([_entry('step_edge', [('Texture01', 'step_edge')])])
    return model, settings, saved(dict(step_edge=Image.new('RGBA', (8, 8), (78, 54, 36, 255))))


def own(kind):
    """(model, settings, texture folder) of `ice_cracked`: one face over the cell, a hair over the sheet."""
    import made_ground
    materials, settings = _model([_entry('ice_cracks', [('Texture01', 'ice_cracks')], cut=True)])
    quad = ((-0.5, 0.008, -0.5), (-0.5, 0.008, 0.5), (0.5, 0.008, 0.5), (0.5, 0.008, -0.5))
    model = made_ground.model_of({kind: [quad]}, {kind: (0, {3: [(1, 0, 0.5), (0, 1, 0.5)]}, 1.0)}, materials)
    return model, settings, saved(dict(ice_cracks=cracks_picture()))
