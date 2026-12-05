# epaint 0.36.2, patched for Craft Anything

This is a copy of `epaint` 0.36.2 (MIT OR Apache-2.0, see `LICENSE-*`) with one change, used through
`[patch.crates-io]` in the workspace `Cargo.toml`.

## The change

`src/text/text_layout.rs`: a shaped cluster that has more glyphs than characters keeps one glyph per
character in `Row::glyphs`. Its first glyph, widened to the whole cluster, stands for it; the other
glyphs go to `Row::extra_glyphs` (`src/text/text_layout_types.rs`) and are painted right after it.
Each glyph of a cluster also gets its own character instead of the cluster's first.

This is a backport of upstream's fix in review, emilk/egui#8990, to 0.36.2.

## Why

The caret, selection and clicks count one glyph per character. Thai "ำ" (sara am) is one character
that the shaper draws as two glyphs, nikhahit and sara aa, so every "ำ" put the caret one character
further back: after typing "น้ำปั้น" the caret showed before the last "น". Bengali and Tamil split
vowels, and Arabic letters drawn as a letter plus its dots, do the same.

`crates/ui-egui/src/theme.rs` `with_craft_fonts_the_caret_follows_thai_sara_am` fails without it.
Wrapping and elision of such clusters are tested in `src/text/text_layout.rs`; with `CRAFT_FONTS_DIR`
set, run them from a copy of this directory outside the workspace (`cargo test --lib -- text_layout`),
since cargo does not test a patched dependency that has dev-dependencies.

## Removing it

Delete this directory and the `[patch.crates-io]` entry once eframe uses an epaint with #8990.
