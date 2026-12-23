import bdsp_place


class Obj:
    def __init__(self, path_id, kind, tt):
        self.path_id, self.tt, self.kind = path_id, tt, kind
        self.assets_file = type('A', (), {'name': 'cab-place', 'externals': []})()


class Fake:
    def __init__(self, objects):
        self.objects = {o.path_id: o for o in objects}

    def of_type(self, name):
        return [o for o in self.objects.values() if o.kind == name]

    def typetree(self, o):
        return o.tt

    def ref(self, owner, p):
        return self.objects.get(p['m_PathID']) if p['m_PathID'] else None


def p(path_id):
    return {'m_FileID': 0, 'm_PathID': path_id}


def v(*values):
    return dict(zip('xyzw', values))


def transform(path_id, go, parent, at, turn=(0, 0, 0, 1), scale=(1, 1, 1)):
    return Obj(path_id, 'Transform', dict(m_GameObject=p(go), m_Father=p(parent), m_Children=[], m_LocalPosition=v(*at), m_LocalRotation=v(*turn), m_LocalScale=v(*scale)))


def test_a_place_is_read_as_its_pieces_with_where_they_stand_and_what_they_wear():
    half = 0.5 ** 0.5      # a quarter turn about up
    scene = Fake([
        Obj(1, 'GameObject', dict(m_Name='room')), transform(11, 1, 0, (10, 0, 0), (0, half, 0, half)),
        Obj(2, 'GameObject', dict(m_Name='wall')), transform(12, 2, 11, (1, 0, 0), scale=(2, 2, 2)),
        Obj(3, 'Mesh', dict(m_Name='wall_mesh')), Obj(21, 'MeshFilter', dict(m_GameObject=p(2), m_Mesh=p(3))),
        Obj(4, 'Texture2D', dict(m_Name='rock_col')),
        Obj(5, 'Material', dict(m_Name='rock', m_SavedProperties=dict(m_TexEnvs=[['_MainTex', dict(m_Texture=p(4))], ['_Normal', dict(m_Texture=p(0))]]))),
        Obj(22, 'MeshRenderer', dict(m_GameObject=p(2), m_Materials=[p(5)])),
    ])
    pieces = bdsp_place.pieces(scene, 'cab-place')
    assert [(x['name'], x['mesh'], x['materials']) for x in pieces] == [('wall', 3, [{'name': 'rock', 'pictures': {'_MainTex': 4}}])]
    at = lambda q: [round(sum(row[i] * q[i] for i in range(3)) + row[3], 6) for row in pieces[0]['world'][:3]]
    assert at((0, 0, 0)) == [10, 0, -1] and at((1, 0, 0)) == [10, 0, -3]      # Unity's own axes: the parent's turn carries the child's place and x


def test_a_zone_s_walk_table_is_read_block_by_block_into_rows():
    block = lambda fill: {'Attributes': [fill] * 1024}
    first = block(8000)
    first['Attributes'][32 * 1 + 2] = 32128      # ice, blocked, at (2, 1)
    cells = bdsp_place.grid(2, [first, None, None, block(94000)])
    assert cells[1][2] == (32, True) and cells[0][0] == (8, False) and cells[32][32] == (94, False)
    assert cells[0][32] is None and len(cells) == 64 and len(cells[0]) == 64
