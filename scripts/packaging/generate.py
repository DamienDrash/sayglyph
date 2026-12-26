# Writes the package manifests in packaging/ for one published release.
#
#   python3 scripts/packaging/generate.py v0.2.0
#   python3 scripts/packaging/generate.py v0.2.0 --from DIR [--out DIR]   (offline, for tests)
#
# Hashes come from the release's own SHA256SUMS, read with `gh`. Nothing is downloaded or
# built. The macOS DMG is notarized and uploaded by hand after the release run, which
# replaces the DMG built by the run: its hash comes from `<dmg>.sha256` if uploaded, and is
# always compared with the digest GitHub records for the uploaded file.
#   packaging/homebrew/Casks/sayglyph.rb      desktop app + `sayglyph` command, macOS (DMG)
#   packaging/winget/<version>/*.yaml         desktop app for Windows (NSIS per user, MSI per machine)
#   packaging/scoop/sayglyph.json             desktop app + `sayglyph` command for Windows (from the MSI)
#   packaging/aur/sayglyph-bin/PKGBUILD       Arch Linux, from the .deb (+ .SRCINFO)
#
# No Homebrew formula: the release has no standalone command line archive. The cask links
# the `sayglyph` command from the app bundle instead.
#
# --from DIR reads DIR/SHA256SUMS, the *.sha256 files in DIR and, if present, DIR/release.json
# (the GitHub API's release object: assets with name and digest, published_at, draft).
import argparse, json, pathlib, re, subprocess, sys, datetime

REPO = "DamienDrash/sayglyph"
HOME = f"https://github.com/{REPO}"
DESC = "Local push-to-talk dictation with Whisper and a local language model"
root = pathlib.Path(__file__).resolve().parents[2]

ap = argparse.ArgumentParser()
ap.add_argument("tag")
ap.add_argument("--from", dest="src", type=pathlib.Path, help="offline: folder with SHA256SUMS")
ap.add_argument("--out", type=pathlib.Path, default=root / "packaging")
args = ap.parse_args()
tag = args.tag
if not re.fullmatch(r"v\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?", tag):
    sys.exit(f"unexpected tag {tag}")
ver = tag[1:]
dl = f"{HOME}/releases/download/{tag}"
out = args.out


def gh(*a):
    return subprocess.run(["gh", *a], check=True, capture_output=True, text=True).stdout


def parse_sums(text):
    s = {}
    for line in text.splitlines():
        if line.strip():
            h, name = line.split(maxsplit=1)
            s[name.strip().lstrip("*")] = h.lower()
    return s


if args.src:
    sums = parse_sums((args.src / "SHA256SUMS").read_text())
    rj = args.src / "release.json"
    rel = json.loads(rj.read_text()) if rj.exists() else {
        "assets": [{"name": n} for n in [*sums, *(p.name for p in args.src.glob("*.sha256"))]],
        "published_at": datetime.date.today().isoformat() + "T00:00:00Z", "draft": False}
    side = lambda n: (args.src / n).read_text()
else:
    # The API lists drafts too (for maintainers), unlike releases/tags/<tag>.
    rels = json.loads(gh("api", f"repos/{REPO}/releases?per_page=30"))
    rel = next((r for r in rels if r["tag_name"] == tag), None) or sys.exit(f"no release {tag}")
    sums = parse_sums(gh("release", "download", tag, "-R", REPO, "-p", "SHA256SUMS", "-O", "-"))
    side = lambda n: gh("release", "download", tag, "-R", REPO, "-p", n, "-O", "-")

if rel.get("draft"):
    print(f"note: {tag} is still a draft – its download URLs work only once it is published")
assets = {a["name"]: (a.get("digest") or "").removeprefix("sha256:") for a in rel["assets"]}
published = (rel.get("published_at") or rel.get("created_at") or datetime.date.today().isoformat())[:10]


