"""One Brilliant Diamond place as data, for the second dress (the maker of models/<zone>.sinnoh.glb). A reader only: it writes nothing.

What the maker must read, and where (measured on the game's own files, 12-23; bdsp_unity.py stays the only file that opens bundles):
  which bundle        Dpr/scriptableobjects/gamesettings, MapInfo.ZoneData: ZoneID, AssetBundleName, Attribute (the walk table), RenderSettings.
  the walk table      Width blocks wide, AttributeBlocks of 32 x 32 squares; a square is kind * 1000 + 128 if blocked (8 cave floor, 32 ice,
                      94 and 95 stairs). `grid`. It says where a shell's floor is and which pieces stand on blocked squares; it is never the
                      place's plan. That the blocks lie row by row is read off the table's Width, not yet seen on a picture.
  the pieces          the place's bundle: a tree of plain game objects (Transform), each drawn one with a MeshFilter and a MeshRenderer; no skin.
                      `pieces`. One unit is one square; walls 4 high, a stair 2 over 3. Unity is left-handed: the maker mirrors x.
  the materials       one shader, Delphis/Map/Standard: _MainTex, a normal map, a third picture, often a second layer and a blend picture.
                      Water (Delphis/Map/Water) is ours, not taken; a mirror picture is not taken.
  the light           not in the bundle (no lightmap, light or particles): our light for the place's kind.
  a mesh              `read_mesh`: positions, normals, UVs and one list of triangles a material, mirrored into our axes.
  the pictures        Texture2D through UnityPy's `.image` (only _MainTex is taken).
  which piece is what its object's name says it (`P_D_004_Floor_..`, `.._Wall_..`, `.._Cliff_..`, `.._Rock_..`, `.._Piller_..`; read in d07r0103,
                      d16r0101, d20r0101, ugspace36): world/sinnoh_dress.py `role_of`. Flat Rock plates in the Underground are floor tiles:
                      that kit's rule is still to be made, and so are the whole-room wall meshes of Stark and the temple on a plan of another shape.
The maker: world/sinnoh_dress.py, so far the ruin room of the Tanoby chambers."""
import bdsp_reader as br
import bdsp_unity as bu

SIDE = 32


def grid(wide, blocks):
    """rows of (kind, blocked), None where the table has no block, from `wide` blocks across; each block the table's typetree or None."""
    high = -(-len(blocks) // wide)
    rows = [[None] * (wide * SIDE) for _ in range(high * SIDE)]
    for n, block in enumerate(blocks):
        if block:
            for i, value in enumerate(block['Attributes']):
                rows[n // wide * SIDE + i // SIDE][n % wide * SIDE + i % SIDE] = (value // 1000, value % 1000 >= 128)
    return rows


def _local(t, q, s):
    x, y, z, w = q
    turn = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
    return [[turn[r][c] * s[c] for c in range(3)] + [t[r]] for r in range(3)] + [[0, 0, 0, 1]]


def _times(a, b):
    return [[sum(a[r][k] * b[k][c] for k in range(4)) for c in range(4)] for r in range(4)]


def _material(B, owner, pointer):
    found = B.ref(owner, pointer)
    if found is None:
        return None
    tt = B.typetree(found)
    pictures = {}
    for slot, env in tt['m_SavedProperties']['m_TexEnvs']:
        picture = B.ref(found, env['m_Texture'])
        if picture is not None:
            pictures[slot] = picture.path_id
    return dict(name=tt['m_Name'], pictures=pictures)


def pieces(B, cab):
    """[{name, world (4x4, rows, Unity's axes), mesh (path id), materials [{name, pictures {slot: path id}} or None]}] of the drawn objects."""
    trs = bu.transforms(B, cab)
    worlds = {}

    def world(path_id):
        if path_id not in worlds:
            tr = trs[path_id]
            own = _local(tr['t'], tr['q'], tr['s'])
            worlds[path_id] = _times(world(tr['parent']), own) if tr['parent'] in trs else own
        return worlds[path_id]

    meshes, worn = {}, {}
    for o in B.of_type('MeshFilter'):
        tt = B.typetree(o)
        go, mesh = B.ref(o, tt['m_GameObject']), B.ref(o, tt['m_Mesh'])
        if go is not None and mesh is not None:
            meshes[go.path_id] = mesh.path_id
    for o in B.of_type('MeshRenderer'):
        tt = B.typetree(o)
        go = B.ref(o, tt['m_GameObject'])
        if go is not None:
            worn[go.path_id] = [_material(B, o, m) for m in tt['m_Materials']]
    return [dict(name=tr['name'], world=world(k), mesh=meshes[tr['go']], materials=worn[tr['go']])
            for k, tr in sorted(trs.items()) if tr['go'] in meshes and tr['go'] in worn]


def surfaces(mesh, handled):
    """{positions, normals, uvs, triangles (one list a submesh)} of a static mesh and its processed MeshHandler, in our right-handed axes."""
    step = 2 if handled.m_Use16BitIndices else 4
    triangles = []
    for sm in mesh.m_SubMeshes:
        if sm.indexCount % 3:
            raise ValueError('a submesh holds %d indices, not whole triangles' % sm.indexCount)
        first = sm.firstByte // step
        idx = [handled.m_IndexBuffer[first + k] + sm.baseVertex for k in range(sm.indexCount)]
        triangles.append(br.convert_triangles([tuple(idx[k:k + 3]) for k in range(0, len(idx), 3)]))
    return dict(positions=[br.convert_vertex(v) for v in handled.m_Vertices], normals=[br.convert_vertex(br.unit(v)) for v in handled.m_Normals],
                uvs=[(u[0], 1.0 - u[1]) for u in handled.m_UV0], triangles=triangles)


def read_mesh(B, cab, path_id):
    """`surfaces` of the mesh a piece of `pieces` names."""
    _, handler = bu._unitypy()
    mesh = B.idx[(cab, path_id)].read()
    handled = handler(mesh)
    handled.process()
    return surfaces(mesh, handled)
