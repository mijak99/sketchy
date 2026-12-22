---
id: TASK-30
title: Protractor with angled guide lines
status: Review
assignee: []
created_date: '2026-12-20T13:01:00Z'
updated_date: '2026-12-22T23:59:00Z'
labels:
  - feat
dependencies:
  - TASK-29
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Protractor: measure an angle and make angled guide lines. Click the vertex, click the zero-degree direction, click or type the angle; arrows lock the rotation plane; a Ctrl tap toggles making a guide. Split out of TASK-22; needs its guides and the Tape Measure (TASK-29).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Protractor: click the vertex, click the zero-degree direction, click or type the angle: an angled guide line through the vertex, one undo step
- [x] #2 Arrows lock the rotation plane (again frees it); a Ctrl tap toggles making a guide, leaving only the measured angle in the Measurements box
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: the Protractor, on top of the guides of TASK-22 and the Tape Measure of TASK-29 (read their plans and docs/specs/guides.md first; GUIDE-001..009 already exist). Behaviour follows SketchUp's help (help.sketchup.com/en/using-guides, read 2026-12-20). Do the steps in order and run the check at the end of each before starting the next. Do not commit until step 6 (one commit per ticket).

Mirror these, read them first: Rotate (RotateTool in crates/app/src/transform.rs, rotate_input and draw_protractor in ui.rs, the arrow-key arm for Rotate in fn shortcuts); the Tape Measure from TASK-29 (crates/app/src/guides.rs, tape_input, App::place, the Tool::TapeMeasure arms in fn taps, busy, cancel, escape, run, reference, hint, takes_values, measurement and apply_typed).

Decisions already made (do not reopen):
D1 Protractor (no shortcut key; toolbar button and Tools menu). Click 1 sets the centre and the plane (normal: the arrow-locked axis, else the face under the cursor, else Z, turned to face the camera, exactly as rotate_input does). Click 2 sets the zero-degree direction (a point on that plane, at least TOLERANCE from the centre). Moving sets the angle (signed, counter-clockwise on screen positive, as RotateTool::hover). Click 3 or a typed angle (degrees or a slope such as 3:12, parse_angle) makes a guide line through the centre in the direction of the zero direction turned by the angle about the normal, undo step "Guide Line" (App::place from TASK-29). A Ctrl tap toggles measure-only (the field measure_only on the tool, default false): the third click then makes nothing and the angle stays in the Measurements box (label Angle). Arrows lock the plane exactly as Rotate (Right = X, Left = Y, Up = Z, again frees). Not built: SketchUp's Alt (free the protractor from its plane while keeping the angle) and 15-degree snapping.

Step 1. Docs.
 a) Append to docs/specs/guides.md (Status: approved): GUIDE-010 Protractor (D1; scenario: centre (200, 200, 0), zero direction along X, typed 45: a guide line through the centre along (1, 1, 0)).
 b) docs/design/modeler-ux.md: the Protractor row stays as it is; add to the sentence about what is not built (after the Tools table paragraph) that Alt on the Protractor is not built.
 Check: devkit check (a warning for GUIDE-010 having no test is expected until step 5).

Step 2. Core: one pure function in crates/core/src/guide.rs.
   pub fn angle_line(centre: DVec3, normal: DVec3, zero: DVec3, angle: f64) -> GuideItem  // Line { origin: centre, dir: DQuat::from_axis_angle(normal, angle) * zero.normalize() }
 Test in crates/core/tests/guides.rs: GUIDE-010 angle_line(ZERO, Z, X, 90 degrees) has dir within 1e-9 of Y; with angle 45 degrees and normal -Z the dir is within 1e-9 of (1, -1, 0)/sqrt 2.
 Check: cargo test -p sketchy-core.

Step 3. App: in crates/app/src/transform.rs make parse_angle and sign pub(crate); in crates/app/src/guides.rs add
   #[derive(Default)] pub struct ProtractorTool { pub locked: Option<DVec3>, pub measure_only: bool, centre: Option<(DVec3, DVec3)>, start: Option<DVec3>, angle: f64 }
 with plane(&self) -> Option<(DVec3, DVec3)>; start_point(&self) -> Option<DVec3>; hover(&mut self, p) (as RotateTool::hover); click(&mut self, p: DVec3, normal: DVec3) -> Option<GuideItem> (click 1 sets centre and normal; click 2 sets start when p is at least TOLERANCE from the centre; click 3 finishes: Some(angle_line(...)) unless measure_only; every finish clears centre and start but keeps the angle for shown); typed(&mut self, text: &str) -> Option<GuideItem> (only after the start; angle = parse_angle(text)? * sign(self.angle); Some unless measure_only); shown(&self) -> f64 (degrees); escape; forget; hint(&self) -> &'static str.
 Hints (cfg!(target_os = "macos") with Option for Ctrl in the first): idle "Click the vertex of the angle. Ctrl = toggle guide, Arrows = Lock plane."; after the centre "Click to set the zero-degree direction."; after the start "Click the angle or enter a value.".
 Unit test in guides.rs: GUIDE-010 three clicks (centre (200, 200, 0), start (700, 200, 0), then hover to (700, 700, 0) and click) make a Line through the centre with dir within 1e-9 of Y; typed "45" after the second click makes dir (1, 1, 0)/sqrt 2; with measure_only the third click returns None.
 Check: cargo test -p sketchy-app.

