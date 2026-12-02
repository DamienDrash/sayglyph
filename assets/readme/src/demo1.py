import sys
sys.path.insert(0, __import__("os").path.dirname(__file__))
from common import *

T = 11.0
W, H = 960, 460
CX = 480
a = Anim(T)

DOWN, UP, DONE, FOLD = 0.9, 4.9, 6.1, 8.0
SPOKEN = "um the release moves to Wednesday and I'll send the notes tonight"
TYPED = "The release moves to Wednesday, and I'll send the notes tonight."
WORDS = len(TYPED.split())

head = svg_open(W, H, "Sayglyph: hold fn, speak, release",
                f"Hold the fn key and speak. A black pill grows out of the notch with a level meter. On release it turns to a swarm of dots while Whisper and a local model work, then shows a check and the word count, and the cleaned-up text appears in the Mail window: {esc(TYPED)}")
b = []
b.append(f'<rect width="{W}" height="{H}" fill="url(#warm)"/>')
b.append(screen_top(W, CX))

# --- editor window
wx, wy, ww, wh = 150, 118, 660, 220
body = []
body.append(f'<text x="22" y="62" font-size="13" fill="#8d8d96">To:</text><text x="52" y="62" font-size="13" fill="#e2e2e6">Anna</text>')
body.append(f'<line x1="16" y1="74" x2="{ww-16}" y2="74" stroke="#fff" stroke-opacity="0.08"/>')
body.append(f'<text x="22" y="96" font-size="13" fill="#8d8d96">Subject:</text><text x="80" y="96" font-size="13" fill="#e2e2e6">Release</text>')
body.append(f'<line x1="16" y1="108" x2="{ww-16}" y2="108" stroke="#fff" stroke-opacity="0.08"/>')
# inserted text: soft highlight then plain
ins = fade(DONE, T - 0.7, 0.18)
body.append(f'<g opacity="1" style="{a.op(ins)}">'
            f'<rect x="18" y="126" width="610" height="28" rx="5" fill="#ee7f2d" opacity="0" style="{a.op([(0,0),(DONE,0),(DONE+0.1,0.22),(DONE+1.2,0)])}"/>'
            f'<text x="24" y="146" font-size="16.5" fill="#f4f4f6">{esc(TYPED)}</text></g>')
# caret: at line start before, after text later (approximate position)
blink = a.op([(i * 0.55, (i + 1) % 2) for i in range(int(T / 0.55) + 1)], ease="steps(1,end)")
body.append(f'<g opacity="0" style="{a.op([(0,1),(DONE,1),(DONE+0.01,0),(T-0.6,0),(T-0.59,1)], ease="steps(1,end)")}"><rect x="23" y="129" width="1.6" height="21" fill="#ffb070" style="{blink}"/></g>')
b.append(window(wx, wy, ww, wh, "New Message", "".join(body)))

# --- notch and pill
b.append(f'<path d="{notch_path(CX, NOTCH_W*1.4, NOTCH_H*1.4)}" fill="#000"/>')
pill = Pill(a, CX, 1.4, static="done")
b.append(pill.svg([
    (DOWN, UP, "hold", "Listening · release to insert", 0),
    (UP, DONE, "processing", "Transcribing …", 0),
    (DONE, FOLD, "done", f"Inserted · {WORDS} words", 0),
], words=WORDS))

# --- key cap
kx, ky = 64, 370
press = a.tr([(0, "translateY(0px)"), (DOWN - 0.08, "translateY(0px)"), (DOWN, "translateY(3px)"), (UP - 0.05, "translateY(3px)"), (UP + 0.05, "translateY(0px)")])
glowk = a.op([(0, 0), (DOWN - 0.05, 0), (DOWN + 0.05, 1), (UP - 0.05, 1), (UP + 0.1, 0)])
b.append(f'<g transform="translate({kx} {ky})"><g style="{press}">{keycap(0, 0, "fn", "", 62, 54)}'
         f'<rect width="62" height="54" rx="9" fill="none" stroke="url(#amber)" stroke-width="2" opacity="0" style="{glowk}"/></g>'
         f'<text x="31" y="74" text-anchor="middle" font-size="12" fill="#ffb070" opacity="0" style="{a.op(fade(DOWN, UP - 0.2, 0.15))}">hold</text>'
         f'<text x="31" y="74" text-anchor="middle" font-size="12" fill="#9a9aa2" opacity="0" style="{a.op(fade(UP, FOLD, 0.15))}">release</text></g>')

# --- speech bubble with word-by-word reveal
bx, by, bw, bh = 160, 372, 640, 50
reveal_end = UP - 0.35
cover = a.tr([(0, "translateX(0px)"), (DOWN + 0.25, "translateX(0px)"), (reveal_end, f"translateX({bw - 60}px)")], ease="linear")
b.append(f'<clipPath id="bc"><rect x="{bx}" y="{by}" width="{bw}" height="{bh}" rx="25"/></clipPath>')
b.append(f'<g opacity="1" style="{a.op([(0,0),(DOWN,0),(DOWN+0.2,1),(DONE+0.6,1),(DONE+1.1,0.45),(T-0.7,0.45),(T-0.4,0)])}">'
         f'<rect x="{bx}" y="{by}" width="{bw}" height="{bh}" rx="25" fill="#1d1e23" stroke="#fff" stroke-opacity="0.08"/>'
         f'<path d="{dots_path(GLYPHS["mic"], 1.15, bx + 30, by + bh/2)}" fill="#ffb070"/>'
         f'<text x="{bx+52}" y="{by+31}" font-size="16" font-style="italic" fill="#c9c9cf">“{esc(SPOKEN)}”</text>'
         f'<g clip-path="url(#bc)"><rect x="{bx+50}" y="{by+6}" width="{bw-60}" height="{bh-12}" fill="#1d1e23" transform="translate({bw-60} 0)" style="{cover}"/></g>'
         f'</g>')
b.append(f'<text x="{bx+bw+24}" y="{by+31}" font-size="12.5" fill="#8d8d96" opacity="0" style="{a.op(fade(DOWN+0.3, UP, 0.2))}">you say</text>')

open(sys.argv[1], "w").write(finish(head, "\n".join(b), a))
