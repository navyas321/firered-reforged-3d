"""RC-14 test over the room pictures (tools/run-smoke.ps1 -Mode capture with --shots): no pixel of a built room's picture has the outdoor sky colour (the clear colour 137,201,225, within 1).
usage: python tools/room_sky_check.py <pictures dir>   (exit 1 when any pixel has it)"""
import sys, os
from PIL import Image
SKY = (137, 201, 225)
bad = 0
for f in sorted(os.listdir(sys.argv[1])):
    if not f.endswith('.png'):
        continue
    im = Image.open(os.path.join(sys.argv[1], f)).convert('RGB')
    n = sum(1 for p in im.get_flattened_data() if all(abs(p[i] - SKY[i]) <= 1 for i in range(3)))
    print(f"{f}: {n} sky pixels of {im.width * im.height}")
    bad += n
sys.exit(1 if bad else 0)
