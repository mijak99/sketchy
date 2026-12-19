---
id: TASK-22
title: Tape Measure and Protractor with guides
status: To Do
assignee: []
created_date: '2026-12-19T21:49:00Z'
updated_date: '2026-12-19T21:49:00Z'
labels:
  - feat
dependencies:
  - TASK-7
  - TASK-8
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Tape Measure (T) and Protractor: measure distances and angles and make guide lines and guide points (Ctrl toggles making a guide; arrows lock direction or rotation plane). After measuring, a typed length resizes the model, or the group being edited. Guides take part in inference and are saved in the document. Split out of TASK-15.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Tape Measure measures a distance and, with Ctrl, makes guide lines and guide points; guides snap and infer
- [ ] #2 A typed length after measuring resizes the model or the open group
- [ ] #3 Protractor measures an angle and makes angled guides; typed Angle; arrows lock the rotation plane
- [ ] #4 Guides persist in the native file format
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->
