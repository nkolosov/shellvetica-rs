# Runtime architecture

## Core principle

Shellvetica is a font-based OS. The program is the OpenType layout data, not a collection of shell command handlers. The original page states that it is distributed as a font and uses TrueType shaping; it has no JavaScript command interpreter.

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

## Why the whole session is shaped

OpenType contextual substitutions inspect glyphs before and after the current glyph. Shellvetica also keeps filesystem and shell state in the text/glyph stream. Commands are therefore not independent function calls: the whole text buffer is the machine's state and must be shaped together.

## Exactness boundary

- The original TTF bytes are passed directly to RustyBuzz. No manual transcription of the 9,773 calt lookups is performed.
- The runtime enables calt explicitly.
- Browser preview uses the same original font and browser's native shaping engine.
- RustyBuzz aims to match HarfBuzz; exact output parity with every browser/platform is not assumed until differential tests are run.
- Glyph names in the CLI are diagnostic identifiers, not decoded terminal text.
