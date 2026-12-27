#!/usr/bin/env python3
"""Builds the website (https://damiendrash.github.io/sayglyph/) and checks it.

    python3 -I site/build.py <output folder>     default: target/site

template.html is the start page, page.html every other page; both share parts/. Texts are in
text/<language>.json, the other pages in pages/<name>.<language>.html. No dependencies. The build
fails when a text is missing or unused, a page lacks a language, a title or description is too long
for search results, a link or image does not exist, or a page would load anything from another site.
"""
import html
import html.parser
import json
import math
import pathlib
import re
import shutil
import sys

SITE = pathlib.Path(__file__).resolve().parent
ROOT = SITE.parent
BASE = 'https://damiendrash.github.io/sayglyph/'
REPO = 'https://github.com/DamienDrash/sayglyph'
LANGUAGES = {'en': '', 'de': 'de/'}
PAGES = ['', 'compare/', 'linux/', 'faq/']
ASSETS = ['logo.svg', 'social-preview.png', 'readme/demo-dictate.svg', 'readme/demo-cleanup.svg',
          'readme/demo-styles.svg', 'readme/demo-command.svg', 'screenshots/home-dark.png']

# 5 × 7 dots per letter, one string per row.
FONT = {
    'S': ['01111', '10000', '10000', '01110', '00001', '00001', '11110'],
    'A': ['01110', '10001', '10001', '11111', '10001', '10001', '10001'],
    'Y': ['10001', '10001', '01010', '00100', '00100', '00100', '00100'],
    'G': ['01110', '10001', '10000', '10111', '10001', '10001', '01110'],
    'L': ['10000', '10000', '10000', '10000', '10000', '10000', '11111'],
    'P': ['11110', '10001', '10001', '11110', '10000', '10000', '10000'],
    'H': ['10001', '10001', '10001', '11111', '10001', '10001', '10001'],
}
ROWS, WAVE = 11, 28


def raster() -> str:
    """The picture of the first screen: a sound wave that turns into the name, all in dots."""
    word = 'SAYGLYPH'
    cols = WAVE + 6 * len(word) + 2
    lit = set()
    for i, letter in enumerate(word):
        for y, row in enumerate(FONT[letter]):
            lit |= {(WAVE + 1 + i * 6 + x, y + 2) for x, dot in enumerate(row) if dot == '1'}
    wave = {}
    for x in range(WAVE - 1):
        height = abs(math.sin(x * .9) * 3.2 + math.sin(x * .37 + 1) * 2.6)
        half = round(min(5, height * min(1, (WAVE - x) / 7)))
        wave[x] = {(x, 5 + d) for d in range(-half, half + 1)}
    on = lit.union(*wave.values())

    def dots(points):
        return ''.join(f'<circle cx="{x * 10 + 5}" cy="{y * 10 + 5}" r="3.6"/>' for x, y in sorted(points))

    out = [f'<svg viewBox="0 0 {cols * 10} {ROWS * 10}" aria-hidden="true" focusable="false">']
    out.append(f'<g class="o">{dots({(x, y) for x in range(cols) for y in range(ROWS)} - on)}</g>')
    for phase in range(4):
        points = set().union(*(p for x, p in wave.items() if x % 4 == phase))
        out.append(f'<g class="l w w{phase}">{dots(points)}</g>')
    out.append(f'<g class="l">{dots(lit)}</g></svg>')
    return ''.join(out)


class Refs(html.parser.HTMLParser):
    def __init__(self):
        super().__init__()
        self.links, self.loads, self.ids, self.problems = [], [], set(), []
        self.headings = 0

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if 'id' in a:
            if a['id'] in self.ids:
                self.problems.append(f'id {a["id"]} twice')
            self.ids.add(a['id'])
        if tag == 'a':
            self.links.append(a.get('href', ''))
        if tag == 'img':
            self.loads.append(a.get('src', ''))
            if 'alt' not in a:
                self.problems.append(f'no alt text: {a.get("src")}')
        if tag == 'link' and a.get('rel') in ('icon', 'stylesheet'):
            self.loads.append(a['href'])
        self.headings += tag == 'h1'
        # Structured data for search engines is not executed.
        if tag in ('script', 'iframe', 'object', 'embed') and a.get('type') != 'application/ld+json':
            self.problems.append(f'<{tag}> is not allowed here')


def check(out: pathlib.Path) -> list:
    problems = []
    pages = {}
    for folder in LANGUAGES.values():
        for path in PAGES:
            pages[(out / folder / path / 'index.html').resolve()] = refs = Refs()
            refs.feed((out / folder / path / 'index.html').read_text(encoding='utf-8'))
    for page, refs in pages.items():
        name = page.parent.relative_to(out.resolve())
        problems += [f'{name}: {p}' for p in refs.problems]
        if refs.headings != 1:
            problems.append(f'{name}: {refs.headings} main headings instead of one')
        for ref in refs.loads:
            if '://' in ref or ref.startswith('//'):
                problems.append(f'{name}: loads from another site: {ref}')
            elif not (page.parent / ref).is_file():
                problems.append(f'{name}: missing file: {ref}')
        for ref in refs.links:
            if ref.startswith(REPO + '/blob/main/'):
                if not (ROOT / ref[len(REPO + '/blob/main/'):].split('#')[0]).is_file():
                    problems.append(f'{name}: not in the repository: {ref}')
            elif not ref.startswith('https://'):
                path, _, section = ref.partition('#')
                target = pages.get((page.parent / path / 'index.html').resolve())
                if target is None:
                    problems.append(f'{name}: broken link: {ref}')
                elif section and section not in target.ids:
                    problems.append(f'{name}: no such section: {ref}')
    if not (out / 'assets/social-preview.png').stat().st_size:
        problems.append('assets/social-preview.png is empty: run site/social-preview.mjs')
    if re.search(r'@import|url\(', (out / 'style.css').read_text(encoding='utf-8')):
        problems.append('style.css loads something')
    return problems


