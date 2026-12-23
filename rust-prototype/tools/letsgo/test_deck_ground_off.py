"""All piers by one rule, 3f: Let's Go's ground lay on the made decks (paving slabs and lawn over the planks). On deck cells and water cells every land
triangle is cut at the cells' edges, whatever its material; the bed under the sea and the land stay."""
import deck
import stand_in
import world_fit

WATER, LAWN, PLANK = 0x12B, 0x008, 0x1C5


def test_the_models_ground_is_cut_off_a_made_deck_and_the_water(tmp_path):
    from PIL import Image
    rows = ['~~~~', '.pp~', '~~~~']
    keys = {'~': (WATER, 'W'), '.': (LAWN, '.'), 'p': (PLANK, '.')}
    fm = dict(id='a', tiles=[''.join(keys[c][1] for c in r) for r in rows], cells=[keys[c][0] for r in rows for c in r], behaviors=[0] * 12,
              tilesets=['primary/general'])
    names = ('grass', 'tile01_01_area09', 'asphalt', 'floor_deck', 'deck_side', 'deck_kerb')
    pictures = {}
    for k in names:
        pictures[k] = str(tmp_path / (k + '.png'))
        Image.new('RGB', (8, 8), (90, 90, 90)).save(pictures[k])

    def slab(x0, x1, z0, z1, y):
        return [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
    faces = {'grass': [slab(-0.5, 3.5, 0.5, 1.5, 0.5)], 'tile01_01_area09': [slab(0.5, 2.5, 0.5, 1.5, 0.52)],
             'asphalt': [slab(-0.5, 3.5, -0.5, 2.5, -1.2)]}      # the last: a bed under the sea
    model = stand_in.write_faces(str(tmp_path / 'model.glb'), faces, pictures, {k: 1.0 for k in faces})
    deck.lay([model], fm, lambda x, z: 0.5, -0.5, pictures, {k: 1.0 for k in pictures}, str(tmp_path / 'a_deck.glb'), log=lambda s: None)

    def tris(word):
        return [t for _, mat, t in world_fit.glb_triangles(model, materials=True) if word in mat]
    assert not tris('tile01'), 'no paving on the planks'
    lawn = tris('grass')
    assert lawn and max(v[0] for t in lawn for v in t) <= 0.5 + 1e-6, 'the lawn ends where the deck begins'
    bed = tris('asphalt')
    assert max(v[0] for t in bed for v in t) == 3.5 and max(v[2] for t in bed for v in t) == 2.5, 'the bed stays under all of it'
