#!/usr/bin/env python3
"""Builds the program for release and packs it with its papers into dist/.

The build keeps no paths of the computer it was made on. It has a target folder of its own,
so the usual builds are left alone.
"""

import json
import os
import platform
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "target" / "package"
PAPERS = [
    "README.md",
    "LICENSE",
    "CREDITS.md",
    "THIRD_PARTY_LICENSES.txt",
    "console-commands.md",
    "console-values.md",
]


def output(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def main():
    subprocess.run([sys.executable, ROOT / "tools" / "licenses.py", "--check"], check=True)
    if output("git", "status", "--porcelain", "--untracked-files=no"):
        print("warning: there are uncommitted changes; a release must match its published source")
    metadata = json.loads(output("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    app = next(p for p in metadata["packages"] if p["name"] == "re_app")
    if not app["repository"]:
        print("warning: Cargo.toml names no repository; the licence asks to say where the source is")

    sysroot = Path(output("rustc", "--print", "sysroot"))
    cargo_home = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")
    # The last one that fits a path is used, so the widest comes first.
    hidden = [(Path.home(), "home"), (sysroot, "rust"), (cargo_home, "cargo"), (ROOT, "reredemption")]
    environment = dict(os.environ)
    environment["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
        f"--remap-path-prefix={path}={name}" for path, name in hidden
    )
    environment["CARGO_TARGET_DIR"] = str(TARGET)
    subprocess.run(
        ["cargo", "build", "--locked", "--profile", "dist", "-p", "re_app", "--bin", "re_app"],
        cwd=ROOT, env=environment, check=True,
    )

    windows = platform.system() == "Windows"
    program = TARGET / "dist" / ("re_app.exe" if windows else "re_app")
    contents = program.read_bytes().lower()
    for path in (Path.home(), ROOT):
        for spelling in {str(path), path.as_posix()}:
            if spelling.lower().encode() in contents:
                sys.exit(f"{program} still holds the path {spelling}")

    machine = {"AMD64": "x86_64", "arm64": "aarch64"}.get(platform.machine(), platform.machine())
    name = f"ReRedemption-{app['version']}-{platform.system().lower()}-{machine}"
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    files = [(program, "ReRedemption.exe" if windows else "ReRedemption")]
    files += [(ROOT / paper, paper) for paper in PAPERS]
    files.append(
        (sysroot / "share" / "doc" / "rust" / "COPYRIGHT-library.html", "rust-standard-library.html")
    )
    if windows:
        archive = dist / f"{name}.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as packed:
            for path, inside in files:
                packed.write(path, f"{name}/{inside}")
    else:
        archive = dist / f"{name}.tar.gz"
        with tarfile.open(archive, "w:gz") as packed:
            for path, inside in files:
                packed.add(path, f"{name}/{inside}")
    print(f"{archive} ({archive.stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
