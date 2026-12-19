---
id: TASK-27
title: Ctrl tap does not toggle copy on real keyboards
status: Done
assignee: []
created_date: '2026-12-19T22:12:00Z'
updated_date: '2026-12-19T22:12:00Z'
labels:
  - fix
dependencies:
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Pressing and releasing Ctrl in Move, Rotate or Push/Pull showed no + and made no copy in the real app (XFORM-006, XFORM-003).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A Ctrl tap toggles copy when egui reports Ctrl itself as a key event
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Cause: egui 0.38 sends Key::ControlLeft/AltLeft etc. as key events; Tap treated that as another key pressed and cancelled the tap. The harness never sent those events, so tests passed. Fix: ui.rs taps() ignores modifier keys (is_modifier); tap_copy test helper now sends them like egui-winit.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
taps() ignores key events of the modifier keys, so a lone Ctrl (Option on macOS) tap toggles copy and a lone Alt tap toggles auto-fold on real keyboards. tap_copy in the tests sends the modifier key events; xform_006 and xform_007 fail without the fix.
<!-- SECTION:FINAL_SUMMARY:END -->
