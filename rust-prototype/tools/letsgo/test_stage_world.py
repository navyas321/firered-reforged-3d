"""The world stage run to its end as Setup runs it, on a made-up world of two small places FireRed has and Let's Go lacks. The reading of
Let's Go's files stands in (its zones are Let's Go's), and so does where its battles are fought; the layers, the added places, the maker
and the dress are the stage's own steps."""
import json

import import_letsgo_world as stage

SET = {'directed': [{'toward': [0.0, -1.0, 0.0]}], 'shadow': {'toward': [0.0, -1.0, 0.0]}}


def place(name, kind, tiles, warps):
    w, h = len(tiles[0]), len(tiles)
    return dict(id=name, name=name, spawn=[1, 1], tiles=tiles, cells=[1] * (w * h), behaviors=[0] * (w * h), terrains=[0] * (w * h),
                encounter_types=[0] * (w * h), indoor=kind == 'MAP_TYPE_INDOOR', map_type=kind, weather='WEATHER_NONE', allow_running=True,
                allow_escaping=False, allow_cycling=False, requires_flash=False, region_section='MAPSEC_NONE', floor_number=0, music=0,
                props=[], npcs=[], signs=[], hidden_items=[], coords=[], warps=warps, dynamic_warps=[], connections=[], source=name,
                alt_layouts=[], border=[1, 1, 1, 1], tilesets=['primary/general', 'primary/general'], door_metatiles={}, tree_metatiles=[],
                bush_metatiles=[], fence_metatiles=[], stone_metatiles=[])


def reader(romfs, world, say):
    import os
    os.makedirs(os.path.join(world, 'zones'), exist_ok=True)
    for name, data in (('lights.json', {'sets': {'default': SET, 'room': SET, 'dungeon': SET}}),
                       ('index.json', {'format': 1, 'zones': [], 'areas': {}, 'start': None})):
        with open(os.path.join(world, name), 'w', encoding='utf-8') as f:
            json.dump(data, f)


def test_the_world_stage_makes_its_places_to_the_end(tmp_path, monkeypatch):
    hall = place('made_hall', 'MAP_TYPE_INDOOR', ['XXXXX', 'X...X', 'X...X', 'XXXXX'], [{'at': [2, 2], 'map': 'made_yard', 'to': [2, 1], 'source_index': 0}])
    yard = place('made_yard', 'MAP_TYPE_ROUTE', ['XXXXX', 'X...X', 'X...X', 'XXXXX'], [{'at': [2, 1], 'map': 'made_hall', 'to': [2, 2], 'source_index': 0}])
    data = tmp_path / 'data'
    data.mkdir()
    (data / 'world.json').write_text(json.dumps({'maps': [hall, yard], 'respawns': [], 'town_map': {}, 'metatile_attributes': {'primary/general': [0, 0]}}))
    (data / 'field.json').write_text('{}')
    monkeypatch.setattr(stage.arenas, 'read', lambda romfs: {})
    said = []
    out = tmp_path / 'assets' / 'letsgo'
    refused = stage.make(str(tmp_path / 'romfs'), str(out), say=said.append, steps=(reader, stage.layers, stage.added, stage.maker, stage.dress))
    assert refused == [], said
    world = out / 'world'
    listed = sorted(p.relative_to(world).as_posix() for p in world.rglob('*') if p.is_file())
    assert [p for p in listed if not p.startswith(('pictures/', 'pieces/'))] == [
        'effects.json', 'index.json', 'layers/made_hall.json', 'layers/made_yard.json', 'lights.json', 'models/made_hall.json',
        'models/made_yard.json', 'whole', 'zones/made_hall.json', 'zones/made_yard.json']
    assert any(p.startswith('pieces/') for p in listed) and any(p.startswith('pictures/') for p in listed)
    assert json.loads((world / 'index.json').read_text())['zones'] == ['made_hall', 'made_yard']
