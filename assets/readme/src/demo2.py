import sys
sys.path.insert(0, __import__("os").path.dirname(__file__))
from common import *

T = 11.0
W, H = 960, 400
a = Anim(T)
FS = 18
CW = FS * 0.6  # monospace advance

RAW = ["um", "so", "the", "cooper", "netties", "upgrade", "ships", "on", "tuesday", "no", "wednesday", "uh", "at", "nine"]
# raw index -> clean text
KEEP = {1: "So", 2: "the", 3: "Kubernetes", 5: "upgrade", 6: "ships", 7: "on", 10: "Wednesday", 12: "at", 13: "nine."}
FILLER = {0, 11}
CORR = {8, 9}
DICT = {3, 4}

RX, RY = 86, 138
CY = 312
t_strike_f, t_strike_c, t_dict, t_move, t_out = 3.0, 3.7, 4.4, 5.5, 10.1

head = svg_open(W, H, "Sayglyph cleans up what you say",
                "The raw transcript 'um so the cooper netties upgrade ships on tuesday no wednesday uh at nine' is cleaned up on the device: the fillers um and uh are removed, the self-correction keeps only Wednesday, the dictionary turns 'cooper netties' into Kubernetes, and punctuation is added: 'So the Kubernetes upgrade ships on Wednesday at nine.'")
b = []
b.append(f'<rect width="{W}" height="{H}" fill="url(#warm)"/>')
out_all = [(0, 1), (t_out, 1), (t_out + 0.5, 0), (T - 0.01, 0), (T, 1)]

def lbl(x, y, s):
    return f'<text x="{x}" y="{y}" font-size="13" font-weight="600" letter-spacing="0.6" fill="#8d8d96">{s}</text>'

b.append(lbl(RX, 84, "WHAT YOU SAID"))
b.append(lbl(RX, CY - 46, "WHAT GETS TYPED"))
b.append(f'<path d="{dots_path(GLYPHS["mic"], 1.1, RX - 30, RY - 6)}" fill="#ffb070"/>')
b.append(f'<g transform="translate({RX - 30} {CY - 6})"><rect x="-9" y="-12" width="3" height="22" rx="1.5" fill="#ffb070"/></g>')

# raw tokens
pos = []
x = RX
for w in RAW:
    pos.append(x)
    x += (len(w) + 1) * CW

raw = ['<g opacity="1" style="%s">' % a.op(out_all)]
clean = ['<g opacity="1" style="%s">' % a.op(out_all)]
chips = []
for i, w in enumerate(RAW):
    t_in = 0.3 + 0.17 * i
    removed = i in FILLER or i in CORR
    dim_to = 0.3 if removed else 0.45
    stops = [(0, 0), (t_in, 0), (t_in + 0.2, 1), (t_move, 1), (t_move + 0.5, dim_to)]
    col = "#e9e9ee"
    raw.append(f'<text class="m" x="{f(pos[i])}" y="{RY}" font-size="{FS}" fill="{col}" opacity="{dim_to}" style="{a.op(stops)}">{w}</text>')
    wpx = len(w) * CW
    if i in FILLER or i in CORR:
        ts = t_strike_f if i in FILLER else t_strike_c
        sc = a.tr([(0, "scaleX(0)"), (ts, "scaleX(0)"), (ts + 0.35, "scaleX(1)")])
        raw.append(f'<g transform="translate({f(pos[i] - 2)} {RY - 6})"><rect width="{f(wpx + 4)}" height="2.4" rx="1.2" fill="#FF7A6B" style="{sc}"/></g>')
    if i in DICT:
        sc = a.tr([(0, "scaleX(0)"), (t_dict, "scaleX(0)"), (t_dict + 0.35, "scaleX(1)")])
        raw.append(f'<g transform="translate({f(pos[i])} {RY + 7})"><rect width="{f(wpx)}" height="2.4" rx="1.2" fill="#FFB070" style="{sc}"/></g>')
    if i == 10:
        sc = a.tr([(0, "scaleX(0)"), (t_strike_c + 0.2, "scaleX(0)"), (t_strike_c + 0.55, "scaleX(1)")])
        raw.append(f'<g transform="translate({f(pos[i])} {RY + 7})"><rect width="{f(wpx)}" height="2.4" rx="1.2" fill="#7FE0A8" style="{sc}"/></g>')
raw.append("</g>")

def chip(x, y, text, col, t):
    w = len(text) * 7.2 + 20
    return (f'<g opacity="1" style="{a.op([(0,0),(t,0),(t+0.3,1)])}"><g transform="translate({f(x)} {y})">'
            f'<rect width="{f(w)}" height="24" rx="12" fill="{col}" fill-opacity="0.12" stroke="{col}" stroke-opacity="0.5"/>'
            f'<text x="{f(w/2)}" y="16.5" text-anchor="middle" font-size="12.5" fill="{col}">{text}</text></g></g>')

chip_y = RY + 22
chips.append(chip(pos[0] - 6, chip_y, "filler", "#FF7A6B", t_strike_f))
chips.append(chip(pos[11] - 6, chip_y, "filler", "#FF7A6B", t_strike_f))
chips.append(chip(pos[8], chip_y + 30, "self-correction: keep Wednesday", "#7FE0A8", t_strike_c + 0.2))
chips.append(chip(pos[3], chip_y + 30, "dictionary → Kubernetes", "#FFB070", t_dict))

# clean tokens fly from the raw positions
cx = RX
order = sorted(KEEP)
for k, i in enumerate(order):
    w = KEEP[i]
    dx, dy = pos[i] - cx, RY - CY
    delay = 0.05 * k
    tr = a.tr([(0, f"translate({f(dx)}px,{f(dy)}px)"), (t_move + delay, f"translate({f(dx)}px,{f(dy)}px)"),
               (t_move + delay + 0.75, "translate(0px,0px)")], ease="cubic-bezier(.3,.7,.2,1)")
    op = a.op([(0, 0), (t_move + delay, 0), (t_move + delay + 0.15, 1)])
    clean.append(f'<g opacity="1" style="{op}"><text class="m" x="{f(cx)}" y="{CY}" font-size="{FS + 2}" font-weight="600" fill="#fff" transform="translate(0 0)" style="{tr}">{w}</text></g>')
    cx += (len(w) + 1) * (FS + 2) * 0.6
clean.append("</g>")
b += raw + chips + clean
# underline glow for the result
b.append(f'<g opacity="1" style="{a.op([(0,0),(t_move+0.9,0),(t_move+1.3,1),(t_out,1),(t_out+0.5,0)])}">'
         f'<rect x="{RX}" y="{CY + 14}" width="{f(cx - RX - 12)}" height="2" rx="1" fill="url(#amberH)"/>'
         f'<text x="{RX}" y="{CY + 44}" font-size="13" fill="#8d8d96">Whisper and a local language model, on your device · no audio stored</text></g>')

open(sys.argv[1], "w").write(finish(head, "\n".join(b), a))
