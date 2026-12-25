"""A test file that defines one name twice runs only the last: the first is dead and nobody hears of it."""
import ast
import collections
import glob
import os

TOOLS = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def twice(source):
    """The test functions and test classes `source` defines more than once, in one body."""
    tree = ast.parse(source)
    bodies = [tree.body] + [n.body for n in tree.body if isinstance(n, ast.ClassDef)]
    out = []
    for body in bodies:
        names = collections.Counter(n.name for n in body if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef))
                                    and n.name.lower().startswith("test"))
        out += [name for name, times in names.items() if times > 1]
    return out


def test_the_check_sees_a_name_defined_twice():
    assert twice("def test_a():\n    pass\n\n\ndef test_a():\n    pass\n") == ["test_a"]


def test_no_test_file_defines_one_name_twice():
    found = {}
    for path in glob.glob(os.path.join(TOOLS, "**", "test_*.py"), recursive=True):
        with open(path, encoding="utf-8-sig") as f:
            names = twice(f.read())
        if names:
            found[os.path.relpath(path, TOOLS)] = names
    assert found == {}
