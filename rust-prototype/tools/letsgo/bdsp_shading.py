"""Brilliant Diamond: the shading look of a kind's materials (0.20.0, rule BD-12 made concrete as BD-25 to BD-27).

Pure Python, standard library only. The game's Let's Go material (src/letsgo_material.rs) reads six picture slots from a material's
extras.lg.tex: [base colour, shade colour (ColSdw0Tex), AmbientTex, LightTblTex, -, -], with shadow, rim and deep-shadow colours beside them
(tools/letsgo/char2glb.py `char_extras` writes them for Let's Go). Brilliant Diamond's materials carry the same property names
(bdsp-m1-m4-facts.md section 5; the feasibility converter wrote `_ConstantColorSd0` and `_RimColor` already), so the same slots are filled from them.

BD-25  The slots are _Col0Tex, _ColSdw0Tex, _AmbientTex, _LightTblTex, each written only when the material binds a real picture (not a 'dummy').
BD-26  Colours: shadow = _ConstantColorSd0 (else _ShadowColor), rim = _RimColor, deep shadow = _DeepShadowColor else the Let's Go default
       (0.49, 0.52, 0.7). A colour missing everywhere takes Let's Go's own default.
BD-27  OFF until the look test (R11): `shading_on()` is False unless the environment says FR3D_BDSP_SHADING=1. Off, the material is written as the
       feasibility test wrote it: the colour picture alone in slot 0, the flat BDSP look, which is also the shipped look until the test passes.
"""
import os

KIND_CHAR = 8
SLOT_PROPS = ('_Col0Tex', '_ColSdw0Tex', '_AmbientTex', '_LightTblTex')
# The shader's own colours for a property a material does not store (Unity stores only what differs from the shader's default).
DEFAULT_SHADOW, DEFAULT_RIM, DEFAULT_DEEP = (0.5, 0.5, 0.5), (1.0, 1.0, 1.0), (0.49, 0.52, 0.7)
RIM_GAINS = [0.55, 1.0, 0.35]       # Let's Go's own (char_extras)


def shading_on(env=None):
    return (os.environ if env is None else env).get('FR3D_BDSP_SHADING') == '1'


def first_colour(colours, names, default):
    for n in names:
        if n in colours:
            return list(colours[n][:3])
    return list(default)


def char_lg(shader, tex_index, colours, shaded=None):
    """The material's extras.lg. tex_index: {property name: the glTF texture index the importer wrote that picture as, or None/-1 when the
    material has no picture there}; colours: {property name: (r, g, b[, a])}. shaded: override (tests); default shading_on()."""
    on = shading_on() if shaded is None else shaded
    slots = [-1] * 6
    for i, prop in enumerate(SLOT_PROPS if on else SLOT_PROPS[:1]):
        t = tex_index.get(prop)
        slots[i] = -1 if t is None or t < 0 else int(t)
    return dict(kind=KIND_CHAR, shader=shader, tex=slots, cloud=-1, discard=0.0, blend5=False, side_uv=0, rim=list(RIM_GAINS),
                shadow=first_colour(colours, ('_ConstantColorSd0', '_ShadowColor'), DEFAULT_SHADOW),
                rim_color=first_colour(colours, ('_RimColor',), DEFAULT_RIM), base_color=[1, 1, 1],
                deep_color=first_colour(colours, ('_DeepShadowColor',), DEFAULT_DEEP), scroll=[0] * 8)


def pictures_wanted(shaded=None):
    """The properties whose pictures the reader should decode and write: the colour alone when shading is off."""
    return SLOT_PROPS if (shading_on() if shaded is None else shaded) else SLOT_PROPS[:1]
