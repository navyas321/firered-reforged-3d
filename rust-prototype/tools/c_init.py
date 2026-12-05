"""A small reader for the C designated initialisers the decompilation's data tables are written in (`{ .a = 1, .b = {2, 3} }`),
used by import_trainer_tower.py. Comments are taken out; `_("text")` is a string; an integer expression of `|`, `<<` and
parentheses is evaluated; a bare name stays a name; a macro call with a name in it (`EC_MOVE2(THIEF)`) stays the text as written;
the one macro `DUMMY_TOWER_TEAM(iv)` is read as {'dummy_iv': iv}. A field written twice takes its last value."""
import re

TOKEN = re.compile(r'''
    (?P<str>_\("(?:[^"\\]|\\.)*"\))
  | (?P<dummy>DUMMY_TOWER_TEAM\(\d+\))
  | (?P<num>0[xX][0-9A-Fa-f]+|\d+)
  | (?P<id>[A-Za-z_]\w*)
  | (?P<op><<|\||[{}(),=.])
''', re.X)


def tokens(text):
    text = re.sub(r'/\*.*?\*/', '', text, flags=re.S)
    text = re.sub(r'//[^\n]*', '', text)
    out, at = [], 0
    for m in TOKEN.finditer(text):
        gap = text[at:m.start()]
        assert not gap.strip(), f'unread text {gap.strip()!r}'
        at = m.end()
        out.append((m.lastgroup, m.group()))
    return out


class Parser:
    def __init__(self, toks):
        self.t, self.i = toks, 0

    def peek(self):
        return self.t[self.i] if self.i < len(self.t) else (None, None)

    def take(self, want=None):
        kind, text = self.t[self.i]
        assert want is None or text == want, (want, text, self.i)
        self.i += 1
        return kind, text

    def value(self):
        kind, text = self.peek()
        if text == '{':
            return self.braces()
        if kind == 'str':
            self.i += 1
            return text[3:-2]
        if kind == 'dummy':
            self.i += 1
            return {'dummy_iv': int(re.search(r'\((\d+)\)', text).group(1))}
        parts = []
        depth = 0
        while True:
            kind, text = self.peek()
            if text in (',', '}') and depth == 0:
                break
            depth += (text == '(') - (text == ')')
            parts.append((kind, text))
            self.i += 1
        if len(parts) == 1 and parts[0][0] == 'id':
            return parts[0][1]
        if any(k == 'id' for k, _ in parts):
            # A macro of the words: EC_MOVE2(THIEF), EC_POKEMON(SKARMORY): kept as written, read by import_easy_chat.py.
            return ''.join(t for _, t in parts)
        expr = ' '.join(t for _, t in parts)
        assert re.fullmatch(r'[0-9a-fA-FxX|<() ]+', expr), expr
        return eval(expr, {'__builtins__': {}})

    def braces(self):
        self.take('{')
        fields, items = {}, []
        while self.peek()[1] != '}':
            if self.peek()[1] == '.':
                self.take('.')
                name = self.take()[1]
                self.take('=')
                fields[name] = self.value()
            else:
                items.append(self.value())
            if self.peek()[1] == ',':
                self.take(',')
        self.take('}')
        assert not (fields and items)
        return fields if fields or not items else items


