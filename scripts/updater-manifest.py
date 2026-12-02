#!/usr/bin/env python3
"""Writes and extends latest.json, the manifest the desktop app's updater reads.

  updater-manifest.py new VERSION DIR [--changelog CHANGELOG.md] [--pubkey-from CONF]
      latest.json for the Windows NSIS installer and the Linux AppImage in DIR
      (each with its .sig), printed to stdout. Release notes: the CHANGELOG
      section of VERSION.
  updater-manifest.py add-macos LATEST_JSON VERSION ARCHIVE [--pubkey-from CONF]
      adds the macOS entry (ARCHIVE = Sayglyph_<version>_aarch64.app.tar.gz,
      next to ARCHIVE.sig) to LATEST_JSON in place.

Every signature is checked before it is written: it must be a minisign
signature by the key in tauri.conf.json (same key id) whose signed trusted
comment carries `version:VERSION` (the app sets `requireSignedVersion`), and
the file name must carry the version. Ed25519 itself is verified by the app on
every update; this script catches the mistakes that would make every update
fail (wrong key, unbound version, wrong file) before anything is published.

Standard library only; run with `python3 -I`.
"""

import argparse
import base64
import datetime
import json
import pathlib
import re
import sys

REPO = "https://github.com/DamienDrash/sayglyph"
PLACEHOLDER = "SAYGLYPH_UPDATER_PUBKEY_PLACEHOLDER"
DEFAULT_CONF = pathlib.Path(__file__).resolve().parent.parent / "app/src-tauri/tauri.conf.json"


def fail(msg):
    sys.exit(f"updater-manifest: {msg}")


def minisign_lines(b64_text, what):
    """A Tauri key/signature file is base64 of minisign's text format."""
    try:
        text = base64.b64decode(b64_text.strip(), validate=True).decode("utf-8")
    except Exception as e:  # noqa: BLE001 – any decoding problem is the same error
        fail(f"{what}: not base64 of a minisign file ({e})")
    return text.splitlines()


def key_id(lines, what):
    """Key id of a minisign public key or signature (bytes 2..10 of line 2)."""
    if len(lines) < 2:
        fail(f"{what}: too short")
    try:
        raw = base64.b64decode(lines[1].strip(), validate=True)
    except Exception as e:  # noqa: BLE001
        fail(f"{what}: bad key line ({e})")
    if len(raw) < 10:
        fail(f"{what}: bad key line")
    return raw[2:10]


def public_key_id(conf):
    pubkey = json.loads(pathlib.Path(conf).read_text())["plugins"]["updater"]["pubkey"]
    if PLACEHOLDER in pubkey:
        fail(f"{conf}: plugins.updater.pubkey is still the placeholder (docs/RELEASING.md)")
    return key_id(minisign_lines(pubkey, "public key"), "public key")


def checked_signature(path, version, kid):
    sig_path = pathlib.Path(f"{path}.sig")
    if not sig_path.is_file():
        fail(f"missing {sig_path.name}")
    sig = sig_path.read_text().strip()
    lines = minisign_lines(sig, sig_path.name)
    if key_id(lines, sig_path.name) != kid:
        fail(f"{sig_path.name}: signed with another key than the one in tauri.conf.json")
    trusted = next((ln for ln in lines if ln.startswith("trusted comment:")), "")
    fields = dict(f.split(":", 1) for f in trusted.removeprefix("trusted comment:").strip().split("\t") if ":" in f)
    if fields.get("version") != version:
        fail(f"{sig_path.name}: signed for version {fields.get('version')!r}, not {version!r} "
             "(sign with `tauri signer sign --app-version`)")
    if fields.get("file") and pathlib.PurePath(fields["file"]).name != pathlib.Path(path).name:
        fail(f"{sig_path.name}: signs {fields['file']!r}, not {pathlib.Path(path).name!r}")
    if f"_{version}_" not in pathlib.Path(path).name:
        fail(f"{pathlib.Path(path).name}: file name does not carry version {version}")
    return sig


def entry(path, version, kid):
    name = pathlib.Path(path).name
    return {"url": f"{REPO}/releases/download/v{version}/{name}", "signature": checked_signature(path, version, kid)}


def notes_from(changelog, version):
    if changelog and pathlib.Path(changelog).is_file():
        text = pathlib.Path(changelog).read_text()
        m = re.search(rf"^## Sayglyph v{re.escape(version)}\b.*?$\n(.*?)(?=^## |\Z)", text, re.M | re.S)
        if m and m.group(1).strip():
            return m.group(1).strip()
    return f"Release notes: {REPO}/releases/tag/v{version}"


def one(folder, pattern):
    found = sorted(pathlib.Path(folder).glob(pattern))
    if len(found) != 1:
        fail(f"expected one {pattern} in {folder}, found {len(found)}")
    return found[0]


def check_version(version):
    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?", version):
        fail(f"not a version: {version!r}")


def cmd_new(a):
    check_version(a.version)
    kid = public_key_id(a.pubkey_from)
    manifest = {
        "version": a.version,
        "notes": notes_from(a.changelog, a.version),
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {
            "windows-x86_64-nsis": entry(one(a.dir, "*-setup.exe"), a.version, kid),
            "linux-x86_64-appimage": entry(one(a.dir, "*.AppImage"), a.version, kid),
        },
    }
    print(json.dumps(manifest, indent=2))


def cmd_add_macos(a):
    check_version(a.version)
    kid = public_key_id(a.pubkey_from)
    path = pathlib.Path(a.latest)
    manifest = json.loads(path.read_text())
    if manifest.get("version") != a.version:
        fail(f"{path} is for version {manifest.get('version')!r}, not {a.version!r}")
    if not pathlib.Path(a.archive).name.endswith(".app.tar.gz"):
        fail(f"{a.archive}: expected a .app.tar.gz")
    e = entry(a.archive, a.version, kid)
    # `-app` for the bundle type the app reports; the plain target for older plugin versions.
    manifest["platforms"]["darwin-aarch64-app"] = e
    manifest["platforms"]["darwin-aarch64"] = e
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(manifest, indent=2) + "\n")
    tmp.replace(path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    n = sub.add_parser("new")
    n.add_argument("version")
    n.add_argument("dir")
    n.add_argument("--changelog")
    n.add_argument("--pubkey-from", default=DEFAULT_CONF)
    n.set_defaults(run=cmd_new)
    m = sub.add_parser("add-macos")
    m.add_argument("latest")
    m.add_argument("version")
    m.add_argument("archive")
    m.add_argument("--pubkey-from", default=DEFAULT_CONF)
    m.set_defaults(run=cmd_add_macos)
    a = ap.parse_args()
    a.run(a)


if __name__ == "__main__":
    main()
