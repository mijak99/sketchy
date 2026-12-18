# sketchy

## Workflow

Use `flow:deliver` for tickets in `backlog/tasks/` (triage → spec → design → ADR → implement → review → commit). Use `flow:triage`, `flow:spec`, `flow:design`, `flow:adr` and `flow:review` for single steps. This repo has a `devkit.toml`, so run `devkit`, never `backlog`.

## Branching

Commit straight to `main`, one commit per ticket. Push to `origin` (https://github.com/mijak99/sketchy.git).

<!-- devkit:begin -->
## devkit

This repository keeps tickets, specs and ADRs with devkit. Run `devkit instructions` for how to use it before running devkit or writing commit messages.
<!-- devkit:end -->
