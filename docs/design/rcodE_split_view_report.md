# rcodE — Split View and State Report (6 new SVGs)

Companion to `rcodE_ui_spec.md` (the base spec from the first two SVGs). **Read both together.** This report only restates what changed, what is new, and what corrects the base spec.

All values are design pixels in a 1280×848 window, origin top-left.

---

## 1. What was analyzed

| # | File (layer name) | State it shows |
|---|---|---|
| 1 | `code_editor_--_menu_closed_1` | Single editor, menu closed (re-export of base state) |
| 2 | `code_editor_--_menu_open_1` | Single editor, menu open (re-export of base state) |
| 3 | `split_off__ordered_tabs` | **Split OFF**, three separate tabs in order |
| 4 | `code_editor_--_split_view__right__file_closed` | **Split ON**, right pane empty (right file closed) |
| 5 | `right_file_closed` | Same state as #4, but a later export (differences in §9) |
| 6 | `split_files_opened` | **Split ON**, two files open side by side |

Unlike the first two SVGs, **these exports keep live `<text>` elements and named layers**, so fonts, sizes, weights and component names are read directly instead of inferred. That confirmed and corrected several things (§2).

---

## 2. Corrections to the base spec (important)

| Item | Base spec said | Now confirmed |
|---|---|---|
| UI font | Cantarell-like | **Cantarell** (exact) |
| Code font | JetBrains Mono-like | **JetBrains Mono**, 13px, ligatures visible |
| Bold weight | 600 | **700 (`bold`)** everywhere something was "semibold" |
| Sidebar title "rcodE" | ~16px | **15px bold** |
| Line numbers | UI font 12px | **JetBrains Mono 12px**, right-aligned to x=325 (left pane) |
| Tree "M" badge | 12px, blue | **11px bold**; blue only on the selected row, **`#656769` gray on other rows** |
| Bottom bar top edge | y=809 | **y=810** (1px border drawn 810–811); bars are 38px tall below it. Editor viewport is y 104–**810** |
| Scrollbar thumb | 5×530 at x=1272 | In the split/off exports: **4×196, radius 2, `#D8D8D8` at 50% opacity, y=116**, 2px from the pane's right edge (x 1274–1278 for a full-width editor) |
| Header button sizes | 28×28 hit areas | **32×32** (see §6) |
| Status bar x positions | `Ln…` @819, Spaces @917, UTF-8 @994, LF @1055, Python @1092 | Newer exports: **`Ln 21, Col 45` @825, `Spaces: 4` @924, `UTF-8` @1000, `LF` @1061, `⌄ Python` @1097**, memory pill x 1172–1262 (90 wide), label @1201. Text baseline y=833.6 |
| Syntax palette | function `#1C5FA4`, string `#287747`, comment `#838784` | **Split exports use a newer palette: function `#1A5FB4`, string `#1B7D3B`, comment `#888C8D`.** Files #1/#2 still carry the older values. Use the newer ones (they equal the accent blue) |

Unchanged: keyword purple `#813D9C`, default text `#2E3436`, line numbers `#939799`, all surface/border tokens from base §2.

### Updated tokens
```css
:root {
  --syn-function: #1A5FB4;   /* was #1C5FA4 */
  --syn-string:   #1B7D3B;   /* was #287747 */
  --syn-comment:  #888C8D;   /* was #838784 */
  --border-tab-divider: #D1D1D1; /* new: 1px divider inside the two-sided split tab */
  --scroll-thumb: rgba(216,216,216,.5); /* #D8D8D8 @ 50% */
}
```

---

## 3. Component names used by the designer (use these in code)

The layer tree gives the intended component structure. Reuse these names for components/classes.

```
Project sidebar
  Integrated project header   → Close window, Project selector, Search files
  File browser
    Browser toolbar → File actions → New file, Project options
    Project tree → Folder / File rows
    Project context → Plugin status
  Sidebar area switcher       → Files, Outline, Plugins
Text editing area
  Integrated document header  → Document tab(s) | Two-sided split tab (File half ×2)
                                New document, Run project,
                                Split editor (active/inactive), Application menu
  Document path               → Path segment ×3 + symbol (box icon)
  Source code                 → Left editor pane / Right editor pane
                                (Empty state → Empty document, Empty state message, File actions[Open file, New file])
  Text status bar             → Project and diagnostics (Branch, Diagnostics[count, count])
                                Cursor and document properties (…, Total app memory)
  Application menu popover    → Menu item ×9
```

