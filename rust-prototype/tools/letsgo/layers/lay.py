"""The layers' files where the game's loader reads them, in one command (from tools/letsgo):

    python layers/lay.py <the game's assets/letsgo/world> <the game's data folder (world.json, field.json)>

Zones that are not there are read first (world.read, wave 0's six; Let's Go's folder from FIRERED_LETSGO_ROMFS). Writes <world>/layers/<zone>.json (FORM.md)."""
import json
import os
import sys

import alias
import anchors
import asked
import audience
import close
import gates
import met
import off_table
import own_people
import pads
import poses
import bed_row
import centre
import unseen_walls
import walks
import way
import plan


def lay(world, data, read, rows=alias.ROWS, only=None):
    if not os.path.exists(os.path.join(world, "index.json")):
        read(world)
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    with open(os.path.join(data, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    got = plan.run(world, maps, rows, field, only=only)      # `only`: a run of named places lays theirs (plan.wanted)
    plan.write(got, world)
    left = close.lay(world, maps, field, rows)
    gates.signs_on_doors_of(world)
    mine = own_people.lay(world, maps)
    mine += pads.keep_rooms_world(world, maps) + met.mend_world(world, data)
    mine += anchors.penned_world(world, maps)
    anchors.creatures_world(world, maps)      # what stood.py lays no copy beside
    mine += anchors.off_rocks_world(world)      # last: the passes above place people too
    mine += gates.off_gates_of(world, maps) + gates.apart_of(world)
    mine += anchors.flanked_world(world, maps, alias.read(rows))      # after the passes that move a person
    mine += way.clear(world, maps)      # before a stand shuts a cell: a ball of a pocket stands in no one-wide way
    mine += off_table.stand_under(world, maps)
    mine += poses.lay(world, maps) + audience.lay(world) + unseen_walls.lay(world, maps) + bed_row.lay(world) + close.turned_world(world, maps)
    mine += anchors.walk_ends_world(world, maps, lambda place: walks.read(place, field).walks)      # the last to move a person
    mine += centre.front_world(world)      # nobody where the PC is used from, whoever moved him there
    mine += walks.ground_ends(world)      # after the last pass that shuts a cell
    mine += gates.unwritten_of(world, maps, field)      # after every pass that moves a gate or shuts a cell
    mine += gates.ways_shut_of(world, maps, field)      # after every pass that moves a gate
    gates.mark_ours(world)      # after every pass that places a piece
    mine.append(asked.lay(world, maps))      # after every pass that moves a person or shuts a cell
    return "\n".join([plan.report(got)] + left + mine)


def _read(world):
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from world import plates, read
    read.make(os.environ["FIRERED_LETSGO_ROMFS"], world)
    plates.write(os.environ["FIRERED_LETSGO_ROMFS"], world)


if __name__ == "__main__":
    print(lay(sys.argv[1], sys.argv[2], _read))
