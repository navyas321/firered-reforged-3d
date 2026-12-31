"""BUG-5e1a7c34: where FireRed's worn earth lies under a cave's way out, the way's light is added over it and the patch is seen through it
(drawn as a sheet of its own colour it lay on the patch as a flat pale band, leaving two brown strips). All places made up."""
import json
import os
import struct

import make_zone


def room(patches=()):
    rows = ['##########', '#........#', '#........#', '##########']
    doors = [dict(id='made_up:door:0', cells=[[4, 2]], dir='south', to='made_up')]
    return dict(zone='made_up', kind='cave', width=10, height=4, cells=rows, doors=doors, heights=[[50] * 10 for _ in range(4)],
                worn_patches=[list(p) for p in patches])


class Sheets:
    low = {'pieces/sheet.glb': 0.005}

    def way_sheet(self):
        return 'pieces/sheet.glb', {'pieces/sheet.png'}, 5.0, 3.0

    def added(self, uri):
        self.low['pieces/added.glb'] = self.low[uri]
        return 'pieces/added.glb'


def test_the_light_over_a_worn_patch_is_added_light_and_lies_above_it():
    (row,), files = make_zone.way_sheets(room(), Sheets())
    assert row['model'] == 'pieces/sheet.glb'
    (row,), files = make_zone.way_sheets(room([(3, 1)]), Sheets())
    assert row['model'] == 'pieces/added.glb' and 'pieces/added.glb' in files and 'pieces/sheet.glb' not in files
    floor, patch = 0.5, 0.012      # made_gates' worn_patch lies this far above its floor
    assert row['at'][1] + 0.005 > floor + patch, 'an added light writes no depth: under the patch it would not be seen'
    (row,), _ = make_zone.way_sheets(room([(7, 0)]), Sheets())
    assert row['model'] == 'pieces/sheet.glb', 'a patch beside the way leaves the light as it was'


def test_the_added_copy_of_a_sheet_says_add_in_its_material(tmp_path):
    j = dict(asset=dict(version='2.0'), materials=[dict(name='bm_comlight01_01', alphaMode='BLEND', extras=dict(lg=dict(blend5=True)))])
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    (tmp_path / 'pieces').mkdir()
    (tmp_path / 'pieces' / 'sheet.glb').write_bytes(struct.pack('<4sII', b'glTF', 2, 12 + 8 + len(text) + 8 + 4)
                                                    + struct.pack('<I4s', len(text), b'JSON') + text + struct.pack('<I4s', 4, b'BIN\0') + b'\0' * 4)
    pieces = make_zone.Pieces('', str(tmp_path), str(tmp_path))
    pieces.low['pieces/sheet.glb'] = 0.005
    uri = pieces.added('pieces/sheet.glb')
    assert uri != 'pieces/sheet.glb' and pieces.low[uri] == 0.005 and os.path.isfile(tmp_path / uri)
    data = (tmp_path / uri).read_bytes()
    size = struct.unpack_from('<I', data, 12)[0]
    (material,) = json.loads(data[20:20 + size])['materials']
    assert material['extras']['lg'] == dict(blend5=True, blend='add')
