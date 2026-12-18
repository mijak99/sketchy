# 0005. Native documents serialized with serde and postcard
Status: Proposed
Date: 2026-12-18
Specs: FILE-004, FILE-005, SCN-009

## Context

sketchy saves the document in its own binary file ([architecture.md](../design/architecture.md), Data & state). The file must hold the model exactly, f64 coordinates bit for bit, read and write fast for models of a few hundred thousand edges, and say which format version wrote it so that a newer file is refused rather than misread. The model's types already live in `sketchy-core`; nothing in the workspace serializes yet.

## Decision

A document file is the 8 bytes `SKETCHY\0`, the format version as a little-endian u32 (2 today), then the `Model` serialized with serde's derives and the `postcard` codec (1.x, MIT or Apache-2.0, built with `use-std` and no default features). glam's `serde` feature serializes its vectors and transforms. `sketchy_core::file` writes and reads it and checks every index in a file read before the model is used.

Any change to a serialized type changes the format: it bumps the version, and the reader keeps reading the older versions it knew.

## Alternatives

- **Hand-written binary writer and reader**: no dependency at all, but a few hundred lines to keep in step with every model type by hand.
- **bincode**: similar size, but its 3.x line ended development; postcard's wire format is specified and stable across 1.x.
- **A text format (JSON, RON)**: readable, but larger and slower, and f64 round trips depend on the formatter.

## Consequences

- New dependencies in `sketchy-core`: `serde` with derives, `postcard` (with `cobs`), and glam's `serde` feature.
- The layout follows the Rust types' field order, so a field added, removed or reordered needs a format version bump; the version check makes a missed bump visible as a refused file rather than a corrupt model.
- The file holds the model and the camera it was saved with; the edit context is not saved. An older version is read through private mirrors of its types, converted to the current model. The model's change counters, which tell indexes and GPU buffers to rebuild, are saved with it, so a document reads back equal to the one written.
