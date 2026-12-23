"""When each map's water tail may start (design SETUP-ORDER piece 9): beside the maps still being made, not after the last of them.

The tail is, per map: A (the neighbour buildings and the borders), then C (wet rules, late bare, far reach, walls), with L (one level
per water body, `wet_rules.water_bodies`) between them. The rule keeps the order the steps of `water_then_walls` have today:
  A of a map: the map and its neighbours are whole.
  L of a body: every map of the body has had its A.
  C of a map: the map and its neighbours have had their A (a neighbour's A reads this map's buildings, which C changes), and every
              body the map or a neighbour is in has had its L.
A map's wet rules read its neighbours' heights as the pass began: the caller takes that copy (res, grid, holes) as each map becomes
whole, before any step of the tail. What runs over the whole world after every map (the same town) is not here.
Only the rule: nothing is run by it yet. Standard library only."""


class Tail:
    """`Tail(todo, neighbours, bodies, donors)`: `todo`: the maps the run makes; a map not in it is whole already and has no tail.
    `neighbours`: {map: maps it reads}; `bodies`: [set of maps]; `donors`: maps every C waits for (Pallet's sea foam is frozen before any
    map's wet rules). `whole(map)` and `done(job)` return the jobs that may start now, each once: ('A', map), ('L', body number), ('C', map)."""

    def __init__(self, todo, neighbours, bodies=(), donors=()):
        self.todo = list(todo)
        here = set(self.todo)
        # both ways: a map is read by the maps it reads across a border, and a one-sided row must not let one of the two start early
        self.near = {m: {n for n in neighbours.get(m, ()) if n in here} | {n for n in here if m in neighbours.get(n, ())} for m in self.todo}
        self.bodies = [set(b) & here for b in bodies]
        self.bodies = [b for b in self.bodies if b]
        self.donors = set(donors) & here
        self.is_whole, self.had, self.given = set(), set(), set()

    def whole(self, mid):
        self.is_whole.add(mid)
        return self._ready()

    def done(self, job):
        self.had.add(job)
        return self._ready()

    def _may(self, job):
        kind, key = job
        if kind == 'A':
            return {key} | self.near[key] <= self.is_whole
        if kind == 'L':
            return all(('A', m) in self.had for m in self.bodies[key])
        around = {key} | self.near[key]
        return (all(('A', m) in self.had for m in around) and self.donors <= self.is_whole
                and all(('L', i) in self.had for i, b in enumerate(self.bodies) if b & around))

    def _ready(self):
        jobs = [('A', m) for m in self.todo] + [('L', i) for i in range(len(self.bodies))] + [('C', m) for m in self.todo]
        new = [j for j in jobs if j not in self.given and self._may(j)]
        self.given.update(new)
        return new
