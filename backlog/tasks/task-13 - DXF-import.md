---
id: TASK-13
title: DXF import
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-20T03:22:00Z'
labels:
  - feat
dependencies:
  - TASK-9
  - TASK-11
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
DXF import per meshar-interop.md: LINE, LWPOLYLINE, ARC, CIRCLE, TEXT; units from header; one sub-group per layer with tags; faces from closed loops; skipped entities counted.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 meshar plan.dxf imports with its layers as tags and PHOTO_LINES hidden
- [x] #2 Wall outline forms faces ready to push up
- [x] #3 Entities other than LINE, LWPOLYLINE, ARC, CIRCLE are skipped and counted by type in the status bar
- [x] #4 One undo step named Import; a bad file changes nothing and names the reason
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: File > Import... also reads a .dxf, as the design says (docs/design/meshar-interop.md, "DXF import"). Mirror the glTF import (TASK-12) everywhere; open crates/core/src/gltf_import.rs, crates/core/tests/gltf_import.rs, docs/specs/gltf-import.md and crates/app/src/ui/document.rs first and copy their shape.

Decisions already made (do not reopen):
- TEXT: no text label exists in the model yet (the Text tool is TASK-23). Until then TEXT counts as a skipped entity, like MTEXT. When TASK-23 lands it imports TEXT as labels.
- Unitless header (INSUNITS 0): read as millimetres and say so in the status bar. Metres (6) gives x1000, millimetres (4) x1, centimetres (5) x10, inches (1) x25.4, feet (2) x304.8; any other unit makes the file fail with a message.
- Drawing coordinates map straight to model coordinates (x, y, z), no axis change: a plan lands on the ground plane.
- ARC, CIRCLE or LWPOLYLINE whose extrusion direction is not +Z: skipped and counted under its type. ponytail: no OCS conversion; add when a real file needs it.
- A layer with the same name as an existing tag reuses that tag and leaves its visibility alone; otherwise a tag is added, visible unless the layer is off or frozen.
- Undo restores only the top-level definition (Model::snapshot(&[ROOT])), as glTF import does, so tags added stay after an undo. Accepted.

Step 1. Docs (flow:spec, flow:adr, flow:design):
a) New docs/specs/dxf-import.md, capability "DXF import", code DXF, style of gltf-import.md, each requirement Status: approved:
 DXF-001 Import command: the same File > Import... dialog offers glTF binaries and DXF drawings; a file ending .dxf (any case) is read as DXF, anything else as glTF; read on another thread, cancel changes nothing.
 DXF-002 Layout: one group named after the file (without .dxf) at the top level origin, holding one sub-group per layer that drew something, named after the layer, in the order the layers first draw something.
 DXF-003 Units: as the decisions above.
 DXF-004 LINE and LWPOLYLINE: a line is an edge; a polyline is edges between its vertices, closed when its closed flag (flags bit 1) is set; a vertex's bulge b makes the segment to the next vertex an arc (bulge = tan of a quarter of the included angle, positive counter-clockwise).
 DXF-005 ARC and CIRCLE: arc from start_angle to end_angle (degrees, counter-clockwise about +Z; an end not after the start adds 360); circle full turn. Both are drawn as curves (Curve record), 24 segments per full turn, at least 2.
 DXF-006 Faces: edges are drawn with Mesh::add_polyline, so a closed coplanar loop forms a face as with the Line tool. Layers never share edges or faces.
 DXF-007 Layers as tags: per decisions above.
 DXF-008 Skipped entities: every other entity (IMAGE, MTEXT, INSERT, SPLINE, ELLIPSE, TEXT, and the extruded ones above) is left out, and the status bar says how many of each type, e.g. "Imported plan.dxf: 7 layers, skipped 3 SPLINE, 1 TEXT".
 DXF-009 Files that cannot import: not a DXF, damaged, unsupported unit, or no entity drawn; fails with a message naming the file and reason, model unchanged.
 DXF-010 Undo: one step named Import; undo removes the drawing group, redo brings it back.
 Give DXF-003..DXF-008 a GIVEN/WHEN/THEN scenario where it clarifies (for example a 4 m by 3 m closed LWPOLYLINE in a metres file becomes one 4000 x 3000 mm face).
