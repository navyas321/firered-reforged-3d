"""The crown census (design/TREE-CROWN-SEAT.md): tree_crowns.owners over every mesh of every Let's Go field model, as gf2glb.convert reads it.

usage: python crown_census.py <Let's Go RomFS folder>     (the folder that holds bin/archive/field)
Prints the meshes, trees, trunk classes and trees alone in their class; the crown parts and how many have an owner; the worst passing fit and
the best failing fit of trunks and of crowns, each against its bound; the reshaped-trunk checks (road015_1 mesh 23's tree 4); then every
mesh that stopped, by its error. Exit 1 when any mesh stopped (a part with no owner or two, or trunks that cannot be paired).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gfbmdl  # noqa: E402
import gfpak  # noqa: E402
import gf2glb  # noqa: E402
import tree_crowns  # noqa: E402


def models(field):
    """(area/name, loaded model) of every field model: the largest file of each <area>/<name>.gfpak, as import_letsgo_field reads it."""
    for area in sorted(os.listdir(field)):
        d = os.path.join(field, area)
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            if f.endswith('.gfpak'):
                files = gfpak.read(os.path.join(d, f))
                yield f'{area}/{f[:-6]}', gfbmdl.load(max(files, key=lambda x: len(x[1]))[1])


def census(field, report):
    """[(where, error)] of every mesh that stopped; `report` gathers the rest."""
    stopped = []
    for name, m in models(field):
        for mi, mesh in enumerate(m['meshes']):
            tris = [x[:3] for x in gf2glb.standing_tris(m, mesh, lambda pi, t: True)]
            if not tris:
                continue
            try:
                tree_crowns.owners(tris, gf2glb.decode_vertices(mesh)[1], f'{name} mesh {mi}', report)
            except tree_crowns.TreeCrownError as e:
                stopped.append((f'{name} mesh {mi}', str(e)))
    return stopped


def fit_line(what, r):
    return f'{what}: none' if r is None else f'{what}: RMS {r[1]:.6g} against bound {r[2]:.6g} ({r[0]:.3f} of it) at {r[3]}'


def main(romfs):
    field = os.path.join(romfs, 'bin', 'archive', 'field')
    rep = tree_crowns.Report()
    stopped = census(field, rep)
    print(f'meshes {rep.meshes}, trees {rep.trees}, trunk classes {rep.classes}, trees alone in their class {rep.alone}')
    print(f'crown parts {rep.parts}, owned {rep.owned}, ambiguous {sum(e.startswith("TreeCrownAmbiguous") for _, e in stopped)}, '
          f'stopped meshes {len(stopped)}; meshes of crown cards with no trunk (each card stands on its own) {rep.trunkless}')
    for what in ('trunk', 'crown'):
        print(fit_line(f'{what} worst pass', rep.worst_pass[what]))
        print(fit_line(f'{what} best fail', rep.best_fail[what]))
    for where, tree, ok in rep.reshaped:
        print(f'reshaped trunk: {where} tree at vertex {tree}: its crown is the template\'s, triangle for triangle: {"yes" if ok else "NO"}')
    for where, e in stopped:
        print(f'STOPPED {where}: {e}')
    return 1 if stopped else 0


if __name__ == '__main__':
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
