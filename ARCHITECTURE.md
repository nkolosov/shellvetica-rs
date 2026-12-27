# Architecture and fidelity boundary

## What the original does

Shellvetica uses OpenType contextual substitutions (`calt` backed by GSUB lookups) as a finite-state machine. A text shaper applies ordered substitution passes to a glyph run. Invisible glyph IDs carry intermediate state. The original author described approximately 45k invisible glyphs, up to 20 passes, and roughly 14k active replacement rules in Chrome.

## What this repository implements now

- Stable `Glyph(u32)` identifiers, with Unicode scalar values for visible text and a reserved private range for internal state glyphs.
- Ordered rewrite passes, contextual left/right matching, prioritized rules, and deterministic left-to-right consumption.
- A hard cap of 20 passes and a per-pass rewrite budget.
- A virtual filesystem and a starter shell adapter.
- One Rust library shared by native CLI and WASM adapters.

## Deliberate gap

The shell adapter is currently a bootstrap convenience layer: it dispatches a small command set to virtual-FS operations. It does **not** yet compile every shell command into glyph opcodes and execute the whole OS solely through rewrite rules. Similarly, there is no binary OpenType GSUB writer and no imported copy of the original font's generated rules. Those are the two major remaining tasks before calling this a close behavioral port.

## Next architectural milestone

Replace `Shell::run_stage` dispatch with a compiler:

```text
shell text
  -> lexical tokens
  -> internal glyph opcodes + argument glyphs
  -> generated transition rules
  -> bounded rewrite passes
  -> output glyphs + updated virtual-state glyphs
```

Then serialize the same rule graph into an OpenType GSUB table. The Rust rewrite engine should remain the reference implementation; HarfBuzz can be used in tests to compare shaping results against the generated font.
