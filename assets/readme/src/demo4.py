import sys
sys.path.insert(0, __import__("os").path.dirname(__file__))
from common import *

T = 11.0
W, H = 960, 460
CX = 480
a = Anim(T)
SEL0, DOWN, UP, DONE, FOLD, RESET = 0.4, 1.7, 4.3, 5.6, 7.6, 10.2
OLD = "the numbers look fine i guess, just send them whenever"
NEW = "The figures look correct. Please send them at your convenience."
WORDS = len(NEW.split())
head = svg_open(W, H, "Sayglyph command mode: change selected text by voice",
                f"Text is selected in a document. Holding fn and control and saying 'make this more formal' turns the pill lilac; after release the local model rewrites the selection to: {esc(NEW)}")
b = [f'<rect width="{W}" height="{H}" fill="url(#warm)"/>', screen_top(W, CX, app="Pages")]

wx, wy, ww, wh = 150, 118, 660, 220
body = [f'<text x="24" y="70" font-size="16.5" fill="#f4f4f6">Hi Tom,</text>']
selw = len(OLD) * 8.1
sel = a.tr([(0, "scaleX(0)"), (SEL0, "scaleX(0)"), (SEL0 + 0.7, "scaleX(1)")], ease="ease-out")
body.append(f'<g opacity="0" style="{a.op([(0,0),(0.01,1),(DONE,1),(DONE+0.25,0),(T-0.01,0),(T,1)])}">'
            f'<g transform="translate(20 92)"><rect width="{f(selw)}" height="26" rx="3" fill="#ee7f2d" fill-opacity="0.32" style="{sel}"/></g>'
            f'<text x="24" y="110" font-size="16.5" fill="#f4f4f6">{esc(OLD)}</text></g>')
body.append(f'<g opacity="1" style="{a.op([(0,0),(DONE+0.1,0),(DONE+0.35,1),(RESET,1),(RESET+0.4,0)])}">'
            f'<rect x="20" y="92" width="{f(len(NEW)*8.1)}" height="26" rx="3" fill="#C9A8FF" opacity="0" style="{a.op([(0,0),(DONE+0.1,0),(DONE+0.3,0.25),(DONE+1.6,0)])}"/>'
            f'<text x="24" y="110" font-size="16.5" fill="#f4f4f6">{esc(NEW)}</text></g>')
body.append(f'<text x="24" y="150" font-size="16.5" fill="#f4f4f6">Thanks!</text>')
b.append(window(wx, wy, ww, wh, "Report.pages", "".join(body)))

b.append(f'<path d="{notch_path(CX, NOTCH_W*1.4, NOTCH_H*1.4)}" fill="#000"/>')
pill = Pill(a, CX, 1.4, static="done")
b.append(pill.svg([
    (DOWN, UP, "command", "Command mode · say what to change", 0),
    (UP, DONE, "processing", "Editing …", 0),
    (DONE, FOLD, "done", f"Inserted · {WORDS} words", 0),
], words=WORDS, meter_seed=5))

press = lambda: a.tr([(0, "translateY(0px)"), (DOWN - 0.08, "translateY(0px)"), (DOWN, "translateY(3px)"), (UP - 0.05, "translateY(3px)"), (UP + 0.05, "translateY(0px)")])
glowk = lambda: a.op([(0, 0), (DOWN - 0.05, 0), (DOWN + 0.05, 1), (UP - 0.05, 1), (UP + 0.1, 0)])
for i, (lab, sub) in enumerate([("fn", ""), ("⌃", "control")]):
    kx = 30 + i * 70
    b.append(f'<g transform="translate({kx} 370)"><g style="{press()}">{keycap(0, 0, lab, sub, 60, 54)}'
             f'<rect width="60" height="54" rx="9" fill="none" stroke="#C9A8FF" stroke-width="2" opacity="0" style="{glowk()}"/></g></g>')
b.append(f'<text x="95" y="444" text-anchor="middle" font-size="12" fill="#C9A8FF" opacity="0" style="{a.op(fade(DOWN, UP - 0.2, 0.15))}">hold</text>')

bx, by, bw, bh = 190, 372, 420, 50
SPOKEN = "make this more formal"
b.append(f'<clipPath id="bc"><rect x="{bx}" y="{by}" width="{bw}" height="{bh}" rx="25"/></clipPath>')
cover = a.tr([(0, "translateX(0px)"), (DOWN + 0.3, "translateX(0px)"), (UP - 0.6, f"translateX({bw-60}px)")], ease="linear")
b.append(f'<g opacity="1" style="{a.op([(0,0),(DOWN,0),(DOWN+0.2,1),(DONE+0.6,1),(DONE+1.1,0.45),(RESET,0.45),(RESET+0.4,0)])}">'
         f'<rect x="{bx}" y="{by}" width="{bw}" height="{bh}" rx="25" fill="#1d1e23" stroke="#fff" stroke-opacity="0.08"/>'
         f'<path d="{dots_path(GLYPHS["star"], 1.15, bx + 30, by + bh/2)}" fill="#C9A8FF"/>'
         f'<text x="{bx+52}" y="{by+31}" font-size="16" font-style="italic" fill="#c9c9cf">“{SPOKEN}”</text>'
         f'<g clip-path="url(#bc)"><rect x="{bx+50}" y="{by+6}" width="{bw-60}" height="{bh-12}" fill="#1d1e23" transform="translate({bw-60} 0)" style="{cover}"/></g></g>')
b.append(f'<text x="{bx+bw+24}" y="{by+22}" font-size="12.5" fill="#8d8d96">select text, hold fn + ⌃,</text>'
         f'<text x="{bx+bw+24}" y="{by+40}" font-size="12.5" fill="#8d8d96">say what to change</text>')
open(sys.argv[1], "w").write(finish(head, "\n".join(b), a))
