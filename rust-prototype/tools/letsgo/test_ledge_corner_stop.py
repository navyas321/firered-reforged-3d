"""pewter-key-stop (12-22): the map run stopped on Pewter with "KeyError: (6700, 296, 6292)", a corner (tiles 33.5, 1.48, 31.46) the ledge-corner rule's own table
did not hold. Made-up triangles, no game files."""
import field_parts
import ledge_corner


def edge_tri(a, b):
    """A triangle whose one edge a-b reads as a profile edge (short sideways, rising); its other two run far sideways."""
    far = (a[0] + 2.0, a[1], a[2] + 2.0)
    return (0, (a, b, far))


def test_a_lone_end_beside_a_junction_is_read_past():
    junction = (33.5, 1.2, 31.46)
    ends = [(33.4, 1.48, 31.46), (33.5, 1.48, 31.46), (33.6, 1.48, 31.46)]
    # three profile edges meet at the junction: the walk from the first end stops there, and the next end has nowhere left to go
    assert ledge_corner.rings([edge_tri(junction, e) for e in ends]) == []


def test_a_maps_stop_says_where_it_happened(capsys):
    def looks_up_a_corner():
        return {}[(6700, 296, 6292)]
    said = []
    assert field_parts.attempt('pewter', looks_up_a_corner, said.append) == (False, None)
    assert said == ['STOP pewter: KeyError: (6700, 296, 6292)']
    out = capsys.readouterr().out
    assert 'looks_up_a_corner' in out and 'test_ledge_corner_stop.py:' in out
