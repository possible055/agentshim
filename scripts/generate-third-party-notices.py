from __future__ import annotations

import hashlib
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> None:
    version = subprocess.run(
        ["cargo", "about", "--version"],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        check=True,
        text=True,
    ).stdout.strip()
    if version != "cargo-about 0.9.3":
        raise RuntimeError(f"cargo-about 0.9.3 is required; found {version}")
    result = subprocess.run(
        ["cargo", "about", "generate", "--workspace", "--locked", "--fail", "--format", "json"],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        check=True,
        text=True,
    )
    data = json.loads(result.stdout)
    lock_hash = hashlib.sha256((ROOT / "Cargo.lock").read_bytes()).hexdigest()
    sections = [
        "Third-party notices\n"
        f"Cargo.lock SHA256: {lock_hash}\n"
        "Regenerate with cargo-about 0.9.3 (cli feature): "
        "python3 scripts/generate-third-party-notices.py\n"
    ]
    for name in ("office-read-core", "pdf-read-core", "gigatoken-core"):
        sections.append((ROOT / "crates" / name / "NOTICE").read_text())
    sections.append((ROOT / "crates" / "office-read-core" / "LICENSE-APACHE").read_text())
    sections.append((ROOT / "crates" / "gigatoken-core" / "LICENSE-MIT").read_text())
    for license_info in sorted(data["licenses"], key=lambda item: (item["id"], item["text"])):
        packages = sorted(
            f"{entry['crate']['name']} {entry['crate']['version']}"
            for entry in license_info["used_by"]
        )
        sections.append(
            f"License: {license_info['id']}\n"
            f"Used by: {', '.join(packages)}\n\n"
            f"{license_info['text'].rstrip()}\n"
        )
    (ROOT / "THIRD-PARTY-NOTICES").write_text("\n".join(sections), encoding="utf-8")


if __name__ == "__main__":
    main()
