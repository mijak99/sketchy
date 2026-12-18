# 0006. File dialogs with rfd, local time with chrono
Status: Proposed
Date: 2026-12-18
Specs: FILE-001, FILE-007, FILE-009

## Context

Open and Save As need the system's file dialogs on Windows, macOS and Linux, as SketchUp users expect ([ADR 0003](0003-sketchup-interaction-conventions.md)), and egui has none. The status bar shows the local time of the last save, and the recovery prompt the time a recovery copy was written; Rust's standard library cannot tell the local time zone.

## Decision

- The app shell shows Open and Save As with the `rfd` crate's blocking `FileDialog` (MIT): the Win32 common dialogs on Windows, NSOpenPanel on macOS, the XDG desktop portal on Linux.
- Local times are formatted with the `chrono` crate (MIT or Apache-2.0) with only its `clock` feature.

## Alternatives

- **A file browser drawn in egui**: no dependency, but not the dialog users know, without the system's places, recent folders or network locations.
- **Showing times in UTC, or as minutes ago**: no dependency, but not the time the user reads on their clock.
- **The `time` crate for local time**: refuses the local offset on Linux once a program runs more than one thread, which sketchy does.

## Consequences

- Two dependencies in `sketchy-app` only; `sketchy-core` stays free of them.
- The dialogs block the event loop while open, as native modal dialogs do; tests answer them in code instead.
