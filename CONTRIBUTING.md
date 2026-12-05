# Contributing to esp32-dl1416

Thank you for your help. This file describes the setup of the repository. It also describes
what a change needs before a merge.

## Setup

1. Install Rust with [rustup](https://rustup.rs/). `rust-toolchain.toml` selects stable and
   the `riscv32imc-unknown-none-elf` target. `Cargo.toml` declares the MSRV
   (`rust-version`).
2. Install [Task](https://taskfile.dev/installation/). All commands below use Task. Run
   `task` to list them.
3. Install [espflash](https://github.com/esp-rs/espflash) to flash the board.
4. Optional tools: if a task needs a tool that is missing, the task tells you.
   - [cargo-deny](https://github.com/EmbarkStudios/cargo-deny);
   - [typos](https://github.com/crate-ci/typos);
   - [uv](https://docs.astral.sh/uv/) for actionlint, zizmor and reuse (through `uvx`);
   - the MSRV toolchain with the target, for `task msrv`.
5. Install the git hooks with [prek](https://prek.j178.dev/) (`prek install`), or with
   `pre-commit install`. Fast checks run on commit. On push, the branch name and clippy are
   checked.

## Everyday commands

| Command | What it does |
|---|---|
| `task build` | Builds the library and all firmware binaries (release) |
| `task flash BIN=app` | Flashes a firmware binary and opens the USB log |
| `task lint` | Runs clippy (pedantic), the separator ban, typos and the workflow lints |
| `task fmt` | Formats the code |
| `task doc` | Builds the docs with private items. It treats warnings as errors |
| `task ci` | Runs all CI steps. Run it before you open a PR |
| `task clean` | Removes the build output |

The crate builds only for the ESP32-C3. There are no host tests: `const` assertions next to
the logic are the self-tests, and every build evaluates them. Cargo runs with
`--lib --bins`, because `--all-targets` adds test harnesses that need `std`.

## Code style

- Every item has a doc comment. This includes private items.
- Do not use `mod.rs`. Use `foo.rs` plus `foo/`.
- Do not use `// ----` separator comments. Split the file into modules instead.
- Keep functions small. Extract helpers and give them descriptive names.
- `clippy::pedantic` must pass. If a lint is wrong in one place, put
  `#[expect(lint, reason = "...")]` on that item. Never use `#[allow]`.
- Do not use unsafe code. Every crate root has `#![forbid(unsafe_code)]`.
- Do not use lossy `as` casts. Do not leave overflow to the build profile.
- Pin numbers, calibration and glyph facts come from measurements on the board. Do not
  change them without a new measurement.
- Write docs and comments in [ASD-STE100 Simplified Technical English](https://www.asd-ste100.org)
  (STE): short sentences, active voice, no -ing forms, one idea per sentence.

## Branches

This repository uses **GitHub Flow**:

- `main` always builds and flashes.
- Do the work on `feature/<topic>` branches. Use feature branches for bug fixes too.
- Open a PR into `main`.

Do not use other prefixes (`fix/`, `chore/`, `deps/`, ...). `task lint:branch`, the pre-push
hook and CI check the branch name. `dependabot/*` branches are the only exception.

## Commits and pull requests

- Write commit subjects in the **imperative mood**, as Git itself does: "Add tap detection",
  "Fix the bubble direction". Do not write "Added ...", "Adds ..." or `feat: ...`.
- Keep the subject to 72 characters or fewer. Start it with a capital letter. Do not end it
  with a period. Then add a blank line and a body that explains *why*. The `commit-msg` hook
  checks the subject.
- Keep PRs focused. CI must be green.

## License

If you contribute, you agree that your contributions are licensed under EUPL-1.2, the same
terms as the project. See the License section of the README.
