#!/usr/bin/env python3
"""Writes THIRD_PARTY_LICENSES.txt: every crate the program is built from and its licence.

Run it from anywhere after changing dependencies; with --check it only says whether the file
is up to date. It reads what Cargo has already downloaded and needs nothing else installed.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "THIRD_PARTY_LICENSES.txt"
TARGETS = [
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "aarch64-linux-android",
]

# Where a crate may be used under one of several licences, the first of these it offers is taken.
PREFERENCE = [
    "MIT", "Zlib", "ISC", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "Unlicense", "Unicode-3.0",
    "BSL-1.0", "Apache-2.0", "MPL-2.0", "GPL-3.0-or-later",
]

# Words only the text of that licence has.
MARKS = {
    "MIT": "permission is hereby granted, free of charge",
    "Zlib": "altered source versions must be plainly marked",
    "ISC": "permission to use, copy, modify, and/or distribute this software for any purpose",
    "BSD-3-Clause": "may be used to endorse or promote products derived from",
    "BSD-2-Clause": "redistributions in binary form must reproduce the above copyright",
    "Unicode-3.0": "unicode license v3",
}

MIT_TEXT = """Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""

INTRO = """THIRD-PARTY LICENCES

ReRedemption is free software under the GNU General Public License, version 3 or later; see
the file LICENSE. It is built from the software of other people listed below, on Windows,
Linux and Android together. Each keeps its own licence, whose text follows the list.

This file is made by tools/licenses.py. Do not edit it by hand.

The source of every crate is at https://crates.io/crates/<name>/<version>, unchanged. That
includes the crates under the Mozilla Public License 2.0. Only the Fused crates come from
https://github.com/phphackerr/fused, at the commit that Cargo.toml names.
"""

OTHER = """OTHER SOFTWARE

AMD FidelityFX Super Resolution 1.0 (MIT)
    https://github.com/GPUOpen-Effects/FidelityFX-FSR
    Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
    crates/re_render/src/surface/fsr1.wgsl is adapted from it.

FFmpeg (LGPL-2.1-or-later)
    https://ffmpeg.org
    The Bink video decoder, infinitier_bik_decoder, follows FFmpeg's bink.c and binkaudio.c.

The Rust standard library (MIT OR Apache-2.0)
    https://github.com/rust-lang/rust
    Copyright (c) The Rust Project Contributors
    Release archives carry its full notices in rust-standard-library.html.

Android launcher only (Apache-2.0):
    AndroidX Activity, Jetpack Compose and Material 3 - The Android Open Source Project
        https://developer.android.com/jetpack/androidx
    Kotlin standard library and kotlinx.coroutines - JetBrains s.r.o. and contributors
        https://github.com/JetBrains/kotlin
"""


def run(*command):
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        sys.exit(done.stderr)
    return done.stdout


def built_in():
    """The crates built in on any of the targets, by their ids, wherever this is run."""
    found = set()
    for target in TARGETS:
        metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1",
                                  "--filter-platform", target))
        needs = {
            node["id"]: [
                dep["pkg"] for dep in node["deps"]
                if any(kind["kind"] != "dev" for kind in dep["dep_kinds"])
            ]
            for node in metadata["resolve"]["nodes"]
        }
        waiting = [p["id"] for p in metadata["packages"] if p["name"] == "re_app"]
        seen = set(waiting)
        while waiting:
            new = set(needs[waiting.pop()]) - seen
            seen |= new
            waiting += new
        found |= seen
    return found


def chosen(expression):
    """The licences to follow: one from every group joined by AND."""
    expression = expression.replace("/", " OR ")
    picks = []
    for group in expression.split(" AND "):
        offers = [offer.strip(" ()") for offer in group.split(" OR ")]
        known = [name for name in PREFERENCE if name in offers]
        if not known:
            sys.exit(f"unknown licence: {expression}")
        picks.append(known[0])
    return picks


def tidy(text):
    lines = [line.rstrip() for line in text.replace("\r\n", "\n").replace("\t", "    ").split("\n")]
    return "\n".join(lines).strip("\n")


def licence_files(folder):
    names = ("LICEN", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE")
    return [
        (path, tidy(path.read_text(encoding="utf-8", errors="replace")))
        for path in sorted(folder.iterdir(), key=lambda path: path.name)
        if path.is_file() and path.name.upper().startswith(names)
    ]


def main():
    packages = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))["packages"]
    wanted = built_in()
    packages = sorted(
        (p for p in packages if p["source"] and p["id"] in wanted),
        key=lambda p: (p["name"], p["version"]),
    )

    texts = {}
    unwritten = []
    listing = []
    for package in packages:
        label = f"{package['name']} {package['version']}"
        picks = chosen(package["license"])
        listing.append(f"{label} ({' AND '.join(picks)})\n    {package['repository'] or ''}".rstrip())
        files = licence_files(Path(package["manifest_path"]).parent)
        for pick in picks:
            mark = MARKS.get(pick)
            found = [
                text for path, text in files
                if mark and mark in re.sub(r"\s+", " ", text.lower())
                and not (pick != "BSD-3-Clause" and MARKS["BSD-3-Clause"] in text.lower())
            ]
            if pick in ("Apache-2.0", "MPL-2.0", "BSL-1.0"):
                texts.setdefault(pick, []).append(label)
            elif pick == "GPL-3.0-or-later":
                texts.setdefault(pick, []).append(label)
            elif found:
                texts.setdefault(min(found, key=len), []).append(label)
            elif pick == "MIT":
                authors = [re.sub(r"\s*<.*?>", "", name) for name in package["authors"]]
                holder = ", ".join(authors) or f"The {package['name']} contributors"
                texts.setdefault(f"Copyright (c) {holder}\n\n{MIT_TEXT}", []).append(label)
                unwritten.append(label)
            else:
                sys.exit(f"{label}: no text for {pick}")
        for path, text in files:
            if path.name.upper().startswith("NOTICE"):
                texts.setdefault(text, []).append(f"{label} (notices)")

    # The long texts come once, for all who use them.
    for pick in ("Apache-2.0", "MPL-2.0", "BSL-1.0"):
        if pick in texts:
            whole = (ROOT / "tools" / "licence_texts" / f"{pick}.txt").read_text(encoding="utf-8")
            texts[tidy(whole)] = texts.pop(pick)
    if "GPL-3.0-or-later" in texts:
        note = "GNU General Public License, version 3 or later. The text is in the file LICENSE."
        texts[note] = texts.pop("GPL-3.0-or-later")

    rule = "=" * 80
    parts = [INTRO, OTHER, "CRATES\n\n" + "\n".join(listing) + "\n"]
    for text, labels in sorted(texts.items(), key=lambda entry: entry[1][0].lower()):
        parts.append(f"{rule}\n{chr(10).join(labels)}\n{rule}\n\n{text}\n")
    result = "\n".join(parts)

    if "--check" in sys.argv:
        current = OUTPUT.read_text(encoding="utf-8") if OUTPUT.is_file() else ""
        if current != result:
            sys.exit("THIRD_PARTY_LICENSES.txt is out of date: run tools/licenses.py")
        print("up to date")
        return
    OUTPUT.write_text(result, encoding="utf-8", newline="\n")
    print(f"{len(packages)} crates, {len(texts)} texts")
    if unwritten:
        print("without a licence file of their own, given the standard MIT text:")
        print("  " + ", ".join(unwritten))


if __name__ == "__main__":
    main()