def sha(name):
    """Hash of a release file; the GitHub digest, where known, must agree."""
    assert name in assets, f"missing {name} in release {tag}"
    digest = assets[name]
    h = None
    if f"{name}.sha256" in assets:  # uploaded after the release run (the notarized DMG)
        h = side(f"{name}.sha256").split()[0].lower()
    elif name in sums:
        h = sums[name]
    if h is None:
        sys.exit(f"no checksum for {name}")
    if not re.fullmatch(r"[0-9a-f]{64}", h):
        sys.exit(f"bad checksum for {name}: {h}")
    if digest and digest != h:
        sys.exit(f"{name}: checksum {h} differs from GitHub's digest {digest}"
                 + (" – the file was replaced; upload its .sha256 too" if name in sums else ""))
    return h


dmg = f"Sayglyph_{ver}_aarch64.dmg"
exe = f"Sayglyph_{ver}_x64-setup.exe"
msi = f"Sayglyph_{ver}_x64_en-US.msi"
deb = f"Sayglyph_{ver}_amd64.deb"
if f"{dmg}.sha256" not in assets:
    print(f"note: no {dmg}.sha256 – using the DMG from SHA256SUMS. Homebrew refuses casks that fail "
          "Gatekeeper: check it is notarized (spctl -a -t open --context context:primary-signature) "
          "before publishing the cask.")


def write(path, text):
    p = out / path
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)
    print("wrote", p)


def u(name):  # the version as a variable in the cask URL
    return name.replace(ver, "#{version}")


# The built-in updater ships from 1.0.0 on; older releases are updated by brew upgrade.
AUTO_UPDATES = ("  # The app updates itself (signed, after the user confirms); brew upgrade skips it.\n"
                "  auto_updates true\n") if tuple(int(x) for x in ver.split("-")[0].split(".")) >= (1, 0, 0) else ""

# --- Homebrew cask ---------------------------------------------------------------------------
write("homebrew/Casks/sayglyph.rb", f'''# Generated by scripts/packaging/generate.py – do not edit by hand.
cask "sayglyph" do
  version "{ver}"
  sha256 "{sha(dmg)}"

  url "{HOME}/releases/download/v#{{version}}/{u(dmg)}"
  name "Sayglyph"
  desc "{DESC}"
  homepage "{HOME}"

  livecheck do
    url :url
    strategy :github_latest
  end

{AUTO_UPDATES}  depends_on arch: :arm64
  depends_on macos: :ventura

  app "Sayglyph.app"
  binary "#{{appdir}}/Sayglyph.app/Contents/MacOS/sayglyph-cli", target: "sayglyph"

  uninstall launchctl: "Sayglyph",
            quit:      "dev.sayglyph.app"

  # The database key stays in the login keychain (service "Sayglyph"); zap does not remove it.
  zap trash: [
    "~/Library/Application Support/dev.sayglyph.app",
    "~/Library/Application Support/dev.Sayglyph.Sayglyph",
    "~/Library/Caches/dev.sayglyph.app",
    "~/Library/Caches/sayglyph",
    "~/Library/LaunchAgents/Sayglyph.plist",
    "~/Library/Preferences/dev.sayglyph.app.plist",
    "~/Library/Saved Application State/dev.sayglyph.app.savedState",
    "~/Library/WebKit/dev.sayglyph.app",
    "~/Library/WebKit/sayglyph",
  ]
end
''')

# --- winget ----------------------------------------------------------------------------------
ident = "DamienDrash.Sayglyph"
MV = "1.10.0"
hdr = lambda kind: (f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{MV}.schema.json\n"
                    "# Generated by scripts/packaging/generate.py\n\n")
