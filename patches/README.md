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

It is checked on Linux, where GPUI shapes with cosmic-text, and on
Windows, where it shapes with DirectWrite and the copy below
(`crates/natizap-ui/tests/right_to_left.rs`); macOS's CoreText path has
not been tried.

Bumping the GPUI pin means copying the new `crates/gpui` here and carrying
the `natizap:` changes over, until GPUI wraps bidirectional text itself.

## gpui-windows

From [Zed](https://github.com/zed-industries/zed) at the commit the root
`Cargo.toml` pins, Apache-2.0 licensed; its manifest is written out from
Zed's workspace with the Git dependencies pinned to the same commit. The
only change is in `src/direct_write.rs`, with `DirectWriteTextSystem`
widened to `pub` and re-exported under `test-support` in
`src/gpui_windows.rs` so the right-to-left test can drive it, all marked
`natizap:`.

At this commit the DirectWrite shaper ignores the run's baseline origin
and lays glyphs out left to right in byte order, so an Arabic or Hebrew
run comes out reversed, letters and numbers alike, everywhere text is
drawn: messages, statuses, contact and group names. The copy places
right-to-left glyphs leftwards from the baseline origin, orders each
run's glyphs by x, orders the runs themselves left to right when a style
boundary delivers them rightmost first, and converts UTF-16 offsets to
byte offsets in any order. It is the fix Zed made later
(zed-industries/zed#67281), adapted to this commit: `ShapedRun.glyphs`
stays a `Vec`, so the layout split in `gpui` above is taught the run's
byte order instead. Caret movement, selection and split widths inside a
right-to-left span are still approximate, as upstream's are.

Remove the copy and its patch entry when a pin bump brings Zed's fix.
