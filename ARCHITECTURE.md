# Runtime architecture

## Core principle

Shellvetica is a font-based OS. The program is the OpenType layout data, not a collection of host-side shell command handlers. All OS semantics must remain in the original font: command recognition, command behavior, filesystem and shell state, state transitions, and error behavior. Rust must not emulate or duplicate any of these rules.

## Execution pipeline

    complete session text
          |
          v
    RustyBuzz Unicode buffer
          |
          v
    OpenType feature selection (calt=1)
          |
          v
    original GSUB lookup graph (font supplied by user)
          |
          v
    shaped glyph IDs + names + clusters
          |
          +----> diagnostic trace (CLI / WASM)
          |
          +----> browser font rendering (visual terminal)

## Responsibility boundary

- **Font / GSUB:** the only implementation of Shellvetica OS logic and state.
- **RustyBuzz runtime:** loads the original font, enables the requested OpenType features, and shapes the complete source buffer.
- **Session adapter:** appends the literal Shellvetica input framing (`$ `, command text, and the space-backslash-newline Enter sequence). It does not parse or interpret command names.
- **REPL:** reads input lines, passes every line to the session adapter, and reshapes the complete accumulated source. It must not reserve host-side commands such as `:q` or `:quit`.
- **Terminal and browser renderers:** display shaping output only; they do not infer or implement OS behavior.
- **EOF / process lifecycle:** Ctrl-D is a terminal input condition, not a Shellvetica command. Handling it may terminate the host input loop without changing the font's semantics.

## Why the whole session is shaped

OpenType contextual substitutions inspect glyphs before and after the current glyph. Shellvetica also keeps filesystem and shell state in the text/glyph stream. Commands are therefore not independent function calls: the whole text buffer is the machine's state and must be shaped together.

## Exactness boundary

- The original TTF bytes are passed directly to RustyBuzz. No manual transcription of the 9,773 calt lookups is performed.
- The runtime enables calt explicitly.
- Browser preview uses the same original font and browser's native shaping engine.
- RustyBuzz aims to match HarfBuzz; exact output parity with every browser/platform is not assumed until differential tests are run.
- Glyph names in the CLI are diagnostic identifiers, not decoded terminal text.
