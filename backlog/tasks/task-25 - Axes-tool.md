---
id: TASK-25
title: Axes tool
status: Review
assignee: []
created_date: '2026-12-19T21:49:00Z'
updated_date: '2026-12-23T00:04:00Z'
labels:
  - feat
dependencies:
  - TASK-7
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Axes: place a custom drawing origin and axis orientation by clicking origin, red-axis and green-axis points. Split out of TASK-15.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Three clicks (origin, red-axis point, green-axis point) place the drawing axes; the drawn axes move
- [x] #2 Inference axis lines, arrow-key locks and the protractor colour follow the new axes; the ground plane does not
- [x] #3 The axes are saved: format version 4 files keep them and version 1 to 3 files still open
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: the Axes tool (toolbar button already exists, action None) lets the user place new drawing axes with three clicks: origin, a point on the red axis, a point in the green direction. This is the riskiest of the small tickets: it adds a field to the saved model (file format version 3) and touches inference, rendering and the app. Do the steps in order; after each one cargo build and cargo test must pass. If a step turns out bigger than described, stop and report instead of improvising.

Decisions already made (do not reopen):
- The axes are an orthonormal right-handed frame stored on the model: `pub axes: DAffine3` on Model, IDENTITY by default (origin 0, red = X, green = Y, blue = Z).
- They change ONLY: the origin and direction of the drawn red/green/blue axes; the red/green/blue inference lines and "From Point" lines; the arrow-key axis locks (Line, Move, arcs, and Rotate's protractor plane); the axis colour of the protractor. They do NOT change the ground plane, the camera's up/gravity, standard views, which plane a shape is drawn on by default, or the section planes. ponytail: a tilted frame then only steers inference; extend to the ground plane when someone needs it.
- Placing: click 1 = origin o. Click 2 = point p2; red = normalize(p2 - o), refused if p2 is within TOLERANCE of o. Click 3 = point p3; green = normalize(w) where w = (p3 - o) minus its component along red, refused if w is shorter than TOLERANCE; blue = red x green. Points come from the inference engine like the Line tool's clicks. Esc cancels the operation; a refused click leaves the tool where it was and shows a message in the status bar.
- Undo: not an undo step. Model::snapshot holds only definitions, and tags and scenes are not undoable either; making the axes undoable means extending Snapshot, which is another ticket. The ticket's first acceptance criterion said "undoably": it is replaced (see the end). ponytail: add to Snapshot when undo for tags and scenes is done.
- The View > Axes checkbox (show_axes) only shows or hides the drawn axes and stays as it is.
- No Reset command. ponytail: re-place the axes by clicking the world origin and points along X and Y.

Step 1. Docs: new docs/specs/axes.md (capability "Axes", code AXES, Status: approved): AXES-001 Starting the tool (toolbar button, Tools menu item; no key; hints "Select the new origin.", "Select a point on the red axis.", "Select a point in the green axis direction."; the Measurements box shows nothing); AXES-002 Placing (the clicks and refusals above; the drawn axes move at once); AXES-003 Inference follows (axis inference lines, From Point lines, arrow locks and the protractor colour use the new directions; the ground plane does not move); AXES-004 Saved with the document (format version 3; version 1 and 2 files open with the default axes; a file whose axes are not orthonormal is damaged). Reword INF-004 and INF-006 in docs/specs/inference.md ("the red, green and blue axis directions" becomes "of the drawing axes") and FILE-004 in docs/specs/document-files.md (version 3). Add one paragraph to docs/design/interaction.md or modeler-ux.md saying what the axes change and do not (copy the decision above).

Step 2. File format (crates/core/src/model.rs, file.rs). Add `pub axes: DAffine3` to Model and `axes: DAffine3::IDENTITY` to Model::default. In file.rs set VERSION to 3 and copy the existing ModelV1 pattern: define `#[derive(Deserialize)] struct ModelV2` with exactly the fields Model had before (defs, versions, tags, scenes, active_section, camera), `impl From<ModelV2> for Model` with axes IDENTITY, and add `2 => postcard::take_from_bytes::<ModelV2>(body).map(|(m, rest)| (m.into(), rest)),` to decode's match; the field order of ModelV2 must equal the old Model's, because postcard is positional. In check(), refuse a model whose axes columns are not finite, unit length and mutually perpendicular within 1e-6 ("its axes are not orthonormal"). Tests in crates/core/tests/file.rs: update file_004_header_and_versions (VERSION is 3 now); a version 2 file still opens with IDENTITY axes (see how the existing tests make a version 1 file and do the same for 2: serialise a mirror of the old struct with postcard and prepend MAGIC and the version); round trip keeps a rotated, translated axes; non-orthonormal axes are refused. Put AXES-004 in a comment above each.

Step 3. Inference (crates/core/src/inference.rs). Add `pub axes: [DVec3; 3]` to Probe, and give Engine::arrow a third parameter `axes: &[DVec3; 3]`. Replace DVec3::AXES and the DVec3::X/Y/Z of the three Arrow lines (about lines 515, 517, 531, 591-593, 604) with them. Leave line 487 (the horizontal-plane perpendicular uses the ground, DVec3::Z) alone. Probe literals in tests (crates/core/tests/inference.rs, tests/model.rs) and in ui.rs fn probe (about line 226) get `axes: DVec3::AXES` or the model's axes columns: `let m = model.axes.matrix3; [m.x_axis, m.y_axis, m.z_axis]`. Add tests in crates/core/tests/inference.rs: with axes rotated 45 degrees about Z, the cursor near the rotated red line snaps On Red Axis; an arrow-key lock follows the rotated direction.

Step 4. App ui.rs: the Rotate arrow arm (about line 1420) and the arrow arm call (about line 1429) use the model's axes; draw_protractor's colour test (about line 1932) compares n with the model's axes. Render (crates/app/src/render.rs): axis_vertices() takes the frame's axes (`DAffine3`) and returns the six lines transformed: origin = axes.translation, ends = origin ± AXIS_LENGTH * column. The buffer is created once; find how the other buffers that change are written each frame in render.rs (look for write_buffer or per-frame vertex_buffer calls) and re-upload it each frame, or only when the axes changed. Add `axes: DAffine3` to the frame struct beside show_axes (set at both places in main.rs: about lines 131 and 201) and fix the render.rs test axes_run_both_ways_in_red_green_blue (pass IDENTITY; add one with a translated frame).

Step 5. The tool: add Tool::Axes to the enum; in TOOLBAR change the axes entry's action from None to Some(Action::Tool(Tool::Axes)); hint() gets three strings from AXES-001. New file crates/app/src/axes.rs with `pub struct AxesTool { clicks: Vec<DVec3> }` and `pub fn click(&mut self, p: DVec3, current: &DAffine3) -> Result<Option<DAffine3>, &'static str>` (Ok(Some(frame)) on the third valid click; Ok(None) for a valid first or second; Err(message) for a refused one), plus `fn preview(&self, cursor: DVec3) -> Vec<[DVec3; 2]>` (origin to cursor after click 1, origin to cursor after click 2 as well as the red segment) drawn the way the Line tool's rubber band is (read crates/app/src/line.rs and how ui.rs draws it). Wire it like PushPullTool: a field on App, a click arm where the other tools' clicks are handled (grep `Tool::PushPull` in ui.rs and mirror each site that applies to a click tool), cancel on Esc. On the third click: self.model.axes = frame; self.edits += 1; no steps.commit. Tests in the ui tests module: a click sequence on the Top view with the Line tool's helpers sets model.axes (origin, columns), a second import-free case where the second click is on the origin is refused with a message and leaves the model alone, and Esc after one click cancels.

Step 6. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check. Run the app, place axes with three clicks and confirm the drawn axes moved and that a Line tool drag snaps to the new red axis; say in the summary whether you did. flow:review, one commit "feat: Axes tool places drawing axes", trailers Task: TASK-25, Req: AXES-001..AXES-004. Tick the ACs, final summary, push to origin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: feat (label set). Spec required (new docs/specs file, see the plan). No ADR. Risk: ambiguity medium (axes semantics fixed in the plan), impact radius high (Model, file format version 3, inference, render, app), reversibility hard (a file format version once released), UI impact new (a tool). Riskiest of the small tickets; stop and ask if a step grows.

Acceptance criteria changed from the original: 'undoably' dropped (undo snapshots hold definitions only, like tags and scenes) and 'Measurements box follows' replaced by what actually uses the axes.

Implemented per the plan's decisions, with these departures:
- Format version 4, not 3: TASK-22 (guides) took version 3. Acceptance criterion 3 is reworded to match.
- The engine gets the axes as Engine::axes, set each frame beside Engine::guides, instead of a Probe field and an extra Engine::arrow parameter: one place to set, no test churn.
- The drawn axes are placed by the shader from uniforms instead of re-uploading vertices. The shader dashes the negative half by summing the vertex coordinates, which the planned transformed vertices would have broken for turned axes.
- Arrow keys lock directions while placing the axes (INF-011).
Review found that a third click far out and close to the red line gave axes a saved file would refuse to open; the frame is now built from cross products and tested through encode and decode.
Also corrects SRCH-002, which TASK-22 should have extended with Delete Guides.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Axes tool (toolbar, Tools menu, search): click the origin, a point on the red axis and a point towards the green axis; the drawn axes move, and inference lines, arrow locks and the protractor follow. The ground plane, standard views, drawing planes, rectangle sides and Scale grips stay with X, Y and Z. Saved in format version 4; versions 1 to 3 still open. Not an undo step, as planned. Specs AXES-001..004. Full test suite, clippy and devkit check pass; independent review had no blockers and its should-fix findings were fixed. Tried in the real renderer through a scripted run (axes_screenshot, writes target/axes.png): axes lie along a turned rectangle and the Line tool snaps On Red Axis. Not tried by hand with a mouse in the running app. Pre-existing: ADR 0005 mentions "version 2 today"; left alone as an ADR.
<!-- SECTION:FINAL_SUMMARY:END -->
