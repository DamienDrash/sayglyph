"""Shared helpers for the README demo SVGs: timeline keyframes, the notch pill, dot glyphs."""
import math

SANS = '-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", "Helvetica Neue", Helvetica, Arial, sans-serif'
MONO = 'ui-monospace, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace'

AMBER = "#FFB070"
CYAN = "#6FD3FF"
LILAC = "#C9A8FF"
SILVER = "#B8BCC6"
GREEN = "#7FE0A8"
CORAL = "#FF7A6B"


def f(x):
    s = f"{x:.2f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


class Anim:
    """Collects @keyframes. Each animated element gets one keyframes rule per property set."""

    def __init__(self, T):
        self.T = T
        self.rules = []
        self.n = 0

    def kf(self, stops, prop="opacity", ease="ease-in-out", unit=""):
        """stops: list of (seconds, value). Returns a style string for the element.
        value for transform is a CSS transform string; for opacity a number."""
        self.n += 1
        name = f"k{self.n}"
        stops = sorted(stops, key=lambda s: s[0])
        if stops[0][0] > 0:
            stops = [(0, stops[0][1])] + stops
        if stops[-1][0] < self.T:
            stops = stops + [(self.T, stops[-1][1])]
        lines = []
        for t, v in stops:
            p = 100 * t / self.T
            val = f(v) + unit if isinstance(v, (int, float)) else v
            lines.append(f"{f(p)}%{{{prop}:{val}}}")
        self.rules.append(f"@keyframes {name}{{{''.join(lines)}}}")
        return f"animation:{name} {f(self.T)}s {ease} infinite"

    def op(self, stops, ease="ease-in-out"):
        return self.kf(stops, "opacity", ease)

    def tr(self, stops, ease="ease-in-out"):
        return self.kf(stops, "transform", ease)

    def css(self):
        return "\n".join(self.rules)


def fade(t_in, t_out=None, d=0.25, lo=0, hi=1):
    """Opacity stops: lo until t_in, hi from t_in+d, back to lo at t_out (+d)."""
    s = [(0, lo), (t_in, lo), (t_in + d, hi)]
    if t_out is not None:
        s += [(t_out, hi), (t_out + d, lo)]
    return s


