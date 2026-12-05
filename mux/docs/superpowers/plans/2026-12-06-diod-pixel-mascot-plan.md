# Diod Pixel Mascot Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build Diode's pixel-art mascot `Diod` (`20x14`, 4 action states × 2 frames) from a single palette-safe ASCII dot matrix and render it inside the `tkinter` confirm/speak windows, the `diode-mux` airlock pane, and the project README showcase SVG.

**Architecture:** `diodelib/sprite.py` holds the authoritative `20x14` frame matrices (`"armed"`, `"forward"`, `"hold"`, `"blocked"`), state resolvers (`confirm_pose`, `speak_pose`), rectangle compressor (`rects_of`), and `tk.Canvas` renderer (`draw_tk_canvas`), which [confirm.py](../../../../diodelib/confirm.py) and [speak.py](../../../../diodelib/speak.py) mount cleanly in their top headers without breaking focus or AST security checks. The exact same matrices and state mapping live in `mux/web/src/diode_sprite.js` to render an animated crisp-edge `<svg>` OLED stage inside `.cnode.chamber` in [diode_pane.js](../../../web/src/diode_pane.js), and a Python build check guarantees exact pixel parity between Python, JS, and `mux/docs/img/diod-mascot.svg`.

**Architecture Diagram:**

```mermaid
flowchart TD
    MATRIX["20x14 ASCII Dot Matrices (. K D G M A)"] --> PYSPRITE["diodelib/sprite.py"]
    MATRIX --> JSSPRITE["mux/web/src/diode_sprite.js"]
    PYSPRITE --> CONFIRM["diodelib/confirm.py (tk.Canvas head)"]
    PYSPRITE --> SPEAK["diodelib/speak.py (tk.Canvas head)"]
    PYSPRITE --> SVG["mux/docs/img/diod-mascot.svg"]
    JSSPRITE --> PANE["mux/web/src/diode_pane.js (.diod-stage)"]
    PANE --> BUNDLE["mux/web/build.mjs -> dist/app.js + dist/app.css"]
    SVG --> READMES["README.md + mux/README.md"]
```

**Tech Stack:** Python 3.8+ standard library (`tkinter.Canvas` passed via dependency injection), vanilla ES modules + inline SVG (`shape-rendering="crispEdges"`), Node build/test (`mux/web/build.mjs`, `mux/web/tests/frontend_check.mjs`), Cargo (`mux/build.rs` bundle checks).

**Spec:** [2026-12-06-diod-pixel-mascot-design.md](../specs/2026-12-06-diod-pixel-mascot-design.md)

## Global Constraints