def include(name: str) -> str:
    text = (SITE / name).read_text(encoding='utf-8')
    return re.sub(r'\{\{>(\w+)\}\}', lambda m: include(f'parts/{m.group(1)}.html'), text)


def fill(template: str, values: dict) -> str:
    def one(m):
        value = values.get(m.group(1), '')
        # Inside an attribute, a quotation mark would end the value.
        inside_attribute = template[:m.start()].rfind('<') > template[:m.start()].rfind('>')
        return html.escape(html.unescape(value)) if inside_attribute else value
    return re.sub(r'\{\{(\w+)\}\}', one, template)


def read_page(path: pathlib.Path) -> dict:
    """The lines `key: text` up to the first empty line, then the content."""
    top, body = path.read_text(encoding='utf-8').split('\n\n', 1)
    return dict(line.split(': ', 1) for line in top.splitlines()) | {'body': body.strip()}


def app_data(text: dict, url: str) -> str:
    """What the program is, for search engines (schema.org)."""
    data = {'@context': 'https://schema.org', '@type': 'SoftwareApplication', 'name': 'Sayglyph', 'url': url,
            'description': text['description'], 'applicationCategory': 'UtilitiesApplication',
            'operatingSystem': 'macOS 13 or later, Windows 10, Windows 11, Linux', 'inLanguage': text['lang'],
            'offers': {'@type': 'Offer', 'price': '0', 'priceCurrency': 'USD'},
            'image': BASE + 'assets/social-preview.png', 'screenshot': BASE + 'assets/screenshots/home-dark.png',
            'downloadUrl': REPO + '/releases/latest', 'license': REPO + '/blob/main/LICENSE-MIT',
            'author': {'@type': 'Person', 'name': 'Damien Frigewski', 'url': 'https://github.com/DamienDrash'},
            'sameAs': [REPO]}
    return json.dumps(data, ensure_ascii=False).replace('<', '\\u003c')


def main() -> int:
    out = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'target' / 'site'
    templates = {'': include('template.html')}
    templates |= {path: include('page.html') for path in PAGES if path}
    wanted = {path: set(re.findall(r'\{\{(\w+)\}\}', t)) for path, t in templates.items()}
    problems = []
    for asset in ASSETS:
        target = out / 'assets' / asset
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / 'assets' / asset, target)
    shutil.copyfile(SITE / 'style.css', out / 'style.css')
    for lang, folder in LANGUAGES.items():
        text = json.loads((SITE / 'text' / f'{lang}.json').read_text(encoding='utf-8'))
        problems += [f'{lang}: text not used: {k}' for k in sorted(set(text) - set().union(*wanted.values()))]
        for path in PAGES:
            root = '../' * (folder + path).count('/')
            up = '../' * path.count('/')
            values = {'base': BASE, 'repo': REPO, 'path': path, 'canonical': BASE + folder + path, 'root': root,
                      'home': up, 'root_lang': up, 'raster': raster(), 'app_data': app_data(text, BASE + folder),
                      'other_href': root + LANGUAGES[text['other_lang']] + path} | text
            if path:
                own = read_page(SITE / 'pages' / f'{path[:-1]}.{lang}.html')
                # Links in the content use the same names as the templates.
                values |= own | {'body': fill(own['body'], values)}
            problems += [f'{lang}/{path}: text missing: {k}' for k in sorted(wanted[path] - set(values))]
            for key, limit in ('title', 62), ('description', 165):
                if len(values[key]) > limit:
                    problems.append(f'{lang}/{path}: {key} has {len(values[key])} characters, at most {limit}')
            (out / folder / path).mkdir(parents=True, exist_ok=True)
            (out / folder / path / 'index.html').write_text(fill(templates[path], values), encoding='utf-8')
    urls = ''.join(f'<url><loc>{BASE}{f}{p}</loc></url>' for f in LANGUAGES.values() for p in PAGES)
    (out / 'sitemap.xml').write_text('<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/'
                                     f'schemas/sitemap/0.9">{urls}</urlset>\n', encoding='utf-8')
    # Read only at the root of a host, so today this is a courtesy; it counts once the site has its own domain.
    (out / 'robots.txt').write_text(f'User-agent: *\nAllow: /\nSitemap: {BASE}sitemap.xml\n', encoding='utf-8')
    problems += check(out)
    for p in problems:
        print('error:', p, file=sys.stderr)
    print(f'{out}: {len(LANGUAGES) * len(PAGES)} pages, {len(problems)} problems')
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main())
