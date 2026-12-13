#!/usr/bin/env python3
"""Składa latest.json dla aktualizacji (Tauri updater) z paczek zebranych do jednego katalogu.

Użycie: python3 scripts/make-latest-json.py WERSJA KATALOG [--notes "tekst"] > latest.json

KATALOG: paczki z wszystkich systemów razem z plikami .sig (tworzy je `tauri build`, gdy ustawione są
TAURI_SIGNING_PRIVATE_KEY i TAURI_SIGNING_PRIVATE_KEY_PASSWORD). Paczka bez .sig jest pomijana.
Adresy wskazują na zasoby wydania v<WERSJA> na GitHubie, więc nazw plików nie wolno zmieniać przy wgrywaniu.
latest.json wgrywa się jako zasób tego samego wydania (aplikacja czyta releases/latest/download/latest.json).
"""
import argparse
import datetime
import json
import pathlib
import re
import sys

REPO = "hasz2k/SiloWhisper"


def platform_keys(name: str) -> list[str]:
    """Klucze platform (os-arch[-bundle]) dla nazwy paczki; pusta lista: plik nie jest paczką aktualizacji."""
    n = name.lower()
    if n.endswith(".appimage"):
        arch = "aarch64" if "aarch64" in n else "x86_64"
        return [f"linux-{arch}-appimage"]
    if n.endswith(".deb"):
        arch = "aarch64" if "arm64" in n else "x86_64"
        return [f"linux-{arch}-deb"]
    if n.endswith(".rpm"):
        arch = "aarch64" if "aarch64" in n else "x86_64"
        return [f"linux-{arch}-rpm"]
    if n.endswith(".app.tar.gz"):
        arch = "x86_64" if re.search(r"x64|x86_64", n) else "aarch64"
        return [f"darwin-{arch}-app", f"darwin-{arch}"]
    if n.endswith("-setup.exe"):
        arch = "aarch64" if "arm64" in n else "x86_64"
        return [f"windows-{arch}-nsis", f"windows-{arch}"]
    if n.endswith(".msi"):
        arch = "aarch64" if "arm64" in n else "x86_64"
        return [f"windows-{arch}-msi"]
    return []


def build(version: str, folder: pathlib.Path, notes: str) -> dict:
    platforms: dict[str, dict] = {}
    for f in sorted(folder.iterdir()):
        keys = platform_keys(f.name)
        sig = f.with_name(f.name + ".sig")
        if not keys or not sig.is_file():
            continue
        entry = {
            "signature": sig.read_text().strip(),
            "url": f"https://github.com/{REPO}/releases/download/v{version}/{f.name}",
        }
        for k in keys:
            if k in platforms:
                sys.exit(f"Dwie paczki dla {k}: {platforms[k]['url']} i {f.name}")
            platforms[k] = entry
    if not platforms:
        sys.exit(f"Brak paczek z plikami .sig w {folder}")
    return {
        "version": version,
        "notes": notes,
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": platforms,
    }


def _selftest() -> None:
    assert platform_keys("SiloWhisper_0.4.5_amd64.deb") == ["linux-x86_64-deb"]
    assert platform_keys("SiloWhisper-0.4.5-1.x86_64.rpm") == ["linux-x86_64-rpm"]
    assert platform_keys("SiloWhisper_0.4.5_amd64.AppImage") == ["linux-x86_64-appimage"]
    assert platform_keys("SiloWhisper_aarch64.app.tar.gz") == ["darwin-aarch64-app", "darwin-aarch64"]
    assert platform_keys("SiloWhisper_x64.app.tar.gz") == ["darwin-x86_64-app", "darwin-x86_64"]
    assert platform_keys("SiloWhisper_0.4.5_x64-setup.exe") == ["windows-x86_64-nsis", "windows-x86_64"]
    assert platform_keys("SiloWhisper_0.4.5_x64_en-US.msi") == ["windows-x86_64-msi"]
    assert platform_keys("SiloWhisper_0.4.5_aarch64.dmg") == []
    assert platform_keys("ai-transkrypt-0.4.5-linux-x86_64.tar.gz") == []


if __name__ == "__main__":
    _selftest()
    ap = argparse.ArgumentParser()
    ap.add_argument("version")
    ap.add_argument("folder", type=pathlib.Path)
    ap.add_argument("--notes", default="")
    a = ap.parse_args()
    json.dump(build(a.version.lstrip("v"), a.folder, a.notes), sys.stdout, indent=2, ensure_ascii=False)
    print()
