"""Brilliant Diamond (0.20.0, the importer finished and switched on): the model's own height, measured from the made .glb, for the size
it is drawn at in the game.

Let's Go's importer draws each kind at `drawn_height` of its model's own height (import_letsgo_pokemon.drawn_height: the first Idle
frame, the whole body, decisions D-16 and D-33). A Brilliant Diamond model is measured the same way here: every skinned mesh the file
holds that the idle shows, posed by its own skin at the first frame of the Idle clip, from its lowest to its highest point. The game then
draws the model at `scale` = drawn height / own height (models.rs `model_from_entry`: `scale`), so a kind from Brilliant Diamond stands
beside the first 151 at the size Let's Go's rule gives a model of its height.
"""
import numpy as np

import stride_speed as ss


class MeasureError(Exception):
    pass


def skinned_meshes(rig):
    """[(joints, inverse binds [J,4,4], positions [V,3], joints [V,4], weights [V,4])] of every skinned mesh node the idle shows (a node
    the idle hides is marked extras.lg_hidden by bdsp_reader.write_model)."""
    out = []
    for n in rig.nodes:
        if 'skin' not in n or 'mesh' not in n or (n.get('extras') or {}).get('lg_hidden'):
            continue      # (a mesh the idle hides is written with extras.lg_hidden: bdsp_reader.write_model)
        skin = rig.j['skins'][n['skin']]
        ibm = ss.accessor(rig.j, rig.b, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
        for prim in rig.j['meshes'][n['mesh']]['primitives']:
            at = prim['attributes']
            if 'JOINTS_0' not in at or 'WEIGHTS_0' not in at:
                raise MeasureError('mesh %s has a primitive with no skin' % rig.j['meshes'][n['mesh']].get('name', n['mesh']))
            out.append((skin['joints'], ibm, ss.accessor(rig.j, rig.b, at['POSITION']),
                        ss.accessor(rig.j, rig.b, at['JOINTS_0']).astype(int), ss.accessor(rig.j, rig.b, at['WEIGHTS_0'])))
    return out


def own_height(path, clip='Idle'):
    """The model's height in metres at the first frame of `clip`: the highest posed vertex less the lowest, over every skinned mesh."""
    rig = ss.Rig(path)
    if clip not in rig.clips:
        raise MeasureError('%s has no %s clip' % (path, clip))
    _, tracks = rig.clips[clip]
    meshes = skinned_meshes(rig)
    if not meshes:
        raise MeasureError('%s has no skinned mesh' % path)
    cache = {}
    lo, hi = np.inf, -np.inf
    for joints, ibm, pos, jts, wts in meshes:
        skinm = np.stack([rig.world(nd, tracks, 0.0, cache) @ ibm[k] for k, nd in enumerate(joints)])
        hom = np.hstack([pos, np.ones((len(pos), 1))])
        acc = np.zeros((len(pos), 4))
        for c in range(jts.shape[1]):
            acc += wts[:, c, None] * np.einsum('nij,nj->ni', skinm[jts[:, c]], hom)
        ys = acc[:, 1]
        lo, hi = min(lo, float(ys.min())), max(hi, float(ys.max()))
    if not hi > lo:
        raise MeasureError('%s stands no height at the first frame of %s' % (path, clip))
    return hi - lo
