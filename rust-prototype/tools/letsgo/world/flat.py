"""The little of FlatBuffers that reading Let's Go's placement and light files takes. Offsets are into the file's bytes."""
import struct


def u32(b, o):
    return struct.unpack_from('<I', b, o)[0]


def table(b, o):
    """{field number: offset of the field} of the table at o."""
    vt = o - struct.unpack_from('<i', b, o)[0]
    n = struct.unpack_from('<H', b, vt)[0]
    out = {}
    for k in range((n - 4) // 2):
        off = struct.unpack_from('<H', b, vt + 4 + 2 * k)[0]
        if off:
            out[k] = o + off
    return out


def ref(b, p):
    """Where the offset stored at p leads."""
    return p + u32(b, p)


def vector(b, p):
    """The offsets of the tables of the vector the field at p leads to."""
    v = ref(b, p)
    return [ref(b, v + 4 + 4 * i) for i in range(u32(b, v))]


def number(b, t, k):
    """Field k of a table as a float; 0 when the file leaves it out."""
    return struct.unpack_from('<f', b, t[k])[0] if k in t else 0.0


def code(b, t, k):
    """Field k of a table as a 64-bit name code, or None."""
    return struct.unpack_from('<Q', b, t[k])[0] if k in t else None


def is_table(b, o):
    if o < 4 or o + 4 > len(b) or o % 4:
        return False
    vt = o - struct.unpack_from('<i', b, o)[0]
    if vt < 0 or vt + 4 > len(b) or vt % 2:
        return False
    size, data = struct.unpack_from('<HH', b, vt)
    return (4 <= size <= 64 and size % 2 == 0 and 4 <= data <= 256 and vt + size <= len(b)
            and all(struct.unpack_from('<H', b, vt + 4 + 2 * k)[0] < data for k in range((size - 4) // 2)))
