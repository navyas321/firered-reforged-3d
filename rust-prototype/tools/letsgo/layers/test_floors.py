"""The walk across a dungeon's floors (made-up zones): a door of the same area is walked through, one of another area is not."""
import floors


def made(zid, area, rows, doors):
    return {"zone": zid, "area": area, "width": len(rows[0]), "height": len(rows), "cells": rows, "spots": [], "joins": [],
            "doors": [{"id": "%s:door:%d" % (zid, i), "cells": [list(c)], "to": to, "arrive": list(a)} for i, (c, to, a) in enumerate(doors)]}


def test_the_floors_of_an_area_are_walked_through_and_another_area_is_not():
    data = {"low": made("low", "cave", [".#..", ".#.."], [((0, 0), "up", (0, 0))]),
            "up": made("up", "cave", ["...."], [((3, 0), "low", (3, 1)), ((1, 0), "town", (0, 0))]),
            "town": made("town", "town", ["..."], [((2, 0), "low", (2, 0))])}
    got = floors.reach(data, "low", (0, 1))
    assert (3, 1) in got and (0, 0) in got
    data["up"]["doors"] = data["up"]["doors"][1:]
    assert (3, 1) not in floors.reach(data, "low", (0, 1)), "the way through the town is no walk of this dungeon"