**Icon set is Lucide** (layer names are Lucide icon names): `x`, `search`, `chevron-down`, `chevron-right`, `file-plus-2`, `ellipsis`, `folder`, `folder-open`, `file-code-2`, `file`, `file-text`, `settings-2`, `files`, `list-tree`, `puzzle`, `plus`, `play`, `columns-2`, `menu`, `box` (symbol icon in the breadcrumb), `git-branch`, `circle-x`, `triangle-alert`, `memory-stick`. Stroke 1.6px.

Mapping notes: `.gitignore` uses `file`; `meson.build` and `pyproject.toml` use `settings-2`; `README.md` uses `file-text`; Python files use `file-code-2`.

---

## 4. Split editor: the core new concept

A **Split editor** toggle in the header (icon `columns-2`) divides the editor area into a **Left editor pane** and a **Right editor pane**. The tab strip adapts: while split is on, the first two tab slots after `editor.py` merge into a single **Two-sided split tab**.

### 4.1 Header toggle states
| State | Layer name | Look |
|---|---|---|
| Off | `Split editor inactive` | icon only, no background (file #3) |
| On | `Split editor` / `Split editor active` | 32×32 button, radius 6, `#DEDEDE` fill behind the icon (files #4, #5, #6) |

⚠️ Files #1 and #2 draw the toggle as **active** (gray fill) even though the editor is single-pane. That is an inconsistency in the earlier exports. Treat file #3 as the correct "off" look. Treat #4–#6 as "on".

### 4.2 Pane geometry (split ON)
| Element | Value |
|---|---|
| Left pane | x 276–778, y 104–810, white |
| Right pane | x 778–1280, y 104–810; white when a file is open, **`#F6F5F4` in the empty state** |
| Divider | two adjacent 1px `#D8D8D8` borders at x 777–778 (left pane's right edge) and x 778–779 (right pane's left edge), i.e. **2px visual line** |
| Pane widths | 502 each (≈ half of 1004, divider included) |
| Left pane code origin | x=342 (gutter right edge x=325) |
| Right pane code origin | x=844 (gutter right edge ≈ x=827.5), i.e. same offsets as left: gutter right edge = pane left + 49, code = pane left + 66 |
| Active-line strip | spans **only the pane that has the cursor**: x 276–778.5 (502.5 wide), not full window width. The 3px accent bar stays at x=276 |
| Scrollbar thumb | one per pane. Left pane thumb x=773–777, right pane thumb x=1274–1278, both y=116, h=196 |
| Breadcrumb | one breadcrumb for the whole editor area; it keeps showing the **left/active file** (`src › harbor › plugin_manager.py › PluginManager`). It does not duplicate for the right pane |
| Status bar | one status bar; the values (`Ln 21, Col 45`, `Python`, etc.) belong to the pane with the cursor (left) |

Because the left pane's content is narrower, long lines should clip or soft-wrap *within the pane*. **Do not** copy the visual wrapping seen in files #1/#2 (see §8).

### 4.3 Two-sided split tab (split ON, both files open, file #6)
One white pill, **x 452–916 (464 wide), y 8–48, radius 6**, divided into two halves of 232px by a **1px `#D1D1D1` divider at x=684** (full tab height).

| | Left half (File half) | Right half (File half 2) |
|---|---|---|
| Range | x 452–684 | x 684–916 |
| File icon | `file-code-2` @465.3, `#1A5FB4` | `file-code-2` @698.3, `#1A5FB4` |
| Label | `plugin_manager.py` @489, 13px bold `#2E3436` | `application.py` @722, 13px bold `#2E3436` |
| Unsaved dot | center x=644, 6px `#656769` | center x=876, 6px `#656769` |
| Close × | @660.8–667.3 (6.5px) `#656769` | @892.8–899.3 `#656769` |

- Both halves look equally "active" (both blue icons, bold labels). The mockup shows no indication of which pane has focus other than the active-line strip and cursor.
- `+` (New document) is at **x≈931–941 (center 936)**: 20px after the pill's right edge.
- `editor.py` stays a normal inactive tab to the left (box ≈ x 284–444).

### 4.4 Tab strip when the right pane is empty (files #4 and #5)
The pill is still **x 452–684** (left half only) with the same 1px `#D1D1D1` divider visible at x=684, and the right half area (684–916) is filled with the header color `#F6F5F4`, labelled in the layers as **"Second file tab — empty"** / **"Empty file half"**. So the layout **reserves** the second half's 232px: `+` stays at x=936 even though no tab is shown there. Implement as: split-on keeps a fixed 464px two-sided group; an empty half renders as an empty slot.

### 4.5 Tab strip with split OFF (file #3, "ordered tabs")
Three independent tabs in order, each its own pill when active and no pill when inactive:

| Tab | State | Icon | Label | Dot | Close × |
|---|---|---|---|---|---|
| `editor.py` | inactive | @297.3 `#656769` | @321 regular `#656769` | none | @424.8 |
| `plugin_manager.py` | **active** (white pill x 452–684) | @465.3 `#1A5FB4` | @489 bold `#2E3436` | center x=644 | @660.8 |
| `application.py` | inactive, **dirty** | @701.3 `#656769` | @725 regular `#656769` | center x=864 | @880.8–887.3 |
| `+` | | | | | @919.3–928.6 (center ≈924) |

- No `#D1D1D1` divider exists in this state.
- Inactive tabs keep their dirty dot and × visible (no hover-only behavior in the mockup).
- Tab order = left-to-right order of opening. "Ordered tabs" in the filename suggests the strip order is meaningful (open order or user-sorted). Activating `application.py` in the right pane (split) should keep this order and merge `plugin_manager.py` + `application.py` into the two-sided tab *(assumed from the pair of states)*.

---

## 5. Right-pane empty state (split ON, no file; files #4 and #5)

Centered in the right pane (pane center x≈1029). Background `#F6F5F4`.

| Element | Spec |
|---|---|
| Icon circle | **56×56, fully round (`rx` 28), `#DEDEDE`**, at x 1001–1057, y ≈ 370.5 (file #4) / 368.5 (file #5). Contains a `file` icon, 16×20, stroke 1.6 `#656769`, centered (x 1021–1037, y 388.5–408.5) |
| Title | "No file selected", 15px bold `#2E3436`, centered (starts x≈967, baseline y≈455) |
| Body | Two centered lines, 13px regular `#656769`: "Open an existing file or create a new one to populate the" / "right side of the split." (baselines ≈477.5 and ≈495.5) |
| Buttons row | two buttons side by side, 32px tall, radius 6, `#DEDEDE`, 6px apart |
| Open file | x 916.5–1027.5 (111 wide), y 511.5–543.5; `folder-open` icon (13.3×11.3) + label "Open file" (13px bold `#2E3436`) |
| New file | x 1035.5–1141.5 (106 wide), y 511.5–543.5; `file-plus-2` icon (10.7×13.3) + label "New file" (13px bold `#2E3436`) |

File #5 differs slightly: the copy reads "…to populate **right** side of the split." (no "the"), buttons are at y 513.5–545.5 (105/110 wide), and the content block is 2px lower. Treat file #5 (later export) as canonical for the copy only if the missing "the" was intentional; the base-grammar version from #4 is the safer text.

Actions: **Open file** opens a file picker or quick-open into the right pane; **New file** creates an untitled document in the right pane *(assumed from labels)*.

---

## 6. Header right cluster (all states)

Positions are consistent across files:

| Control | Box | Notes |
|---|---|---|
| Run | x 1127–1200, y 12–44 (73×32), radius 6, `#DEDEDE` | `play` icon @1141.9 (9.3×10.5), label "Run" @1160 bold 13px |
| Split editor | **x 1204–1236, y 12–44 (32×32)**, radius 6; fill `#DEDEDE` only when active | `columns-2` icon @1214–1226 (12×12) |
| Application menu | ≈ x 1240–1272 (32×32), no fill | `menu` icon @1250.7–1261.4; when the popover is open (file #2) the button shows **no pressed fill** |

Gaps between buttons are 4px; right margin from the last button to the window edge is 8px. The `+` button (New document) sits in the tab strip, not in this cluster.

---

## 7. Menu open (file #2)

Identical to the base spec §9: popover x=988, y=52, 280×332, radius 10, fill `#F6F5F4`, 1px `#D8D8D8` inner border (drawn as a 0.5px-inset stroke), shadow `0 8px 20px rgba(0,0,0,.10)` applied only to the shadow layer. The layer group is named **Application menu popover** with 9 **Menu item** children.

Text metrics from the live text: label x=1000, 13px `#2E3436`, baseline y = 75 + 37·i. Shortcut 12px `#656769`, baseline y = 74.6 + 37·i, right edge ≈ x 1255. Separators are 1px `#D8D8D8` rects at y = 88, 125, 162, 199, 236, 273, 310, 347 (width 280). Strings: New window / Open project… / Close window / Save all / Preferences / Plugins (`3 active`) / Keyboard shortcuts / Help / About rcodE; shortcuts `Ctrl+Shift+N`, `Ctrl+O`, `Ctrl+Shift+W`, `Ctrl+S`, `Ctrl+,`, —, `Ctrl+K Ctrl+S`, —, —.

---

## 8. Code content across files (two versions + a second file)

The mockups show **two versions of `plugin_manager.py`**, plus `application.py`.

### 8.1 Version 1 (files #1, #2, #4): has try/except
Same code as base spec §7.3 (with `def __init__(self, window: Gtk.ApplicationWindow):` and the try/except `load()`). **Files #1, #2 and #4 render lines 17 and 23 as two visual rows** (the gutter rows for those lines are 43px tall instead of 21.5). Those are text-box wrapping artifacts of the export (the wrap points fall mid-line, e.g. between `in` and `entry_points`, even though the lines are short). That is why the active line (21) sits at y=555.5 in those files instead of y=534. **Ignore the wrap.**

### 8.2 Version 2 (files #3, #5, #6): canonical, shows a "modified" state
Shortened so nothing wraps. Line 21 is the active line (y 534–555.5), cursor at its end.

```python
from importlib.metadata import entry_points
import logging
from gi.repository import Gtk

logger = logging.getLogger(__name__)


class PluginManager:
    """Discover and manage Harbor plugins."""

    def __init__(self, window):
        self._window = window
        self._plugins = []

    def load(self) -> None:
        # Discover registered plugins.
        entries = entry_points(
            group="harbor.plugins")
        for entry in entries:
            plugin = entry.load()(self._window)
            self._plugins.append(plugin)
            plugin.activate()

    def unload(self) -> None:
        for plugin in reversed(self._plugins):
            plugin.deactivate()
        self._plugins.clear()

    @property
    def active_count(self) -> int:
        return len(self._plugins)
```

Line 21 here is `self._plugins.append(plugin)`, with `Ln 21, Col 45` unchanged (16 spaces + 28 chars = col 45).

### 8.3 `application.py` (right pane, file #6)

```python
from gi.repository import Adw, Gio

from .window import HarborWindow
from .plugin_manager import PluginManager


class Application(Adw.Application):
    """The Harbor editor application."""

    def __init__(self):
        super().__init__(
            application_id="io.github.harbor",
            flags=Gio.ApplicationFlags.DEFAULT,
        )
        self.plugins = None

    def do_activate(self):
        window = self.props.active_window
        if window is None:
            window = HarborWindow(
                application=self)
            self.plugins = PluginManager(window)
            self.plugins.load()
        window.present()

    def do_shutdown(self):
        if self.plugins is not None:
            self.plugins.unload()
        Adw.Application.do_shutdown(self)
```

Right pane has 32 gutter numbers (lines 30–32 empty), same 21.5px rhythm and the same JetBrains Mono 13px.

### 8.4 Syntax coloring rules (newer palette, verified from token fills)
| Token | Color |
|---|---|
| keywords `from import class def if is not for in try except as return`, constant `None` | `#813D9C` |
| function/method names at definition **and** call: `__init__ load unload active_count entry_points getLogger activate deactivate append clear reversed present do_activate do_shutdown unload` | `#1A5FB4` |
| builtin-like callees `super`, `HarborWindow`, `PluginManager` (when called/constructed) | `#1A5FB4` |
| class name in `class Application(...)` of `application.py` | `#1A5FB4` (blue) |
| class name in `class PluginManager:` of `plugin_manager.py` | `#2E3436` (default). Inconsistent across files, see §11 |
| strings and docstrings | `#1B7D3B` |
| comments | `#888C8D` |
| everything else (identifiers, `self`, attributes, operators, `->`, decorators like `@property`, type hints) | `#2E3436` |
| line numbers | `#939799`; the active line's number is `#1A5FB4` (left pane line 21 only) |

---

## 9. Difference between the two "right file closed" exports (#4 vs #5)

| | #4 `split_view__right__file_closed` | #5 `right_file_closed` |
|---|---|---|
| Code version in left pane | v1 (wrapping artifact, active line y=555.5) | **v2** (active line y=534) |
| Active strip | y 555.5, x 276–778 | y 534, x 276–778 |
| Left scrollbar thumb | none | **present** at x 772–776, y 116, 196 tall, 50% `#D8D8D8` |
| Tab dot / M badges | `application.py` has no M | `application.py` has **M** (gray) in the tree |
| Empty-state block | y≈370.5 | y≈368.5 |
| Copy | "…populate **the** right side…" | "…populate right side…" |

Use #5 as the canonical "right empty" state; it matches files #3 and #6 (same code version, M badges, thumbs).

---

## 10. Sidebar and status differences between states

- **Tree "M" badges**: v1 files → only `plugin_manager.py` (blue, selected). v2 files → `plugin_manager.py` (blue, selected) **and** `application.py` (gray `#656769`, x=247, 11px bold). Meaning: both files are modified in git; the selected row's badge uses the accent color.
- **Dirty dots (unsaved)**: `plugin_manager.py` dirty in all states. `application.py` dirty when it is open (files #3 and #6).
- **Sidebar footer**: "3 plugins active" x=33 (12px `#656769`), path x=20 baseline y≈788 (11px `#939799`). Dot center (23, 757.5), r=3, `#3584E4`.
- Sidebar header title "rcodE" starts x=103, baseline y≈33.8 (15px bold).

---

## 11. Behaviors implied by the split states

1. **Toggle**: clicking Split editor switches single → split. The current file stays on the left; the right pane opens in its empty state with Open file / New file.
2. **Open into right pane**: choosing a file from the empty state (or opening one while the right pane is focused) fills the right half of the two-sided tab and the right pane. The tab strip's `+` stays at x=936 in split mode.
3. **Close right file**: closing the right half returns the right pane to the empty state (file #4/#5), the pane remains open.
4. **Turn split off**: the two halves become separate tabs again in order (file #3). The previously right-hand file becomes a normal tab (inactive).
5. **Focus**: whichever pane has the cursor owns the active-line strip, status bar values and breadcrumb. Focus indication in the header is not shown.
6. **Git/dirty indicators** are per file and independent of panes (tree badge vs tab dot).

---

## 12. Implementation notes

- Build the header with a **mode** prop: `tabs` (split off) vs `split` (two-sided group of fixed width 464px at x=452).
- Keep the pane geometry in CSS variables: `--sidebar-w: 276px`, `--pane-w: 502px`, `--divider-w: 2px`, `--gutter-right: 49px`, `--code-left: 66px` (relative to the pane's left edge).
- Each pane has its own scroll container, gutter, active-line layer and scrollbar thumb.
- Active-line strip width = pane width, not window width; accent bar at the pane's left edge in the pane with the cursor *(the mockup only shows it in the left pane at x=276)*.
- Line numbers are monospace 12px, right-aligned with a right edge 49px from the pane's left edge.
- Empty state: flex column, centered; icon circle 56px; 6px gap between the two buttons.

### Acceptance checks
- Two-sided tab: x 452–916, divider at x=684, `+` icon at x≈931.
- Split pane divider at x 777–779; right pane bg `#F6F5F4` only in the empty state.
- Empty-state buttons: 111×32 at x 916.5 and 106×32 at x 1035.5, same y.
- Header buttons: Run 1127–1200, Split 1204–1236 (32×32).
- Active line (v2) y 534–555.5, width 502.5 in split mode; 1004 in single mode (file #3).
- Scroll thumb: 4×196 at y=116.

---

## 13. Open questions / flags

1. **Palette**: files #1/#2 use the older syntax palette; split exports use the newer one. Confirm the newer is final (this report assumes yes).
2. **Class name color**: `PluginManager` (default) vs `Application` (blue). One of them is probably unintended. Suggest coloring class names consistently (blue, as definition names).
3. **Split toggle in #1/#2** is drawn active while the editor is single-pane (likely a leftover). Assumed wrong.
4. **Pane focus** indicator is not designed (both halves of the split tab look active).
5. **Empty-state copy** differs by one word between #4 and #5.
6. The wrapped lines in #1/#2/#4 are treated as export artifacts, not a word-wrap feature. If soft-wrap is intended, the gutter would show only the first row's number (as drawn), and rows would be 43px tall.
7. No hover/focus/pressed states are shown; no dark theme.
