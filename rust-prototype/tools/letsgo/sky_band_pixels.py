"""Sky-band check of a still (row sky-band-check, receipts 12-06 #15: the Route 3 green line in the sky).

Reads a still's PICTURE and the camera line the game wrote beside it (`<still>.camera.json`, still_camera.rs: the values the renderer used for
that frame). Nothing is chosen by eye:

* the SKY BAND is, per column, the pixels above that column's HORIZON: the row where a ray through the column points level (world y = 0), solved from the
  camera line's right, up and forward vectors, its vertical fov and the picture's size. A ray above the level is sky-side; the horizon is the camera's own.
* the GROUND COLOUR is the median colour of the pixels below the horizon (the still's own ground); the SKY COLOUR the median colour of the sky band.
* a sky-band pixel is ground-coloured when it is nearer the ground colour than the sky colour (a comparison of two distances, no cut-off).
* a GROUND LINE is a chain of such pixels, each column's within one row of the column before it, that crosses every column of a run of sky-band columns.

A still with no camera line, an orthographic one (it has no horizon), a camera turned over, a camera line for a picture of another size, or with no sky or no ground in the picture is NOT CHECKED, said
by name, and never passes.
usage: python sky_band_pixels.py <still.png> [...]   (exit 1 when any still has a ground line; not checked stills are listed and do not fail the run)
"""
import json
import math
import os
import sys

import numpy as np
from PIL import Image

PASSED, FAILED, NOT_CHECKED = "passed", "failed", "not checked"


def camera_path(still):
    return os.path.splitext(still)[0] + ".camera.json"


def horizon_rows(cam, width, height):
    """Per column, the picture row (float, 0 at the top edge) of the horizon; None for the whole picture when the camera is turned over (its up has no upward part: no level direction)."""
    right, up, fwd = cam["right"], cam["up"], cam["forward"]
    t = math.tan(cam["fov_y"] / 2.0)
    aspect = cam["aspect"]
    if up[1] <= 0:
        return None
    rows = np.empty(width)
    for x in range(width):
        nx = 2.0 * (x + 0.5) / width - 1.0
        a = nx * t * aspect
        b = -(right[1] * a + fwd[1]) / up[1]
        rows[x] = (1.0 - b / t) / 2.0 * height
    return rows


def _chain_across(near, cols):
    """True when a chain of True pixels, each column's within one row of the previous column's, crosses all of `cols` (consecutive columns)."""
    reach = near[:, cols[0]].copy()
    for c in cols[1:]:
        grown = reach.copy()
        grown[1:] |= reach[:-1]
        grown[:-1] |= reach[1:]
        reach = grown & near[:, c]
        if not reach.any():
            return None
    return np.flatnonzero(reach)


def check_image(rgb, cam):
    """(status, why) for a picture (height x width x 3 array) and its camera line."""
    height, width = rgb.shape[:2]
    if cam is None:
        return NOT_CHECKED, "no camera line beside the still"
    if cam.get("kind") != "perspective":
        return NOT_CHECKED, "the camera is %s: no horizon" % cam.get("kind")
    if list(cam["size"]) != [width, height]:
        return NOT_CHECKED, "the camera line is for a picture of %s, the still is %dx%d" % (cam["size"], width, height)
    rows = horizon_rows(cam, width, height)
    if rows is None:
        return NOT_CHECKED, "the camera is turned over (its up points down)"
    centres = np.arange(height)[:, None] + 0.5
    sky = centres < rows[None, :]
    if not sky.any():
        return NOT_CHECKED, "no sky in the picture (the horizon is above its top edge)"
    if sky.all():
        return NOT_CHECKED, "no ground in the picture (the horizon is below its bottom edge)"
    px = rgb.astype(float)
    sky_col = np.median(px[sky], axis=0)
    ground_col = np.median(px[~sky], axis=0)
    near = sky & (np.linalg.norm(px - ground_col, axis=2) < np.linalg.norm(px - sky_col, axis=2))
    sky_cols = np.flatnonzero(sky.any(axis=0))
    runs = np.split(sky_cols, np.flatnonzero(np.diff(sky_cols) != 1) + 1)
    for run in runs:
        got = _chain_across(near, list(run))
        if got is not None:
            return FAILED, "a line of ground colour %s (sky %s) crosses the sky band over columns %d-%d, at rows %d-%d in the last column" % (
                [int(v) for v in ground_col], [int(v) for v in sky_col], run[0], run[-1], got[0], got[-1])
    return PASSED, "no line of ground colour crosses the sky band"


def check_still(path):
    cam_file = camera_path(path)
    cam = None
    if os.path.exists(cam_file):
        with open(cam_file, encoding="utf-8") as f:
            cam = json.load(f)
    return check_image(np.asarray(Image.open(path).convert("RGB")), cam)


def main(argv):
    bad = 0
    for p in argv:
        status, why = check_still(p)
        print("%s: %s: %s" % (status.upper(), p, why))
        bad += status == FAILED
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
