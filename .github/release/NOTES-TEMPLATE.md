# Release notes: the layout every release page follows

Every release page has the same nine parts in the same order and style as the 1.3.1 page. `NOTES-NEXT.md` is the skeleton; `rust-prototype/tools/test_release_notes.py` holds the order, the one-line style and the two feature lines.

## The layout

Order by what a player needs first. Nine parts, always in this order, with these exact headings:

| # | Heading | What it holds | Changes each release? |
|---|---|---|---|
| 1 | `## FireRed Reforged 3D <version> for Windows` | Two or three sentences: what it is ("remade from scratch" must be in it), what makes it special, how far it goes | Rarely |
| 2 | `### Install` | Three numbered steps | No |
| 3 | `### What you need` | A Windows PC; the optional game files, one sub-bullet each; what you see without them; no game files included | Rarely |
| 4 | `### Update` | "Open the new setup and click **Update**. Your saves and settings are kept." Then one sentence: Setup remakes only the maps and rooms this version changes, the ones under What's new. No second list. | Rarely |
| 5 | `### Report a problem` | F8, the menu path, where to paste, the SUPPORT.md link | No |
| 6 | `### What you get` | Three or four lines, the last one pointing to the README's feature list. Features are not repeated here. | Rarely |
| 7 | `### What's new in <version>` | The changelog, grouped (see below) | Yes |
| 8 | `### Known problems` | Made by the generator, never by hand. One line a fault. | Generated |
| 9 | `### What's coming` | Three bullets: fix releases go on until every known problem is fixed (name the next numbers), then the README's What's coming lines word for word | Each release (the version numbers) |

### Style

- Plain words, short sentences. Bullets over paragraphs.
- Say a fact once. If "Update" names what is remade, "What's new" does not repeat it.
- One short line per change: what the player now sees, the places, and the count of maps or rooms. No bold lead.
- The result only ("Routes 3 and 4: dirt paths show dirt"). How it was fixed is left out.
- Aim: a release page about half the length of the 1.3.0 and first 1.3.1 pages.
- No internal ids, no pull request numbers, no names of tools or people, no file paths, no promises of a version.
- No link the text does not need. The only link is SUPPORT.md.

### Groups inside "What's new"

Use only the groups that have something in them, in this order. A group with more than about 15 bullets is split by a colon ("Maps: caves").

1. **New** (features; minor releases)
2. **Setup**
3. **Game** (battles, story, menus, controls, saves)
4. **Maps** (split when long: ground and paths; ledges and banks; where two maps meet; fences, props and trees; buildings, doors and gates; water, sea and shores; piers, bridges and harbours; caves; Sevii Islands)
5. **Rooms**

Inside a group, put the fixes a player is most likely to have seen first.

### The skeleton (the new `NOTES-NEXT.md`)

```markdown
## FireRed Reforged 3D <version> for Windows

Pokémon FireRed, remade from scratch as a 3D game for your PC: FireRed's own rules and story, Let's Go's look, battles right where you stand. 1.x is the whole story: Pallet Town to the Hall of Fame, then the Sevii Islands and MEWTWO. Rooms and scenery are still being fitted, so some places draw plain blocks where Let's Go's scenery is not in yet.

### Install

1. Download **FireRed-Reforged-3D-Setup.exe** below and open it.
2. If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. The file isn't signed with a paid certificate, which is why Windows asks.
3. Setup walks you through it: choose a folder, point it at your own files if you have them, and click **Install**, then **Play now**.

### What you need

(as in the 1.3.1 page)

### Update

Open the new setup and click **Update**. Your saves and settings are kept. Setup remakes, from your own game files, only the maps and rooms this version changes: the ones under What's new.

### Report a problem

(as in the 1.3.1 page)

### What you get

(as in the 1.3.1 page: three or four lines and the pointer to the README)

### What's new in <version>

**Setup**

- What the player now sees, the places, the count.

**Maps: ground and paths**

- ...

**Rooms**

- ...

### Known problems

(the output of `python -I tools/known_faults.py notes`, pasted whole)

### What's coming

(as in the 1.3.1 page)
```

## Each release, in order

1. Bring `docs/known-faults.json` up to date.
2. In `NOTES-NEXT.md`: write "What's new" in its groups, paste the generator's Known problems, and leave the other parts alone.
3. Run the release-notes test and the wording check.
4. Cut. The cut renames the file, puts the version in, and copies it over `NOTES.md`.
5. After the cut, start the next `NOTES-NEXT.md` from the skeleton, not from the last release's change list.
