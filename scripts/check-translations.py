#!/usr/bin/env python3
"""Translations of English documents, and whether their English source changed since
(docs/TRANSLATIONS.md). English is authoritative; a translation follows it.

    python3 -I scripts/check-translations.py check           errors fail (exit 1); a changed
                                                             English source is only a warning
    python3 -I scripts/check-translations.py check --strict  a warning fails too
    python3 -I scripts/check-translations.py list            every translation with its state and,
                                                             when stale, how to see what changed
    python3 -I scripts/check-translations.py selftest         checks the rules on made-up files

A translation is a Markdown file `<name>.<language tag>.md` next to its English `<name>.md`
(README.zh-CN.md next to README.md), or any Markdown file that carries the marker. The marker is
an HTML comment in one of the first ten lines:

    <!-- translation-of: README.md blob: <40 hex digits> -->

The path is relative to the repository root; the blob is the Git blob id of the English file as it
was translated (`git hash-object README.md`).

Errors (exit 1), caused only by a change of the translation itself:
  - a translation file without the marker, or with a marker that does not parse;
  - a source outside the repository, or the translation named as its own source;
  - a recorded blob that is not in the repository's objects (a typo, or the English text was never
    committed). In a shallow clone this is only a warning, since old objects are missing there.

Warnings (exit 0; with --strict exit 1): the English source changed since the recorded blob, or is
gone. So the English README keeps moving without breaking CI. Under GitHub Actions each warning is
also printed as a `::warning` annotation.

Python standard library only; run with `python3 -I`.
"""
import hashlib
import os
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
MARKER = re.compile(r'translation-of:\s*(\S+)\s+blob:\s*(\S+?)\s*(?:-->)?\s*$')
BLOB = re.compile(r'^[0-9a-f]{40}$')
# <name>.<language tag>.md, for example README.zh-CN.md or GUIDE.pt-BR.md.
TRANSLATION_NAME = re.compile(r'^(?P<base>.+)\.(?P<tag>[a-z]{2,3}(?:-(?:[A-Z]{2}|Han[st]))?)\.md$')
HEAD_LINES = 10
SKIP = {'.git', 'target', 'node_modules', 'dist', 'build', '.svelte-kit'}


def blob_id(data: bytes) -> str:
    """The id `git hash-object` gives a file with this content (SHA-1 object format)."""
    return hashlib.sha1(b'blob %d\0' % len(data) + data).hexdigest()


