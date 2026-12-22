---
id: TASK-29
title: Tape Measure with guide lines, guide points and resize
status: Review
assignee: []
created_date: '2026-12-20T13:01:00Z'
updated_date: '2026-12-22T23:56:00Z'
labels:
  - feat
dependencies:
  - TASK-22
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Tape Measure (T): three modes cycled by a Ctrl tap: Guide Line (default; a guide parallel to an edge or guide, or through two points), Guide Point and Measure. Arrows lock direction. In Measure mode, a typed length after measuring resizes the model, or the group being edited. Split out of TASK-22; needs its guides.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tape Measure (T) has three modes cycled by a Ctrl tap: Guide Line (default), Guide Point and Measure; arrows lock direction
- [x] #2 Guide Line mode: click a start point (on an edge or guide for a parallel guide), move away, click or type a distance: a guide line; Guide Point mode: one click makes a guide point; each is one undo step
- [x] #3 Measure mode: two clicks show the distance; a typed length after measuring resizes the model, or the open group, as one undo step named Resize
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: the Tape Measure (T), on top of the guides of TASK-22 (read its plan and spec docs/specs/guides.md first; GUIDE-001..005 already exist). Behaviour follows SketchUp's help (help.sketchup.com/en/using-guides and /en/measuring-distance, read 2026-12-20). Do the steps in order and run the check at the end of each before starting the next. Do not commit until step 6 (one commit per ticket).

Mirror these, read them first: Offset (TASK-20: crates/app/src/offset.rs, ui.rs offset_input, apply_typed, hint, takes_values, measurement, busy, cancel, escape, run, and the offs_ tests); the Line tool's arrow arm in fn shortcuts and App::line_moved / App::reference in ui.rs; fn taps and ui::Tap; Inference::along and Engine::guides, App::guides and App::draw_guide from TASK-22.

Decisions already made (do not reopen):
D1 Modes (SketchUp: Ctrl cycles three modes). Guide Line (the default), Guide Point, Measure. A tap of Ctrl (Option on macOS) cycles Guide Line, Guide Point, Measure, Guide Line, and drops any start point. Use the existing copy tap in fn taps (ui::Tap, self.copy_tap), add a Tool::TapeMeasure arm. Switching tool resets the mode to Guide Line.
D2 Guide Point mode: one click makes a guide point at the inferred point; one undo step "Guide Point".
D3 Guide Line mode: click 1 picks the start A (the inferred point) and, when that inference lay on an edge or a guide line, remembers that line's direction d (Inference::along from TASK-22). The end point B follows the cursor: with d, B = A + the part of (cursor - A) perpendicular to d; without d, B = the cursor. Click 2 (or a typed length L > 0) places a guide line: with d, through B, direction d; without d, through A and B (origin B, direction (B - A) normalized). The distance shown in the Measurements box (label Length) is |B - A|. A typed L moves B to A + (B - A).normalized() * L, so with d it is the offset from the line, in the direction the cursor was. Refused with the status-bar message "Click away from the start point." when |B - A| is within TOLERANCE, nothing changes. One undo step "Guide Line". After it the tool returns to its start state. No amend after the step is made (ponytail: retyping a finished guide is not built).
D4 Measure mode: click 1 picks the start, click 2 the end; the distance |end - start| is kept and shown (Length) until the next click or Esc. A distance within TOLERANCE is refused with "Nothing to measure." A typed length L > TOLERANCE after measuring resizes by factor L / measured: every thing in the edit context (its mesh, the instances it holds, its section planes and guides) is scaled uniformly about the origin of the context's own coordinates: the model's origin at the top level, the open group's or component's own origin inside one. Do it with Definition::mapped(&DAffine3::from_scale(DVec3::splat(k))) on the context's definition, inside App::command, one undo step "Resize". No confirmation dialog (SketchUp asks; the step is undoable). A typed value before anything is measured is refused (red). Not built: hover-to-measure.
D5 UI. Tool::TapeMeasure: key T, the toolbar entry gets Some(Action::Tool(Tool::TapeMeasure)) (the Tools menu and search pick it up by themselves). Arrows lock axes from the start through the engine as in Move. Typed values are lengths (parse_length). Measurements label Length.

Step 1. Docs.
 a) Append to docs/specs/guides.md (Status: approved): GUIDE-006 Starting the Tape Measure (T, toolbar, Tools menu, status-bar hint, the three modes and the Ctrl tap of D1, label Length, Esc cancels). GUIDE-007 Guide lines (D3; scenario: start on a 1000 mm edge along X at (300, 0, 0), type 250 with the cursor above it: a guide line through (300, 250, 0) along X). GUIDE-008 Guide points (D2). GUIDE-009 Measuring and resizing (D4; scenario: measure a 1000 mm edge, type 2m: everything is twice the size and the edge is 2000 mm).
 b) docs/design/modeler-ux.md: the Tape Measure row's Modifiers cell becomes "Ctrl cycles Guide Line, Guide Point and Measure modes; arrows lock direction"; add one sentence after the Tools table paragraph that Tape Measure's hover-to-measure and the resize confirmation are not built.
 c) docs/design/interaction.md, section "Guides": one sentence that the Tape Measure (app module guides) yields a GuideItem or a resize factor which ui.rs commits.
 Check: devkit check (a warning for requirements with no test is expected until step 5).

