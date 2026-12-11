"""Lays out the How it works diagrams on a character grid and writes web/how.html
from scripts/how.template.html. Run: python3 scripts/diagrams.py

Classes: l = lines (dim), t = text (grey), w = white, a = accent (warm).
"""
import html, pathlib


class Grid:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.cells = [[(' ', '') for _ in range(w)] for _ in range(h)]

    def put(self, x, y, s, cls='t'):
        for i, ch in enumerate(s):
            if 0 <= x + i < self.w:
                self.cells[y][x + i] = (ch, cls)

    def box(self, x, y, w, h, cls='l'):
        self.put(x, y, '┌' + '─' * (w - 2) + '┐', cls)
        for j in range(1, h - 1):
            self.put(x, y + j, '│', cls)
            self.put(x + w - 1, y + j, '│', cls)
        self.put(x, y + h - 1, '└' + '─' * (w - 2) + '┘', cls)

    def down(self, x, y0, y1, cls='l'):
        for y in range(y0, y1):
            self.put(x, y, '│', cls)
        self.put(x, y1, '▼', cls)

    def right(self, x0, x1, y, cls='l'):
        self.put(x0, y, '─' * (x1 - x0), cls)
        self.put(x1, y, '▶', cls)

    def live(self, x, y, name, width, cls='w'):
        """A slot the page fills in with a live value, padded to `width`."""
        for i in range(width):
            self.cells[y][x + i] = ('\x01', f'L:{name}:{cls}')

    def html(self):
        lines = []
        for row in self.cells:
            # trim trailing blanks
            while row and row[-1][0] == ' ':
                row = row[:-1]
            def flush(cur, run):
                if cur and cur.startswith('L:'):
                    _, name, cls = cur.split(':')
                    return f'<span class="d-{cls}" data-live="{name}" data-width="{len(run)}">{" " * len(run)}</span>'
                return f'<span class="d-{cur}">{html.escape(run)}</span>' if cur else html.escape(run)
            out, run, cur = '', '', None
            for ch, cls in row:
                cls = cls if ch != ' ' else cur if (cur is not None and not cur.startswith('L:')) else ''
                if cls != cur and run:
                    out += flush(cur, run)
                    run = ''
                cur = cls
                run += ch
            if run:
                out += flush(cur, run)
            lines.append(out)
        while lines and not lines[-1]:
            lines.pop()
        return '\n'.join(lines)


D = {}

# ── 1. a file and a link ──────────────────────────────────────────────────
g = Grid(72, 12)
g.put(2, 0, 'a video file', 'w')
g.put(40, 0, 'a hashreel', 'w')
g.box(2, 2, 18, 4)
g.put(5, 3, 'clip.mp4', 'w')
g.put(5, 4, '12 MB', 't')
g.box(40, 2, 30, 4)
g.put(43, 3, 'https://…/#', 't'); g.put(54, 3, '1', 'a'); g.live(55, 3, 'head', 12, 'a')
g.live(43, 4, 'chars', 5, 't'); g.put(49, 4, 'characters', 't')
g.down(10, 6, 8)
g.put(12, 7, 'upload, store, stream', 't')
g.down(54, 6, 8)
g.put(56, 7, 'paste anywhere', 't')
g.box(2, 9, 18, 3)
g.put(6, 10, 'a server', 'w')
g.box(40, 9, 30, 3)
g.put(43, 10, 'your browser draws it', 'w')
D['file'] = g.html()

# ── 2. script to link ─────────────────────────────────────────────────────
g = Grid(72, 13)
g.box(2, 0, 34, 3)
g.put(5, 1, 'the script', 'w'); g.live(20, 1, 'script', 5, 't'); g.put(26, 1, 'bytes', 't')
g.down(18, 3, 5)
g.put(21, 4, 'compress with DEFLATE', 't')
g.box(2, 6, 34, 3)
g.put(5, 7, 'compressed', 'w'); g.live(20, 7, 'packed', 5, 't'); g.put(26, 7, 'bytes', 't')
g.down(18, 9, 11)
g.put(21, 10, 'write a version byte, then URL-safe base64', 't')
g.put(2, 12, '#', 'w'); g.put(3, 12, '1', 'a'); g.live(4, 12, 'head', 22, 'a'); g.put(26, 12, '…', 't')
g.live(29, 12, 'chars', 5, 'w'); g.put(35, 12, 'characters in all', 'w')
D['pipeline'] = g.html()

# ── 3. what the server sees ───────────────────────────────────────────────
g = Grid(72, 9)
g.put(2, 0, 'https://hashreel.example/', 'w'); g.put(27, 0, '#1', 'a'); g.live(29, 0, 'head', 15, 'a'); g.put(44, 0, '…', 'a')
g.put(2, 1, '└' + '─' * 23 + '┘', 'l'); g.put(27, 1, '└' + '─' * 17 + '┘', 'l')
g.down(14, 2, 4)
g.down(36, 2, 4)
g.box(2, 5, 25, 3)
g.put(5, 6, 'sent to the server', 't')
g.box(29, 5, 29, 3)
g.put(32, 6, 'stays in your browser', 'w')
D['fragment'] = g.html()

