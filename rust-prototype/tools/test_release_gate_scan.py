"""tools/release_gate_scan.py: the release gate's fail rule on fixture logs, and tools/release-gate.json's shape.
usage: python -I tools/test_release_gate_scan.py"""
import json, sys, tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import release_gate_scan as g

# What the game wrote on 12-09 when its Let's Go field shader did not compile (v0.19.1 and v0.19.2 went out with it): the
# error line carries the color codes the logger writes.
TONIGHT = ("\x1b[2m2026-12-09T23:22:27.101Z\x1b[0m \x1b[31mERROR\x1b[0m \x1b[2mbevy_render::render_resource::pipeline_cache\x1b[0m: "
           "failed to process shader:\nerror: redefinition of `srgb_decode`\n  \u250c\u2500 letsgo_field.wgsl:412:4")
CLEAN = ("[start] data 78 ms (world 70, battle 7, intro 0, shops 0)\n"
         "\x1b[2m2026-12-09T23:22:26.489Z\x1b[0m \x1b[32m INFO\x1b[0m bevy_render::renderer: AdapterInfo { name: \"NVIDIA GeForce RTX 5070\" }\n"
         "\x1b[33m WARN\x1b[0m bevy_render::view::window::screenshot: the screenshot writer is busy\n"
         "[slice-model] red Idle\n[slice-model] ready tr0036_00_swimmerm\n")


def write(d, name, text):
    p = Path(d) / name
    p.write_text(text, encoding='utf-8')
    return str(p)


def main():
    with tempfile.TemporaryDirectory() as d:
        clean = write(d, 'a-errors.log', CLEAN)
        assert g.first_fault([clean]) is None, 'INFO, WARN and slice-model lines are not faults'
        assert g.main(['--log', clean]) == 0
        bad = write(d, 'b-errors.log', CLEAN + TONIGHT)
        f = g.first_fault([clean, bad])
        assert f and f[0] == 'log' and f[1] == 'b-errors.log' and 'ERROR' in f[2], f
        lines = g.fault_lines(CLEAN + TONIGHT)
        assert any('redefinition of `srgb_decode`' in l for l in lines), lines
        assert all('\x1b' not in l for l in lines), 'color codes are cut off'
        # the redefinition line alone, with no level word on it, fails too
        only = write(d, 'c-errors.log', 'error: redefinition of `srgb_decode`\n')
        assert g.main(['--log', only]) == 41
        # each of the other kinds of fault
        for text in ("thread 'main' panicked at src/x.rs:1:1:\nboom", "ERROR bevy_asset::server: Path not found: assets/battle/voltorb_front.png",
                     "naga: validation failed", "letsgo_field.wgsl:12:3 unknown identifier", "shader pipeline could not be created"):
            assert g.fault_lines(text), text
        # a log of the run that is not there is a fault: the game did not run
        assert g.first_fault([str(Path(d) / 'none-errors.log')])[0] == 'log'
        # stills: one missing, one empty, one made
        made = write(d, 'tour-route4-top.png', 'png')
        assert g.first_fault([clean], [made]) is None
        assert g.first_fault([clean], [made, str(Path(d) / 'tour-pallet-top.png')])[0] == 'still'
        assert g.first_fault([clean], [write(d, 'empty.png', '')])[0] == 'still'
        assert g.main(['--log', clean, '--still', made]) == 0
        assert g.main([]) == 2
    cfg = json.loads((TOOLS / 'release-gate.json').read_text(encoding='utf-8'))
    maps = cfg['tour_maps']
    assert len(maps) == len(set(maps)) >= 4 and all(isinstance(m, str) and m == m.strip().lower() and ' ' not in m for m in maps), maps
    assert {'rival_home', 'route4', 'mt_moon_1f'} <= set(maps), 'the house, the route and the cave of the list'
    b = cfg['battle']
    assert b['case'] and b['smoke'] == 'battle-flow-smoke' and b['timeout_seconds'] >= 60, b
    print('release gate scan: ok')
    return 0


if __name__ == '__main__':
    sys.exit(main())
