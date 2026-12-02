import sys
sys.path.insert(0, __import__("os").path.dirname(__file__))
from common import *

T = 12.0
W, H = 960, 450
a = Anim(T)
SPOKEN = "um so the deploy is moving to friday uh I'll update the release notes"
T_OUT = 10.7
head = svg_open(W, H, "Sayglyph writes in the style of the app you are in",
                "The same spoken sentence, 'um so the deploy is moving to friday uh I'll update the release notes', becomes a casual chat message in Messages without a full stop, a formal email in Mail ('The deploy is moving to Friday. I will update the release notes.') and stays verbatim, only without fillers, in a code editor.")
b = [f'<rect width="{W}" height="{H}" fill="url(#warm)"/>']
allop = [(0, 1), (T_OUT, 1), (T_OUT + 0.5, 0), (T - 0.01, 0), (T, 1)]
b.append(f'<g opacity="1" style="{a.op(allop)}">')

# spoken line, word by word
FS = 16
x = 66
b.append(f'<path d="{dots_path(GLYPHS["mic"], 1.1, 40, 62)}" fill="#ffb070"/>')
for i, w in enumerate(SPOKEN.split()):
    t = 0.3 + 0.12 * i
    col = "#8d8d96" if w in ("um", "uh") else "#d6d6dc"
    b.append(f'<text class="m" x="{f(x)}" y="68" font-size="{FS}" fill="{col}" opacity="1" style="{a.op([(0,0),(t,0),(t+0.18,1)])}">{w}</text>')
    x += (len(w) + 1) * FS * 0.6

cards = [
    ("Messages", "Personal · Casual", "no full stop in a chat", "chat",
     ["So the deploy is moving to", "Friday, I'll update the", "release notes"]),
    ("Mail", "Email · Formal", "complete sentences", "mail",
     ["The deploy is moving to Friday.", "I will update the release", "notes."]),
    ("VS Code", "Code · Verbatim", "your words, fillers out", "code",
     ["// So the deploy is moving", "   to Friday. I'll update", "   the release notes."]),
]
CW, CH, CY = 280, 262, 108
for k, (app, cat, note, kind, lines) in enumerate(cards):
    cx = 30 + k * (CW + 35)
    t0 = 2.3 + 1.55 * k
    g = [f'<g transform="translate({cx} {CY})">']
    g.append(f'<rect width="{CW}" height="{CH}" rx="14" fill="#18191d" stroke="#fff" stroke-opacity="0.09"/>')
    g.append(f'<rect width="{CW}" height="{CH}" rx="14" fill="none" stroke="url(#amber)" stroke-width="1.6" opacity="0" style="{a.op([(0,0),(t0,0),(t0+0.25,1),(t0+1.4,1),(t0+1.8,0)])}"/>')
    g.append(f'<circle cx="22" cy="24" r="4.5" fill="#ff5f57"/><circle cx="36" cy="24" r="4.5" fill="#febc2e"/><circle cx="50" cy="24" r="4.5" fill="#28c840"/>')
    g.append(f'<text x="{CW-18}" y="29" text-anchor="end" font-size="13" font-weight="600" fill="#e8e8ec">{app}</text>')
    g.append(f'<line x1="0" y1="46" x2="{CW}" y2="46" stroke="#fff" stroke-opacity="0.07"/>')
    lop = lambda j: a.op([(0, 0), (t0 + 0.35 + 0.12 * j, 0), (t0 + 0.55 + 0.12 * j, 1)])
    if kind == "chat":
        g.append(f'<g opacity="1" style="{lop(0)}"><rect x="36" y="72" width="226" height="84" rx="18" fill="#2d2e35"/>')
        for j, ln in enumerate(lines):
            g.append(f'<text x="52" y="{98 + j*22}" font-size="15" fill="#f2f2f5">{esc(ln)}</text>')
        g.append("</g>")
        g.append(f'<text x="262" y="172" text-anchor="end" font-size="11" fill="#6e6e77" opacity="1" style="{lop(1)}">Delivered</text>')
    elif kind == "mail":
        g.append(f'<text x="18" y="72" font-size="12.5" fill="#8d8d96">To: <tspan fill="#e2e2e6">Team</tspan></text>')
        g.append(f'<text x="18" y="96" font-size="12.5" fill="#8d8d96">Subject: <tspan fill="#e2e2e6">Deploy</tspan></text>')
        g.append(f'<line x1="14" y1="108" x2="{CW-14}" y2="108" stroke="#fff" stroke-opacity="0.07"/>')
        for j, ln in enumerate(lines):
            g.append(f'<text x="18" y="{136 + j*22}" font-size="15" fill="#f2f2f5" opacity="1" style="{lop(j)}">{esc(ln)}</text>')
    else:
        g.append(f'<text class="m" x="16" y="76" font-size="12" fill="#55555d">40</text>')
        g.append(f'<text class="m" x="44" y="76" font-size="13" fill="#c9a8ff">fn <tspan fill="#ffb070">retry</tspan><tspan fill="#d6d6dc">() {{</tspan></text>')
        for j, ln in enumerate(lines):
            g.append(f'<text class="m" x="60" y="{98 + j*22}" font-size="13" fill="#7FE0A8" opacity="1" style="{lop(j)}" xml:space="preserve">{esc(ln)}</text>')
        g.append(f'<text class="m" x="16" y="98" font-size="12" fill="#55555d">41</text>')
        g.append(f'<text class="m" x="16" y="164" font-size="12" fill="#55555d">42</text>')
        g.append(f'<text class="m" x="44" y="164" font-size="13" fill="#d6d6dc">}}</text>')
    # category chip
    cw = len(cat) * 7 + 24
    g.append(f'<g transform="translate(18 {CH - 66})"><rect width="{f(cw)}" height="24" rx="12" fill="#ee7f2d" fill-opacity="0.12" stroke="#ee7f2d" stroke-opacity="0.45"/>'
             f'<text x="{f(cw/2)}" y="16.5" text-anchor="middle" font-size="12.5" font-weight="600" fill="#ffb070">{cat}</text></g>')
    g.append(f'<text x="18" y="{CH - 20}" font-size="12.5" fill="#8d8d96">{note}</text>')
    g.append("</g>")
    b.append("".join(g))

b.append(f'<text x="{W/2}" y="{H - 30}" text-anchor="middle" font-size="13" fill="#8d8d96">Five categories, five styles. Move any app to another category in Styles.</text>')
b.append("</g>")
open(sys.argv[1], "w").write(finish(head, "\n".join(b), a))