- **W-02 Zero Dependencies & Python 3.8 Syntax:** All Python runtime files ([diode.py](../../../../diode.py), `diodelib/*.py`) must use Python 3.8+ standard library only and pass `ast.parse(..., feature_version=(3, 8))`. Neither `diodelib/sprite.py` nor module-level `diodelib/speak.py` may import `tkinter`.
- **W-03 100% Offline:** Zero external URLs, zero CDNs, zero Google Fonts; SVGs use only `http://www.w3.org/2000/svg` namespace.
- **W-04 / AL-11 Zero Secret Output:** Never write secrets, dictionary words, prompts, or file paths into sprite helpers, SVGs, stdout, or logs.
- **W-07 / AL-02 Human Gate & `Tab` Focus:** Preserve `confirm.py` default focus on `[discard]`, Enter-does-not-send, `2s` delay, and manual `[copy]`. Sprite `tk.Canvas` widgets must set `takefocus=0`, `bd=0`, `highlightthickness=1`.
- **W-10 / W-12 Dark Carbon Palette & Zero-Radius Geometry:** Use only `#000000`, `#0f0e12`, `#17161c`, `#26252b`, `#66656d`, `#b2b2b2`, `#f6f8f7`, `#f0a800`, `#332505`. Zero red hues, zero gradients, zero non-zero `border-radius` / `rx` / `ry`, zero emoji (`U+1F000..1FAFF`), zero wide symbols (`\u2713`, `\u26a0`, `\u2605`), zero personal paths or private IPs; follow [STYLE.md](../../../../docs/STYLE.md).
- **`confirm.py` & `speak.py` AST Security Invariants:**
  - `diodelib/speak.py` enforces a top-level stdlib import allowlist (`level == 0`; relative `from . import sprite` has `level == 1`, see [test_speak.py](../../../../tests/test_speak.py#L960)), zero raw `#RRGGBB` hex strings in `speak.py` (use `PALETTE` keys via `CELL_COLORS`), zero non-ASCII symbols outside `{Hangul, ·, ›, ‼}`, and zero forbidden identifier substrings (`fake|bypass|skip|silent|quiet|headless|unattended|assume|force|auto|noconfirm|yes`) in `sprite.py`, `confirm.py`, or `speak.py`.
  - Keep `docs/img/` strictly containing only `diode-banner.png` (`mux/docs/img/diod-mascot.svg` lives under `mux/docs/img/`).

## Review Focus

1. **Zero `tkinter` import at module load time:** Importing `diodelib.sprite` or `diodelib.speak` via `python -I` must never import `tkinter` or `_tkinter` (pinned in Task 1).
2. **`speak.py` & `confirm.py` AST/palette/focus invariants with Canvas mounted:** `diodelib/sprite.py` and `TkView` canvas changes must trigger zero banned identifier matches, zero raw hex codes in `speak.py`, valid `PALETTE` colors across `COLOR_OPTIONS`, and keep default focus on `[discard]` in `confirm.py` and `[input]` in `speak.py` (pinned in Task 1).
3. **Graceful fallback on malformed state or frame inputs:** Calling `sprite.rects_of` (Python) or `renderDiodSvg` (JS) with an unknown state string, `null`, negative number, or float must safely fall back to `"armed"` frame `0` without throwing or returning empty markup (pinned in Tasks 1 & 2).
4. **Live `diode-mux` pane scroll, bundle build & anti-goal rules:** Mounting `.diod-stage` inside `.cnode.chamber` must preserve `scrollTop` across `tick` re-renders, enforce `border-radius: 0`, stack cleanly on `375px` mobile, and rebuild `mux/web/dist/app.js` + `app.css` cleanly without banned CSS/JS patterns (pinned in Task 2).
5. **`docs/img/` single-banner rule, cross-language sprite parity & test count:** `docs/img/` must remain `["diode-banner.png"]`, `mux/docs/img/diod-mascot.svg` must pass SVG URL/color/`rx` checks, `diodelib/sprite.py` and `mux/web/src/diode_sprite.js` `FRAMES` must be 100% identical, and `README.md` `테스트 <N>` must equal exact `unittest` count (pinned in Task 3).

---

### Task 1: Shared Pixel Matrix Engine & `tkinter` Window Mascot

**Files:**
- Create: [diodelib/sprite.py](../../../../diodelib/sprite.py)
- Modify: [diodelib/confirm.py](../../../../diodelib/confirm.py#L60-L980) (`import sprite`, `_build` head canvas & `_render` pose sync)
- Modify: [diodelib/speak.py](../../../../diodelib/speak.py#L48-L1005) (`import sprite`, `_build` head canvas & `_render` pose sync)
- Test: Create `tests/test_sprite.py`, update [tests/test_confirm.py](../../../../tests/test_confirm.py) and [tests/test_speak.py](../../../../tests/test_speak.py)

**Interfaces:**
- Produces in `diodelib/sprite.py`:
  - `WIDTH = 20`, `HEIGHT = 14`, `STATES = ("armed", "forward", "hold", "blocked")`
  - `CELL_COLORS = {"K": "carbon", "D": "hairline", "G": "graphite", "M": "mist", "A": "amber"}`
  - `FRAMES`: dict mapping each state in `STATES` to `(frame0_tuple, frame1_tuple)` where each frame has `14` strings of length `20` from `".KDGMA"`.
  - Exact `20x14` character matrices (shared verbatim across Tasks 1–3):
    - `armed`: capsule body (`cols 3..16`, `rows 3..9`) with `M` cathode band (`cols 12..13`), 2px tall `M` eyes (`cols 5, 9`), axial `G` lead arms (`cols 1..2, 17..18`), `4` stubby `G` legs (`cols 4-5, 7-8, 11-12, 14-15`), `D` floor rail (`row 12`, `cols 2..17`); Frame 1 blinks eyes and pulses left lead col `0` (`M`).
    - `forward`: energized `M` eyes + cathode band, left anode intake dot (`col 0`/`1` `M`), right `►` masked arrow pulse (`cols 17..19` `M` shifting right across frames `0`/`1`) with stepping legs.
    - `hold`: raised `G` arms (`rows 4..6` at `cols 1, 18`) tipped with `A`, `A` eyes, `A` cathode band, and overhead `[Vth]` amber bar (`rows 0..1`, `cols 4..15` solid/pulsed `A` across frames `0`/`1`).
    - `blocked`: body shifted `1px` left (`cols 2..14`) bracing behind a tall vertical `A` **Cathode Shield `|`** (`rows 2..11`, `cols 15..16`) while right-side `A` raw sparks (`cols 17..19`) bounce off cleanly between frames `0`/`1`.
  - `confirm_pose(check_ok, send_enabled, decision=None) -> str`: returns `"blocked"` if `not check_ok`; `"forward"` if `send_enabled` or `decision == "send"`; `"hold"` otherwise (`check_ok` and still in delay or unviewed items).
  - `speak_pose(check_kind, copy_enabled, level="") -> str`: returns `"blocked"` if `check_kind == "block"`; `"forward"` if `copy_enabled`; `"hold"` if `level == "ask"`; `"armed"` otherwise.
  - `rects_of(state, frame=0, scale=3) -> list`: returns merged horizontal `(x1, y1, x2, y2, color_key)` tuples for non-`.` cells; falls back safely to `"armed"` frame `0` on invalid `state`/`frame` (raises `ValueError` only if `scale < 1`).
  - `draw_tk_canvas(canvas, palette, state, frame=0, scale=3) -> str`: clears canvas tag `"diod"`, draws `canvas.create_rectangle(x1, y1, x2, y2, fill=palette[ckey], outline="")`, and returns `"armed"`/`"forward"`/`"hold"`/`"blocked"` rendered pose name.

- [ ] **Step 1: Write failing tests in `tests/test_sprite.py`, `tests/test_confirm.py`, and `tests/test_speak.py`**

```python
# tests/test_sprite.py
def test_frames_shape_and_colors(self):
    self.assertEqual(sprite.STATES, ("armed", "forward", "hold", "blocked"))
    for st in sprite.STATES:
        frames = sprite.FRAMES[st]
        self.assertEqual(len(frames), 2)
        for rows in frames:
            self.assertEqual(len(rows), sprite.HEIGHT)
            for row in rows:
                self.assertEqual(len(row), sprite.WIDTH)
                self.assertTrue(set(row) <= set(".KDGMA"))

def test_pose_resolvers_and_invalid_fallbacks(self):
    self.assertEqual(sprite.confirm_pose(False, False), "blocked")
    self.assertEqual(sprite.confirm_pose(True, False), "hold")
    self.assertEqual(sprite.confirm_pose(True, True), "forward")
    self.assertEqual(sprite.speak_pose("block", False, "alert"), "blocked")
    self.assertEqual(sprite.speak_pose("pass", True, "ok"), "forward")
    self.assertEqual(sprite.speak_pose("none", False, "ask"), "hold")
    self.assertEqual(sprite.speak_pose("none", False, "info"), "armed")
    self.assertEqual(sprite.rects_of("unknown", -5, scale=2), sprite.rects_of("armed", 0, scale=2))

def test_importing_sprite_never_loads_tkinter_and_matches_security_rules(self):
    # python -I subprocess check verifying no tkinter/_tkinter imported and no banned names/hex/unicode issues
```

Also add Canvas mascot tests in `TestRealWindow` inside `tests/test_confirm.py` (`self.w["mascot"]` updates pose between `"hold"`, `"forward"`, and `"blocked"`, `str(self.w["mascot"].cget("takefocus")) == "0"`) and `TestRealWindow` inside `tests/test_speak.py` (`self.w["mascot"]` switches across `"armed"`, `"forward"`, and `"blocked"`).

- [ ] **Step 2: Run targeted tests to verify RED failure**

Run: `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest tests.test_sprite tests.test_confirm tests.test_speak`
Expected: FAIL (`ImportError: cannot import name 'sprite' from 'diodelib'`).

- [ ] **Step 3: Implement `diodelib/sprite.py` and wire `w["mascot"]` into `diodelib/confirm.py` and `diodelib/speak.py`**

- Create `diodelib/sprite.py` implementing all constants, exact `20x14` `FRAMES`, pose helpers, run-length rectangle generator `rects_of`, and `draw_tk_canvas`. Keep function/variable names strictly clean of the `TestNoWayAround` regex (`fake|bypass|skip|silent|quiet|headless|unattended|assume|force|auto|noconfirm|yes`).
- In `diodelib/confirm.py`:
  - Import `from . import sprite` alongside `.render`.
  - In `TkView._build` inside `head` (to the right of title/subtitle using `head.columnconfigure(1, weight=1)` and placing `mascot` at `row=0, column=2, rowspan=2, sticky="ne", padx=(16, 0)`): if `hasattr(tk, "Canvas")`, create `tk.Canvas(head, width=sprite.WIDTH * 3, height=sprite.HEIGHT * 3, bg=c["black"], highlightthickness=1, highlightbackground=c["hairline"], bd=0, takefocus=0)` (`w["mascot"] = canvas`, plus `self._mascot_pose = None` / `self._mascot_frame = 0`).
  - In `TkView._render(self, snap)`: compute `pose = sprite.confirm_pose(snap.check_ok, snap.send_enabled)` and redraw `w["mascot"]` when pose/frame changes (`self._mascot_frame` toggles `0`/`1` or toggles on animation/render tick), without changing `takefocus` or breaking `snap == self._last`. Wait — notice `_render` returns early on `snap == self._last`: keep that exact early return so existing tests asserting no redundant work pass, and update `self._mascot_pose` cleanly whenever `snap` changes (plus toggle frame or draw initial frame on `open`).
- In `diodelib/speak.py`:
  - Import `from . import sprite` (relative import `level == 1`, allowed by `test_speak.py:960`).
  - In `SpeakSession` or `TkView._build`: add `w["mascot"]` `tk.Canvas` (same TE OLED frame `bg=c["black"]`, `highlightbackground=c["hairline"]`, `takefocus=0`) in `head` (`head.columnconfigure(1, weight=1)`, `column=2, rowspan=2, sticky="ne", padx=(16, 0)`), and in `TkView._render(self, snap)`: compute `pose = sprite.speak_pose(snap.check_kind, snap.copy_enabled, snap.level)` and draw via `sprite.draw_tk_canvas(w["mascot"], PALETTE, pose, ...)`.
  - Verify `test_python38_syntax_colors_and_symbols`, `test_no_name_offers_a_way_around`, and `TestNoWayAround` pass with zero failures in both `test_confirm.py` and `test_speak.py`.

- [ ] **Step 4: Run targeted tests to verify GREEN**

Run (with `PYTHONDONTWRITEBYTECODE=1` on macOS): `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest tests.test_sprite tests.test_confirm tests.test_speak`
Expected: `OK` (with Windows/DISPLAY-only skips on headless macOS).

- [ ] **Step 5: Commit Task 1**

```bash
git add diodelib/sprite.py diodelib/confirm.py diodelib/speak.py tests/test_sprite.py tests/test_confirm.py tests/test_speak.py
git commit -m "diode: Diod 도트 스프라이트 엔진 및 승인 · 말 봉인 창 캐릭터 표시 추가"
```

---

### Task 2: `diode-mux` Live Airlock OLED Sprite & Bundle

**Files:**
- Create: [mux/web/src/diode_sprite.js](../../../web/src/diode_sprite.js)
- Modify: [mux/web/src/diode_pane.js](../../../web/src/diode_pane.js) (`import { resolveDiodState, renderDiodSvg } from "./diode_sprite.js";` and `.diod-stage` markup inside `.cnode.chamber`)
- Modify: [mux/web/styles/terminal.css](../../../web/styles/terminal.css) (styles for `.diod-stage`, `.diod-stage.amber`, `.diod-svg`, `.diod-cap`)
- Modify: [mux/web/build.mjs](../../../web/build.mjs#L31-L39) (add `"src/diode_sprite.js"` before `"src/diode_pane.js"` in `moduleOrder`)
- Regenerate: [mux/web/dist/app.js](../../../web/dist/app.js), [mux/web/dist/app.css](../../../web/dist/app.css)
- Test: [mux/web/tests/frontend_check.mjs](../../../web/tests/frontend_check.mjs)

**Interfaces:**
- Consumes: Task 1's exact `20x14` `FRAMES` matrices and state names `("armed", "forward", "hold", "blocked")`.
- Produces in `mux/web/src/diode_sprite.js`:
  - `export const DIOD_WIDTH = 20;`
  - `export const DIOD_HEIGHT = 14;`
  - `export const DIOD_COLORS = { K: "#0f0e12", D: "#26252b", G: "#b2b2b2", M: "#f6f8f7", A: "#f0a800" };`
  - `export const DIOD_FRAMES = { armed: [...], forward: [...], hold: [...], blocked: [...] };`
  - `export function resolveDiodState(vm, mode)`: returns `"blocked"` if `vm && vm.blocked`; `"hold"` if `mode === "confirm" || (vm && (vm.confirm > 0 || vm.stateTone === "amber"))`; `"forward"` if `mode === "forward" || (vm && (vm.outbox > 0 || vm.inbox > 0 || String(vm.workerJob || "").includes("busy")))`; `"armed"` otherwise.
  - `export function renderDiodSvg(state, tick = 0)`: clamps/falls back invalid `state` to `"armed"`, resolves frame index `(Number.isFinite(Number(tick)) ? Math.abs(Math.trunc(Number(tick))) : 0) % 2`, coalesces horizontal run-length `<rect>` elements inside `<svg class="diod-svg" width="80" height="56" viewBox="0 0 20 14" shape-rendering="crispEdges" role="img" aria-label="Diod pixel sprite: ...">`, with zero `rx`/`ry` and zero banned strings (`<b>`, box drawing chars, gradients, red/cyan hex).

- [ ] **Step 1: Add failing unit and anti-goal tests in `mux/web/tests/frontend_check.mjs`**

```javascript
// test_diode_sprite_svg_and_state_mapping() in mux/web/tests/frontend_check.mjs
const { DIOD_FRAMES, resolveDiodState, renderDiodSvg } = await import("../src/diode_sprite.js");
assert.equal(Object.keys(DIOD_FRAMES).sort().join(","), "armed,blocked,forward,hold");
assert.equal(resolveDiodState({ blocked: true }, "blocked"), "blocked");
assert.equal(resolveDiodState({ blocked: false, confirm: 2 }, "confirm"), "hold");
assert.equal(resolveDiodState({ blocked: false, confirm: 0, outbox: 1 }, "forward"), "forward");
assert.equal(resolveDiodState({ blocked: false, confirm: 0, outbox: 0, inbox: 0 }, "live"), "armed");
const svgFallback = renderDiodSvg("bogus", -3.7);
assert.equal(svgFallback.includes('shape-rendering="crispEdges"'), true);
assert.equal(svgFallback, renderDiodSvg("armed", 1));
```
Also assert `.diod-stage` renders inside `renderDiodePane` for `live`, `forward`, `confirm`, and `blocked`, update `test_te_carbon_dark_tokens_and_anti_goals` to include `src/diode_sprite.js` in its banned-token & `border-radius: 0` scans, and assert `dist/app.js` includes `renderDiodSvg`.

- [ ] **Step 2: Run frontend test suite to verify RED failure**

Run: `node mux/web/tests/frontend_check.mjs`
Expected: FAIL (`ERR_MODULE_NOT_FOUND` for `../src/diode_sprite.js`).

- [ ] **Step 3: Implement `diode_sprite.js`, integrate into `diode_pane.js`, `terminal.css`, `build.mjs`, and rebuild `dist/`**

- Write `mux/web/src/diode_sprite.js` with exact `20x14` `DIOD_FRAMES` matching `diodelib/sprite.py`, `resolveDiodState`, and `renderDiodSvg`.
- In `mux/web/src/diode_pane.js`: render `<div class="diod-stage ${isWarning ? "amber" : ""}" data-diod-state="${diodState}">${renderDiodSvg(diodState, tick)}<div class="diod-cap">DIOD · ${diodLabel}</div></div>` cleanly inside `.cnode.chamber` (where `diodLabel` maps `armed -> "ARMED"`, `forward -> "FWD V>Vth"`, `hold -> "V<Vth HOLD"`, `blocked -> "R-BLOCK"`).
- In `mux/web/styles/terminal.css`: style `.diod-stage` (`background: var(--color-ink-black)`, `border: 1px solid var(--color-hairline)`, zero `border-radius`, centered pixel SVG + monospace uppercase caption; `.diod-stage.amber` border/caption highlighted in `--color-amber`).
- Add `"src/diode_sprite.js"` to `mux/web/build.mjs` and run `node mux/web/build.mjs`.

- [ ] **Step 4: Run frontend and Rust suites to verify GREEN**

Run: `node mux/web/tests/frontend_check.mjs && cargo test --manifest-path mux/Cargo.toml`
Expected: `ALL FRONTEND TESTS PASSED (10/10)` and `cargo test` `29 passed; 0 failed`.

- [ ] **Step 5: Commit Task 2**

```bash
git add mux/web/src/diode_sprite.js mux/web/src/diode_pane.js mux/web/styles/terminal.css mux/web/build.mjs mux/web/dist/app.js mux/web/dist/app.css mux/web/dist/index.html mux/web/tests/frontend_check.mjs
git commit -m "diode: diode-mux 에어록 패인에 실시간 Diod 도트 애니메이션 반영"
```

---

### Task 3: Documentation Pixel Showcase SVG, README Sync & Full Verification

**Files:**
- Create: [mux/docs/img/diod-mascot.svg](../../../docs/img/diod-mascot.svg)
- Modify: [README.md](../../../../README.md) (embed `mux/docs/img/diod-mascot.svg` card below banner/architecture and update `테스트 <N>`)
- Modify: [mux/README.md](../../../README.md) (embed `docs/img/diod-mascot.svg` showing Diod's 4 action states in airlock)
- Modify: [tests/test_skeleton.py](../../../../tests/test_skeleton.py#L440-L478) (expect `"diod-mascot.svg"` in `expected_assets` + enforce cross-language parity between `diodelib.sprite.FRAMES` and `mux/web/src/diode_sprite.js` `DIOD_FRAMES`)
- Commit existing design/plan docs: [2026-12-06-diod-pixel-mascot-design.md](../specs/2026-12-06-diod-pixel-mascot-design.md) & `mux/docs/superpowers/plans/2026-12-06-diod-pixel-mascot-plan.md`

**Interfaces:**
- Consumes: `diodelib.sprite` (`WIDTH`, `HEIGHT`, `STATES`, `CELL_COLORS`, `FRAMES`, `rects_of`) and `confirm.PALETTE`.
- Produces: `mux/docs/img/diod-mascot.svg` rendered cleanly in TE Carbon Dark (`#0f0e12` background canvas, `#000000` OLED viewports, `#26252b` 1px borders, zero rounded corners `rx`/`ry`, monospace captions, top 3-character strip showing `Clawd` ↔ `Diod` ↔ `opencode`, and 4 action cards for `ARMED` · `FORWARD` · `VTH HOLD` · `BLOCKED`).

- [ ] **Step 1: Add parity & SVG asset assertions in `tests/test_skeleton.py` (TDD RED)**

Extend `test_mux_readme_and_dark_svg_assets` in `tests/test_skeleton.py` to:
- Add `"diod-mascot.svg"` to `expected_assets`.
- Parse `mux/web/src/diode_sprite.js` (`DIOD_FRAMES`) via regex/JSON or lightweight JS parser in Node/Python and assert exact matrix equality (`frame 0` and `frame 1` for all 4 states) with `diodelib.sprite.FRAMES`! (Note: Python AST parity check keeps `unittest` 100% Node-free by extracting the 4 JSON-compatible arrays from `DIOD_FRAMES`.)

- [ ] **Step 2: Run `tests.test_skeleton` to verify RED failure**

Run: `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest tests.test_skeleton`
Expected: FAIL (`AssertionError: ['diod-mascot.svg']` missing).

- [ ] **Step 3: Generate `mux/docs/img/diod-mascot.svg` from `diodelib.sprite` and update `README.md` / `mux/README.md`**

- Generate deterministic crisp-edge SVG at `mux/docs/img/diod-mascot.svg` (`viewBox="0 0 920 340"`) using `diodelib.sprite.rects_of` (guaranteed pixel-identical to code, `http://www.w3.org/2000/svg` only, zero `rx`/`ry`, zero red hues, `< 100 KB`).
- Embed `<img src="mux/docs/img/diod-mascot.svg" ...>` in `README.md` (keeping single `docs/img/diode-banner.png` exception + exact descriptive `alt` text `> 10` chars + zero emoji/wide symbols) and `<img src="docs/img/diod-mascot.svg" ...>` in `mux/README.md`.
- Run full `unittest` with macOS `realpath` `python` shim to obtain exact test count `<N>` and update `README.md` line 18 `테스트 <N>`.

- [ ] **Step 4: Run full verification gates (Python + `diode_check` + `kit` + Rust + frontend)**

Run:
```bash
PYTHONDONTWRITEBYTECODE=1 python3 tools/diode_check.py --strict
PYTHONDONTWRITEBYTECODE=1 python3 kit/leak_rate.py --self-test --with-checker
PYTHONDONTWRITEBYTECODE=1 python3 kit/bundle_corpus.py --self-test
node mux/web/tests/frontend_check.mjs
cargo test --manifest-path mux/Cargo.toml
```
And run full `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests` (with temp `python -> os.path.realpath(sys.executable)` symlink on `PATH` on macOS).
Expected: `diode_check --strict` `위반 0 · 결과: OK`, `leak_rate` `40/40 · 120/120`, `bundle_corpus` `38/38 · 103/103`, `frontend_check.mjs` `10/10 PASS`, `cargo test` `29 passed`, `unittest` `OK` with exact count matching `README.md`.

- [ ] **Step 5: Commit Task 3**

```bash
git add mux/docs/img/diod-mascot.svg README.md mux/README.md tests/test_skeleton.py mux/docs/superpowers/specs/2026-12-06-diod-pixel-mascot-design.md mux/docs/superpowers/plans/2026-12-06-diod-pixel-mascot-plan.md
git commit -m "diode: Diod 액션 도식 SVG 추가 및 README · 문서 검증 동기화"
```
