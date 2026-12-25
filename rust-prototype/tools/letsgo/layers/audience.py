"""The people in a gym's stands: every seated spot of Let's Go's that names a model (world/spots.py) and that nobody of FireRed's was
laid on, as the layer's `audience`. They sit, say nothing and are not walked to."""
import json
import os

# the owner's pick of 12-23: Let's Go's Jessie and James are left out, so her seat in Viridian stays empty
LEFT_OUT = ("tr0016_00_musashi",)


def seats(zone, layer):
    taken = set(layer.get("spots", {}).values())
    return [{"spot": s["id"], "cell": s["cell"], "at": s["at"], "facing": s.get("facing"), "model": s["model"]} for s in zone.get("spots", [])
            if s.get("pose", "").startswith("chairwait") and s.get("model") and s["model"] not in LEFT_OUT and s["id"] not in taken]


def lay(world):
    """Over every written layer of the world. -> [report line]."""
    folder, out = os.path.join(world, "layers"), []
    for name in sorted(os.listdir(folder)):
        zone = os.path.join(world, "zones", name)
        if "gym" not in name or not name.endswith(".json") or not os.path.exists(zone):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            layer = json.load(f)
        with open(zone, encoding="utf-8") as f:
            found = seats(json.load(f), layer)
        if found:
            layer["audience"] = found
            with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as f:
                json.dump(layer, f, separators=(",", ":"))
            out.append("%s: %d in the stands" % (name[:-5], len(found)))
    return out
