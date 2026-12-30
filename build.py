# SPDX-License-Identifier: MPL-2.0
"""Build the client mods on Linux x86-64 using JDK 25 and Rust."""

import json
import os
import shutil
import subprocess
import tomllib
import zipfile
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path

ROOT = Path(__file__).resolve().parent
os.chdir(ROOT)
VERSION = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
MINECRAFT = "26.3"
SOURCE = Path("game/src/vescryl")
FABRIC = {"IndigoHook", "MeshHook", "WriterHook", "SeparateAoHook"}
NATIVES = {
    "linux-x86_64/libvescryl_core.so": "target/release/libvescryl_core.so",
    "windows-x86_64/vescryl_core.dll": "target/x86_64-pc-windows-gnu/release/vescryl_core.dll",
    "windows-x86_64/vescryl_shader.dll": "shader/target/x86_64-pc-windows-gnu/release/vescryl_shader.dll",
    "linux-x86_64/libvescryl_shader.so": "shader/target/release/libvescryl_shader.so",
}


def dependency(line):
    scope, expected, url = line.split()
    dest = Path("build/deps") / url.split("/")[-1]
    if not dest.exists() or sha256(dest.read_bytes()).hexdigest() != expected:
        subprocess.run(
            [
                "curl",
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--retry",
                "4",
                "--output",
                dest,
                url,
            ],
            check=True,
        )
        if sha256(dest.read_bytes()).hexdigest() != expected:
            raise ValueError(f"SHA-256 mismatch for {url}")
    return scope, dest


def package(loader, deps):
    neo = loader == "neoforge"
    fabric = loader == "fabric"
    scopes = {"common", loader}
    if loader != "forge":
        scopes.add("modern")
    cp = os.pathsep.join(str(p) for scope, p in deps if scope in scopes)
    exclude = {"DeltaHook" if neo else "NeoCompileHook"}
    exclude.update({"FmlAoHook"} if fabric else FABRIC | {"VertexBatch"})
    sources = [p for p in sorted(SOURCE.rglob("*.java")) if p.stem not in exclude]
    mixins = [p.stem for p in sources if p.parent.name == "mixin"]
    classes = Path("build/classes") / loader
    if classes.exists():
        shutil.rmtree(classes)
    classes.mkdir(parents=True)
    meta = Path("game") / loader
    if not fabric:
        sources.append(meta / "Entry.java")
    subprocess.run(
        [
            "javac",
            "--release",
            "25",
            "-encoding",
            "UTF-8",
            "-proc:none",
            "-classpath",
            cp,
            "-d",
            classes,
            *sources,
        ],
        check=True,
    )
    out = Path("dist") / f"vescryl-{loader}-{MINECRAFT}-{VERSION}.jar"
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as jar:
        for file in sorted((meta / "resources").rglob("*")):
            if file.is_file():
                content = file.read_text().replace("@VERSION@", VERSION)
                if file.name == "MANIFEST.MF":
                    content = "\r\n".join(content.splitlines()) + "\r\n\r\n"
                jar.writestr(file.relative_to(meta / "resources").as_posix(), content)
        jar.writestr(
            "vescryl.mixins.json",
            json.dumps(
                {
                    "required": True,
                    "package": "vescryl.mixin",
                    "minVersion": "0.8",
                    "compatibilityLevel": "JAVA_21",
                    "client": mixins,
                    "injectors": {"defaultRequire": 1},
                },
                indent=2,
            ),
        )
        for file in sorted(classes.rglob("*.class")):
            jar.write(file, file.relative_to(classes))
        for name, path in NATIVES.items():
            jar.write(path, "natives/" + name)
        for name in ("LICENSE", "NOTICE"):
            jar.write(name, "META-INF/" + name)
        jar.write("docs/brand/vescryl.png", "vescryl.png")
    print(out, flush=True)
    return out


def main():
    if (
        tomllib.loads(Path("shader/Cargo.toml").read_text())["package"]["version"]
        != VERSION
    ):
        raise ValueError("Rust package versions differ")
    if (
        os.getenv("GITHUB_REF_TYPE") == "tag"
        and os.environ["GITHUB_REF_NAME"] != f"v{VERSION}"
    ):
        raise ValueError("Tag does not match package version")
    Path("build/deps").mkdir(parents=True, exist_ok=True)
    Path("dist").mkdir(exist_ok=True)
    with ThreadPoolExecutor(max_workers=5) as workers:
        deps = list(
            workers.map(dependency, Path("dependencies.lock").read_text().splitlines())
        )
    cargo = ["cargo", "build", "--locked", "--release"]
    subprocess.run(cargo, check=True)
    subprocess.run([*cargo, "--target", "x86_64-pc-windows-gnu"], check=True)
    subprocess.run(cargo, cwd="shader", check=True)
    subprocess.run(
        [*cargo, "--target", "x86_64-pc-windows-gnu"], cwd="shader", check=True
    )
    jars = [package(loader, deps) for loader in ("fabric", "neoforge", "forge")]
    Path("dist/SHA256SUMS").write_text(
        "".join(f"{sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in jars)
    )


if __name__ == "__main__":
    main()
