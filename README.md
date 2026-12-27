# Shellvetica-RS

A Rust implementation of the *computational model* behind Shellvetica: a bounded, ordered glyph-rewriting machine with a virtual Unix-like shell on top. It ships with a terminal CLI and a browser UI powered by the same Rust library compiled to WebAssembly.

> **Scope / fidelity note:** this is a faithful architectural prototype, not a byte-for-byte or feature-for-feature port of Nolen Royalty's original font. The original implementation is an OpenType `calt`/GSUB finite-state machine with tens of thousands of invisible glyphs and roughly fourteen thousand substitution rules. This repository implements the same core idea in an inspectable Rust rewrite engine, but does not yet include the original font's complete generated rule database or an OpenType font compiler.

## Architecture

```text
CLI (src/main.rs) ─────┐
                       ├── Rust core (src/lib.rs)
Browser UI (web/) ─────┘      ├── Glyph stream (Unicode + private internal IDs)
                              ├── Ordered contextual rewrite passes (max 20)
                              ├── Rewrite limits / deterministic evaluation
                              └── Virtual filesystem + shell command front-end
```

The rewrite engine is deliberately independent from the shell. A `RewriteProgram` contains ordered `RewritePass` values; each pass contains prioritized contextual `RewriteRule`s. Rules match left context + input + right context and replace the input with an output glyph sequence. Each pass is applied once, left-to-right, with a bounded rewrite count.

The shell adapter currently exposes a useful starter command set: `help`, `pwd`, `ls`, `cd`, `cat`, `echo`, `printf`, `grep`, `head`, `tail`, `wc`, `sort`, `cut`, `touch`, `mkdir`, `rm`, `chmod`, `export`, `whoami`, `uname`, `clear`, and `exit`. It supports simple pipelines (`|`) and output redirection (`>` / `>>`). All files live in an in-memory virtual filesystem.

## Requirements

- Rust stable (edition 2021)
- For WASM: `wasm32-unknown-unknown` target and `wasm-pack`

## Run CLI

```bash
cargo run
```

Examples:

```text
$ help
$ ls
$ cat notes.txt | grep glyph
$ cat data.csv | cut -d , -f 1 | sort
$ echo hello > greeting.txt
$ cat greeting.txt
$ mkdir projects
$ cd projects
$ pwd
```

## Run tests

```bash
cargo test
```

## Build browser / WASM version

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
wasm-pack build --target web --features wasm --out-dir web/pkg
```

Then serve the repository root with any static HTTP server (ES modules and WASM generally should be served over HTTP, not `file://`):

```bash
python3 -m http.server 8000
```

Open `http://localhost:8000/web/`.

## Example: use the rewrite engine directly

```rust
use shellvetica::{encode, decode, RewritePass, RewriteProgram, RewriteRule};

let mut program = RewriteProgram::default();
let mut pass = RewritePass::default();
pass.rules.push(RewriteRule::new("hello", "world"));
program.add_pass(pass)?;
let output = program.execute(&encode("hello, font!"))?;
assert_eq!(decode(&output), "world, font!");
# Ok::<(), shellvetica::RewriteError>(())
```

## Important limitations in this first cut

- The shell parser is intentionally small: no subshells, globbing, command substitution, heredocs, job control, or full POSIX quoting/escaping.
- `chmod` models mode bits but does not yet enforce permissions on every filesystem operation.
- The current `RewriteProgram` is a generic GSUB-inspired engine, not a parser/serializer for binary OpenType tables.
- The browser front-end is a thin terminal UI; it does not execute JavaScript shell commands. All shell state and command execution are in Rust/WASM.
- The initial demo rewrite rules are intentionally tiny. The shell's starter commands currently run through the virtual-shell adapter; next step is lowering the full command language into internal glyph opcodes and generated rewrite passes.

## Roadmap toward a closer port

1. Add a shell lexer/parser that lowers input into explicit internal glyph opcodes.
2. Represent virtual filesystem state as glyph-encoded registers/tape, rather than a Rust `BTreeMap`.
3. Generate command transitions as rewrite rules; prohibit direct command dispatch in the faithful execution path.
4. Add OpenType GSUB writer and round-trip tests using HarfBuzz shaping as an oracle.
5. Import/reconstruct the original font's rule corpus where licensing and source availability permit.
6. Add differential tests against the browser demo for documented commands and edge cases.

## License

MIT for this Rust implementation. This does not relicense or include the original Shellvetica font or its glyph assets.
