#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Build, verify and measure the Java/Rust boundary in a throwaway directory."""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import shutil
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parent
LIBS = {
    "org/openjdk/jmh/jmh-core/1.37/jmh-core-1.37.jar":
        "dc0eaf2bbf0036a70b60798c785d6e03a9daf06b68b8edb0f1ba9eb3421baeb3",
    "org/openjdk/jmh/jmh-generator-annprocess/1.37/jmh-generator-annprocess-1.37.jar":
        "6a5604b5b804e0daca1145df1077609321687734a8b49387e49f10557c186c77",
    "org/apache/commons/commons-math3/3.6.1/commons-math3-3.6.1.jar":
        "1e56d7b058d28b65abd256b8458e3885b674c1d588fa43cd7d1cbb9c7ef2b308",
    "net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar":
        "df26cc58f235f477db07f753ba5a3ab243ebe5789d9f89ecf68dd62ea9a66c28",
}
JVM_FLAGS = ["-Xms256m", "-Xmx256m", "-XX:+UseG1GC", "--enable-native-access=ALL-UNNAMED"]

def build(javac):
    lib = Path("build/lib")
    lib.mkdir(parents=True, exist_ok=True)
    for key, checksum in LIBS.items():
        path = lib / Path(key).name
        if not path.is_file():
            with urllib.request.urlopen("https://repo.maven.apache.org/maven2/" + key, timeout=30) as r:
                data = r.read()
            if hashlib.sha256(data).hexdigest() != checksum:
                raise RuntimeError(f"Checksum mismatch for {key}")
            path.write_bytes(data)
        if hashlib.sha256(path.read_bytes()).hexdigest() != checksum:
            raise RuntimeError(f"Invalid cached file {path}")
    subprocess.run(["cargo", "test", "--locked"], check=True)
    subprocess.run(["cargo", "build", "--release", "--locked"], check=True)
    classes = Path("build/classes")
    if classes.exists():
        shutil.rmtree(classes)
    classes.mkdir()
    subprocess.run([javac, "--release", "21", "-proc:full", "-cp", "build/lib/*",
                    "-d", classes, *sorted(Path("java/vescryl").glob("*.java"))], check=True)

def main():
    os.chdir(ROOT)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["verify", "calls", "frames", "paired", "all"])
    parser.add_argument("--jdk", default=os.environ.get("JAVA_HOME"))
    parser.add_argument("--samples", type=int, default=1200)
    parser.add_argument("--out", type=Path, default=Path("build/run"))
    parser.add_argument("--filter", default="vescryl.Frames.*", help="JMH filter for frames")
    args = parser.parse_args()
    java = str(Path(args.jdk) / "bin/java") if args.jdk else "java"
    javac = str(Path(args.jdk) / "bin/javac") if args.jdk else "javac"
    args.out.mkdir(parents=True, exist_ok=True)
    os.environ["RAYON_NUM_THREADS"] = "4"
    build(javac)
    run = [java, *JVM_FLAGS, "-Djava.library.path=" + str(ROOT / "target/release"),
           "-cp", os.pathsep.join(["build/lib/*", "build/classes"])]
    print(platform.system(), platform.machine(), "JVM flags", *JVM_FLAGS, flush=True)
    subprocess.run([java, "-version"], check=True)
    subprocess.run([*run, "-Xcheck:jni", "vescryl.Verify"], check=True)
    for test in ["calls", "frames"]:
        if args.mode not in [test, "all"]:
            continue
        calls = test == "calls"
        path = args.out / (test + ".json")
        cmd = [*run, "org.openjdk.jmh.Main", "vescryl.Calls.*" if calls else args.filter,
               "-bm", "avgt", "-tu", "ns" if calls else "us", "-t", "1",
               "-f", "2" if calls else "1", "-wi", "3", "-w", "300ms", "-i", "5",
               "-r", "300ms", "-rf", "json", "-rff", path, "-foe", "true"]
        if not calls:
            cmd.extend(["-prof", "gc"])
        subprocess.run(cmd, check=True)
    if args.mode in ["paired","all"]:
        path = args.out / "paired.csv"
        with path.open("w") as out:
            result = subprocess.run([*run, "vescryl.Paired", str(args.samples)], stdout=out,
                                    stderr=subprocess.PIPE, text=True)
        print(result.stderr, end="")
        result.check_returncode()
        (args.out / "collections.txt").write_text(result.stderr)
        print(path.read_text(), end="")

if __name__ == "__main__":
    main()
