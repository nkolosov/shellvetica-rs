# Shellvetica-RS

A Rust runtime for the original Shellvetica font operating system.

Shellvetica is not a conventional command interpreter. Its OS is encoded in the font's OpenType GSUB rules. The correct way to execute it is to shape the complete session with a HarfBuzz-compatible engine. This project uses RustyBuzz, a Rust implementation of HarfBuzz's shaping algorithm.

## Original font inspection

The user-provided original font was inspected:

| OpenType property | Value |
|---|---:|
| Glyphs | 44,467 |
| GSUB lookups | 11,369 |
| calt lookups | 9,773 |
| ss01 lookups | 1 |
| GSUB table size | 3,444,038 bytes |

The GSUB program includes contextual/chaining contextual substitutions, single substitutions, multiple substitutions, ligatures, and reverse chaining substitutions. RustyBuzz interprets the original tables directly; the rules are not manually reimplemented.

The font file is not committed here. Load the original font locally in the web UI or provide its path to the CLI. This avoids silently redistributing font assets. The official download page provides the font and its license.

## Requirements

- Rust stable, edition 2021
- For WebAssembly: wasm32-unknown-unknown and wasm-pack
- Original Shellvetica TTF from https://eieio.games/shellvetica/

## CLI

    cargo run --release -- --font ./Shellvetica-1.ttf --interactive

Enter commands without the dollar prompt. The REPL appends each entered line to the same persistent source buffer using Shellvetica's original Enter convention (space + backslash + newline), then reshapes the complete buffer after every line. The host does not recognize, reserve, or implement Shellvetica command names: every entered line is passed to the font. Ctrl-D is only the terminal's EOF signal and exits the input loop; it is not a Shellvetica command.

The library exposes the same input framing protocol through `Session`:

