"""The step clock (row setup-areas-stage-chain, step 1): every second of a map's import lies in exactly one timed step, and import_map's marks are the
STEPS, in order, each once. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_step_clock.py (or python -I test_step_clock.py)."""
import ast
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import step_clock  # noqa: E402


class Fake:
    def __init__(self):
        self.t = 1000.0

    def __call__(self):
        return self.t


def test_the_steps_add_up_to_the_maps_total_with_nothing_untimed():
    fake = Fake()
    clock = step_clock.StepClock(fake)
    for i, name in enumerate(step_clock.STEPS[:-1]):
        fake.t += 0.5 + i
        clock.mark(name)
    fake.t += 2.25
    total = clock.finish()
    assert abs(sum(clock.seconds.values()) - total) < 1e-9
    assert list(clock.seconds) == list(step_clock.STEPS)
    assert abs(clock.seconds['entry'] - 2.25) < 1e-9


def test_a_step_a_map_never_reaches_is_zero_and_its_time_falls_in_the_next_one():
    fake = Fake()
    clock = step_clock.StepClock(fake)
    fake.t += 1.0
    clock.mark('models')
    fake.t += 4.0
    clock.mark('buildings')
    fake.t += 1.0
    total = clock.finish()
    assert clock.seconds['heights'] == 0.0 and clock.seconds['entries'] == 0.0 and clock.seconds['buildings'] == 4.0
    assert abs(sum(clock.seconds.values()) - total) < 1e-9


def test_a_step_cannot_be_marked_twice_or_out_of_order():
    clock = step_clock.StepClock(Fake())
    clock.mark('heights')
    for bad in ('heights', 'models', 'entry'):
        try:
            clock.mark(bad)
        except ValueError:
            continue
        raise AssertionError('marked %r' % bad)


def test_import_map_marks_every_step_once_in_order_and_finishes_before_it_returns():
    tree = ast.parse(open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read())
    fn = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == 'import_map')
    marks = []
    for node in ast.walk(fn):
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and isinstance(node.func.value, ast.Name) and node.func.value.id == 'clock':
            if node.func.attr == 'mark':
                marks.append((node.lineno, node.args[0].value))
    marks.sort()
    assert [m for _, m in marks] == list(step_clock.STEPS[:-1]), marks
    finishes = [n.lineno for n in ast.walk(fn) if isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute) and n.func.attr == 'finish'
                and isinstance(n.func.value, ast.Name) and n.func.value.id == 'clock']
    returns = []

    def own(node):      # the returns of import_map itself, not of a function or lambda defined inside it
        for child in ast.iter_child_nodes(node):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda, ast.ClassDef)):
                continue
            if isinstance(child, ast.Return):
                returns.append(child.lineno)
            own(child)
    own(fn)
    assert len(finishes) == 1 and finishes[0] < max(returns) and not [r for r in returns if r < finishes[0]], (finishes, returns)


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')


def test_a_timeline_says_when_each_phase_began_and_ended_with_the_time_of_day():
    fake = Fake()
    said = []
    tl = step_clock.Timeline(said.append, now=fake)
    tl.to('door table')
    fake.t += 12.5
    tl.to('walls')
    fake.t += 3.0
    tl.end()
    day = lambda t: step_clock.clock_text(t)      # noqa: E731
    assert said == [
        'field clock: door table began ' + day(1000.0),
        'field clock: door table ended ' + day(1012.5) + ', 12.5 s',
        'field clock: walls began ' + day(1012.5),
        'field clock: walls ended ' + day(1015.5) + ', 3.0 s']


def test_main_marks_every_phase_of_a_run_in_order_and_ends_the_last_before_each_return():
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    body = src[src.index('\ndef main('):]
    body = body[:body.index('\n    maps = world()')]
    phases = [l.split("'")[1] for l in body.splitlines() if l.strip().startswith('timeline.to(') and "'" in l]
    assert phases[:4] == ['door pictures', 'update plan', 'released importer and its rewrites', 'clear the maps to be made']
    # water-walls-order: the 'water pass' and 'walls' marks moved into water_then_walls (called with step=timeline.to), so main no longer
    # spells them; the helper's own step(...) calls are read here and must stay in the order water pass, then walls.
    helper = src[src.index('\ndef water_then_walls('):]
    helper = helper[:helper.index('\ndef water_pass(')]
    marks = [l.split("'")[1] for l in helper.splitlines() if l.strip().startswith('step(')]
    assert marks == ['water pass', 'walls'], marks
    assert 'step=timeline.to' in body
    assert 'door table' in phases and 'whole order' in phases
    # every `return` of main's whole-run branch is preceded by timeline.end()
    lines = [l.strip() for l in body.splitlines()]
    for i, l in enumerate(lines):
        if l == 'return':
            assert lines[i - 1] == 'timeline.end()', lines[i - 3:i + 1]
