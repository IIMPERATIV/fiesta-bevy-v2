# Performance

Stand: 2026-11-25

## Test bench

- CPU: AMD Ryzen 9 5950X, 32 GB RAM
- GPU: NVIDIA GeForce RTX 3060, driver 621.01, Vulkan
- OS: Windows 11
- Engine: Bevy 0.20.1
- Window: 1280x720
- Workload: `Eld.shmd` from the NA2016 base client, normal Eld,
  close-up `--distance 3000`, all 569 props, 1 morph, 22 UV animations
  and 28 node-animation instances (10 NIF types, including skinned
  horses, dog, duck and MINIPIG)
- Build: debug unless marked release

## Scene budget

- 6 ground objects, 2 water objects, 1 sky, 569 props
- 33 unique prop NIFs
- approx. 561.000 triangles across all blocks before culling/LOD
- 864 unique mesh parts; 2.657 instanced parts (upper bound if nothing batches)
- 198 unique texture names, 146 material names
- 2.879 entities

The biggest single block is `ElderinGround.nif` with 517 mesh parts,
117.435 triangles and 2.550 blocks. `horse1.nif` alone has 127 parts.

## Debug result (close-up, all props)

- FPS: 11.7 (avg 10.7)
- Frame time: 85 ms (avg 94 ms)
- Main opaque pass CPU: 9.6 ms, transparent pass CPU: 3.0 ms
- Main opaque pass GPU: 0.6 ms, transparent pass GPU: 0.03 ms
- Vertex shader invocations: ~225.000
- Fragment shader invocations: ~2.96 M
- Clipper primitives out: ~289.000
- Process memory: 0.96 GiB
- Process CPU: ~4-5%, system CPU: ~15%
- Conclusion: the debug build is CPU/submission bound, the GPU is idle.
  Debug overhead and the 517 town parts dominate; the scene is not yet
  GPU-limited.

## Release result

Release build, close-up with all props, 1280x720:

- VSync on: 54 FPS current, 60.5 FPS average, 18.5 ms frame time
- VSync off (`NO_VSYNC=1`): 67-72 FPS, 14-15 ms frame time
- Main opaque pass CPU: 0.7 ms, transparent pass CPU: 0.15 ms
- Main opaque pass GPU: 0.7 ms, transparent pass GPU: 0.03 ms
- Vertex shader invocations: ~225.000
- Fragment shader invocations: ~2.6 M
- Entity count: 2.879
- Process memory: 0.73 GiB
- Process CPU: 3-6%

Release build, top-down with all props:

- FPS: 59-63, frame time 15.8-16.8 ms
- Main opaque pass CPU: 0.8 ms, transparent pass CPU: 0.22 ms
- Main opaque pass GPU: 0.42 ms, transparent pass GPU: 0.03 ms
- Vertex shader invocations: ~336.000
- Fragment shader invocations: ~1.0 M
- Entity count: 2.879
- Process memory: 0.76 GiB
- `nvidia-smi`: 44-51% GPU utilization, 2.36 GiB VRAM, 58 W

Release build, close-up without props:

- FPS: 81, frame time 12.3 ms
- Entity count: 1.145
- Main opaque pass CPU: 0.62 ms, GPU: 0.50 ms
- Vertex shader invocations: ~113.000
- Fragment shader invocations: ~1.88 M

Release build, close-up with all props and `--lit` (SHMD ambient,
directional light, exponential fog):

- FPS: 63-68 (avg 67.9), frame time 15.1-15.9 ms
- Entity count: 2.880 (one extra directional light)
- Main opaque pass CPU: 0.70 ms, GPU: 0.72 ms
- Unlit reference in the same session: 72 FPS, 13.9-14.5 ms
- Difference: about 2 ms frame time. The measured 3D pass is unchanged;
  the cost sits in the extra lighting path and frame work, not in more
  triangles or draw calls.
- `--lit` is opt-in; the default unlit path and all material rules stay
  unchanged.

Interpretation: the measured 3D pass is cheap in release (under 1 ms CPU
and under 1 ms GPU). The frame time is dominated by presentation/frame
pacing and CPU/entity/draw submission. The props add about 1.734 entities
and ~2.3 ms frame time, but only ~0.15 ms GPU. The scene has enough headroom
for node animation. The main scaling risk before a 120 FPS target is the
864 unique parts (517 of them in `ElderinGround.nif`) and the entity/draw
submission count, not shader cost.

For `NiTransformController`: animate only the props that actually have
controllers (AIRDOLL, castle ship, horse2/4, dogAnd, MINIPIG, duck). Use a
cached node hierarchy per unique NIF and update the spawned parts, not one
entity per node for the whole town.

## How to reproduce

```
PERF_LOG=1 NO_VSYNC=1 cargo run --release -p fiesta-game -- \
  --map <Eld.shmd> --client <client> --distance 3000 \
  --capture-frame 1000000 --exit-frame 1000001
```

`PERF_LOG=1` enables FPS, frame time, entity count, process CPU/memory and
the Bevy render diagnostics. `NO_VSYNC=1` switches the window to
`AutoNoVsync`.

## Next performance work

1. Measure release before changing the scene.
2. Merge static `ElderinGround.nif` parts by material. 517 unique meshes
   become far fewer draw calls.
3. Verify how much of the 2.657 instanced parts Bevy really batches.
4. Generate mipmaps for runtime textures; currently only mip 0 is uploaded.
5. Add LOD instead of always taking the highest detail child.
6. Profile with Tracy or RenderDoc before adding more animated nodes.
