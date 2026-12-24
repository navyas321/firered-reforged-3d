"""Design 9a: what the game draws of each material setting Let's Go's field shaders set, and the mend where it does not. A made zone carries every
one (extras.lg_world); this is the list the material code is worked down (letsgo_material.rs, shaders/letsgo_field.wgsl).

DRAWN: the game draws it for a made zone today (through the made glTF or extras.lg). PART: drawn for some shaders, or only in part.
NOT: carried, not drawn; the words are the mend. NONE: nothing to draw (the game's own, or no look of its own).
"""

DRAWN, PART, NOT, NONE = 'drawn', 'part', 'not', 'none'


def _each(names, state, note):
    return {name: (state, note) for name in names.split()}


MAPS = {
    **_each('Texture01 TextureMap01 GrassTex01 Rock_tex CliffTex01', DRAWN, 'the first picture (gf2glb.choose)'),
    **_each('GroundTex01', DRAWN, 'the soil over the grass by the vertex weight; a cliff\'s top'),
    **_each('LightProjMap', PART, 'cloud shadow read, its scale and strength not (LightProjMapScaleU/V, ColorPow)'),
    **_each('NormalMap', DRAWN, 'the material\'s normal slot when switched on; water reads its own'),
    **_each('WaterNetTex01 WaterNetTex02', PART, 'water only, its own look'),
    **_each('WaterLightTex01 sky_tex', NOT, 'bound for water, never sampled: flecks and sky reflection in water_surface'),
    **_each('WaterLightTex02', NOT, 'no slot: a second fleck picture'),
    **_each('Texture02', PART, 'a tree\'s ramp (04, 05); on objects a see-through one with TextureBlendType 0 is laid over the first; the other kinds of blend are not'),
    **_each('Texture03 lightToonTable', NOT, 'bound for trees, not sampled: shade by the two ramps; places need them too'),
    **_each('ShadowToonTable', PART, 'objects read it; where it is flat white no face is shaded by direction (`flat`); trees not sampled'),
    **_each('GrassTex02 GroundTex02 GrassBlendTex', PART, 'laid over the first grass and soil by the blend picture, read at the ground\'s first coordinates x 0.3'),
    **_each('BlendTex', PART, 'its alpha says where soil lies and its colour tints the ground (the game: ground_whole)'),
    **_each('BorderTex', PART, 'the edge band, a layer of its own (extras.lg `edge`): the ground times it'),
    **_each('TextureMap02 green_blend', NOT, 'bound for grass, not sampled: the second layer and its blend'),
    **_each('Hilight light_line green_hikari', NOT, 'no slot: grass\'s highlight and its scrolling light line'),
    **_each('HighlightMap HightlightMap', PART, 'where the surface takes its light colour (make_zone `gleam`); not on trees or ground'),
    **_each('EmissionMap', PART, 'emissive texture of the made glTF, on FieldObjectShader_Emission alone'),
    **_each('LightMask_uv1 Mask_texture alpha01', NOT, 'no slot: mask by the second coordinates'),
    **_each('Reflection_tex', NOT, 'no slot: reflection picture'),
    **_each('DepthBuffer ParallaxMap ParallaxTexture01', NOT, 'no slot: depth (parallax) of floors'),
}

SWITCHES = {
    **_each('DiscardEnable TextureAlphaTestEnable', DRAWN, 'alpha mask'),
    **_each('RimLight', DRAWN, 'the rim in extras.lg'),
    **_each('CastShadow ReceiveShadow', DRAWN, 'extras.lg no_cast / no_receive (world_material.rs)'),
    **_each('NormalMap', DRAWN, 'switches the normal map on'),
    **_each('AutoShadow ShadowMapPrevEnable', NOT, 'what they switch is not found out'),
    **_each('DepthWrite DepthTest Overlay SkipMainRendering', NOT, 'the pipeline\'s depth state; a mesh left out'),
    **_each('FogEnable', NOT, 'the material\'s fog flag'),
    **_each('VertexColor', PART, 'vertex colours are always taken; leave them off when off'),
    **_each('CloudEnable', PART, 'the cloud picture is drawn whenever named'),
    **_each('TextureBlend EmissionMap Highlight HighlightMap LightDir_Hilight ParallaxMap ParallaxMapEnable ReflectionMap TextureLight', NOT,
            'switches the picture of its name on: each with that picture\'s mend'),
}