def svg_open(w, h, title, desc, extra_css=""):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" aria-labelledby="t d">
<title id="t">{title}</title>
<desc id="d">{desc}</desc>
<defs>
<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#0c0d10"/><stop offset="0.6" stop-color="#15161a"/><stop offset="1" stop-color="#1c1712"/></linearGradient>
<radialGradient id="warm" cx="0.5" cy="0.1" r="0.6"><stop offset="0" stop-color="#ee7f2d" stop-opacity="0.14"/><stop offset="1" stop-color="#ee7f2d" stop-opacity="0"/></radialGradient>
<linearGradient id="amber" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffc48f"/><stop offset="1" stop-color="#ee7f2d"/></linearGradient>
<linearGradient id="amberH" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#ffc48f"/><stop offset="1" stop-color="#ee7f2d"/></linearGradient>
<pattern id="grid" width="24" height="24" patternUnits="userSpaceOnUse"><circle cx="12" cy="12" r="1.2" fill="#fff" fill-opacity="0.045"/></pattern>
<filter id="glow" x="-30%" y="-60%" width="160%" height="220%"><feGaussianBlur stdDeviation="4"/></filter>
<filter id="shadow" x="-10%" y="-10%" width="120%" height="130%"><feDropShadow dx="0" dy="10" stdDeviation="12" flood-color="#000" flood-opacity="0.5"/></filter>
<clipPath id="frame"><rect width="{w}" height="{h}" rx="22"/></clipPath>
</defs>
<style>
text{{font-family:{SANS};}}
.m{{font-family:{MONO};}}
@@CSS@@
{extra_css}
@media (prefers-reduced-motion: reduce){{*{{animation:none!important;}}}}
</style>
<g clip-path="url(#frame)">
<rect width="{w}" height="{h}" fill="url(#bg)"/>
<rect width="{w}" height="{h}" fill="url(#grid)"/>
'''


def svg_close():
    return "</g>\n</svg>\n"


def finish(head, body, anim):
    return head.replace("@@CSS@@", anim.css()) + body + svg_close()


# ---------------------------------------------------------------- dot glyphs

def glyph(rows, pitch, pitch_y=None):
    pitch_y = pitch_y or pitch
    h, w = len(rows), len(rows[0])
    pts = []
    for y, r in enumerate(rows):
        for x, c in enumerate(r):
            if c == "#":
                pts.append(((x - (w - 1) / 2) * pitch, (y - (h - 1) / 2) * pitch_y))
    return pts


GLYPHS = {
    "mic": glyph(["..###..", ".#####.", ".#####.", ".#####.", "#.###.#", "#.....#", ".#...#.", "..###..", "...#..."], 2.6),
    "inf": glyph([".......", ".##.##.", "#..#..#", "#..#..#", ".##.##.", ".......", "......."], 2.9),
    "star": glyph(["...#...", "...#...", "..###..", "#######", "..###..", "...#...", "...#..."], 2.9),
    "check": glyph(["......#", ".....##", "#...##.", "##.##..", ".###...", "..#....", "......."], 2.9),
    "warn": glyph(["...#...", "..#.#..", "..#.#..", ".#.#.#.", ".#...#.", "#..#..#", "#######"], 2.9),
}

DIGITS = {
    "0": ["###", "#.#", "#.#", "#.#", "###"], "1": [".#.", "##.", ".#.", ".#.", "###"],
    "2": ["###", "..#", "###", "#..", "###"], "3": ["###", "..#", ".##", "..#", "###"],
    "4": ["#.#", "#.#", "###", "..#", "..#"], "5": ["###", "#..", "###", "..#", "###"],
    "6": ["###", "#..", "###", "#.#", "###"], "7": ["###", "..#", ".#.", ".#.", ".#."],
    "8": ["###", "#.#", "###", "#.#", "###"], "9": ["###", "#.#", "###", "..#", "###"],
}


def num_glyph(n):
    ds = [DIGITS[c] for c in str(n)]
    rows = [".".join(d[r] for d in ds) for r in range(5)]
    return glyph(rows, 2.7)


def dots_path(pts, r, ox=0, oy=0):
    """All dots as one path of tiny circles (two arcs each)."""
    out = []
    for x, y in pts:
        cx, cy = x + ox, y + oy
        out.append(f"M{f(cx - r)},{f(cy)}a{f(r)},{f(r)} 0 1,0 {f(2*r)},0a{f(r)},{f(r)} 0 1,0 {f(-2*r)},0")
    return "".join(out)


# ---------------------------------------------------------------- notch pill

SHOULDER = 7


def notch_path(cx, W, H):
    L, Rt, s = cx - W / 2, cx + W / 2, SHOULDER
    R = min(10 + (H - 34) * 0.36, H / 2, W / 2)
    return (f"M{f(L - s)},0Q{f(L)},0 {f(L)},{s}L{f(L)},{f(H - R)}Q{f(L)},{f(H)} {f(L + R)},{f(H)}"
            f"L{f(Rt - R)},{f(H)}Q{f(Rt)},{f(H)} {f(Rt)},{f(H - R)}L{f(Rt)},{s}Q{f(Rt)},0 {f(Rt + s)},0Z")


def rim_path(cx, W, H):
    """The lower outline (sides and bottom), the part the rim colour is drawn on."""
    L, Rt = cx - W / 2, cx + W / 2
    R = min(10 + (H - 34) * 0.36, H / 2, W / 2)
    top = 10
    return (f"M{f(L)},{top}L{f(L)},{f(H - R)}Q{f(L)},{f(H)} {f(L + R)},{f(H)}"
            f"L{f(Rt - R)},{f(H)}Q{f(Rt)},{f(H)} {f(Rt)},{f(H - R)}L{f(Rt)},{top}")


NOTCH_W, NOTCH_H, WING, LIP = 190, 34, 48, 26


class Pill:
    """A notch pill drawn at (cx, 0) in its own coordinates, scaled by `scale`.

    phases: list of (t_start, t_end, state, label, extra) where state in
    hold/handsfree/command/processing/done. Between phases the pill stays live;
    before the first and after the last it is folded into the notch.
    """

    COL = {"hold": AMBER, "handsfree": CYAN, "command": LILAC, "processing": SILVER, "done": GREEN, "error": CORAL}

    def __init__(self, anim, cx, scale=1.4, static="done"):
        self.a = anim
        self.cx = cx
        self.s = scale
        self.static = static

    def svg(self, phases, words=0, meter_seed=1):
        a, s = self.a, self.s
        W = NOTCH_W + 2 * WING
        H = NOTCH_H + LIP
        t0 = phases[0][0]
        t1 = phases[-1][1]
        out = [f'<g transform="translate({f(self.cx)} 0) scale({f(s)})">']
        # body grows from the notch: scale from notch size to live size around the top centre.
        sx0, sy0 = NOTCH_W / W, NOTCH_H / H
        grow = [(0, f"scale({f(sx0)},{f(sy0)})"), (t0, f"scale({f(sx0)},{f(sy0)})"),
                (t0 + 0.22, "scale(1.03,1.06)"), (t0 + 0.38, "scale(1,1)")]
        # processing is narrower
        for (ta, tb, st, _, _) in phases:
            if st == "processing":
                grow += [(ta, "scale(1,1)"), (ta + 0.3, f"scale({f((W - 40) / W)},1)"),
                         (tb, f"scale({f((W - 40) / W)},1)"), (tb + 0.3, "scale(1,1)")]
        grow += [(t1, "scale(1,1)"), (t1 + 0.12, "scale(1.02,1.04)"), (t1 + 0.45, f"scale({f(sx0)},{f(sy0)})")]
        out.append(f'<g transform="scale(1,1)" style="{a.tr(grow)}">')
        out.append(f'<path d="{notch_path(0, W, H)}" fill="#000"/>')
        # rims per state
        for (ta, tb, st, _, _) in phases:
            col = self.COL[st]
            st_op = 1 if st == self.static else 0
            stops = [(0, 0), (ta, 0), (ta + 0.25, 1), (tb, 1), (tb + 0.25, 0)]
            if tb >= t1:
                stops = [(0, 0), (ta, 0), (ta + 0.25, 1), (t1, 1), (t1 + 0.35, 0)]
            out.append(f'<g opacity="{st_op}" style="{a.op(stops)}">'
                       f'<path d="{rim_path(0, W, H)}" fill="none" stroke="{col}" stroke-width="5" opacity="0.35" filter="url(#glow)"/>'
                       f'<path d="{rim_path(0, W, H)}" fill="none" stroke="{col}" stroke-width="1.3"/></g>')
        out.append("</g>")
        # ears and label, per phase
        exL, exR = -W / 2 + 26, W / 2 - 26
        ey = NOTCH_H / 2 + 1
        for i, (ta, tb, st, label, extra) in enumerate(phases):
            col = self.COL[st]
            st_op = 1 if st == self.static else 0
            end = tb if tb < t1 else t1 - 0.05
            stops = [(0, 0), (ta + 0.15, 0), (ta + 0.45, 1), (end, 1), (end + 0.2, 0)]
            g = [f'<g opacity="{st_op}" style="{a.op(stops)}">']
            if st in ("hold", "handsfree", "command"):
                gl = {"hold": "mic", "handsfree": "inf", "command": "star"}[st]
                g.append(f'<path d="{dots_path(GLYPHS[gl], 1.1, exL, ey)}" fill="{col}"/>')
                g.append(self.meter(exR, ey, col, ta, end, meter_seed + i))
            elif st == "processing":
                g.append(self.swarm(exL + 20, ey, col))
            elif st == "done":
                g.append(f'<path d="{dots_path(GLYPHS["check"], 1.15, exL, ey)}" fill="{col}"/>')
                g.append(f'<path d="{dots_path(num_glyph(words), 1.1, exR, ey)}" fill="{col}"/>')
            g.append(f'<text x="0" y="{NOTCH_H + 16}" text-anchor="middle" font-size="11.5" font-weight="500" fill="#f2f2f4">{label}</text>')
            g.append("</g>")
            out.append("".join(g))
        out.append("</g>")
        return "\n".join(out)

    def meter(self, x, y, col, ta, tb, seed):
        """7 columns x 5 rows of dots; a black lid per column moves to show the level."""
        a = self.a
        px, py = 3.6, 3.2
        cols = []
        rnd = _rng(seed)
        for c in range(7):
            cx = x + (c - 3) * px
            pts = [(cx, y + (r - 2) * py) for r in range(5)]
            bright = "".join(dots_path([p], 1.05) for p in pts)
            # lid: covers from the top down to the level; level drawn from a smooth random walk
            dur = 0.5 + 0.35 * rnd()
            n = 6
            stops = []
            for k in range(n + 1):
                t = dur * k / n
                lvl = 0.12 + 0.85 * rnd() * (1 - abs(c - 3) / 6)
                if k == n:
                    lvl = stops[0][2]
                stops.append((t, lvl * 5 * py, lvl))
            # keyframes in a short loop of its own (hidden outside the phase anyway)
            a.n += 1
            name = f"k{a.n}"
            ks = "".join(f"{f(100 * t / dur)}%{{transform:translateY({f(-h)}px)}}" for t, h, _ in stops)
            a.rules.append(f"@keyframes {name}{{{ks}}}")
            lid = (f'<rect x="{f(cx - 1.8)}" y="{f(y - 2.5 * py - 0.1)}" width="3.6" height="{f(5 * py)}" fill="#000" '
                   f'transform="translate(0 -{f(2.5*py)})" style="animation:{name} {f(dur)}s ease-in-out {f(-rnd()*dur)}s infinite alternate"/>')
            dim = "".join(dots_path([p], 1.05) for p in pts)
            cols.append(f'<path d="{bright}" fill="{col}"/>{lid}<path d="{dim}" fill="{col}" opacity="0.28"/>')
        return "".join(cols)

    def swarm(self, x, y, col):
        a = self.a
        rnd = _rng(7)
        groups = []
        for k, (dur, rad) in enumerate([(1.1, 7), (1.7, 11), (2.3, 4)]):
            pts = []
            for i in range(7):
                an = rnd() * 6.283
                rr = rad * (0.6 + 0.4 * rnd())
                pts.append((math.cos(an) * rr, math.sin(an) * rr))
            a.n += 1
            name = f"k{a.n}"
            a.rules.append(f"@keyframes {name}{{to{{transform:rotate({360 if k % 2 == 0 else -360}deg)}}}}")
            groups.append(f'<g transform="translate({f(x)} {f(y)})"><path d="{dots_path(pts, 1.05)}" fill="{col}" opacity="{0.55 + 0.2*k}" style="animation:{name} {dur}s linear infinite"/></g>')
        return "".join(groups)


def _rng(seed):
    state = [seed * 9301 + 49297]

    def r():
        state[0] = (state[0] * 9301 + 49297) % 233280
        return state[0] / 233280
    return r


# ---------------------------------------------------------------- scenery

def screen_top(w, cx, menu=True, app="Mail"):
    """A MacBook screen top: dark wallpaper band with a thin menu bar."""
    s = []
    if menu:
        s.append(f'<rect x="0" y="0" width="{w}" height="40" fill="#0b0b0d" opacity="0.85"/>')
        s.append(f'<text x="28" y="26" font-size="13" font-weight="600" fill="#e8e8ea">{app}</text>')
        s.append(f'<text x="{28 + 9*len(app)+16}" y="26" font-size="13" fill="#9a9aa2" xml:space="preserve">File   Edit   View</text>')
        # tray icon: small dot glyph square
        s.append(f'<g transform="translate({w-120} 13)"><rect width="14" height="14" rx="4" fill="none" stroke="#9a9aa2" stroke-width="1.2"/><circle cx="7" cy="7" r="2" fill="url(#amber)"/></g>')
        s.append(f'<text x="{w-28}" y="26" text-anchor="end" font-size="13" fill="#9a9aa2">9:41</text>')
    return "".join(s)


def window(x, y, w, h, title, body=""):
    return (f'<g transform="translate({f(x)} {f(y)})" filter="url(#shadow)">'
            f'<rect width="{w}" height="{h}" rx="12" fill="#1b1c20" stroke="#ffffff" stroke-opacity="0.09"/>'
            f'<path d="M0,12a12,12 0 0 1 12,-12h{w-24}a12,12 0 0 1 12,12v22h-{w}z" fill="#232429"/>'
            f'<circle cx="20" cy="17" r="5.5" fill="#ff5f57"/><circle cx="38" cy="17" r="5.5" fill="#febc2e"/><circle cx="56" cy="17" r="5.5" fill="#28c840"/>'
            f'<text x="{w/2}" y="22" text-anchor="middle" font-size="12.5" font-weight="600" fill="#9a9aa2">{title}</text>'
            f'{body}</g>')


def keycap(x, y, label, sub="", w=62, h=54):
    """A keyboard key drawn at (x, y). Returns (svg, inner group id) – caller animates."""
    sub_svg = f'<text x="{w/2}" y="{h-11}" text-anchor="middle" font-size="10" fill="#8d8d96">{sub}</text>' if sub else ""
    return (f'<rect width="{w}" height="{h}" rx="9" fill="#1f2025" stroke="#ffffff" stroke-opacity="0.14"/>'
            f'<rect x="1" y="{h-6}" width="{w-2}" height="5" rx="3" fill="#000" opacity="0.35"/>'
            f'<text x="{w/2}" y="{h/2 + 3 if sub else h/2 + 6}" text-anchor="middle" font-size="17" font-weight="500" fill="#ececf0">{label}</text>{sub_svg}')


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
