"""An arrow floor's trainers are all met: who can neither see the player nor be talked to on any way over the arrows (Viridian Gym: one
trainer behind the others' lanes) stands the fewest cells off where he can be and nobody else is lost. The trainers walk up as the game has
them: seen straight ahead at a cell a move ends a step on, they come to stand beside him and stay."""
import anchors

STEPS = anchors.STEPS
FACES = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0), "up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}
FAR = 5  # how far from his cell another is looked for


def met(floor, movers, people, start):
    """`people`: [(who, cell, facing way or None, sight)] -> who of them one comes to talk to or is seen by."""
    home = tuple(c for _, c, _, _ in people)
    state = (start, home, 0)
    done, todo, got = {state}, [state], set()
    while todo and len(done) < 400000:
        pos, at, beat = todo.pop()
        got.update(people[k][0] for k in range(len(people)) if abs(pos[0] - at[k][0]) + abs(pos[1] - at[k][1]) == 1)
        for way in STEPS:
            cur, now, fought, spin, seen = pos, list(at), beat, False, set()
            while True:
                n = (cur[0] + way[0], cur[1] + way[1])
                if n not in floor or n in now:
                    break
                cur = n
                if cur in movers:
                    spin = movers[cur][0]      # None: a stop
                for k, (who, _, face, sight) in enumerate(people):
                    if fought >> k & 1 or not face:
                        continue
                    for d in range(1, sight + 1):
                        c = (now[k][0] + face[0] * d, now[k][1] + face[1] * d)
                        if c == cur:
                            now[k] = (cur[0] - face[0], cur[1] - face[1])
                            fought |= 1 << k
                            got.add(who)
                            break
                        if c not in floor or c in now:
                            break
                if not spin or spin == (0, 0):
                    break
                way = spin
                if (cur, way, fought) in seen:
                    break
                seen.add((cur, way, fought))
            new = (cur, tuple(now), fought)
            if new not in done:
                done.add(new)
                todo.append(new)
    return got


def seen_all(place, cells, walked, movers, starts, faces):
    """Moves `cells` (events) on an arrow floor; `faces`: event -> way name. -> the events moved."""
    if not starts or not any(kind == "arrow" for _, kind in movers.values()):
        return []
    people = []
    for n in place.get("npcs", []):
        ident = "npc:%d" % n["local_id"]
        if ident in cells and not str(n.get("graphics", "")).endswith(anchors.THINGS + anchors.OBSTACLES):
            face = str(faces.get(ident) or str(n.get("movement", "")).rsplit("_", 1)[-1]).lower()
            people.append((ident, tuple(cells[ident]), FACES.get(face), int(n.get("trainer_sight") or 0)))
    out = []
    got = met(walked, movers, people, starts[0])
    for i, (ident, cell, face, sight) in enumerate(list(people)):
        if ident in got or not sight:
            continue
        taken = {tuple(c) for c in cells.values()} - {cell}
        near = sorted((c for c in walked if 0 < abs(c[0] - cell[0]) + abs(c[1] - cell[1]) <= FAR and c not in movers and c not in taken and c not in starts),
                      key=lambda c: (abs(c[0] - cell[0]) + abs(c[1] - cell[1]), c))
        for c in near:
            people[i] = (ident, c, face, sight)
            new = met(walked, movers, people, starts[0])
            if new >= got | {ident}:
                got, cells[ident] = new, c
                out.append(ident)
                break
        else:
            people[i] = (ident, cell, face, sight)
    return out
