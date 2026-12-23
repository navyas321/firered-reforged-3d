"""Let's Go's send-out and entrance cameras, one track of frames each, for assets/letsgo/battle/waiting.json (`views`)."""


def aim(eye, look):
    """The turn (x, y, z, w) of a camera at `eye` that looks at `look`."""
    return [0.0, 0.0, 0.0, 1.0]


def bake(clip, start, moves, end):
    """Frames 0 to `end` (60 a second): the clip from frame `start`, then each of `moves` [(from, to, eye, look, lens)] eased to."""
    return dict(fps=60, position=[], rotation=[], fov=[])


def views(event, camera):
    """The made views: `event(number)` gives an event's camera {stem, start, moves, end, throw, appear}, `camera(stem)` a clip's frames."""
    return []
