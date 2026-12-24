"""The places of a standing world folder that a change of the maker's rule touches, so that only those are made again in it:

    python touched.py <assets/letsgo/world> <term> [<term> ...]      prints `zone,zone,...`, or `-` for none

That line is the maker's launcher's zone list (FR3D_LETSGO_WORLD_AREAS): those places' records go and the maker takes every other place a
record holds as it is, unless its zone file, what the layers ask of it or make_zone.MADE changed. A change that raises MADE still makes every
place; one of effects or sounds needs no list (they are written again on every run), and the second dress runs over all its places anyway.

A term names places by their zone files; several terms take any of them; `&` inside one asks for all of its parts:
    name:<pattern>   the zone's name (`*_elevator`)          kind:<kind>    its kind (`cave`, `room`, `town`, ...)
    floor:<kind>     a cell wears that floor kind (`ice`)     walls:<letter> a shut cell has that letter (`t` wood, `r` rock)
    added            a place Let's Go lacks (no source)"""
import fnmatch
import json
import os
import sys


def wears(zone, kind):
    letters = {letter for letter, named in zone.get('floor_kinds', {}).items() if named == kind}
    return any(letters & set(row) for row in zone.get('floor', []))


def has(name, zone, part):
    word, _, value = part.partition(':')
    if word == 'name':
        return fnmatch.fnmatchcase(name, value)
    if word == 'kind':
        return zone.get('kind') == value
    if word == 'floor':
        return wears(zone, value)
    if word == 'walls':
        return any(value in row for row in zone.get('walls', []))
    if part == 'added':
        return not zone.get('source')
    raise ValueError('no such term: %s' % part)


def zones(world, terms):
    """The names, sorted, of `world`'s zones that any of `terms` takes."""
    top, out = os.path.join(world, 'zones'), []
    for file in sorted(os.listdir(top)):
        if file.endswith('.json'):
            with open(os.path.join(top, file), encoding='utf-8') as f:
                zone = json.load(f)
            name = file[:-len('.json')]
            if any(all(has(name, zone, part) for part in term.split('&')) for term in terms):
                out.append(name)
    return out


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    print(','.join(zones(argv[0], argv[1:])) or '-')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
