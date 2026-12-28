"""Step 5 beside step 4 (a speed-up: the same files): an added place is dressed as soon as its own models are made, for its dress reads nothing
of another place. One process of its own, so Brilliant Diamond's bundles are opened once. What it did not do, a place the maker kept among
them, step 5 goes over as before; so does every place it fell over on."""
import par

ROOM = 6 << 30      # physical memory free, or step 5 waits its turn: the maker's own gate has no figure for this process

WORKER = None


def _start(opener, second, world):
    global WORKER
    said = []
    WORKER = opener(second, world, said.append), said


def _one(name):
    one, said = WORKER
    del said[:]
    return one(name), list(said)


class Beside:
    def __init__(self, second, world, names, opener):
        """`names`: the places that may be dressed; `opener(second, world, say)`, a module's top function: one(name) -> False where the place
        was refused (said)."""
        self.names, self.todo = set(names), {}
        self.done, self.refused, self.said = set(), [], []
        self.pool = par.pool(1, _start, (opener, second, world))

    def place(self, name):
        if name in self.names and name not in self.todo:
            self.todo[name] = self.pool.submit(_one, name)

    def wait(self):
        """Every place handed over is finished with: `done`, `refused` and `said` hold what became of them."""
        for name, job in self.todo.items():
            try:
                ok, lines = job.result()
            except Exception:      # out of memory, a worker gone: step 5 does the place, and says what stops it
                continue
            self.done.add(name)
            self.said += lines
            if not ok:
                self.refused.append(name)
        self.close()

    def close(self):
        self.pool.shutdown(cancel_futures=True)