Step 2. Core: two pure functions in crates/core/src/guide.rs.
   pub fn offset_end(start: DVec3, along: Option<DVec3>, cursor: DVec3) -> DVec3  // D3's B
   pub fn tape_line(start: DVec3, along: Option<DVec3>, end: DVec3) -> Option<GuideItem>  // None when end is within TOLERANCE of start; Some(Line { origin: end, dir: along or (end - start).normalize() })
 Tests in crates/core/tests/guides.rs: GUIDE-007: offset_end(ZERO, Some(X), (700, 300, 50)) == (0, 300, 50); tape_line(ZERO, Some(X), (0, 300, 0)) == Line { origin (0, 300, 0), dir X }; tape_line(ZERO, None, (0, 0, 1000)) has dir Z; tape_line(p, _, p) is None. GUIDE-009: Definition::mapped with from_scale(2) is already tested by GUIDE-001; add nothing.
 Check: cargo test -p sketchy-core.

Step 3. App: new crates/app/src/guides.rs, mod guides; in main.rs.
   #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Mode { #[default] GuideLine, GuidePoint, Measure } with pub fn next(self) -> Mode.
   pub enum Outcome { Guide(GuideItem), Resize(f64) } (Resize holds the factor).
   #[derive(Default)] pub struct TapeTool { pub mode: Mode, start: Option<(DVec3, Option<DVec3>)>, end: DVec3, measured: Option<f64> } with:
     start(&self) -> Option<DVec3>; end(&self) -> DVec3; hover(&mut self, cursor: DVec3) (end = offset_end(...) in GuideLine mode, else the cursor); click(&mut self, p: DVec3, along: Option<DVec3>) -> Result<Option<Outcome>, &'static str>; typed(&mut self, text: &str) -> Result<Option<Outcome>, &'static str> (Ok(None) = value unusable, the box shows red; Err = refusal message); shown(&self) -> f64 (measured, else |end - start|, else 0); preview(&self) -> Option<GuideItem> (the guide a click would place now, GuideLine mode only, via tape_line); escape (clears start and measured); forget (same); hint(&self) -> &'static str.
   click and typed follow D2, D3, D4 exactly. Errors: "Click away from the start point." and "Nothing to measure.". Typed values come from parse_length (sketchy_core::units) and must be > TOLERANCE; typed in Guide Point mode, or before a start, is Ok(None).
   Hints (use cfg!(target_os = "macos") with Option for Ctrl in the three idle ones): GuideLine idle "Click the start point of a guide line. Ctrl = change mode."; GuideLine started "Click to place the guide line or enter a distance."; GuidePoint "Click to place a guide point. Ctrl = change mode."; Measure idle "Click the start point of the measurement. Ctrl = change mode."; Measure started "Click the end point."; Measure measured "Enter a length to resize the model, or click to measure again."
   Unit tests in guides.rs (as transform.rs has): GUIDE-006 Mode::next cycles; GUIDE-007 two clicks make a Guide(Line) and a second click on the start is refused with the message; GUIDE-009 measure then typed "2000" over a measured 1000 gives Resize(2.0), and typed before measuring is Ok(None).
 Check: cargo test -p sketchy-app (the new module's unit tests; the tool is not wired yet).

Step 4. App: wiring in crates/app/src/ui.rs. Follow Offset's wiring; run rg "Tool::Offset|offset" crates/app/src/ui.rs and add the matching Tool::TapeMeasure case at each hit that applies:
 - enum Tool: TapeMeasure. TOOLBAR entry. fn hint(tool): TapeTool::default().hint(); App::hint with the live tool. takes_values. App field tape: TapeTool. busy(): self.tape.start().is_some(). cancel() and escape(): forget / escape. run(): the tool-switch reset (add self.tape = Default::default();). reference(): Tool::TapeMeasure => self.tape.start().
 - Shortcuts: (Key::T, false) => Action::Tool(Tool::TapeMeasure) in the final match of fn shortcuts. Arrows: add Tool::TapeMeasure to the arm with Line and Move.
 - fn taps: Tool::TapeMeasure => { self.tape.mode = self.tape.mode.next(); self.tape.escape(); self.line_moved(); }.
 - measurement(): TapeMeasure => ("Length", typed else format_length(self.tape.shown())).
 - fn apply_typed: a branch like Offset's: Ok(Some(Outcome::Guide(g))) => self.place(g); Ok(Some(Outcome::Resize(k))) => self.resize(k); Err(e) => self.error = Some(e); typed_bad = !matches!(result, Ok(Some(_))); on success clear typed and call line_moved.
 - fn place(&mut self, g: GuideItem) { self.work.guides.push(g); self.commit(g.name()); self.line_moved(); } and fn resize(&mut self, k: f64) per D4: self.command("Resize", |m, d| { let version = m.defs[d].version; m.defs[d] = Definition { version, ..m.defs[d].mapped(&DAffine3::from_scale(DVec3::splat(k))) }; m.touch(d); }).
 - fn tape_input, called from the match at the end of fn viewport. Like rotate_input without a target: bail unless the pointer is in the viewport; request_repaint_after(DWELL); inf = self.infer(pos, time, false); self.tape.hover(inf.point); on primary_pressed call self.tape.click(inf.point, inf.along) and handle the result as apply_typed does (Ok(None) clears self.error), then self.line_moved(). Draw: the segment from the start to self.tape.end() in black when there is a start, the preview guide with self.draw_guide, then self.draw_inference(painter, &inf, pos); store self.inference like the other inputs (including the request_repaint when it changed).
 Check: cargo build.

Step 5. Tests in the ui.rs tests module (read Harness, ground_rect, tap_copy, grouped, has_vertex, the offs_ tests and grp_006 first). Put the requirement ID in a comment above each test. ground_rect(&mut h, &[]) draws a 1000 x 800 rectangle at the origin and sets the top view.
 - GUIDE-006: T key, toolbar entry has an action, Tools menu contains "Tape Measure", measurement() == ("Length", "0 mm"), hint idle contains "guide line"; one Ctrl tap (tap_copy) gives a hint containing "guide point"; a second gives "measurement"; a third "guide line"; Esc keeps the tool.
 - GUIDE-007: on the rectangle press T, click_at (300, 0, 0) (on the bottom edge), hover (300, 100, 0), type 250, Enter: h.app.work.guides has one Line whose origin is within 1 mm of (300, 250, 0) and whose dir is parallel to X; steps.names() == (Some("Guide Line"), None); undo removes it. Also the two-click version: click (300, 0, 0), click (300, 250, 0): same guide. Also: click twice at the same point: hint is "Click away from the start point." and no guide.
 - GUIDE-008: Ctrl tap once, click_at (300, 300, 0): one Point within 1 mm of (300, 300, 0), step "Guide Point".
 - GUIDE-009: two Ctrl taps (Measure), click_at the corners (0, 0, 0) and (1000, 0, 0), measurement().1 shows 1000, type 2m, Enter: has_vertex for (2000, 1600, 0) and (2000, 0, 0), step "Resize", undo restores the mesh. A typed value before measuring leaves the model unchanged and typed_bad true. Inside an open group (as grp_006): only that group's mesh changes.
 - The existing srch_ tests and layout_follows_modeler_ux must still pass unchanged.
 Check: cargo test.

Step 6. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check (no errors; GUIDE-006..009 each have a test naming them). Run the app (cargo run): draw a rectangle, press T, click on an edge and move away and click (a dashed guide appears), press Ctrl once and click (a guide point), draw a Line and confirm it snaps to the guide point (tooltip Guide Point) and to the guide line (On Guide); Ctrl twice, measure an edge, type a length, Enter: the model resizes; Edit > Undo undoes it. Say in the final summary whether you did. flow:review, one commit "feat: Tape Measure", trailers Task: TASK-29, Req: GUIDE-006..GUIDE-009. Tick the ACs, write the final summary, push to origin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: feat (label set). Spec required (GUIDE-006..009 appended to docs/specs/guides.md, modeler-ux.md and interaction.md edits). No ADR. Risk: ambiguity low (decisions in the plan, from SketchUp's help pages), impact radius medium (a new tool, the resize touches the whole edit context), reversibility easy (one undo step), UI impact new (a tool with three modes).

Split from TASK-22; depends on it for guides, Inference::along, Engine::guides and draw_guide. Deliberately not built (ponytail): hover-to-measure, the resize confirmation dialog, retyping a finished guide.

Implemented per plan. Changes from the plan after review:
- A start point at an edge's midpoint also gives a parallel guide (Inference::along is set for Midpoint); at an endpoint or crossing the guide runs through two points, and GUIDE-007 says so.
- A refused click or value keeps the start point and an arrow-key lock.
- Esc clears a measured distance before it closes an open group.
Not fixed: a typed length of about 200 digits overflows the resize; Undo takes it back.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Tape Measure (T, toolbar, Tools menu, search) with three modes cycled by a Ctrl tap: Guide Line (parallel to an edge or guide, or through two points; click or typed distance), Guide Point, and Measure (a typed length afterwards resizes the model or the open group, one undo step Resize). Arrows lock directions. Specs GUIDE-006..009. Full test suite, clippy and devkit check pass; independent review had no blockers and its should-fix findings were fixed. Tried in the real renderer through a scripted run (the ignored test guides_screenshot, writes target/guides.png): parallel guide, guide point and preview look right. Not tried by hand with a mouse in the running app.
<!-- SECTION:FINAL_SUMMARY:END -->
