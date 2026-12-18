# Architecture

## Context

sketchy is a desktop 3D modeler for architecture and construction work. It has one user, who works on Windows, macOS and Linux. It models with planar faces and push/pull, and its interaction follows SketchUp's so that SketchUp skills carry over ([ADR 0003](../adr/0003-sketchup-interaction-conventions.md)). It runs entirely on the local machine: there is deliberately no network access, account or telemetry.

Its one external partner is meshar, the photogrammetry service: sketchy imports meshar's scans, fitted primitives and drawings, and exports drawings in the same DXF conventions ([meshar-interop.md](meshar-interop.md)).

## Components

```mermaid
flowchart LR
  Shell[App shell<br/>window, panels, input] --> Tools[Tools & inference]
  Tools -->|preview| Renderer
  Tools -->|edit| Model
  Model --> Geometry[Geometry ops]
  Model --> Undo
  Model --> Renderer
  Model <--> IO[File I/O<br/>native, glTF, DXF]
```

- **App shell**: one native window per document, the panels and menus around the viewport, and routing of input to the active tool. Built on winit and egui ([ADR 0001](../adr/0001-rust-wgpu-egui-native-app.md)).
- **Tools & inference**: one state machine per tool, the inference engine that turns the cursor into a precise point, and the Measurements box. See [interaction.md](interaction.md).
- **Model**: the document, its component definitions and their instances, tags, scenes, section planes, materials, guides, dimensions, text and reference scans. Each definition owns one surface mesh ([ADR 0002](../adr/0002-planar-surface-mesh-per-group.md)). A reference scan is a locked, textured triangle mesh with its own triangle index for surface snapping; its triangles are never edited or merged, its placement and scale are ordinary undoable changes, and its textures load after its geometry.
- **Geometry ops**: face finding, edge splitting and merging, push/pull, intersection and offset. Each op works on one mesh and either completes or leaves it untouched. The mesh and its face finding are in [surface-mesh.md](surface-mesh.md).
- **Renderer**: wgpu. Each definition's triangles ([ADR 0004](../adr/0004-earcut-face-triangulation.md)) and edges live in GPU buffers that are rebuilt when an edit to its mesh commits; components draw instanced. Picking casts the cursor ray against each placed mesh's BVH on the CPU (`inference::pick_entity`). Section planes clip in the shader: a uniform holds the active plane relative to the eye, and face and edge fragments on its far side are discarded; the cut lines, found on the CPU per placed mesh (`SectionPlane::cut`), and the section planes' outlines are drawn over the viewport by the app shell, without a depth test, so a cut line behind geometry left in front of the plane shows through it.
- **Undo**: before a tool commits, the meshes it will touch are snapshotted; one tool commit is one undo step, and the last 100 steps are kept.
- **File I/O**: the native document format, glTF import and export, DXF import and export.

## Code layout

A Cargo workspace with two crates:

- **crates/core** (`sketchy-core`): the model, geometry ops and the camera. No window or GPU code, so everything in it is unit-tested headlessly.
- **crates/app** (`sketchy-app`, binary `sketchy`): the app shell, renderer and tools. The UI runs on egui-winit and egui-wgpu directly rather than eframe, so the same frame renders into the window or, with `sketchy --screenshot <file.png>`, into an offscreen texture saved as a PNG.

## Data & state

- Model coordinates are f64. The renderer sends f32 positions relative to each mesh's bounding-box centre and draws relative to the camera, so geometry far from the world origin, such as a georeferenced site plan, does not jitter.
- A mesh keeps these invariants after every op: every face is planar within the model tolerance, vertices closer than the tolerance are one vertex, and edges that cross within a mesh are split at the crossing. Ops check the invariants in debug builds.
- Geometry in different groups or components never merges; that is what groups are for.
- Tags, scenes and the active section plane live in the `Model`; each instance names its tag and each definition holds the section planes placed in it, so undo snapshots cover tagging and section planes. Tag visibility filters `Model::visible`, the placements everything else draws, picks and snaps to ([tags-scenes-sections.md](../specs/tags-scenes-sections.md)).
- The native file (`.sketchy`) is the model serialized with serde and postcard behind a magic header and a format version ([ADR 0005](../adr/0005-postcard-document-format.md)); `sketchy_core::file` writes it, and reads and validates it before the app uses it. Saving writes a temporary file, flushes it and renames it over the document, so a crash never leaves a half-written file. Autosave writes a recovery copy, `AutoSave_<file name>`, beside the document every 5 minutes; a save or a clean close deletes it, so a copy found when opening means a crash, and the user is offered it ([document-files.md](../specs/document-files.md)). The app shell reads and writes files on a background thread, one at a time, and uses the system's file dialogs ([ADR 0006](../adr/0006-rfd-file-dialogs-and-chrono-local-time.md)). The file also keeps the camera it was saved with, which the document opens at.

## Cross-cutting

- **Robustness**: orientation and intersection tests use exact predicates; tolerances decide only which points count as the same point.
- **Performance**: the inference engine answers within one frame of a mouse move. An edit costs time in proportion to the mesh it touches, not to the model; undo snapshots and spatial-index rebuilds are per mesh, so a large ungrouped mesh makes its own edits slower, and grouping keeps them fast, as in SketchUp.
- **Errors**: an op that fails leaves the model as it was and says why in the status bar.
- **Preferences**: units, shortcuts and the default template live in a preferences file in the OS config folder.

## Decisions

- [0001. Rust, wgpu and egui as a native app](../adr/0001-rust-wgpu-egui-native-app.md)
- [0002. Planar surface mesh per group, not a solid kernel](../adr/0002-planar-surface-mesh-per-group.md)
- [0003. SketchUp's interaction conventions](../adr/0003-sketchup-interaction-conventions.md)
- [0004. Faces triangulated with the earcut crate](../adr/0004-earcut-face-triangulation.md) (proposed)
- [0005. Native documents serialized with serde and postcard](../adr/0005-postcard-document-format.md) (proposed)
- [0006. File dialogs with rfd, local time with chrono](../adr/0006-rfd-file-dialogs-and-chrono-local-time.md) (proposed)
- [0008. Toolbar icons are SVGs rasterized at build time, revised](../adr/0008-icons-rasterized-at-build-time-revised.md) (proposed; supersedes 0007)
- [0009. glTF read with the gltf crate](../adr/0009-gltf-crate.md) (proposed)