wdir = f"winget/{ver}"
write(f"{wdir}/{ident}.yaml", hdr("version") + f"""PackageIdentifier: {ident}
PackageVersion: {ver}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: {MV}
""")
write(f"{wdir}/{ident}.installer.yaml", hdr("installer") + f"""PackageIdentifier: {ident}
PackageVersion: {ver}
Platform:
- Windows.Desktop
MinimumOSVersion: 10.0.17763.0
InstallModes:
- interactive
- silent
- silentWithProgress
UpgradeBehavior: install
ReleaseDate: {published}
Installers:
# Per user, no admin rights (the default). Silent switch /S, as winget passes it to NSIS.
- Architecture: x64
  InstallerType: nullsoft
  Scope: user
  InstallerUrl: {dl}/{exe}
  InstallerSha256: {sha(exe).upper()}
  ProductCode: Sayglyph # uninstall key of the Tauri NSIS installer (checked in the Packages workflow)
# Per machine, for software distribution (msiexec /qn).
- Architecture: x64
  InstallerType: wix
  Scope: machine
  InstallerUrl: {dl}/{msi}
  InstallerSha256: {sha(msi).upper()}
ManifestType: installer
ManifestVersion: {MV}
""")
common = f"""Publisher: Sayglyph contributors
PublisherUrl: {HOME}
PublisherSupportUrl: {HOME}/issues
PrivacyUrl: {HOME}/blob/main/docs/PRIVACY.md
Author: Damien Frigewski
PackageName: Sayglyph
PackageUrl: {HOME}
License: MIT OR Apache-2.0
LicenseUrl: {HOME}/blob/main/LICENSE-MIT
Copyright: © 2026 Damien Frigewski and the Sayglyph contributors
ReleaseNotesUrl: {HOME}/releases/tag/{tag}
"""
write(f"{wdir}/{ident}.locale.en-US.yaml", hdr("defaultLocale") + f"""PackageIdentifier: {ident}
PackageVersion: {ver}
PackageLocale: en-US
{common}ShortDescription: Free, local dictation – hold right Ctrl, speak, release.
Description: |-
  Sayglyph is free, open-source dictation that never leaves your computer. Hold right Ctrl, speak,
  let go: Whisper transcribes on your device, a local language model removes fillers and
  self-corrections in the tone of the app you are in, and the text is typed where your cursor is.
  No cloud, no account, no telemetry. 99 dictation languages, encrypted history, dictionary and
  snippets, Group Policy (ADMX) for organisations, a command line and an MCP server.
Moniker: sayglyph
Tags:
- dictation
- mcp
- offline
- open-source
- privacy
- speech-to-text
- voice-typing
- whisper
ManifestType: defaultLocale
ManifestVersion: {MV}
""")
write(f"{wdir}/{ident}.locale.de-DE.yaml", hdr("locale") + f"""PackageIdentifier: {ident}
PackageVersion: {ver}
PackageLocale: de-DE
{common}ShortDescription: Kostenloses, lokales Diktieren – rechte Strg-Taste halten, sprechen, loslassen.
Description: |-
  Sayglyph ist kostenloses Open-Source-Diktieren, das deinen Computer nie verlässt. Rechte Strg-Taste
  halten, sprechen, loslassen: Whisper schreibt auf deinem Gerät mit, ein lokales Sprachmodell
  entfernt Füllwörter und Selbstkorrekturen im Ton der App, in der du bist, und der Text erscheint
  am Cursor. Keine Cloud, kein Konto, keine Telemetrie.
Tags:
- diktieren
- datenschutz
- open-source
- spracherkennung
- whisper
ManifestType: locale
ManifestVersion: {MV}
""")

