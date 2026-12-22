"""BUG-48d7ae15 (Navel Rock outside): a bank face ran to the mesa's top through the cliff that stands on the same edge. Made-up triangles."""
import wet_rules

FACE = ((2.0, 5.5), (3.0, 5.5), 2.46, 2.46, -0.8, (0, 1))


def cliff(lo, hi):
    return [(2.5 + dx, 5.45, y, y + 0.3) for dx in (-0.2, 0.0, 0.2) for y in [lo + 0.3 * i for i in range(int((hi - lo) / 0.3))]] + [(2.5, 5.5, hi - 0.3, hi)]


def test_under_a_cliff_the_face_ends_over_the_cliffs_foot():
    got = wet_rules.under_the_cliff(FACE, cliff(-0.2, 2.46))
    assert got[2] == got[3] and abs(got[2] + 0.1) < 1e-9 and got[4:] == FACE[4:] and got[:2] == FACE[:2]


def test_without_a_cliff_to_its_top_the_face_stays():
    assert wet_rules.under_the_cliff(FACE, []) == FACE
    assert wet_rules.under_the_cliff(FACE, cliff(-0.2, 0.7)) == FACE, 'a low rock covers no face'
    assert wet_rules.under_the_cliff(FACE, [(9.0, 9.0, -0.2, 2.46)]) == FACE, 'a cliff elsewhere'
    low = FACE[:2] + (0.0, 0.0) + FACE[4:]
    assert wet_rules.under_the_cliff(low, cliff(-0.2, 0.1)) == low, 'a plain bank'
