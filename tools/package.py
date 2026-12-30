# SPDX-License-Identifier: MPL-2.0
"""Package Vescryl sources, optionally including locally archived measurements."""
import argparse
import re
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]
PROJECT = (
    ".gitignore", "LICENSE", "NOTICE", "README.md", "README.ko.md", "bench.py", "tools/package.py",
    "docs/banner.svg", "docs/testing.md", "docs/brand/vescryl.png",
    "Cargo.toml", "Cargo.lock", "shader/Cargo.toml", "shader/Cargo.lock",
)
SOURCES = (
    "docs/brand/vescryl-*.svg",
    "src/**/*.rs", "java/**/*.java", "shader/src/**/*.rs",
    "shader/src/**/*.comp", "shader/src/**/*.frag", "shader/example/shaders/**/*.[fv]sh",
    "shader/example/shaders/**/*.glsl", "game/*.md", "game/*.py", "game/*.sh",
    "game/src/**/*.java", "game/tests/*.java", "game/tools/*.java",
    "game/resources/*.html", "game/resources/content13.json", "game/resources/azure-lang/*.json",
    "game/resources/Forest/shaders/*.[fv]sh", "game/resources/Forest/shaders/*.glsl",
)
MEASUREMENTS = {".bin", ".csv", ".gz", ".html", ".json", ".png", ".txt"}


def entries(with_results):
    files = {ROOT / name for name in PROJECT}
    for pattern in SOURCES:
        files.update(ROOT.glob(pattern))
    if with_results:
        for folder in [ROOT / "results", *sorted((ROOT / "game").glob("results*"))]:
            files.update(p for p in folder.rglob("*") if p.suffix in MEASUREMENTS)
        files.update(ROOT / "game" / name for name in
                     ("results-v4/Forest.zip", "results-shader/DepthField.zip"))
    for path in sorted(files):
        if not path.is_file() or path.resolve() != path:
            raise ValueError(f"Expected a regular project file at {path}")
        yield path


def measurement_doc(path, files):
    # Link local result paths only when the referenced files ship in the archive.
    def link(match):
        target = match[1]
        if path.parent / target in files:
            return f"([`{target}`]({target}))"
        return match[0]
    return re.sub(r"\(`(results[^`]+)`\)", link, path.read_text())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--with-results", action="store_true")
    full = parser.parse_args().with_results
    label = "with-results" if full else "source"
    output = ROOT / "build" / f"vescryl-mc263-v13-{label}.zip"
    output.parent.mkdir(exist_ok=True)
    files = set(entries(full))
    with ZipFile(output, "w", compression=ZIP_DEFLATED) as z:
        for file in sorted(files):
            name = "vescryl/" + file.relative_to(ROOT).as_posix()
            if full and file.suffix == ".md":
                z.writestr(name, measurement_doc(file, files))
            else:
                z.write(file, name)
    with ZipFile(output) as z:
        if bad := z.testzip():
            raise ValueError(f"Invalid archive member {bad}")
        print(f"{output.name} ({len(z.namelist())} files, {output.stat().st_size:,} bytes)")


if __name__ == "__main__":
    main()