b) docs/specs/gltf-import.md GLTF-001: reword "system's file dialog for glTF binaries" to "for glTF binaries and DXF drawings (DXF-001)". Check nothing else in that file or its tests contradicts.
c) docs/adr/0010-dxf-crate.md, in the style of 0009-gltf-crate.md (Status: Proposed, Specs: DXF-001, DXF-009): sketchy-core reads DXF with the dxf crate 0.6 (MIT), default features; alternatives: a hand-written group-code reader, dxf-tools-rs. ADR 0001 already names this crate.
d) docs/design/meshar-interop.md "DXF import": add a short "How a drawing becomes groups" paragraph like the glTF one (sketchy_core::dxf_import::import, Imported::add_to, background thread, one undo step) and change the TEXT bullet to say it is skipped until text labels exist (TASK-23).
e) Append a note to TASK-23: DXF import skips TEXT; import it as labels once the Text tool exists.

Step 2. Core. Run `cargo add dxf@0.6 -p sketchy-core`. New crates/core/src/dxf_import.rs, and add `pub mod dxf_import;` to crates/core/src/lib.rs (alphabetical). API:
 pub struct Layer { pub name: String, pub visible: bool, pub mesh: Mesh }
 pub struct Imported { pub name: String, pub layers: Vec<Layer>, pub skipped: BTreeMap<String, usize>, pub unitless: bool }
 pub fn import(bytes: &[u8], name: &str) -> Result<Imported, String>
 impl Imported { pub fn add_to(self, model: &mut Model) }
