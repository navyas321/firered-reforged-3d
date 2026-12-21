"""pallet-bank-end: the torn end of a bank. The game's own end piece of a bank (Pallet's block05_area02: top 0.35 where the lip beside it is 0.5, its toe bent
diagonally) is cut a step lower than the lip and slanted at its toe, so the end shows as a torn corner. `square_toe` takes the triangles of that ONE end piece and
the lip's top height and returns them with the top raised to the lip's (when the lip is over it by no more than a step) and the toe's diagonal squared. Pure over
triangles ([(x, y, z)] * 3); DECIDED FOR THE OWNER (12-21): the geometry reading stays. Read on the 1.3.1 files, the block05_area02 rims judge 'closed' (51), 'seam' (50) and open (2) with the skirt's lip rule too: the one end rim the rule moved ('inside the hill' to 'closed') gets no skirt either way, so the skirt reading changes nothing at Pallet and is dropped."""

CENTRE_STEP = 0.25      # the step the rule calls a real one (riser_skirt.CENTRE_STEP): a lip further over the piece is a different thing, left alone
TOE_BAND = 0.25         # how far back from the toe's outermost line a vertex still belongs to the diagonal
EPS = 1e-6


def square_toe(tris, lip_top, axis=0):
    """The piece's triangles, top matched to `lip_top` and the toe (its end along `axis`, 0 = x, 2 = z, at the larger coordinate) squared."""
    tris = [list(t) for t in tris]
    top = max(v[1] for t in tris for v in t)
    raised = 0 < lip_top - top <= CENTRE_STEP
    far = max(v[axis] for t in tris for v in t)
    out = []
    for t in tris:
        nt = []
        for v in t:
            v = list(v)
            if raised and abs(v[1] - top) < EPS:
                v[1] = lip_top
            if far - TOE_BAND <= v[axis] < far - EPS:      # on the diagonal's near end: out to the toe's line
                v[axis] = far
            nt.append(tuple(v))
        out.append(nt)
    return out
