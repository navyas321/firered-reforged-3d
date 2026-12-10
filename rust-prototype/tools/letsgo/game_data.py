"""Where a python tool finds a file of the game's made data (world.json, actors.json, core.json ...): ONE data set, the one the game and
tools/make_data.ps1 use. FR3D_GAME_DATA, when it is set (and not empty, as build.rs reads it), names the folder; else the tree's own
`data` folder. A tree's ignored data/ folder can be stale, so a tool that reads the made data reads it from here and nowhere else
(the importers that WRITE data/ in a private copy of the tree, make_data.ps1's steps, keep the copy's own)."""
import os


def data_dir(proto):
    """The folder of the game's made data: the one FR3D_GAME_DATA names, else `proto`'s own data folder."""
    folder = os.environ.get('FR3D_GAME_DATA')
    return folder if folder else os.path.join(proto, 'data')


def data_file(name, proto):
    """The path of data file `name`: in the folder FR3D_GAME_DATA names, else in `proto`'s own data folder (`proto`: the rust-prototype folder)."""
    folder = os.environ.get('FR3D_GAME_DATA')
    return os.path.join(folder if folder else os.path.join(proto, 'data'), name)
