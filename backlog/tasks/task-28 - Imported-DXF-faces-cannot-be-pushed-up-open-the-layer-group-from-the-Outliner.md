---
id: TASK-28
title: 'Imported DXF faces cannot be pushed up: open the layer group from the Outliner'
status: Review
assignee: []
created_date: '2026-12-20T12:31:00Z'
updated_date: '2026-12-20T13:40:00Z'
labels:
  - fix
dependencies:
  - TASK-13
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Review of TASK-13 AC #2 ("Wall outline forms faces ready to push up"). The faces do form (core: DXF-006, tested), but the user cannot pull them up: every layer's faces sit in a layer sub-group inside the drawing group (DXF-002), Push/Pull only touches the open edit context (GRP-003, GRP-005), and nothing tells the user to open two groups. Verified in the app harness: with the Push/Pull tool at the top level or inside the drawing group nothing is picked (no face, no operation); after opening the drawing group and then the layer group (two double-clicks with Select) Push/Pull works (closed 1000 x 800 outline pulled 3000 mm gives a 6-face solid). TASK-13's app test never pushes a face, so the AC was ticked on the core test alone.

Fix: keep the layer structure (DXF-002, DXF-006 stay), make the layer one gesture from the Outliner, and prove the whole path with an app test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Double-clicking an Outliner row opens that group or component for editing
- [x] #2 An app test imports a closed outline on layer CUT, opens its layer group and Push/Pulls the face into a solid
- [x] #3 Specs (GRP-011, DXF-006) and meshar-interop.md say how to reach a layer's faces
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: a user who imports plan.dxf can reach the CUT layer's faces and Push/Pull them without knowing groups must be opened one by one. Read first: crates/app/src/ui.rs fns outliner (~1393), outliner_select (~941), enter (~856); docs/specs/groups-components.md GRP-005, GRP-011; the test dxf_001_dxf_010_... in ui.rs (~4310) and push_009_... (~3565) for the harness style.

Decisions already made (do not reopen):
- Layers stay separate sub-groups under the drawing group; do not flatten, explode on import, or let tools edit outside the open context (GRP-003).
- No context-sensitive tool hint (hint() is a plain fn of Tool; not worth changing).
- A typed positive Push/Pull distance on a plan face goes down (-Z): a hand-drawn ground rectangle does the same (face normal -Z). Existing behaviour, out of scope; the test asserts the height, not the sign.

Step 1. Outliner double-click enters the row (crates/app/src/ui.rs).
 In fn outliner, keep the single-click behaviour (outliner_select). Take the label's response: let r = ui.selectable_label(selected, name); if r.clicked() { self.outliner_select(&path); } if r.double_clicked() { self.outliner_select(&path); self.enter(last); }. enter(i) opens instance i of the current edit context; after outliner_select the context is the row's parent, so enter(last) opens the row itself. (double_clicked is also preceded by two clicked() frames; calling outliner_select twice is harmless, but if it is not, enter only on double_clicked and select only when clicked and not double.)
 Add a pub fn outliner_enter(&mut self, path: &[usize]) { self.outliner_select(path); if let Some(&last) = path.last() { self.enter(last); } } and call it from the double-click so the test can call it without egui.

Step 2. Docs.
 a) docs/specs/groups-components.md GRP-011: append "A double-click on a row SHALL open that group or component for editing, as a double-click in the viewport does (GRP-005)." Add a GIVEN/WHEN/THEN scenario if the file's style has them for this requirement.
 b) docs/specs/dxf-import.md DXF-006: add scenario "Pulling a wall": GIVEN an imported closed LWPOLYLINE on layer CUT WHEN the user opens the drawing group, then the CUT group, and pulls its face with Push/Pull THEN the layer's sub-group holds a solid. Status stays approved.
 c) docs/design/meshar-interop.md "How a drawing becomes groups": one sentence: "To edit a layer, open the drawing group and then the layer group, by double-clicking each in the viewport or its row in the Outliner."

