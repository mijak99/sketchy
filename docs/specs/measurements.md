---
capability: Measurements box
code: MEAS
---
# Measurements box

Purpose: the user types exact values for the active tool, such as a line's length, without clicking anywhere, as in SketchUp.

## Requirements

### MEAS-001: Typing without clicking
Status: approved
While the active tool takes a value, typing a digit, `.` or `-`, or `/` in a tool that takes a copy count, SHALL start a value in the Measurements box. Once a value is started, every typed character SHALL go to it, so letters such as unit suffixes do not start tools. Backspace SHALL delete the last character, Enter SHALL apply the value to the tool, and Esc SHALL discard it along with the operation in progress.

### MEAS-002: Lengths
Status: approved
A length SHALL be a decimal number with an optional unit suffix `mm`, `cm`, `m` (in any case), `'` for feet or `"` for inches, or feet and inches such as `2'6"` or `2' 6`, optionally preceded by `-`. A number without a suffix SHALL be in the document's units, millimetres.

#### Scenario: Suffixes
- WHEN the user types `2.4m`, `240cm`, `2400` or `2400mm`
- THEN the length is 2400 mm

### MEAS-003: Malformed values
Status: approved
A value that is not well formed, or that the tool cannot use, SHALL change nothing and SHALL show in red until the user types again, which starts a new value.

### MEAS-004: Showing lengths
Status: approved
The Measurements box SHALL show lengths in millimetres rounded to whole millimetres, with `~` before a value that was rounded.
