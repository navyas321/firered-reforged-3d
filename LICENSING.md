# Licensing

FireRed Reforged 3D's own work is offered under the PolyForm Noncommercial License 1.0.0, in
[LICENSE](LICENSE), with this notice:

> Required Notice: Copyright (c) 2026 navyas321 (https://github.com/navyas321/firered-reforged-3d)

That licence covers the work of the project's owner (navyas321). Other parts of this repository were
written by others and keep their own terms, set out folder by folder below. Nothing here changes those
terms.

## Who wrote what

The project began as another person's work, published in October 2026 by its original author (GitHub:
benpushkarev-commits). That first version came without a licence file of its own. Its README described
it as a non-commercial fan project and carried a "licence: non-commercial" badge. It is kept here as
it was published, and the licence above does not cover it. The owner's work since then is covered.

Shares of lines last changed by each author, from `git blame` on commit 5e81c9a (code files only):

| Folder | Lines | Owner | Original author |
|---|---|---|---|
| `rust-prototype/src` (the game) | 27,594 | 49% | 51% |
| `rust-prototype/tools` (the importers) | 4,795 | 24% | 76% |
| `rust-prototype/shaders` | 253 | 100% | 0% |
| `installer` (Setup) | 4,139 | 100% | 0% |
| `.github` (checks and releases) | 225 | 100% | 0% |
| `letsgo-pipeline` | 2,210 | 0% | 100% |
| `tools` (at the top: the earlier Remaster's scripts) | 2,691 | 0% | 100% |

## Other projects' folders

`FireRedLeafGreenRecomp/` and `FireRedLeafGreenRecomp/gbarecomp/` come from another project and each
carry that project's own LICENSE file, kept here unchanged. It is titled PolyForm Noncommercial License
1.0.0 but is shorter than the published text of that licence (it has no Distribution License, Notices,
Changes and New Works License or Patent License sections). The terms for these folders are whatever that
file says; this project adds nothing to them and takes nothing away.

`FireRedLeafGreenRecomp/recomp-ui/` carries its own LICENSE file, an MIT licence (Copyright (c) 2026
Matthew Stanley), kept here unchanged.

`deps/` (SDL2 and toml++) keep their own licences, in their folders.

Of all these folders, the game, its importers, Setup and the automatic checks use only two files: the
symbol tables `FireRedLeafGreenRecomp/variants/firered/symbols/all_symbols.tsv` and
`all_symbols_rev1.tsv`, which list where things are in the FireRed cartridge.

## In Setup's download

Setup installs this file and LICENSE in the game's `licenses` folder, beside the notices of every
library the game and Setup are built with (`THIRD-PARTY-NOTICES.txt`), the Poppins font's licence and
the source of the music tools.

## Game files

No ROM, BIOS, key or Let's Go file is in this repository or in any download. Pokémon is © Nintendo /
Creatures Inc. / Game Freak / The Pokémon Company; this unofficial project is not affiliated with them.
