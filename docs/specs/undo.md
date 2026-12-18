---
capability: Undo
code: UNDO
---
# Undo

Purpose: the user steps backwards and forwards through edits to the model, as in SketchUp.

## Requirements

### UNDO-001: One step per commit
Status: approved
Each tool commit (a Line segment, an Eraser click or drag, Delete, Unhide All) SHALL be one undo step. A typed value that amends the last commit SHALL change that step rather than add one.

### UNDO-002: Undo and Redo
Status: approved
Ctrl+Z and Edit > Undo SHALL restore the model exactly as it was before the last step; Ctrl+Y and Edit > Redo SHALL restore it exactly as it was after the step last undone. A new step SHALL discard the steps that could be redone. On macOS the keys are Command+Z and Shift+Command+Z.

#### Scenario: Undo and redo an erase
- GIVEN a rectangle face whose bottom edge was erased
- WHEN the user presses Ctrl+Z
- THEN the mesh equals the mesh before the erase, vertex for vertex, edge for edge and face for face
- AND Ctrl+Y gives the mesh after the erase again

### UNDO-003: Naming the step
Status: approved
The Edit menu SHALL name the step that Undo and Redo would apply, such as "Undo Line", and SHALL disable either when there is no step to apply.

### UNDO-004: Depth
Status: approved
At least the last 100 steps SHALL be undoable.

### UNDO-005: Undo cancels the operation in progress
Status: approved
Undo and Redo SHALL end the active tool's operation in progress, as Esc does.