def git(root: pathlib.Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(['git', '-C', str(root), *args], capture_output=True, text=True)


def have_object(root: pathlib.Path, blob: str) -> bool:
    try:
        return git(root, 'cat-file', '-e', blob + '^{blob}').returncode == 0
    except OSError:
        return False


def is_shallow(root: pathlib.Path) -> bool:
    try:
        return git(root, 'rev-parse', '--is-shallow-repository').stdout.strip() == 'true'
    except OSError:
        return False


def documents(root: pathlib.Path):
    for path in sorted(root.rglob('*.md')):
        rel = path.relative_to(root)
        if any(part in SKIP for part in rel.parts[:-1]) or not path.is_file():
            continue
        yield path


def expected_source(path: pathlib.Path):
    """The English file a `<name>.<tag>.md` translates, if that file exists."""
    m = TRANSLATION_NAME.match(path.name)
    if m:
        source = path.with_name(m.group('base') + '.md')
        if source.is_file():
            return source
    return None


def scan(root: pathlib.Path, check_objects=True):
    """Yields (translation, source, recorded blob, state, detail) for each translation.

    state: current, stale, missing (source gone), unknown (blob not in a shallow clone), error."""
    shallow = None
    for path in documents(root):
        rel = path.relative_to(root).as_posix()
        with path.open(encoding='utf-8', errors='replace') as f:
            head = [next(f, '') for _ in range(HEAD_LINES)]
        line = next((l for l in head if 'translation-of:' in l), None)
        if line is None:
            if expected_source(path) is not None:
                yield rel, None, None, 'error', ('no marker in the first %d lines; add '
                                                 '<!-- translation-of: <source> blob: <id> -->' % HEAD_LINES)
            continue
        m = MARKER.search(line)
        if not m or not BLOB.match(m.group(2)):
            yield rel, None, None, 'error', 'marker does not parse: ' + line.strip()
            continue
        source, recorded = m.group(1), m.group(2)
        target = (root / source).resolve()
        if root.resolve() not in target.parents:
            yield rel, source, recorded, 'error', 'source lies outside the repository'
            continue
        if target == path.resolve():
            yield rel, source, recorded, 'error', 'a translation cannot be its own source'
            continue
        now = blob_id(target.read_bytes()) if target.is_file() else None
        if check_objects and recorded != now and not have_object(root, recorded):
            if shallow is None:
                shallow = is_shallow(root)
            if not shallow:
                yield rel, source, recorded, 'error', (
                    f'blob {recorded} is not in this repository; record the id of a committed '
                    f'version of {source} (git hash-object {source})')
                continue
            yield rel, source, recorded, 'unknown', 'shallow clone: the recorded blob cannot be checked'
            continue
        if now is None:
            yield rel, source, recorded, 'missing', 'source not found (moved or deleted?)'
        else:
            yield rel, source, recorded, ('current' if now == recorded else 'stale'), now


def warn(rel: str, message: str) -> None:
    print(f'WARNING: {rel}: {message}', file=sys.stderr)
    if os.environ.get('GITHUB_ACTIONS') == 'true':
        text = message.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A')
        print(f'::warning file={rel},line=1,title=Translation out of date::{text}')


def check(root: pathlib.Path, strict: bool, check_objects=True) -> int:
    errors = warnings = total = 0
    for rel, source, recorded, state, detail in scan(root, check_objects):
        total += 1
        if state == 'error':
            errors += 1
            print(f'error: {rel}: {detail}', file=sys.stderr)
        elif state == 'missing':
            warnings += 1
            warn(rel, f'its source {source} was not found; point the marker at the new source '
                      'or remove the translation (docs/TRANSLATIONS.md)')
        elif state == 'stale':
            warnings += 1
            warn(rel, f'{source} changed since it was translated (blob {recorded[:12]}); '
                      f'see the change with: git diff {recorded} {detail}')
        elif state == 'unknown':
            warnings += 1
            warn(rel, detail)
    print(f'translations: {total} checked, {warnings} warning(s), {errors} error(s)')
    return 1 if errors or (strict and warnings) else 0


def listing(root: pathlib.Path) -> int:
    rows = list(scan(root))
    if not rows:
        print('no translations')
        return 0
    for rel, source, recorded, state, detail in rows:
        print(f'{state:8} {rel}  <-  {source or "?"}')
        if state == 'stale':
            print(f'         what changed: git diff {recorded} {detail}')
            print(f'         when updated: set the marker to blob: {detail}')
        elif state in ('error', 'missing', 'unknown'):
            print(f'         {detail}')
    return 1 if any(r[3] == 'error' for r in rows) else 0


def selftest() -> int:
    failures = []
    os.environ.pop('GITHUB_ACTIONS', None)  # no CI annotations for the made-up files

    def expect(name, got, want):
        if got != want:
            failures.append(f'{name}: got {got!r}, want {want!r}')

    expect('blob of empty file', blob_id(b''), 'e69de29bb2d1d6434b8b29ae775ad8c2e48c5391')
    expect('blob of "hello\\n"', blob_id(b'hello\n'), 'ce013625030ba8dba906f756967f9e9ca394464a')
    for name, want in (('README.zh-CN.md', 'README'), ('GUIDE.pt-BR.md', 'GUIDE'),
                       ('X.zh-Hans.md', 'X'), ('README.md', None), ('notes.2026.md', None)):
        m = TRANSLATION_NAME.match(name)
        expect(f'name {name}', m.group('base') if m else None, want)
    good = 'ce013625030ba8dba906f756967f9e9ca394464a'
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / 'docs').mkdir()
        (root / 'node_modules').mkdir()
        (root / 'README.md').write_bytes(b'hello\n')
        (root / 'docs' / 'FAQ.md').write_text('faq\n', encoding='utf-8')
        (root / 'README.zh-CN.md').write_text(
            f'<!-- translation-of: README.md blob: {good} -->\n# x\n', encoding='utf-8')
        (root / 'docs' / 'old.md').write_text(
            f'<!-- translation-of: README.md blob: {"0" * 40} -->\n', encoding='utf-8')
        (root / 'docs' / 'gone.md').write_text(
            f'<!-- translation-of: docs/nothing.md blob: {good} -->\n', encoding='utf-8')
        (root / 'node_modules' / 'x.zh-CN.md').write_text('no marker\n', encoding='utf-8')
        (root / 'docs' / 'notes.de.md').write_text('no English notes.md, not a translation\n',
                                                   encoding='utf-8')
        # Without Git objects: only the content rules.
        states = {rel: state for rel, _, _, state, _ in scan(root, check_objects=False)}
        expect('states', states, {'README.zh-CN.md': 'current', 'docs/old.md': 'stale',
                                  'docs/gone.md': 'missing'})
        expect('check passes with warnings', check(root, False, check_objects=False), 0)
        expect('check --strict fails on warnings', check(root, True, check_objects=False), 1)
        (root / 'docs' / 'FAQ.zh-CN.md').write_text('# 常见问题\n', encoding='utf-8')
        (root / 'docs' / 'bad.md').write_text(
            '<!-- translation-of: README.md blob: abc -->\n', encoding='utf-8')
        (root / 'docs' / 'out.md').write_text(
            f'<!-- translation-of: ../outside.md blob: {good} -->\n', encoding='utf-8')
        states = {rel: state for rel, _, _, state, _ in scan(root, check_objects=False)}
        expect('a translation without marker is an error', states.get('docs/FAQ.zh-CN.md'), 'error')
        expect('a bad marker is an error', states.get('docs/bad.md'), 'error')
        expect('a source outside is an error', states.get('docs/out.md'), 'error')
        expect('check fails on an error', check(root, False, check_objects=False), 1)
        for name in ('FAQ.zh-CN.md', 'bad.md', 'out.md'):
            (root / 'docs' / name).unlink()
        # With Git: a recorded blob that was never committed is an error.
        try:
            ok = git(root, 'init', '-q').returncode == 0
        except OSError:
            ok = False
        if ok:
            env = {'GIT_AUTHOR_NAME': 't', 'GIT_AUTHOR_EMAIL': 't@example.invalid',
                   'GIT_COMMITTER_NAME': 't', 'GIT_COMMITTER_EMAIL': 't@example.invalid'}
            subprocess.run(['git', '-C', str(root), 'add', 'README.md'], capture_output=True)
            subprocess.run(['git', '-C', str(root), '-c', 'commit.gpgsign=false', 'commit', '-qm', 'x'],
                           capture_output=True, env={**os.environ, **env})
            states = {rel: state for rel, _, _, state, _ in scan(root)}
            expect('committed blob is current', states.get('README.zh-CN.md'), 'current')
            expect('unknown blob is an error', states.get('docs/old.md'), 'error')
            (root / 'README.md').write_bytes(b'hello, world\n')
            states = {rel: state for rel, _, _, state, _ in scan(root)}
            expect('changed source is stale', states.get('README.zh-CN.md'), 'stale')
        else:
            failures.append('git is not available')
    for f in failures:
        print('selftest: ' + f, file=sys.stderr)
    print(f'selftest: {"ok" if not failures else str(len(failures)) + " failure(s)"}')
    return 1 if failures else 0


def main(argv) -> int:
    if argv[:1] == ['check'] and argv[1:] in ([], ['--strict']):
        return check(ROOT, strict=argv[1:] == ['--strict'])
    if argv == ['list']:
        return listing(ROOT)
    if argv == ['selftest']:
        return selftest()
    print(__doc__.split('\n\n')[1], file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
