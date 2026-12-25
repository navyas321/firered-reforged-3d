"""No tracked source, shader, script or json holds a merge's conflict line (a water head carried two in a shader, 12-25)."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KINDS = ("*.rs", "*.wgsl", "*.py", "*.sh", "*.json")


def marked_lines(tree):
    """`path:line:text` of every line of a tracked file that starts with seven "<" or seven ">"."""
    found = subprocess.run(["git", "-C", str(tree), "grep", "-nE", "^(<{7}|>{7})", "--", *KINDS],
                           capture_output=True, text=True, encoding="utf-8", errors="replace")
    if found.returncode not in (0, 1):  # git grep: 1 is nothing found
        raise RuntimeError(found.stderr)
    return found.stdout.splitlines()


def test_a_made_up_file_with_conflict_lines_is_named(tmp_path):
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    # (written by their parts, so this file holds no such line itself)
    (tmp_path / "a.wgsl").write_text("fn a() {}\n" + "<" * 7 + " HEAD\nx\n=======\ny\n" + ">" * 7 + " b\n")
    subprocess.run(["git", "-C", str(tmp_path), "add", "a.wgsl"], check=True)
    assert [line.split(":")[:2] for line in marked_lines(tmp_path)] == [["a.wgsl", "2"], ["a.wgsl", "6"]]


def test_no_tracked_file_holds_a_conflict_line():
    assert marked_lines(ROOT) == []