Inside import:
 1. `Drawing::load(&mut &bytes[..])`; map the error to a short message ("not a DXF drawing: ..."). Field names are in ~/.cargo/registry/src/*/dxf-0.6.2/spec/EntitiesSpec.xml, HeaderVariablesSpec.xml and TableSpec.xml (grep them; do not guess): Line has p1, p2; Arc has center, radius, start_angle, end_angle; Circle has center, radius; LwPolyline has flags, vertices (x, y, bulge) and extrusion_direction; every entity has common.layer; the unit is drawing.header.default_drawing_units; a layer is hidden when its is_layer_on is false or its frozen flag is set.
 2. Scale factor from the unit (decision above); `unitless` records the fallback.
 3. For each entity in drawing.entities(), pick the Mesh of its layer (a Vec<Layer> plus a HashMap<String, usize> by name, created on first use, layer visibility looked up in drawing.layers()). Draw with the scaled points:
    LINE: mesh.add_edge(a, b).
    ARC/CIRCLE: build a Curve { centre, normal: DVec3::Z, start: (r cos a0, r sin a0, 0), sweep, segments, polygon: false } and mesh.add_polyline(&curve.points(), Some(curve)).
    LWPOLYLINE: for each segment a to b (plus last to first when closed) with bulge k at a: when k is not 0, p = mid + (dir.y, -dir.x, 0) * (k * chord / 2) and the arc is crate::shapes::two_point_arc(a, b, p, segments) (None means draw a line); draw with add_polyline as above, else add_edge(a, b). z is 0 unless the crate exposes the polyline's elevation.
    anything else, or extruded: *skipped.entry(type name).or_default() += 1. Type name: format!("{:?}", entity.specific), cut at the first '(' and upper-cased (ponytail: a Debug trick, replace with a match when it breaks).
 4. Drop layers whose mesh has no edge (they stay out of the model but their entities were not skipped). If no layer is left, return Err("it holds no entity sketchy reads").
 add_to: for each layer push a Definition { name, group: true, mesh, ..Default } and call model.touch(d); find or push its Tag (see decisions); then push the drawing group Definition { name: model.unique_name(name) if name is empty use "Drawing", group: true, instances: one Instance { def, transform: DAffine3::IDENTITY, tag } per layer }, touch it and ROOT, and push an Instance of it with tag UNTAGGED onto model.defs[ROOT].instances. Copy the touch/push pattern from gltf_import.rs Imported::add_to.

Step 3. Core tests: crates/core/tests/dxf_import.rs, style of gltf_import.rs. Build inputs with the dxf crate itself (Drawing::new(), header.default_drawing_units, add_entity, add_layer, save(&mut Vec<u8>)). Put the requirement ID as a standalone word in a comment above each test (// DXF-004), as gltf_import.rs does. Cover: DXF-002/003 metres file (a 4 x 3 closed LWPOLYLINE gives a 4000 x 3000 mm face, group named after the file); mm/cm/inch factors and unitless flag; DXF-004 bulge arc is a Curve and a closed polyline closes; DXF-005 arc sweep wrap and full circle; DXF-006 four LINEs make one face and two layers with identical lines do not merge; DXF-007 layers become tags in the file's layer order, a frozen layer (PHOTO_LINES) arrives hidden, a second import reuses the tags; DXF-008 SPLINE, TEXT and extruded ARC are counted; DXF-009 garbage bytes, empty drawing, unsupported unit. Meshar's layer names (CUT, VISIBLE, WINDOWS, DOORS, STAIRS, LABELS, ORTHO_FRAME, PHOTO_LINES) make a good fixture for one test.

Step 4. App (crates/app/src/ui/document.rs, ui.rs):
 - Job::Import's thread returns Result<Loaded, String> with a private enum Loaded { Gltf(Imported), Dxf(dxf_import::Imported) }; import() picks the reader by the path's extension (case-insensitive), reading the file name for the DXF name argument. add_imported matches on Loaded; DXF path: cancel(), steps.commit("Import", snapshot [ROOT]), add_to, edits += 1, load(), saved_label per DXF-008 ("Imported plan.dxf: 7 layers" and ", unitless, read as millimetres" when set).
 - pick_import: add `.add_filter("DXF drawing", &["dxf"])` beside the glTF filter.
 - Menu is unchanged. Failure goes through the existing Ask::Failed("Could not import \"x.dxf\": reason").
 - App test in ui.rs next to gltf_001_gltf_005_gltf_006_...: DXF-001 and DXF-010 (write a small DXF with the dxf crate to a temp dir, import, check group and tags, undo/redo), and a bad .dxf leaves the model unchanged. dxf must then be a dev or normal dependency of the app crate: prefer re-exporting nothing and writing the file text by hand (a 30-line ASCII DXF string) to avoid a second dependency edge.

Step 5. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check (fix errors, warnings are advisory). Then flow:review, commit "feat(core): import DXF drawings" with trailers Task: TASK-13, Req: DXF-001..DXF-010, ADR: 0010, one commit, push to origin. Tick the ACs and write the final summary. No real meshar plan.dxf is in the repo: AC #1 is proven with a fixture mimicking its layers; ask the user to import a real one and say so in the summary.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: feat (label already set). Spec required (new docs/specs/dxf-import.md, DXF-001..010; GLTF-001 reworded). ADR required (0010, dxf crate, a new dependency). Risk: ambiguity low, impact radius low (new module, one change in the import job), reversibility easy, UI impact adjust (File > Import... also takes .dxf; no new screen). TEXT import is deferred to the Text tool (TASK-23).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
File > Import... reads .dxf via the dxf crate (ADR 0010): LINE, LWPOLYLINE, ARC and CIRCLE draw into one sub-group per layer under a drawing group named after the file, scaled from the file's units (unitless read as millimetres, stated in the status bar), each layer tagged with its name and visibility; other entities are skipped and counted by type. One undo step named Import; tags stay after undo. Independent review: no blockers; all three should-fix and four nit findings fixed (bulge-sign test, draw-order tag test, tag-after-undo assertion, fixture group code 21, design wording for frozen layers, full status-bar label test, TASK-23 note dedup). AC #1 is proven with a fixture mimicking meshar's layers (CUT visible, PHOTO_LINES off) because no real plan.dxf is in the repo — ask the user to import a real one and confirm. Known ceiling: the dxf crate 0.6.2 exposes no frozen-layer flag, so a frozen layer reads visible (ADR 0010); TEXT is skipped until the Text tool exists (TASK-23 note).
<!-- SECTION:FINAL_SUMMARY:END -->
