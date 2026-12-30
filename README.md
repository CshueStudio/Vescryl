![Vescryl](docs/banner.svg)

# Vescryl

Vescryl is an experimental terrain and shader renderer for **Minecraft Java Edition 26.3**. It uses Rust to process chunk data inside the Java client and runs shaders through OpenGL.

[Developer guide](docs/testing.md) · [Flight benchmarks](docs/testing.md#flight-benchmarks) · [Content mod versions](game/resources/content13.json) · [한국어](README.ko.md)

> [!IMPORTANT]
> **Developer preview.** The current JAR hides the game window, flies a fixed route and closes the client. Keep it out of your regular mods folder.

## Why Vescryl?

Flying into new terrain gives the renderer a lot to do at once. Chunks arrive, meshes need rebuilding, and the shader pack still has to draw shadows, water and clouds every frame. A high average FPS can hide the few frames where the game stutters.

Vescryl explores how much of that work can run in parallel. Java and Rust share buffers so workers can process a whole chunk section in one call. We track the slowest frames and check the rendered scene along the same route.

## Compatibility

We tested **Complementary Reimagined r5.10.1** on the **High** profile in the Overworld. Each loader uses a separate test build.

| Loader | Tested configuration |
| --- | --- |
| Fabric | 193 mods, including Create Fly, Tech Reborn, Farmer’s Delight and Plasmo Voice |
| NeoForge | Five Macaw’s mods covering furniture, bridges, roofs, lights and doors |
| Forge | The same five Macaw’s mods using their Forge builds |

The flights check chunk loading and selected modded blocks. Voice chat, other dimensions and arbitrary shader packs remain untested in this configuration.

## Getting started

To verify the Java and Rust code without launching Minecraft, install Python 3, JDK 21 or later and the stable Rust toolchain. Run these commands from the project root.

```sh
python3 bench.py verify
cargo test --locked --manifest-path shader/Cargo.toml
```

For an in-game run, follow the [developer guide](docs/testing.md). It covers the local game files, shader pack and test server.

## FAQ

**Do I need Sodium or Iris?**

Vescryl runs its own rendering path. The benchmark launches Sodium and Iris together in a separate client for comparison.

**Is Vescryl faster?**

The Fabric results varied with background CPU load. Vescryl led on average FPS, while Sodium and Iris had better lows when we pooled all frames. See the [measurements and limitations](docs/testing.md#flight-benchmarks) before drawing a conclusion.

**Where can I help?**

A useful bug report includes the loader, mod list, GPU and driver, shader settings, and steps to reproduce the issue. For visual bugs, include a screenshot and the camera position. Remove personal information from logs before sharing them.

## License

Vescryl is available under the [Mozilla Public License 2.0](LICENSE). Minecraft, third-party mods and shader packs are distributed separately under their own licenses.
