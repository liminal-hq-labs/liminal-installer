# li-canvas-view

The page view of the `canvas` renderer. It turns the web runner's wire (`li_render_web::{RunInfo, PageView}`, the same JSON the WinUI 3 shell reads) into [Lintel](../PROVENANCE.md) elements and holds no installer logic: the session decides, the view draws and reports what the person did.

- `Page` holds one page: its view, the answers typed so far and the latest progress. `Page::update` turns a `Msg` (a button, a change, a key) into an `Effect`: an answer for the session, a change the session should hear about, Cancel, or Browse.
- `view::build` draws a `Page`. It sorts the layout into regions the way the WinUI shell does (side rail, body, status, footer) and draws every node kind (`heading`, `text` roles, `image`, `billboard`, `meter`, `progress`, `button`, `checklist`, `radio`, `field`, `path`, and a muted line for `custom`).
- `theme` resolves the look: the built-in pairs (`win11` and `neutral` from the JSON files in `themes/`, `afterglow` from Lintel), the project's override files read from bytes, and the accent rule: a system accent is darkened or lightened until it reads. Override files Lintel refuses (a colour under its contrast floor) are left out with a note, so the window always opens.
- `PageApp` is the Lintel `App`; `Headless` draws it with the CPU backend for the tests and the goldens.

## The keyboard and accessibility contract

What holds with the pinned Lintel, each with a test:

- The first focus is the first input of the page, else its default button, never a caption button (`keyboard.rs`).
- The caption buttons come last in the Tab order; a fixed-size window has no Maximise.
- Enter presses the default button unless a button has the focus; a text field leaves Enter to the default button too. Ctrl+Enter presses it from anywhere. A switched-off default button ignores both and is disabled to assistive technology.
- Esc cancels, except on the commit page. Alt+Left presses Back where there is one. Alt and a button's `hotkey` press it.
- Every focusable node has a name (`goldens.rs`, `kinds.rs`). The page is a Main landmark named for the product, the step list a Navigation landmark, and the page's heading and problems are announced on arrival.

## What waits on Lintel (WP-RTO-11b)

These need Lintel changes that are on branches. The tests are marked `#[ignore = "waits on Lintel: …"]` and are lifted when the pin moves.

| 11b item | What | Test |
|---|---|---|
| 2 | A default `Button`: drawn as primary and exposed as the default button | `keyboard::the_default_button_is_exposed_as_the_default` |
| 3 | Access keys: underline while Alt is held, and UIA's AccessKey | `keyboard::a_hotkey_is_the_buttons_access_key` |
| 4 | Fixed-size windows: no maximise on double-click, `WM_NCHITTEST` for the custom title bar | the runner does it for its own window (`../PROVENANCE.md`) |
| 6 | Author ids, so every control has a UIA AutomationId | `keyboard::every_control_has_an_automation_id` |
| 10 | Heading level through UI Automation | see below |
| UIK-186 | A text adapter for the harness; `src/text.rs` is a copy of Lintel's harness `SharedText` until then | — |

**Heading level.** The view gives each page heading `Role::Heading` at level 1, and the accessibility golden shows it. On Windows 11, UI Automation reports the heading as control type Text with the localized type "heading", but no `HeadingLevel`: the `accesskit_windows` adapter (0.35.2, the version Lintel locks) does not set that property, so Narrator's heading keys do not find it. An Edge page measured the same way reports `HeadingLevel_1`. The fix is in accesskit, not in the view or in Lintel's widgets (`docs/decisions.md`).

The step list does not tell a screen reader which step is current or done yet: each step is a text line beside a drawn mark.

## Tests

```sh
cd canvas
cargo nextest run -p li-canvas-view                          # goldens, keyboard, kinds, themes, budget
LI_UPDATE_GOLDEN=1 cargo nextest run -p li-canvas-view       # regenerate tests/golden after a reviewed change
cargo nextest run --release -p li-canvas-view --test budget  # the 50 ms budget, asserted only in release
```

The pages the goldens draw are real runs: `tests/pages/*.jsonl` are the event streams of headless installs of Lt. Fizz, the neutral example and Planboard, written by `canvas/tools/capture-pages.sh` (`--check` fails if they drift from what the session produces now). A failed golden writes the frame it drew to `LI_GOLDEN_FAILURES` (or a temporary folder) for review.
