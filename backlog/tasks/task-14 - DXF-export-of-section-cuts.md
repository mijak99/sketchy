---
id: TASK-14
title: DXF export of section cuts
status: Review
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-23T00:17:00Z'
labels:
  - feat
dependencies:
  - TASK-11
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Export a section plane's cut as DXF R2010 in metres with CUT and VISIBLE layers per meshar-interop.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Output opens with meshar's layer conventions
- [x] #2 $INSUNITS is metres
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The ticket had no plan and the user was away, so docs/specs/dxf-export.md and ADR 0011 were written with the change and are for the user to confirm. Decisions beyond meshar-interop.md's original text:
- Everything the plane cuts goes on CUT, whatever its tag; tagged edges beyond the cut go on their tag's layer instead of VISIBLE, the innermost tag winning.
- Edges behind faces are drawn (no hidden-line removal); hidden and softened edges are left out.
- Coordinates are from the model's origin; up is Z, or Y for a plane within a degree of level.
- Separate LINEs, joined where they continue each other; curves as segments.
- The command is only in the section plane's context menu.
First review: the dxf crate writes incomplete R2010 files (no BLOCKS section, empty OBJECTS, no owners), which strict programs may refuse, so the file is written by hand (ADR 0011). The other findings, an almost level plane giving a turned plan, no extents or opening view, and missing tests, are fixed. Re-review: no blockers; its four findings are fixed (^ in tag names, view test, layer count, tolerance test).
Checked by reading exports back with the dxf crate, and an export made before the re-review fixes opened in FreeCAD 1.0 with every line, the layers and the metre scale right. FreeCAD's console drops the first object of the first file it imports in a session; the same file read second is complete.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Right-click a section plane, Export Section as DXF: saves a flat DXF R2010 in metres ($INSUNITS 6) seen along the plane's arrows, with layers CUT, VISIBLE and one per visible tag. Specs DXFX-001..005, ADR 0011 (Proposed). Full test suite, clippy and devkit check pass; reviewed twice, no open findings. Not tested: AutoCAD or another strict CAD program, meshar, and the menu item and save dialog by hand. Please open one export in your CAD program before setting Done, and confirm the decisions listed in the notes.
<!-- SECTION:FINAL_SUMMARY:END -->
