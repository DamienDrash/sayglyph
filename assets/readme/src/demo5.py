import sys
sys.path.insert(0, __import__("os").path.dirname(__file__))
from common import *

T = 8.0
W, H = 960, 330
a = Anim(T)
head = svg_open(W, H, "Everything runs on your device",
                "Audio from the microphone goes to Whisper (whisper.cpp) and then to a local language model (Qwen3 4B through llama.cpp), and the text goes into your app, all inside your device. The path to a cloud server is crossed out: no server, no account, no telemetry. The network is used only for model downloads you start.")
b = [f'<rect width="{W}" height="{H}" fill="url(#warm)"/>']
# boundary
b.append('<rect x="36" y="58" width="680" height="246" rx="22" fill="#ee7f2d" fill-opacity="0.03" stroke="#ee7f2d" stroke-opacity="0.6" stroke-width="1.5" stroke-dasharray="6 6"/>')
b.append('<text x="60" y="88" font-size="13" font-weight="600" letter-spacing="0.6" fill="#ffb070">YOUR DEVICE</text>')
stages = [
    ("Microphone", "while you hold the key", "audio stays in memory"),
    ("Recognition", "whisper.cpp · Whisper", "+ Silero VAD"),
    ("Clean-up", "llama.cpp · Qwen3 4B", "or your own local server"),
    ("Your app", "text at the cursor", "never into password fields"),
]
BW, BY, BH = 142, 116, 120
xs = [60 + i * (BW + 21) for i in range(4)]
for i, (t1, t2, t3) in enumerate(stages):
    x = xs[i]
    t = 0.4 + i * 1.3
    g = [f'<g transform="translate({x} {BY})">']
    g.append(f'<rect width="{BW}" height="{BH}" rx="14" fill="#18191d" stroke="#fff" stroke-opacity="0.1"/>')
    g.append(f'<rect width="{BW}" height="{BH}" rx="14" fill="none" stroke="url(#amber)" stroke-width="1.6" opacity="0" style="{a.op([(0,0),(t,0),(t+0.25,1),(t+1.3,1),(t+1.7,0)])}"/>')
    icon = {0: dots_path(GLYPHS["mic"], 1.3, BW/2, 30), 1: dots_path(glyph(["...#...", ".#.#.#.", "##.#.##", ".#.#.#.", "...#..."], 3.2), 1.25, BW/2, 30),
            2: dots_path(GLYPHS["star"], 1.3, BW/2, 30), 3: dots_path(GLYPHS["check"], 1.3, BW/2, 30)}[i]
    g.append(f'<path d="{icon}" fill="url(#amber)"/>')
    g.append(f'<text x="{BW/2}" y="70" text-anchor="middle" font-size="15" font-weight="600" fill="#f2f2f5">{t1}</text>')
    g.append(f'<text x="{BW/2}" y="91" text-anchor="middle" font-size="11.5" fill="#a4a4ad">{t2}</text>')
    g.append(f'<text x="{BW/2}" y="107" text-anchor="middle" font-size="11.5" fill="#a4a4ad">{t3}</text>')
    g.append("</g>")
    b.append("".join(g))
    if i < 3:
        ax = x + BW
        b.append(f'<line x1="{ax+3}" y1="{BY+BH/2}" x2="{ax+18}" y2="{BY+BH/2}" stroke="#ffb070" stroke-opacity="0.35" stroke-width="1.5"/>')
        for k in range(3):
            mv = a.tr([(0, "translateX(0px)"), (t + 0.9, "translateX(0px)"), (t + 1.4, "translateX(15px)"), (t + 1.41, "translateX(0px)")], ease="ease-in")
            b.append(f'<g transform="translate({ax+3} {BY+BH/2 + (k-1)*5})"><g style="{mv}"><circle r="1.8" fill="#ffc48f" opacity="0" style="{a.op([(0,0),(t+0.85+k*0.05,0),(t+0.95+k*0.05,1),(t+1.35,1),(t+1.4,0)])}"/></g></g>')
b.append(f'<text x="60" y="280" font-size="12.5" fill="#8d8d96">The network is used only for model downloads you start: pinned revision, SHA-256 checked.</text>')

# cloud, crossed out
cx, cy = 840, 150
cloud = f"M{cx-46},{cy+22}a22,22 0 0 1 4,-43a30,30 0 0 1 56,-8a22,22 0 0 1 32,20a16,16 0 0 1 -4,31z"
b.append(f'<path d="{cloud}" fill="none" stroke="#6e6e77" stroke-width="2" stroke-dasharray="5 5"/>')
b.append(f'<text x="{cx+2}" y="{cy+8}" text-anchor="middle" font-size="13" fill="#8d8d96">cloud</text>')
b.append(f'<line x1="718" y1="{cy}" x2="{cx-52}" y2="{cy}" stroke="#6e6e77" stroke-width="1.5" stroke-dasharray="4 5"/>')
# packet that tries to leave and is stopped
b.append(f'<g transform="translate(722 {cy})"><circle r="3" fill="#ffc48f" opacity="0" style="{a.op([(0,0),(1.0,0),(1.1,1),(1.75,1),(1.95,0),(5.0,0),(5.1,1),(5.75,1),(5.95,0)])}"/></g>')
xc = 756
xop = a.op([(0, 0.55), (1.7, 0.55), (1.8, 1), (2.6, 0.55), (5.7, 0.55), (5.8, 1), (6.6, 0.55)])
b.append(f'<g transform="translate({xc} {cy})" opacity="1" style="{xop}"><circle r="15" fill="#15161a" stroke="#FF7A6B" stroke-width="1.6"/>'
         f'<path d="M-6,-6L6,6M6,-6L-6,6" stroke="#FF7A6B" stroke-width="2.4" stroke-linecap="round"/></g>')
for i, s in enumerate(["no server", "no account", "no telemetry", "no audio stored"]):
    b.append(f'<text x="{cx-46}" y="{cy+70+i*22}" font-size="13.5" fill="#d6d6dc"><tspan fill="#FF7A6B">×</tspan>  {s}</text>')
open(sys.argv[1], "w").write(finish(head, "\n".join(b), a))
