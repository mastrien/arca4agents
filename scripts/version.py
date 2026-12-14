"""Versão única do Arca for Agents em todos os pacotes.

    python scripts/version.py                        # mostra a versão de cada arquivo
    python scripts/version.py 0.4.0                  # grava 0.4.0 em todos
    python scripts/version.py --check v0.4.0         # CI: falha se algum arquivo não tiver essa versão
    python scripts/version.py --release-body v0.4.0  # notas do CHANGELOG.md + instruções de instalação

No Android, o versionCode é derivado (MAJOR*10000 + MINOR*100 + PATCH) e precisa crescer a cada
release, senão o instalador recusa a atualização.
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO = ROOT / "Cargo.toml"
TAURI = ROOT / "apps/desktop/src-tauri/tauri.conf.json"
PACKAGE = ROOT / "apps/desktop/package.json"
PUBSPEC = ROOT / "apps/mobile/pubspec.yaml"
CHANGELOG = ROOT / "CHANGELOG.md"

SEMVER = re.compile(r"^\d+\.\d+\.\d+$")

INSTALL_FOOTER = "\n".join([
    "- **Windows:** instale o `Arca for Agents_*_x64-setup.exe`. As próximas versões chegam pelo próprio app.",
    "- **Linux:** instale o `.deb` (Ubuntu/Debian) ou execute o `.AppImage`.",
    "- **Android:** instale o `arca-*.apk` (permita \"instalar apps desta fonte\"). As próximas versões chegam pelo próprio app.",
    "- **CLI:** `arca-cli-windows-x64.exe` (Windows) ou `arca-cli-linux-x64` (Linux), ou `cargo install --path crates/arca-cli`.",
])


def read_all() -> dict[str, str]:
    cargo = re.search(r'\[workspace\.package\]\s*\nversion = "([^"]+)"', CARGO.read_text(encoding="utf-8"))
    pubspec = re.search(r"^version:\s*([^+\s]+)", PUBSPEC.read_text(encoding="utf-8"), re.M)
    return {
        "Cargo.toml": cargo.group(1) if cargo else "?",
        "tauri.conf.json": json.loads(TAURI.read_text(encoding="utf-8"))["version"],
        "package.json": json.loads(PACKAGE.read_text(encoding="utf-8"))["version"],
        "pubspec.yaml": pubspec.group(1) if pubspec else "?",
    }


def version_code(version: str) -> int:
    major, minor, patch = (int(p) for p in version.split("."))
    return major * 10000 + minor * 100 + patch


def write_json_version(path: Path, version: str) -> None:
    data = json.loads(path.read_text(encoding="utf-8"))
    data["version"] = version
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def write_all(version: str) -> None:
    text = CARGO.read_text(encoding="utf-8")
    text = re.sub(r'(\[workspace\.package\]\s*\nversion = ")[^"]+(")', rf"\g<1>{version}\g<2>", text)
    CARGO.write_text(text, encoding="utf-8")
    write_json_version(TAURI, version)
    write_json_version(PACKAGE, version)
    text = PUBSPEC.read_text(encoding="utf-8")
    text = re.sub(r"^version:.*$", f"version: {version}+{version_code(version)}", text, count=1, flags=re.M)
    PUBSPEC.write_text(text, encoding="utf-8")


def extract_release_notes(tag: str) -> str:
    if not CHANGELOG.exists():
        return ""
    target = tag.strip().lstrip("vV")
    if not target:
        return ""
    lines = CHANGELOG.read_text(encoding="utf-8").splitlines()
    collecting = False
    collected: list[str] = []
    for line in lines:
        if line.startswith("## "):
            if collecting:
                break
            heading = line[3:].strip().lstrip("vV")
            token = re.split(r"(?:\s|[—–])+", heading, maxsplit=1)[0]
            if token == target:
                collecting = True
            continue
        if collecting:
            collected.append(line)
    return "\n".join(collected).strip()


def release_body(tag: str) -> str:
    notes = extract_release_notes(tag)
    if notes:
        return f"{notes}\n\n{INSTALL_FOOTER}"
    return INSTALL_FOOTER


def main(args: list[str]) -> int:
    if not args:
        for name, version in read_all().items():
            print(f"{name:16} {version}")
        return 0
    if args[0] == "--check":
        expected = args[1].removeprefix("v")
        wrong = {k: v for k, v in read_all().items() if v != expected}
        for name, version in wrong.items():
            print(f"{name}: {version} (esperado {expected})", file=sys.stderr)
        return 1 if wrong else 0
    if args[0] == "--release-body":
        if len(args) < 2:
            print("Uso: version.py --release-body vX.Y.Z", file=sys.stderr)
            return 1
        sys.stdout.reconfigure(encoding="utf-8")
        print(release_body(args[1]))
        return 0
    version = args[0].removeprefix("v")
    if not SEMVER.match(version):
        print(f"Versão inválida: {version} (use MAJOR.MINOR.PATCH)", file=sys.stderr)
        return 1
    write_all(version)
    for name, value in read_all().items():
        print(f"{name:16} {value}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