# ── 4. drawing a frame ────────────────────────────────────────────────────
g = Grid(72, 15)
g.box(0, 0, 60, 15, 'l')
g.put(2, 0, ' this tab ', 'w')
g.put(4, 2, 'link', 'a'); g.right(9, 13, 2); g.put(15, 2, 'decode', 't'); g.right(22, 26, 2); g.put(28, 2, 'script', 'w')
g.down(30, 3, 5)
g.put(33, 4, 'once per frame', 't')
g.box(10, 6, 42, 4)
g.put(13, 7, 'Rust renderer, as WebAssembly', 'w')
g.put(13, 8, 'runs the script, paints the picture', 't')
g.down(30, 10, 12)
g.put(26, 13, 'frame', 'w'); g.right(32, 36, 13); g.put(38, 13, 'screen', 'w')
D['render'] = g.html()

# ── 5. the grain ──────────────────────────────────────────────────────────
g = Grid(72, 19)
g.put(0, 0, 'one frame', 'w')
g.box(0, 1, 26, 8)
signs = ['+-+--++-+-+--+-++-+-+-', '-++-+--+-++-+--+-+-++-', '+--++-+-+--+-++-+-+--+',
         '-+-+--++-+-+--+-++-+-+', '++-+-+--+-++-+--+-+-++', '-+--+-++-+--+-+-++-+--']
for j, row in enumerate(signs):
    for i, ch in enumerate(row):
        g.put(2 + i, 2 + j, '+' if ch == '+' else '−', 'a' if ch == '+' else 't')
g.put(30, 2, 'each cell nudges brightness', 't')
g.put(30, 3, 'up (', 't'); g.put(34, 3, '+', 'a'); g.put(35, 3, ') or down (−) by about', 't')
g.put(30, 4, '3 levels of 255, more where', 't')
g.put(30, 5, 'the picture is busy', 't')
g.down(12, 9, 10)
g.put(15, 10, 'together, the cells spell one packet', 't')
labels = [('index', 7), ('count', 7), ('length', 8), ('16 bytes of the link', 22), ('check', 7)]
x = 0
g.put(x, 11, '┌', 'l'); g.put(x, 12, '│', 'l'); g.put(x, 13, '└', 'l')
for i, (name, w) in enumerate(labels):
    last = i == len(labels) - 1
    g.put(x + 1, 11, '─' * w, 'l'); g.put(x + 1, 13, '─' * w, 'l')
    g.put(x + 1 + (w - len(name)) // 2, 12, name, 'w' if i == 3 else 't')
    x += w + 1
    g.put(x, 11, '┐' if last else '┬', 'l'); g.put(x, 12, '│', 'l'); g.put(x, 13, '┘' if last else '┴', 'l')
g.put(0, 14, 'with error correction, 396 bits in each frame', 't')
g.put(0, 16, 'frame  ', 't'); g.put(8, 16, '0 1 2 3 4 5 6 7 8 9 …', 't')
g.put(0, 17, 'packet ', 't'); g.put(8, 17, '0 1 2 3 4 5 6 0 1 2 …', 'a')
g.put(32, 17, 'then again, and again', 't')
D['grain'] = g.html()

# ── 6. reveal ─────────────────────────────────────────────────────────────
g = Grid(74, 18)
g.box(0, 0, 14, 3); g.put(2, 1, 'a copy.mp4', 'w')
g.right(14, 18, 1); g.put(20, 1, 'read the grain over many frames', 't')
g.down(36, 2, 4)
g.box(28, 5, 18, 3); g.put(31, 6, 'the script', 'w')
g.down(36, 8, 10)
g.put(39, 9, 'draw every frame again', 't')
g.box(0, 11, 18, 3); g.put(2, 12, 'frame in copy', 'w')
g.box(28, 11, 18, 3); g.put(30, 12, 'frame it draws', 'w')
g.put(18, 12, '◀───────▶', 'l')
g.put(19, 14, 'compare', 't')
g.put(0, 16, 'small differences everywhere', 't'); g.put(40, 16, 'compression, left alone', 't')
g.put(0, 17, 'one region far off, frame after frame', 'a'); g.put(40, 17, 'an edit, marked on the copy', 'a')
D['reveal'] = g.html()

root = pathlib.Path(__file__).resolve().parent
page = (root / 'how.template.html').read_text()
for key, body in D.items():
    page = page.replace('{{' + key + '}}', body)
assert '{{' not in page, 'a diagram slot was left empty'
(root.parent / 'web' / 'how.html').write_text(page)
