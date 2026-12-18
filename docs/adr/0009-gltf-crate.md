# 0009. glTF read with the gltf crate
Status: Proposed
Date: 2026-12-18
Specs: GLTF-001, GLTF-002, GLTF-005

## Context

sketchy imports meshar's glTF binaries and, later, exports one ([meshar-interop.md](../design/meshar-interop.md)). A `.glb` is a JSON document and a binary chunk of typed, strided accessors; reading it correctly means handling accessor component types, normalisation, byte strides, sparse accessors and the node tree. Nothing in the workspace reads glTF yet.

## Decision

`sketchy-core` depends on the `gltf` crate (MIT or Apache-2.0) with default features off and `names` and `utils` on: it parses the file, walks the scene's nodes and reads positions and indices through its accessor reader. The `import` feature, which decodes images and loads external files, stays off; textures are added by the scan and export tickets when they need them, and the importer reads only the binary chunk of a `.glb`.

## Alternatives

- **A hand-written GLB reader on serde_json**: no glTF crate, but a few hundred lines for accessors, strides and sparse data that the crate already tests against the glTF sample models.
- **Another loader** such as `russimp` (Assimp bindings): imports many formats, but needs a native library and flattens the node and extras structure sketchy reads.

## Consequences

- One new dependency in `sketchy-core`, with `gltf-json`, `serde_json` and a few small crates below it; `serde` is in the tree already through postcard.
- Export in a later ticket can use the same crate's JSON types, or write the JSON itself.
- Files with external `.bin` buffers or embedded images are not read until a ticket needs them.