VALUES = {
    **_each('DiscardValuie CullMode', DRAWN, 'mask cut-off; both sides at 2'),
    **_each('Tex01_UV RimLight_Min RimLight_Max RimLight_Strength', DRAWN, 'extras.lg'),
    **_each('BlendMode', PART, '5 only; the others: the blend state by value'),
    **_each('tex01_U tex01_V tex02_U tex02_V Tex01_Translate_U Tex01_Translate_V Tex02_Translate_U Tex02_Translate_V', PART, 'carried to scroll_a/b, scrolled by water, gas and fire only'),
    **_each('Tex00_Scale_U Tex00_Scale_V Tex01_Scale_U Tex01_Scale_V Tex02_Scale_U Tex02_Scale_V Tex03_Scale_U Tex03_Scale_V Tex01_Rotate Tex02_Rotate UV_tex02 UV_tex03 tex03_U tex03_V Tex02_UV Tex03_UV UVSet01 scroll_U scroll_V Emission_UV ReflectionMap_UV', NOT,
            'each picture\'s own coordinates, tiling, turn and scroll'),
    **_each('TexBlendType TextureBlendType TexAlpha', NOT, 'how the second picture is laid'),
    **_each('LightSetNo', NOT, 'which of the zone\'s four lights (lights.json, seat 4\'s loader)'),
    **_each('LightProjMapColorPow LightProjMapScaleU LightProjMapScaleV', NOT, 'the cloud shadow\'s scale and strength'),
    **_each('Shadow_Max Shadow_Min Shadow_Strangth ShadowBias ShadowDisappear ShadowSampingScale', NOT, 'how deep and soft the shade is'),
    **_each('Intensity LightDir_Max LightDir_Min Camera_Light Max Min Strangth Strength GroundBlend ParallaxScale ParallaxScale1 Reflection_Level Reflection_tex_size', NOT,
            'the strength of the picture or light of its name'),
    **_each('HighrightMap_Val Hilight_Strength', PART, 'the highlight\'s strength (make_zone `gleam`)'),
    **_each('Emissive_Intensity', PART, 'the emissive factor\'s strength, up to 1; more is bloom'),
    **_each('MipMapBias', NOT, 'the sampler\'s level bias'),
    **_each('OnGameAlpha OnGameColorVal Priority PreMultiplieMode Transparent', NOT, 'what the game drives while playing, draw order and blend'),
}

COLORS = {
    **_each('Shadow_Color RimColor Base_Color1 Base_Color2 Color', PART, 'in extras.lg; the shade colour is the shaded side of people, foliage and what says `tint`'),
    **_each('ShadowColor LightColor lightColor DirlightColor', NOT, 'the shade\'s and light\'s tint'),
    **_each('EmissionColor', PART, 'the emissive factor, with the emissive picture'),
    **_each('Alpha_light', PART, 'shows where a ground\'s vertex is see-through'),
    **_each('Color01 Color02 GreenColor rimColor02', NOT, 'tree, grass and ground tints'),
    **_each('WaterLight_Color WaterNetTex01_Color WaterNetTex02_Color', PART, 'in extras.lg of a water sheet (net_color, light_color); the shader reads them with the water design\'s own piece'),
    **_each('OnGameColor', NOT, 'the tint the game sets while playing'),
}

SETTINGS = dict(maps=MAPS, switches=SWITCHES, values=VALUES, colors=COLORS)
