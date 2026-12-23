"""The second dress (the Sinnoh pieces) of FireRed's added places: which set of pieces and how sure the match is, in the layer alone
(reports/second-dress-58-1223.md). The plan is the same with and without it: a dress maker reads the zone and writes a model beside the zone's."""
import re

RULES = ((r"mt_ember_.*", "stark", "B"), (r"icefall_cave_.*", "icefall", "B slide, C rest"), (r"resort_gorgeous_house", "villa", "C"),
         (r"lost_cave_.*", "turnback", "B"), (r"dotted_hole_.*|tanoby_key", "ruin_hall", "B"), (r"tanoby_ruins_.*_chamber", "ruin_room", "A"),
         (r"trainer_tower_(lobby|\df)", "battle_tower", "B"), (r"navel_rock_summit", "spear_pillar", "B"), (r"navel_rock_base", "legend_room", "B"))


def of(place):
    """{"set", "grade"} of the FireRed place, else None. A grade may say which part it is for (the ice caves' slide)."""
    return next(({"set": pieces, "grade": grade} for name, pieces, grade in RULES if re.fullmatch(name, place["id"])), None)