```rust
use shellvetica::{Session, Shellvetica};

let mut session = Session::new();
session.append_command("help")?;
session.append_command("version")?;
let result = session.shape(&engine)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Shape a complete session:

    cargo run --release -- --font ./Shellvetica-1.ttf --session < session.txt

Shape one string:

    cargo run --release -- --font ./Shellvetica-1.ttf --text '$ help \\'

When stdout is an interactive terminal, the CLI rasterizes the actual TrueType outlines selected by RustyBuzz and displays them using ANSI true-colour half-block characters. This works in ordinary ANSI-compatible terminals without Kitty Graphics or Sixel support. When stdout is redirected or piped, the CLI prints the diagnostic glyph trace instead. Pass --trace to force the trace in a terminal. The shaping API also returns each glyph outline, advance, offset, cluster, and units-per-em for other renderers.

## Browser / WebAssembly

    rustup target add wasm32-unknown-unknown
    cargo install wasm-pack
    wasm-pack build --target web --features wasm --out-dir web/pkg
    python3 -m http.server 8000

Open http://localhost:8000/web/, load the original font, and enter a session. The page shows two independent renderings: browser-native shaping of the source buffer, and an SVG assembled from the actual glyph outlines and positions returned by Rust/WASM RustyBuzz. A width-parity check compares browser layout width with Rust's summed advances (1.5 px tolerance); this is a useful smoke check, not proof of full glyph-by-glyph parity.

## Session scaling profiler

The interactive CLI reshapes the complete accumulated source after every command. This is intentionally faithful to Shellvetica's execution model, but means the same earlier input is processed again on each turn. The total work across a session can therefore grow faster than the cost of one final shape.

Use the profiler to measure the exact behavior of the original font on your machine:

```sh
SHELLVETICA_FONT=./Shellvetica-1.ttf cargo run --release --example session_profile -- 20 help
```

It appends one command at a time to a single `Session`, reshapes the whole buffer after each append, and prints CSV columns for command count, source bytes, glyph count, total advance, and shaping time. The default maximum is 20 commands. You can substitute another single-line command; the default is `help`.

For peak resident memory, run it under an OS-level monitor (for example, `/usr/bin/time -v` on Linux). Increase the command limit cautiously: the original font's author warns that long sessions can exhaust shaping-engine memory. Do not treat 20 lines as a guaranteed safe limit or a formal GSUB limit.

## Compatibility and limitations

- Execution depends on the exact original font file. A different version can produce different behavior.
- RustyBuzz is a Rust implementation of HarfBuzz, but exact parity with every browser/platform shaping configuration has not yet been established. Differential testing against Chrome remains necessary.
- The CLI renders actual glyph outlines in ANSI-compatible terminals using a half-block raster; redirected output remains a diagnostic glyph trace.
- Browser/Rust width comparison catches many configuration mismatches but does not compare browser-internal glyph IDs. Full cross-engine glyph-by-glyph parity is not exposed by standard browser APIs.
- The original interaction convention is "$ " + command, then " \\" (space and backslash) to submit. A literal newline is not a substitute.
- The font author warns that long sessions (over roughly 20 lines) can exhaust shaping-engine memory.
- This is a runtime/port of the original font program, not a clean-room reimplementation of Unix semantics.

## Tests

Native tests and the original-font acceptance test:

    cargo test
    SHELLVETICA_FONT=./Shellvetica-1.ttf cargo test --test acceptance

The CI acceptance job installs `hb-shape` and compares RustyBuzz against HarfBuzz's OpenType shaper for glyph IDs, clusters, advances, and offsets across several Shellvetica session samples. It uses the same original font and explicitly enables `calt=1`. The browser UI separately reports width parity for single-line samples; browser APIs do not expose the selected glyph IDs, so the browser comparison is not a glyph-by-glyph oracle.

The full CI also builds the native CLI and drives the interactive REPL through a Linux pseudo-terminal (PTY). This verifies that command-like input (including `:q` and `:quit`) is forwarded to font shaping rather than intercepted by the host, Ctrl-D EOF handling, one redraw per entered line, TTY ANSI raster output, and `--trace` diagnostics:

    cargo build --release --bin shellvetica
    python3 tests/terminal_pty_smoke.py target/release/shellvetica ./Shellvetica-1.ttf

    cargo check --features wasm

## License

The Rust runtime code is MIT-licensed. The Shellvetica font is not included. The official page distributes the font with a separate SIL Open Font License notice; consult that notice for the font's terms.


## Docker

Docker builds both runnable parts from the same revision:

- Native Rust CLI for interactive terminal sessions.
- Browser application with the RustyBuzz WebAssembly package prebuilt into the image.

The original font is deliberately **not** copied into the image or repository. Put `Shellvetica-1.ttf` in the project root, or set `SHELLVETICA_FONT` to its path on the host. Compose mounts it read-only for CLI execution and tests.

Start the interactive CLI:

```sh
docker compose run --rm cli
```

Start the browser UI:

```sh
docker compose up --build web
```

Open http://localhost:8000/web/ and use **Load original Shellvetica font** to select the TTF from your computer. The browser does not need the font mounted inside the container.

Run the native and HarfBuzz-backed test suite (requires the original font at the configured path):

```sh
docker compose --profile test run --rm test
```

To use a font outside the project directory:

```sh
SHELLVETICA_FONT=/absolute/path/to/Shellvetica-1.ttf docker compose run --rm cli
```

The web port defaults to `8000`; override it with `SHELLVETICA_PORT`, for example `SHELLVETICA_PORT=8080 docker compose up --build web`.

The Dockerfile has separate `runtime` and `test` targets. The runtime image contains the CLI and static browser/WASM files; the test target additionally contains HarfBuzz's `hb-shape` reference CLI. Neither image contains the original font.


## CI workflow policy

CI is split by branch purpose:

- Feature and test branches, plus pull requests, run only fast checks: Rust formatting, patch whitespace, Cargo metadata, and Docker Compose configuration validation. These checks do not compile the project, run tests, build WASM, or build Docker images.
- The full pipeline runs only after a push to `master`. It runs Rust and HarfBuzz differential tests, native and WASM checks, the browser/Chromium smoke test, Docker image build, and uploads the browser WASM artifact.

This keeps feature-branch feedback short while retaining the complete verification gate on the integration branch.


## Terminal renderer

The native CLI renders the shaped glyph outlines directly in the terminal using ANSI 24-bit colour and Unicode upper-half-block cells. Each terminal character represents two vertical raster pixels. No terminal-specific graphics protocol is required.

```sh
cargo run --release -- --font ./Shellvetica-1.ttf --interactive
```

- Interactive TTY: clears and redraws the current accumulated Shellvetica session after each entered line.
- Non-interactive stdout (pipes/files): prints the glyph diagnostic trace.
- `--trace`: forces the diagnostic trace even in a terminal.
- The raster is fitted to the current terminal dimensions. The renderer uses glyph advances, offsets, clusters, and original TrueType outlines returned by RustyBuzz.
- ANSI true-colour support is required for the intended appearance. Terminals without it may show a monochrome or degraded image.
