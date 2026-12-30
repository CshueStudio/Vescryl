# Testing Vescryl

[Project overview](../README.md) · [Java and Rust benchmarks in Korean](../README.ko.md) · [Full V13 report in Korean](../game/RESULTS-v13.md)

V13 is the name of the multi-loader experiment. The version number in the test JAR identifies the harness. It does not indicate a public release.

## Check the code without Minecraft

Run these commands from the project root. You need Python 3, a JDK with `javac` (21 or later), a stable Rust toolchain and a system linker. The first build downloads Rust crates and checks the hashes of the Java benchmark dependencies.

```sh
python3 bench.py verify
cargo test --locked --manifest-path shader/Cargo.toml
```

The first command tests the Rust core and compares its output with Java for 1, 16 and 64 chunk sections. The second tests the shader code. Two extra shader tests require local pack files or a graphics context and are skipped by default.

To measure the cost of sharing data, run `python3 bench.py paired --samples 1500 --out build/paired`. This writes `paired.csv` and `collections.txt` under `build/paired/`. These timings measure CPU work and data transfer. They cannot predict in-game FPS.

## Run a flight

The [test harness](../game/series13.py) expects a working Minecraft development environment. It starts a server on `127.0.0.1:25678`, copies a test world, places blocks along the route and launches a hidden client. Use a disposable world. The server and clients write to `build/mc/`.

### Prepare the environment

1. Use Linux x86-64 with JDK 25, an X11 or XWayland session, NVIDIA OpenGL, `curl` and the C preprocessor `cpp`. The [shader setup](../game/high_pack.py) currently defines NVIDIA-specific options.
2. Prepare a Minecraft 26.3 Fabric Loom client with Fabric Loader 0.20.1 and Fabric API 0.170.0+26.3. The launcher reads the client classpath from the Loom argument file and the game assets and server JAR from `~/.gradle/caches/fabric-loom/`. All three builds use this classpath during compilation.
3. Put the original **Complementary Reimagined r5.10.1** archive at `build/mc/ComplementaryReimagined_r5.10.1.zip`. The launcher checks the archive against the [pinned hash](../game/run.py).
4. Set the following paths to your existing Loom argument file and accepted local server EULA file. Fetch the shader dependencies before starting the launcher, which builds in offline mode.

```sh
export LAB_LOOM_ARGS=/path/to/loom-cache/argFiles/runClient1
export EULA=/path/to/server/eula.txt
cargo fetch --locked
cargo fetch --locked --manifest-path shader/Cargo.toml
```

If `build/mc/server/bench/` is missing, run `python3 game/run.py --prefix seed --eula "$EULA" --check base` to create the seed world. The benchmark uses seed 777.

### Choose a loader

For Fabric, the first command downloads the selected Azure Visuals files. The harness fetches additional [content mods](../game/resources/content13.json) for each loader and checks their hashes. The first NeoForge or Forge run also installs that loader under `build/mc/v13lab/`.

```sh
python3 game/azure_fetch.py --compat
python3 game/series13.py fabric flightfabric v13 --eula "$EULA"
```

For either of the other two loaders, run the corresponding command.

```sh
python3 game/series13.py neoforge flightneo v13 --eula "$EULA"
python3 game/series13.py forge flightforge v13 --eula "$EULA"
```

Use a fresh prefix for each run. For example, the Fabric command writes `build/mc/flightfabric-1-v13/`. Look for `finished` at the end of `report.txt`, then inspect the flight line for `ticks=960` and `missing=0`. For a failed run, check `stdout.log` in the same directory.

## Flight benchmarks

The original V13 comparison used a Core i5-12400F, RTX 3060 Ti 8 GB, OpenJDK 25 with ZGC, 1920 × 1080, a 10-chunk render distance and a 260 FPS cap. Each client flew two laps over 1,217 blocks in total while daylight and rain changed. Both configurations used Complementary Reimagined r5.10.1 on High.

### Fabric with 193 mods

Four runs per renderer produced 36,823 frames in total. The baseline used Sodium 0.9.4 and Iris 1.12.3. The first pair of rows gives equal weight to each run. The second combines the frame times from all four runs before calculating each metric.

| Calculation | Renderer | Average FPS | 1% low | 0.1% low |
| --- | --- | ---: | ---: | ---: |
| Median of runs | Vescryl | 101.59 | 29.05 | 20.13 |
| Median of runs | Sodium + Iris | 87.47 | 19.75 | 12.08 |
| All frames pooled | Vescryl | 104.71 | 15.31 | 8.13 |
| All frames pooled | Sodium + Iris | 87.31 | 17.39 | 11.08 |

**Background CPU load varied enough to change the interpretation.** In every pair, the run with less outside CPU activity had higher average FPS. One Vescryl run accounted for 318 of its 365 frames over 33.3 ms. Pooling the frames gives that run more influence on the lows. These measurements do not establish which renderer will be faster on another system.

For each low, the harness selects the slowest fraction of frames, rounds the count up and divides 1,000 by their mean frame time in milliseconds. A single run's 0.1% low depended on just 3 to 9 frames.

### NeoForge and Forge

The smaller tests placed 80 blocks from five Macaw’s mods. On NeoForge, Sodium and Iris led in all three metrics in one paired test. Forge completed a Vescryl flight without a matching baseline. These runs test loader integration and cover a different workload from the Fabric comparison.

### Verify the archived data

The measurements archive includes `game/results-v13/`. If you have that directory, you can check the saved flights without a GPU or a game installation.

```sh
python3 game/verify_flight.py game/results-v13
python3 game/loader_report.py game/results-v13/loaders
```

The [original method](../game/METHOD-v13.md) describes the route, comparison runs and scene checks in Korean. To export a source archive, run `python3 tools/package.py`. Add `--with-results` only when the archived measurements are present.
