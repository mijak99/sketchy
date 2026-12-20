# 0010. DXF read with the dxf crate
Status: Proposed
Date: 2026-12-20
Specs: DXF-001, DXF-009

## Context

sketchy imports meshar's drawings as DXF ([meshar-interop.md](../design/meshar-interop.md), DXF import). A DXF is a stream of group codes; reading LINE, LWPOLYLINE, ARC, CIRCLE, the layer table and the header's units means handling code pairs, entity subclasses and R12 to R2013 version differences. [ADR 0001](0001-rust-wgpu-egui-native-app.md) already names the **dxf** crate for this. Nothing in the workspace reads DXF yet.

## Decision

`sketchy-core` depends on the `dxf` crate 0.6 (MIT) with default features: it parses the file into a `Drawing` of entities, layers and header variables, and the importer reads entity fields, the layer table and `default_drawing_units` from it.

## Alternatives

- **A hand-written group-code reader**: no dependency, but a few hundred lines for code pairs, version differences and the entity subclasses the crate already parses and tests.
- **dxf-tools-rs**: reads DXF, but exposes a DOM rather than typed entities, leaving the same mapping work here.

## Consequences

- One new dependency in `sketchy-core`, with `num-traits`, `xmltree` and a few small crates below it.
- The crate's layer entries expose layer-on and plotted but not the frozen flag, so a frozen layer is imported as visible until a ticket needs the flag.
- Export in a later ticket (DXF export of section cuts, TASK-14) can write with the same crate.