Step 4. App: wiring in crates/app/src/ui.rs, as the Tape Measure and Rotate are wired:
 - enum Tool: Protractor. TOOLBAR entry gets Some(Action::Tool(Tool::Protractor)). fn hint(tool) and App::hint. takes_values. App field protractor: ProtractorTool. busy(): self.protractor.plane().is_some(). cancel() and escape(): forget / escape. run(): the tool-switch reset (self.protractor = Default::default();). reference(): Tool::Protractor => self.protractor.plane().map(|p| p.0).
 - Arrows: widen the Rotate arrow arm to Tool::Rotate | Tool::Protractor and write the lock into self.rotate.locked or self.protractor.locked by tool (let locked = if self.tool == Tool::Rotate { &mut self.rotate.locked } else { &mut self.protractor.locked };).
 - fn taps: Tool::Protractor => self.protractor.measure_only = !self.protractor.measure_only.
 - measurement(): Protractor => ("Angle", typed else format!("{:.1}", self.protractor.shown())).
 - fn apply_typed: a branch: Some(g) => self.place(g); typed_bad = result.is_none(); clear typed on success.
 - fn protractor_input, called from the match at the end of fn viewport: copy rotate_input's plane choice (n from self.protractor.locked, face_under, Z; turned to face the camera), self.onto_plane when the centre is placed, hover, click on primary_pressed (Some(g) => self.place(g)), draw_protractor with the start point, then draw_inference; store self.inference like the other inputs.
 Check: cargo build.

Step 5. Tests in the ui.rs tests module (read Harness, ground_rect, tap_copy, the xform_009 test and the Tape Measure tests first; requirement ID in a comment above each test; set the top view with h.app.camera.set_view(StandardView::Top)).
 - GUIDE-010: h.app.run(Action::Tool(Tool::Protractor)), measurement() label "Angle"; click_at (200, 200, 0), click_at (700, 200, 0), type 45, Enter: one Line through (200, 200, 0) with dir within 1e-3 of (1, 1, 0)/sqrt 2, step "Guide Line", undo removes it. With three clicks (centre, start, then a click at (200, 700, 0)) the dir is within 1e-2 of Y. With a Ctrl tap first (measure only) the third click makes no guide and the box still shows the angle. Key::ArrowUp sets the protractor's locked to Some(Z), again None.
 - The existing srch_ tests and layout_follows_modeler_ux must still pass unchanged.
 Check: cargo test.

Step 6. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check (no errors; GUIDE-010 has a test naming it). Run the app (cargo run): pick the Protractor from the toolbar, click a vertex, click along an edge, click at an angle: a dashed guide line appears at that angle; type an angle instead of the third click; Ctrl tap then three clicks makes no guide. Say in the final summary whether you did. flow:review, one commit "feat: Protractor", trailers Task: TASK-30, Req: GUIDE-010. Tick the ACs, write the final summary, push to origin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: feat (label set). Spec required (GUIDE-010 appended to docs/specs/guides.md, modeler-ux.md sentence). No ADR. Risk: ambiguity low (decisions in the plan), impact radius small (one tool, mirrors Rotate), reversibility easy, UI impact new (a tool).

Split from TASK-22; depends on TASK-29 (guides.rs module, App::place, the Ctrl-tap arm in fn taps) and so on TASK-22. Deliberately not built (ponytail): Alt to free the protractor from its plane, 15-degree snapping.

Implemented per plan. Additions: the guide shows as a preview before it is placed; the idle hint says when a Ctrl tap has turned guides off; Rotate and the Protractor share one plane choice (App::on_protractor). Review found that rounding noise could turn a typed angle clockwise when the cursor had only drifted along the zero direction; fixed in the shared sign(), so Rotate gets the fix too.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Protractor (toolbar, Tools menu, search): click the vertex, the zero-degree direction, then the angle, or type degrees or a slope: a guide line through the vertex, one undo step. Arrows lock the plane; a Ctrl tap toggles measuring only. Spec GUIDE-010. Full test suite, clippy and devkit check pass; independent review had no blockers and both findings were fixed (one also fixes Rotate). Tried in the real renderer through a scripted run (guides_screenshot, writes target/protractor.png). Not tried by hand with a mouse in the running app.
<!-- SECTION:FINAL_SUMMARY:END -->
