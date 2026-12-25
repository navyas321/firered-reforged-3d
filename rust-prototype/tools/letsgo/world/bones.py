"""A point of a model's part in the model's own frame (read.py places furniture by it, the maker everything)."""
import gf2glb


def _turn(rx, ry, rz, p):
    x, y, z, w = gf2glb.quat_xyz(rx, ry, rz)
    tx, ty, tz = 2 * (y * p[2] - z * p[1]), 2 * (z * p[0] - x * p[2]), 2 * (x * p[1] - y * p[0])
    return (p[0] + w * tx + y * tz - z * ty, p[1] + w * ty + z * tx - x * tz, p[2] + w * tz + x * ty - y * tx)


def placed(bones, bone, p, direction=False):
    """`p`, given in the frame of part `bone`, in the model's own frame (each part's scale, turn and move, up to the root)."""
    seen = set()
    while 0 <= bone < len(bones) and bone not in seen:
        seen.add(bone)
        b = bones[bone]
        if not direction:      # (written out: this is run for every vertex of every model)
            s = b['scale']
            p = (p[0] * s[0], p[1] * s[1], p[2] * s[2])
        if any(b['rot']):
            p = _turn(*b['rot'], p)
        if not direction:
            t = b['trans']
            p = (p[0] + t[0], p[1] + t[1], p[2] + t[2])
        bone = b['parent']
    return tuple(p)
