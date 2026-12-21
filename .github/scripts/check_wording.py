"""Player-facing wording check (run by CI): README, release notes and the text setup and the game show.

Fails on phrasing that reads as machine-written filler rather than a plain statement of fact:
reassurance strings ("nothing is downloaded", "never leave your PC"), sales words ("seamless",
"effortless"), and emoji. Say a fact once, plainly, where it matters; see docs/DEVELOPMENT.md,
"Writing for players". Usage: python .github/scripts/check_wording.py  (exit 1 on any hit)
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
FILES = ['README.md', '.github/release/NOTES.md', '.github/release/NOTES-NEXT.md', '.github/release/NOTES-1.0.0.md', 'SUPPORT.md', 'installer/src/ui.rs', 'rust-prototype/src/main.rs',
         'rust-prototype/src/gamepad.rs', 'rust-prototype/src/battle_screen.rs', 'rust-prototype/src/launcher.rs',
         'rust-prototype/src/start_menu.rs']
# Only string literals are checked in source files, so code comments can say what they need to.
RUST_STRING = re.compile(r'"(?:[^"\\]|\\.)*"')

BANNED = [
    (r'never leaves? your (pc|computer|device)', 'reassurance filler: say what setup does, once'),
    (r'nothing is (ever )?(downloaded|uploaded|sent)', 'reassurance filler'),
    (r'stays? (safely )?on your (pc|computer|device)', 'reassurance filler'),
    (r"\b(rest assured|don't worry|no need to worry|worry[- ]free)\b", 'reassurance filler'),
    (r'\b(seamless(ly)?|effortless(ly)?|hassle[- ]free|just works|out of the box)\b', 'sales word'),
    (r'\b(unleash|elevate|supercharge|game[- ]changer|delve|dive (in|into)|embark|journey)\b', 'sales word'),
    (r'\b(easy|simple) to (install|update|use|remove)\b', 'claim instead of fact: say what to do'),
    (r'\bsimply\b', 'filler word'),
    (r'[\U0001F300-\U0001FAFF☀-➿⭐✅❌]', 'emoji'),
    # D-281 (launcher design section 11, V3-1 and test 5): the save recycle bin is gone; nothing offers kept copies.
    (r'\b(recycle bin|earlier copies|put back)\b', 'the save recycle bin is gone (D-281): say nothing of kept copies'),
]

# The only texts that may name the bin: the 0.7.4 note saying it is gone, and the game's one line at the start
# that moved the old copies (V3-6). Matched by their start, so a reworded line is checked again.
ALLOWED = [
    '- **Deleting a save is for good, and the SAVE RECYCLE BIN is gone.**',
    'The SAVE RECYCLE BIN is gone. Its old copies are in the folder',
]


def texts(path):
    body = path.read_text(encoding='utf-8')
    if path.suffix == '.rs':
        for n, line in enumerate(body.splitlines(), 1):
            for lit in RUST_STRING.findall(line):
                yield n, lit
    else:
        for n, line in enumerate(body.splitlines(), 1):
            yield n, line


def main():
    hits = []
    for rel in FILES:
        path = ROOT / rel
        if not path.exists():
            continue
        for n, text in texts(path):
            if any(text.strip().strip('"').startswith(a) for a in ALLOWED):
                continue
            for pattern, why in BANNED:
                m = re.search(pattern, text, re.IGNORECASE)
                if m:
                    hits.append(f'{rel}:{n}: "{m.group(0)}" ({why})')
    for h in hits:
        print(h)
    if hits:
        print(f'{len(hits)} wording problem(s). Rewrite as a plain fact said once (docs/DEVELOPMENT.md, "Writing for players").')
        return 1
    print('player-facing wording: ok')
    return 0


if __name__ == '__main__':
    sys.exit(main())
