# SPDX-License-Identifier: MPL-2.0
"""Preprocess the locally installed shader pack for the OpenGL backend."""

import hashlib
import io
import re
import subprocess
import zipfile
from pathlib import Path

PACK = Path("shaderpacks/vescryl/ComplementaryReimagined_r5.10.1.zip")
CACHE = Path("config/vescryl/shaders")
SHA512 = "0dd864b05e7682b7321111ffce667b7599bf61f8e99a53790a5fd6911cd16809e4b8f381b5d6b316e930e14eafafe1eb8b6e69a99c51459f931078edb224321e"
ENTITY_PROGRAMS = [
    "gbuffers_entities",
    "gbuffers_entities_translucent",
    "gbuffers_block",
]
PROGRAMS = [
    "shadow",
    "gbuffers_skybasic",
    "gbuffers_terrain",
    "deferred1",
    "gbuffers_water",
    "composite",
    "composite1",
    "composite4",
    "composite5",
    "composite6",
    "composite7",
    "final",
]
DEFINES = """
#define MC_VERSION 260300
#define IS_IRIS
#define IRIS_HAS_TRANSLUCENCY_SORTING
#define IRIS_FEATURE_BLOCK_EMISSION_ATTRIBUTE
#define MC_GL_VENDOR_NVIDIA
#define MC_GL_RENDERER_GEFORCE
#define MC_OS_LINUX
#define MC_RENDER_STAGE_STARS 5
#define MC_RENDER_STAGE_SUN 3
#define MC_RENDER_STAGE_MOON 4
#define MC_RENDER_STAGE_TERRAIN_SOLID 8
#define MC_RENDER_STAGE_TERRAIN_CUTOUT_MIPPED 9
#define MC_RENDER_STAGE_TERRAIN_CUTOUT 10
#define MC_RENDER_STAGE_TERRAIN_TRANSLUCENT 12
"""


def cpp(text):
    cmd = ["/usr/bin/cpp", "-P", "-C", "-nostdinc", "-undef", "-x", "c", "-"]
    result = subprocess.run(
        cmd, input=DEFINES + text, text=True, capture_output=True, check=False
    )
    if result.returncode:
        raise ValueError(result.stderr[:1000])
    return result.stdout


def prepare():
    data = PACK.read_bytes()
    if hashlib.sha512(data).hexdigest() != SHA512:
        raise ValueError("Unsupported Complementary archive")
    cache = CACHE
    cache.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(data)) as z:

        def read(name):
            return z.read("shaders/" + name).decode("utf-8-sig").replace("\r", "")

        props = read("shaders.properties")
        high = re.search(r"profile\.HIGH\s*=\s*(.+)", props)[1].split()
        options = dict(item.split("=") for item in high)
        if options["SHADOW_QUALITY"] != "2" or options["COLORED_LIGHTING"] != "0":
            raise ValueError(high)

        def expand(name, stack=()):
            if name in stack or len(stack) > 32:
                raise ValueError(name)
            text = read(name)

            def include(match):
                key = match[1]
                path = (
                    key[1:]
                    if key.startswith("/")
                    else (Path(name).parent / key).as_posix()
                )
                return "\n" + expand(path, stack + (name,)) + "\n"

            text = re.sub(r'(?m)^\s*#include\s+"([^"]+)"', include, text)
            text = re.sub(r"(?m)^\s*#(?:version|extension)\b.*", "", text)
            if name == "lib/common.glsl":
                for key, val in options.items():
                    if key == "shadowDistance":
                        pattern = r"const float shadowDistance\s*=\s*([\d.]+)"
                    else:
                        pattern = r"#define\s+" + key + r"\s+(-?[\d.]+)"
                    if val not in re.findall(pattern, text):
                        raise ValueError((key, val))
            return text

        content = read("entity.properties")
        filtered = "\n".join(
            l
            for l in content.splitlines()
            if not l.lstrip().startswith("#")
            or re.match(r"^\s*#(if|else|elif|endif)", l)
        )
        (cache / "entities").write_text(cpp(filtered))
        blocks = read("block.properties")
        body = "\n".join(
            line
            for line in blocks.splitlines()
            if not line.lstrip().startswith("#")
            or re.match(r"^\s*#(if|else|elif|endif)", line)
        )
        (cache / "blocks").write_text(cpp(body))
        for file in ["noise.png", "cloud-water.png"]:
            (cache / file).write_bytes(z.read("shaders/lib/textures/" + file))

        def active(name, ext):
            return cpp(expand(f"world0/{name}.{ext}"))

        for name in PROGRAMS + ENTITY_PROGRAMS:
            for ext in ["vsh", "fsh"]:
                source = active(name, ext)
                (cache / f"{name}.{ext}").write_text(source)
        rotation = re.search(
            r"const float sunPathRotation\s*=\s*([-\d.]+)",
            (cache / "gbuffers_terrain.vsh").read_text(),
        )[1]
        (cache / "rotation").write_text(rotation)


if __name__ == "__main__":
    prepare()
