# 0011. DXF export written by hand
Status: Proposed
Date: 2026-12-23
Specs: DXFX-002, DXFX-003

## Context

A section cut exports as DXF R2010 for CAD programs and meshar ([dxf-export.md](../specs/dxf-export.md)). [ADR 0010](0010-dxf-crate.md) expected the `dxf` crate, which reads the imports, to write it too. From R2000 on, a DXF file is expected to hold a BLOCKS section with the model and paper space, a root dictionary, and a handle and an owner for every table and entity. The crate's 0.6 writer leaves these out: its R2010 files have no BLOCKS section, an empty OBJECTS section, tables without handles and entities without owners, and adding the blocks through its interface repeats block records and handles. Lenient readers open such a file; strict ones may refuse or repair it.

## Decision

`sketchy_core::dxf_export` writes the file's text itself: a fixed skeleton of header, tables, blocks and dictionaries, and one LINE per line. The `dxf` crate stays the reader, and the tests read exports back with it.

## Alternatives

- **The `dxf` crate's writer**: no code of our own, but incomplete R2010 files.
- **The `dxf` crate writing R12**: R12 needs neither handles, owners nor dictionaries, but it has no `$INSUNITS`, so the file could not say it is in metres.
- **Patching the crate**: the right place for the fix, but a fork to carry until a release has it.

## Consequences

- About a hundred lines of group codes to keep, covering LINE only; other entity types add their own.
- Exports are checked by a reader that shares no code with the writer.
- Once the crate writes complete files, the skeleton can go.
