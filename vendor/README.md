# Vendored crates

`wgpu-hal` is wgpu-hal 30.0.1 from crates.io (MIT or Apache-2.0, the licences
are in its folder) with one change, in `src/dx12/pipeline_desc.rs`: each part of
a pipeline stream is aligned to a pointer, as `d3d12.h` declares it, not always to
8 bytes. Without it no Direct3D 12 pipeline can be made in a 32-bit program.

Used through `[patch.crates-io]` in the workspace's `Cargo.toml`. Delete it once a
version of wgpu with the fix is in use.
