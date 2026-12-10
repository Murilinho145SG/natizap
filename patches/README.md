# Patched dependencies

Copies of published crates with a fix natizap needs before upstream ships
it. Each is wired through a `[patch]` section of the root `Cargo.toml` and
kept out of the workspace, so it builds with its own lints. Remove the copy
and its patch entry once a release carries the fix.

## wacore-appstate

From [whatsapp-rust](https://github.com/oxidezap/whatsapp-rust) at the
commit the root `Cargo.toml` pins, MIT licensed; its manifest has the
workspace inheritance written out. The only change is in `src/processor.rs` (`process_patch`), marked
`natizap:`, and the test that covered the old behavior.

When a device syncs a collection from version N, WhatsApp's server can
answer with its latest snapshot and every patch after it, older than N
included. The library skips the stale snapshot, then rejects the first
older patch as a version mismatch, so the collection never syncs again
and the client retries forever (`patch version mismatch: expected N+1,
got M`). The copy skips patches the state already went through instead:
nothing from them is applied, so they still cannot roll the state back.

## gpui

From [Zed](https://github.com/zed-industries/zed) at the commit the root
`Cargo.toml` pins, Apache-2.0 licensed; its manifest is written out from
Zed's workspace with the Git dependencies pinned to the same commit, and
the examples, benches and tests are left out. Every change is marked
`natizap:`:

- `src/text_system/bidi_wrap.rs` (new) wraps a paragraph holding
  right-to-left letters, and finds positions in it.
- `src/text_system/line_layout.rs` sends such paragraphs there and gives
  `WrappedLineLayout::row_offset`, where an aligned row starts.
- `src/text_system/line.rs` looks a glyph's decoration up by its byte,
  and continues underlines and backgrounds where an aligned row starts.
- `src/elements/text.rs` takes the text's alignment into account when it
  maps the mouse to a character and back.

GPUI shapes a whole paragraph once, with its bidirectional reordering, and
then wraps it in the order the glyphs are drawn. Arabic and Hebrew are
drawn right to left, so a long message came out with its rows in reverse,
cut in the middle of words. The copy breaks such a paragraph in reading
order, shapes each row on its own as a line of the paragraph's direction,
and lays the rows side by side in one layout. Paragraphs with no
right-to-left letter take GPUI's own path, unchanged.

It is checked on Linux, where GPUI shapes with cosmic-text
(`crates/natizap-ui/tests/right_to_left.rs`); macOS's CoreText path has
not been tried. On Windows, GPUI's DirectWrite shaper at this commit also
reverses right-to-left runs; Zed fixed that later
(zed-industries/zed#67281), and bumping the pin brings it.

Bumping the GPUI pin means copying the new `crates/gpui` here and carrying
the `natizap:` changes over, until GPUI wraps bidirectional text itself.
