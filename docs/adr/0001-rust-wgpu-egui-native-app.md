# 0001. Rust, wgpu and egui as a native app
Status: Accepted
Date: 2026-12-17

## Context

sketchy starts from an empty repository. It is a personal 3D modeler that has to stay responsive on large architectural models, run on Windows first and on macOS and Linux as well, and work fully offline. Its geometry ops need f64 precision and exact predicates, and its interaction needs sub-frame response to every mouse move. The author's other tools (devkit) are in Rust, and the toolchain is installed.

## Decision

- sketchy is one native Rust binary per platform.
- Windowing and input use **winit**; rendering uses **wgpu** (DirectX 12 on Windows, Metal on macOS, Vulkan on Linux); the panels and menus use **egui**, drawn in the same wgpu frame as the viewport.
- Maths uses **glam**; triangulation of planar faces with holes uses an existing crate; orientation and intersection tests use exact predicates from the **robust** crate; DXF uses the **dxf** crate and glTF the **gltf** crate.
- There is no `.skp` support.

## Alternatives

- **TypeScript and three.js in Tauri or Electron**: quickest to prototype, but JavaScript's f64-only maths with no exact predicates, garbage-collection pauses and WebGL's ceiling make it slower on large models and topology edits.
- **C++ with Qt and OpenGL or Vulkan**: same performance, more build and memory-safety cost for one developer, and no shared tooling with devkit.
- **Godot or another game engine**: rendering for free, but a mesh-editing core and CAD-style precision fight the engine's scene model.
- **Native UI toolkit per platform**: best platform look, three UIs to maintain.
- **`.skp` via the SketchUp SDK**: proprietary, closed-source and not available on Linux.

## Consequences

- One codebase covers all three platforms; release builds are a `cargo build` per machine.
- egui looks the same everywhere rather than native; acceptable for a personal tool.
- SketchUp models reach sketchy only through glTF or DXF exported from SketchUp.
