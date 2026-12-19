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
- [ ] #1 A Ctrl tap toggles copy when egui reports Ctrl itself as a key event
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
