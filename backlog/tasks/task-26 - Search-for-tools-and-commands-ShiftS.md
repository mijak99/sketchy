---
id: TASK-26
title: Search for tools and commands (Shift+S)
status: Review
assignee: []
created_date: '2026-12-19T21:49:00Z'
updated_date: '2026-12-20T11:15:00Z'
labels:
  - feat
dependencies:
  - TASK-7
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Search (Shift+S): type a tool or command name, Enter runs it. Split out of TASK-15.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Shift+S opens a search box listing matching tools and commands as the user types
- [x] #2 Enter runs the chosen item; Esc closes the box
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Goal: Shift+S opens a small search box; typing a tool or command name lists matches; Enter runs the first or the highlighted one (docs/design/modeler-ux.md, Commands table). All code is in crates/app/src/ui.rs; no core change, no ADR, no new dependency.

Decisions already made (do not reopen):
- What can be found: every TOOLBAR entry whose action is Some (its name is the entry's second field) plus these commands, in this order: New, Open..., Save, Save As..., Import..., Undo, Redo, Select All, Select None, Delete. Not Exit. Tools not built yet (action None) are not listed.
- Matching: case-insensitive; the query must appear in the name; names starting with the query come first, then the rest in list order; at most 8 rows; an empty query lists nothing; no match shows one disabled row "No match".
- Enter runs the highlighted row (the first until Up or Down moves it). A click on a row runs it too. Esc, running something, or Shift+S again closes the box.
- Search does nothing while a question dialog (self.ask) is showing.

Step 1. Docs: new docs/specs/search.md (style of docs/specs/shape-tools.md, capability "Search", code SRCH, Status: approved):
 SRCH-001 Opening and closing: Shift+S opens the box with the cursor in it and empty; Esc closes it and changes nothing.
 SRCH-002 Matching: as the decisions say. Scenario: typing "pu" lists Push/Pull first.
 SRCH-003 Running: Up and Down move the highlight, Enter or a click runs the row and closes the box; the command then does what its menu item or shortcut does, as one undo step where that one is.
 SRCH-004 Keys stay in the box: while it is open, letters, digits and arrows do not start tools, lock inferences or start typed values.
 In docs/design/modeler-ux.md nothing changes (the row for Shift+S already exists).

Step 2. Code in crates/app/src/ui.rs (read fn shortcuts, fn tool_item, fn file_dialog and enum Action first):
 a) Add `enum Command { Run(Action), New, Open, Save, SaveAs, Import, Undo, Redo, SelectAll, SelectNone, Delete }`, a `fn commands() -> Vec<(&'static str, Command)>` that chains the TOOLBAR entries (flat_map over TOOLBAR, keep those with Some(action), map to (name, Command::Run(action))) with the fixed commands, and `fn run_command(&mut self, c: Command)` calling the methods the menus call: self.run(a), self.request(Then::New), self.open(), self.save(), self.save_as(), self.import(), self.undo(false), self.undo(true), self.select_all(), self.selection.clear(), self.erase_selection(). Copy the exact calls from file_menu and edit_menu.
 b) A pure function `fn matches(query: &str) -> Vec<(&'static str, Command)>` implementing the matching rule (put it next to commands()). It is what the unit test checks.
 c) A field `search: Option<Search>` on App (set to None where the other fields are initialised, around line 319), with `struct Search { query: String, selected: usize }` deriving Default.
 d) Opening: in fn shortcuts, add before the arm `_ if m.ctrl || m.command || m.alt => {}`:
    Key::S if m.shift && !m.command && !m.alt && !repeat => { self.search = Some(Search::default()); ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_)))); }
    The retain matters: the same key press also delivers a Text("S") event, which the new text box would otherwise swallow as its first letter. (shortcuts already returns early when egui wants keyboard input, so an open box needs no other guard.) Opening while self.search is Some closes it instead.
 e) Drawing: a method `fn search_box(&mut self, ctx: &egui::Context)`, called where file_dialog(ctx) is called. If self.search is None or self.ask is Some, return. Use egui::Window::new("search").title_bar(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 48.0]); inside: a TextEdit::singleline(&mut s.query).hint_text("Search tools and commands").desired_width(280.0); call request_focus() on its response in the frame the box was opened (add a bool field `fresh` to Search); Up/Down read ctx.input(|i| i.key_pressed(Key::ArrowUp / ArrowDown)) and move s.selected within the rows; then one ui.selectable_label(selected, name) per row of matches(&s.query), with the key text from the TOOLBAR shortcut when it has one (see how tool_item shows it). Enter (ctx.input key_pressed Key::Enter) or a clicked row picks a row; Esc (key_pressed Key::Escape) closes. Reset s.selected to 0 when the query changed. After the closure: if a command was picked, set self.search = None then self.run_command(c). Clone what you need out of self.search before calling &mut self methods (borrow checker).
 f) No toolbar or menu change.

Step 3. Tests in the tests module of ui.rs, next to the other Harness tests (read Harness::key and Harness::frame first; to type, use h.frame(vec![Event::Text("pu".into())]) after one empty frame so the box has focus):
 - SRCH-002: matches("pu") starts with Push/Pull; matches("PUSH") equals it (case); matches("") is empty; matches("zzz") is empty; Exit is never matched; a tool with action None (e.g. "Follow Me" until TASK-21 lands, else pick another None one, else skip) is not matched.
 - SRCH-001/003: h.key(Key::S, Modifiers::SHIFT); h.frame(vec![]); h.frame(vec![Event::Text("push".into())]); h.key(Key::Enter, Modifiers::NONE); assert h.app.tool == Tool::PushPull and h.app.search.is_none(). The query must be exactly "push", not "Spush".
 - SRCH-001: Esc closes with the tool unchanged.
 - SRCH-003: type "undo" after drawing one edge: Enter undoes it.
 - SRCH-004: with the box open, h.key(Key::L, NONE) leaves the tool as it was.
 Put each requirement ID in a comment above its test as the other tests do.

Step 4. Verify and finish: cargo build; cargo test; cargo clippy --all-targets -- -D warnings; devkit check. Run the app once (cargo run), press Shift+S, type "rect", Enter, and confirm the Rectangle tool is active; say in the summary whether you did. Then flow:review, one commit "feat(app): search tools and commands with Shift+S", trailers Task: TASK-26, Req: SRCH-001..SRCH-004. Tick the ACs, write the final summary, push to origin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Triage: feat (label set). Spec required (new docs/specs file, see the plan). No ADR. Risk: ambiguity low, impact radius low (app shell only), reversibility easy, UI impact new (a search box; no new screen layout beyond it).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Shift+S opens a search box listing matching tools and commands; Enter or a click runs the row; Esc or Shift+S closes it; keys stay in the box while it is open (SRCH-001..004, docs/specs/search.md). Decisions: the box is an egui window anchored top-centre; matching is case-insensitive containment with prefix-first ordering, at most 8 rows; the list is the TOOLBAR entries with an action plus the fixed commands. Review: no blockers; one should-fix and three nits applied (the shortcuts guard for an open box, repeat:false on the close key). Verified: cargo test green, clippy clean, devkit check clean. Ran the app: Shift+S opened the box, typing rect listed Rectangle with its R shortcut, Enter activated it.
<!-- SECTION:FINAL_SUMMARY:END -->