# --- Scoop -----------------------------------------------------------------------------------
# Scoop prefers portable apps: the MSI is unpacked (no installer runs, no admin rights), the
# app gets a Start menu shortcut and the command line a shim named `sayglyph`.
scoop = {
    "version": ver,
    "description": DESC + " (desktop app and command line)",
    "homepage": HOME,
    "license": "MIT|Apache-2.0",
    "suggest": {"Microsoft Edge WebView2": "extras/webview2"},
    "notes": ["Hold right Ctrl to dictate. Models are downloaded on first start (about 3.5 GB).",
              "MCP server for AI assistants: sayglyph mcp"],
    "architecture": {"64bit": {"url": f"{dl}/{msi}", "hash": sha(msi)}},
    "extract_dir": "PFiles\\Sayglyph",
    "bin": [["sayglyph-cli.exe", "sayglyph"]],
    "shortcuts": [["sayglyph-app.exe", "Sayglyph"]],
    "checkver": {"github": HOME},
    "autoupdate": {
        "architecture": {"64bit": {"url": f"{HOME}/releases/download/v$version/Sayglyph_$version_x64_en-US.msi"}},
        "hash": {"url": "$baseurl/SHA256SUMS"},
    },
}
write("scoop/sayglyph.json", json.dumps(scoop, indent=4, ensure_ascii=False) + "\n")

# --- AUR (sayglyph-bin) ----------------------------------------------------------------------
pkgrel = "1"
deb_sha = sha(deb)
write("aur/sayglyph-bin/PKGBUILD", f"""# Maintainer: Damien Frigewski <https://github.com/DamienDrash>
# Generated by scripts/packaging/generate.py from the release's SHA256SUMS – do not edit by hand.
pkgname=sayglyph-bin
pkgver={ver}
pkgrel={pkgrel}
pkgdesc="{DESC}"
arch=('x86_64')
url="{HOME}"
license=('MIT OR Apache-2.0')
depends=('webkit2gtk-4.1' 'gtk3' 'libayatana-appindicator' 'alsa-lib' 'libxkbcommon' 'xdg-desktop-portal' 'gcc-libs' 'glibc')
optdepends=('wtype: text insertion on Wayland'
            'vulkan-icd-loader: use the graphics card')
provides=('sayglyph')
conflicts=('sayglyph')
options=('!strip' '!debug')
source=("{HOME}/releases/download/v$pkgver/Sayglyph_${{pkgver}}_amd64.deb"
        "LICENSE-MIT::{HOME}/raw/v$pkgver/LICENSE-MIT")
noextract=("Sayglyph_${{pkgver}}_amd64.deb")
sha256sums=('{deb_sha}'
            'SKIP')

package() {{
  bsdtar -xOf "Sayglyph_${{pkgver}}_amd64.deb" 'data.tar*' | bsdtar -xf - -C "$pkgdir"
  # The command line and MCP server under the name the documentation uses
  ln -s sayglyph-cli "$pkgdir/usr/bin/sayglyph"
  install -Dm644 LICENSE-MIT "$pkgdir/usr/share/licenses/$pkgname/LICENSE-MIT"
}}
""")
write("aur/sayglyph-bin/.SRCINFO", f"""pkgbase = sayglyph-bin
\tpkgdesc = {DESC}
\tpkgver = {ver}
\tpkgrel = {pkgrel}
\turl = {HOME}
\tarch = x86_64
\tlicense = MIT OR Apache-2.0
\tdepends = webkit2gtk-4.1
\tdepends = gtk3
\tdepends = libayatana-appindicator
\tdepends = alsa-lib
\tdepends = libxkbcommon
\tdepends = xdg-desktop-portal
\tdepends = gcc-libs
\tdepends = glibc
\toptdepends = wtype: text insertion on Wayland
\toptdepends = vulkan-icd-loader: use the graphics card
\tprovides = sayglyph
\tconflicts = sayglyph
\tnoextract = Sayglyph_{ver}_amd64.deb
\toptions = !strip
\toptions = !debug
\tsource = {HOME}/releases/download/v{ver}/Sayglyph_{ver}_amd64.deb
\tsource = LICENSE-MIT::{HOME}/raw/v{ver}/LICENSE-MIT
\tsha256sums = {deb_sha}
\tsha256sums = SKIP

pkgname = sayglyph-bin
""")
# Older winget folders stay; winget-pkgs keeps one folder per version.