Step 3. Tests (crates/app/src/ui.rs tests module, next to the DXF tests).
 a) // GRP-011 test: build a model with a group inside a group (use the existing grouped() helper then make a second group, or reuse whatever a nearby GRP-011 test builds); call h.app.outliner_enter(&[0, 0]) and assert h.app.path == [0, 0].
 b) // DXF-006 test dxf_006_an_imported_outline_can_be_pushed_up: write a DXF string by hand (see walls_dxf()) with four LINE entities on layer CUT forming a 1000 x 800 rectangle, units mm; h.app.picked = Some(path); h.app.import(); settle(&mut h); h.app.outliner_enter(&[0, 0]); assert h.app.path == [0, 0] and h.app.work.mesh.faces().len() == 1; h.key(Key::P, Modifiers::NONE); h.click_at(DVec3::new(500.0, 400.0, 0.0)); h.type_text("3000"); h.key(Key::Enter, Modifiers::NONE); assert faces().len() == 6 and the work mesh bounds are 3000 mm tall (bounds().1.z - bounds().0.z == 3000, either sign). This is the test that was missing: it guards AC #2 of TASK-13 end to end.

Step 4. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check. Run flow:review. One commit "fix(app): open a group from the Outliner by double-click" with trailers Task: TASK-28, Req: GRP-011, DXF-006. Push to origin. Tick the ACs, write the final summary. Ask the user to confirm with a real plan.dxf: import, double-click the CUT row in the Outliner, press P, click a wall face.

Ceiling / not done here: real meshar walls are often open (door and window gaps) or doubled-line outlines; whether they close into faces depends on the file, which is not in the repo. If a real file shows walls that do not close, that is a separate ticket against DXF-006.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented per plan. ui.rs: new pub fn outliner_enter (outliner_select + enter); Outliner rows select on click and open on double-click (clicked && !double_clicked / else double_clicked). Tests: grp_011_double_click_opens_the_row_for_editing; dxf_006_an_imported_outline_can_be_pushed_up imports a closed 1000x800 CUT rectangle, opens the layer group via outliner_enter, Push/Pulls a typed 3000 to a 6-face solid of exact 3000 mm height - the end-to-end guard TASK-13 AC#2 lacked. Docs: GRP-011 sentence + scenario, DXF-006 Pulling-a-wall scenario, meshar-interop.md reach-a-layer sentence, modeler-ux.md Outliner double-click line (review should-fix). Review: no blockers; nits fixed (PUSH-008 citation, scenario antecedent, exact height equality); egui wiring left untested per review (matches existing outliner test style). Follow-up candidate, pre-existing: DXF-006 text names Mesh::add_polyline but LINE and straight LWPOLYLINE segments are drawn with Mesh::add_edge (add_polyline wraps add_edge, so faces form; wording only). Commit b4c47c6 pushed to origin.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Delivered: an Outliner row now opens on double-click (pub fn outliner_enter in ui.rs; rows select on click, open on double-click), so an imported layer's faces are reachable in one gesture and Push/Pull works on them. App tests added: grp_011_double_click_opens_the_row_for_editing and dxf_006_an_imported_outline_can_be_pushed_up, the end-to-end guard TASK-13 AC#2 lacked (import a closed CUT rectangle, open its layer group, Push/Pull a typed 3000 to a 6-face solid of exact 3000 mm height). Docs updated: GRP-011 + scenario, DXF-006 + Pulling-a-wall scenario, meshar-interop.md reach-a-layer sentence, modeler-ux.md Outliner double-click line. cargo test, cargo clippy -D warnings and devkit check all pass. Commit b4c47c6 pushed to origin. Follow-up candidate (pre-existing, not from this change): the DXF-006 requirement text names Mesh::add_polyline, but LINE and straight LWPOLYLINE segments are drawn with Mesh::add_edge (add_polyline wraps add_edge, so closed loops still form faces and the core test passes) - wording only, no behaviour change; consider a docs-only reword. Manual check for the user: import a real plan.dxf, double-click the CUT row in the Outliner, press P, click a wall face.
<!-- SECTION:FINAL_SUMMARY:END -->
