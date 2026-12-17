---
id: TASK-2
title: App shell and viewport navigation
status: In Progress
assignee: []
created_date: '2026-12-17T22:35:00Z'
updated_date: '2026-12-17T22:43:00Z'
labels:
  - feat
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Cargo workspace; winit + wgpu + egui window with menu bar, toolbar column, tray and status bar per modeler-ux.md; viewport with axes, ground plane and horizon; Orbit/Pan/Zoom (mouse + O/H/Z), Zoom Extents, standard views, perspective/parallel.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Window opens on Windows with the layout of modeler-ux.md
- [ ] #2 Middle-drag orbits, Shift+middle pans, scroll zooms to cursor, double middle click recentres
- [ ] #3 O, H, Z, Shift+Z and Camera menu views work
- [ ] #4 cargo test and clippy pass
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 devkit check passes
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Workspace crates/core (camera maths, headless tests) + crates/app (winit/egui-winit/egui-wgpu shell, wgpu background+axes renderer, egui panels, navigation input). --screenshot renders the same frame offscreen to PNG. Spec docs/specs/viewport-navigation.md NAV-001..014; architecture.md gains Code layout; modeler-ux.md notes toolbar button codes.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spec: NAV-001..NAV-014
<!-- SECTION:NOTES:END -->
