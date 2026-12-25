"""Let's Go's own cameras of a part of a map (placement list 6) as a zone's `cameras`, in the zone's cells (FORM.md). A camera is a box on the
floor and, while the player is in it, where the eye stands from what it looks at."""
import math

from .zones import CELL
from .placing import CAMERAS as LIST, cameras as placed, grown      # noqa: F401  (the reading asks placing.py alone)
