# Diode × diode-mux Teenage Engineering Carbon Dark UI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Unify all `Diode` Python `tkinter` windows (`confirm.py`, `policy_window.py`, `speak.py`), `mux` PTY ANSI banners/theme, and the `mux/web/` browser application under a single 100% dark Teenage Engineering Carbon Dark design system (`#0f0e12` / `#000000` / `#f6f8f7` / `#b2b2b2` / `#26252b` + rationed `#f0a800` amber, zero red, zero radius, hairline weights `100`/`300`).

**Architecture:** First, amend the constitutional design rule (`RULES.md` W-10 and `AGENTS.md`) in its own commit so downstream UI changes obey the repository's constitution. Second, update `diodelib/confirm.py`'s shared `PALETTE` and the three `TkView` implementations (`confirm.py`, `policy_window.py`, `speak.py`) plus their AST/color tests while preserving every security invariant and pinned Korean widget label. Third, overhaul `mux/web/` (`index.html`, `terminal.css`, `pty_pane.js`, `diode_pane.js`, `overview_pane.js`, `app.js`) and `mux/src/ws.rs`, bundle `mux/web/dist/`, rebuild `diode-mux` (re-embedding the updated `Diode` archive), and verify both automated checks and live browser visuals.

**Architecture Diagram:**

```mermaid
flowchart TD
    subgraph "1. Constitution"
        R["RULES.md (W-10)"] --> A["AGENTS.md"]
        R --> TS["tests/test_skeleton.py"]
    end

    subgraph "2. Diode Python tkinter Windows"
        CP["diodelib/confirm.py (PALETTE + TkView)"] --> PW["diodelib/policy_window.py (TkView)"]
        CP --> SP["diodelib/speak.py (TkView)"]
        CP --> TC["tests/test_confirm.py · test_policy_window.py · test_speak.py"]
    end

    subgraph "3. diode-mux Web + PTY + Embedded Bundle"
        CSS["mux/web/styles/terminal.css"] --> DIST["mux/web/dist/ (build.mjs)"]
        JS["mux/web/src/*.js + index.html"] --> DIST
        WS["mux/src/ws.rs (PTY ANSI banners)"] --> BIN["diode-mux binary"]
        DIST --> BIN
        CP --> BIN
        PW --> BIN
        SP --> BIN
    end
```

**Tech Stack:** Python 3.8+ standard library (`tkinter`, `unittest`, `ast`), Vanilla ES Modules + CSS Custom Properties (`@xterm/xterm` 5.5 bundled offline via `mux/web/build.mjs`), Rust (`axum`, `tokio`, `cargo test`).

**Spec:** [2026-11-29-te-dark-ui-design.md](../../../mux/docs/superpowers/specs/2026-11-29-te-dark-ui-design.md)

## Global Constraints

- **Constitutional commit order (`RULES.md`):** Modifying W-10 requires committing `RULES.md` + `AGENTS.md` BEFORE committing code that uses the new palette.
- **Palette (5 neutrals + 1 rationed state color, zero red):** `carbon: #0f0e12`, `carbon1: #17161c`, `hairline: #26252b`, `black: #000000`, `dim: #66656d`, `graphite: #b2b2b2`, `mist: #f6f8f7`, and sole chromatic state color `amber: #f0a800` (`amber_dim: #332505`). Never use red, crimson, cyan, violet, or emerald anywhere in `diodelib/` or `mux/web/`.
- **Zero-radius & flat elevation:** `border-radius: 0px`, `box-shadow: none`, `backdrop-filter: none`, zero CSS gradients across every component.
- **Web typography & spacing:** `--font-te-20` / `--font-te-40` offline local stack; `font-weight: 100` for body/labels/tables/links (`13px` floor, `line-height: 1.5`) and `font-weight: 300` for `19px` / `24px` / `26px` / `40px` headings and numeric readouts; never use `font-weight > 300` or `<b>`/`<strong>` in `mux/web/` UI chrome; left-align all body text; spacing scale `15px`, `22px`, `33px`, `66px`.
- **100% offline (`W-03`) & public-repo hygiene (`W-04` · `W-12`):** Zero external URLs/CDNs/Google Fonts in `.py`/`.js`/`.html`/`.css`; zero secrets or personal paths (`/Users/...`); zero emojis or 2-cell wide symbols (`\u2713`, `\u26a0`, `\u2605`, `U+1F000..U+1FAFF`).
- **Pinned `Diode` invariants (`docs/STYLE.md` §6 & AST tests):** Keep Python 3.8 syntax (`ast.parse(..., feature_version=(3, 8))`), `docs/img/diode-banner.png` exception wording in `RULES.md`, exact Korean window titles (`Diode - 승인`, `Diode - 정책`, `Diode - 말 봉인`), exact button/field labels, `policy_window.py` symbol allowlist (`· › ‼ ● ○`), `speak.py` symbol allowlist (`· › ‼`), and zero hex literals outside `confirm.PALETTE` in `policy_window.py` and `speak.py`.
- **Commit format (`S-08`):** Korean `diode: 무엇 · 무엇` on branch `feat/merge-diode-mux`; keep `README.md` `테스트 N` synchronized whenever Python `unittest` count changes (`tools/diode_check.py --strict`).

## Review Focus

1. **`policy_window.py` / `speak.py` non-ASCII character allowlist violation:** Adding box-drawing or arrow glyphs (`─`, `▶`, `△`) into `policy_window.py` or `speak.py` breaks `test_no_emoji_or_wide_symbols_and_only_the_design_symbols` (`extra <= {"·", "›", "‼", "●", "○"}` in `policy_window.py` and `{"·", "›", "‼"}` in `speak.py`) -> Task 2 keeps existing symbols only and runs all three AST symbol tests.
2. **Tkinter 16-bit RGB rounding drift on `winfo_rgb`:** X11/macOS `winfo_rgb` converts `#0F0E12` or `#332505` slightly when shifted `>> 8`, causing overly tight HSV hue checks to fail -> Task 2 tests `color_ok(r, g, b)` against both hex strings and simulated `±1` RGB channel rounding, while strictly rejecting red/pink/green/blue hues.
3. **Top nav (`#te-nav`) breaking `TmuxKeymap` modal trap or stealing PTY keyboard focus:** Clicking top-nav buttons (`split v`, `split h`, `diode`, `help`, `shutdown`) while a modal is open or leaving focus on `<button>` after splitting -> Task 3 disables/guards top-nav actions when `state.modal` is open, blurs nav buttons to refocus the active PTY pane, and tests keymap + DOM invariants in `frontend_check.mjs`.
4. **`renderDiodePane` 450ms tick resetting scroll position or reintroducing `<b>` / `font-weight: 700`:** Periodic re-renders in `diode_pane.js` must keep `scrollTop` intact and contain zero `<b>` tags or `700` weights -> Task 3 pins both in `frontend_check.mjs`.
5. **Narrow `375px` viewport horizontal overflow from `66px` padding or 8-icon top nav:** Desktop `66px` catalogue padding or rigid nav widths can cause `scrollWidth > innerWidth` at `375px` -> Task 3 & Task 4 test responsive collapse (`?vp=375` and `375×812` headless viewport) with `scrollWidth <= innerWidth`.

---

### Task 1: Amend Constitutional Design Rule (`RULES.md` W-10 & `AGENTS.md`)

**Files:**
- Modify: [RULES.md](../../../RULES.md#L48-L51) and [RULES.md](../../../RULES.md#L114-L120)
- Modify: [AGENTS.md](../../../AGENTS.md#L24-L27)
- Test: [test_skeleton.py](../../../tests/test_skeleton.py#L436-L442)

**Interfaces:**
- Consumes: Constitutional amendment rule in [RULES.md](../../../RULES.md#L30-L35)
- Produces: Updated W-10 rule authorizing the Teenage Engineering Carbon Dark palette (`#0f0e12`, `#000000`, `#f6f8f7`, `#b2b2b2`, `#26252b` + `#f0a800` amber, zero red) across `Diode` windows and `mux/`, while keeping the `docs/img/diode-banner.png` single-banner exception intact.

- [ ] **Step 1: Add W-10 Carbon Dark clause assertion to `tests/test_skeleton.py`**

In [test_skeleton.py](../../../tests/test_skeleton.py#L436-L442), extend `test_w10_exception_names_the_one_banner` so it also verifies that `RULES.md` states the Carbon Dark + single amber rule and zero-red prohibition:

```python
    def test_w10_exception_names_the_one_banner(self):
        rules = read("RULES.md")
        self.assertEqual(rules.count("docs/img/diode-banner.png"), 1)        # 예외는 이 한 장뿐
        self.assertRegex(rules, r"한 장에만 (걸린다|적용되는 예외)")
        self.assertIn("빨강은 쓰지 않습니다", rules)
        self.assertIn("호박색", rules)
        self.assertTrue(os.path.isfile(os.path.join(ROOT, "docs", "img", "diode-banner.png")))
        self.assertEqual(sorted(os.listdir(os.path.join(ROOT, "docs", "img"))), ["diode-banner.png"])   # 예외가 슬그머니 늘지 않게
```

- [ ] **Step 2: Run `test_skeleton.py` to verify it fails**

Run: `python3 -m unittest tests.test_skeleton.TestDocs.test_w10_exception_names_the_one_banner -v`
Expected: FAIL with `AssertionError: '호박색' not found`

- [ ] **Step 3: Update W-10 in `RULES.md` and `AGENTS.md`**

Update [RULES.md](../../../RULES.md) (`채택표` W-10 row and `### W-10 디자인은 하나`) and [AGENTS.md](../../../AGENTS.md) (`- W-10 **디자인은 하나**`):

```diff
--- a/RULES.md
+++ b/RULES.md
@@ -46,7 +46,7 @@
 | W-07 | 바꾸기 전에 보여 준다 | 채택 — 전송 승인 창(confirm window)이 전부 |
 | W-08 | 설치는 에이전트가, 되돌릴 수 있게 | 채택 — 플러그인 설치 절차 · 설치 경로 준수 |
 | W-09 | 이름을 바꾸면 데려간다 | 채택 — 공개 후에는 `diode` 이름을 바꾸지 않음 |
-| W-10 | 디자인은 하나 | 채택 — works `DESIGN.md`는 링크로만 참조 |
+| W-10 | 디자인은 하나 | **변경** — 소형 하드웨어 계측기 다크 카본 규격(무채색 + 단일 호박색 · 빨강 금지 · 사용자 결정 2026-11-29) · 문서 구성은 works `DESIGN.md` 참조 |
 | W-11 | 약속은 CI가 지킨다 | 채택 + 자체 검증 스크립트 |
 | W-12 | 공개 저장소다 | 채택 |
@@ -112,9 +112,9 @@
 ### W-10 디자인은 하나
-- 승인 창과 문서 이미지는 works의 [DESIGN.md](https://github.com/leebobegogigug-blip/Works/blob/13e56a0a5801da56dc18523363cd219ebf6d2e21/docs/DESIGN.md)를 따릅니다. 색상은 네이비와 라임 두 계열만 쓰고 나머지는 무채색(회색 계열)을 사용합니다. **빨강은 쓰지 않습니다.** 걸린 항목을 강조할 때는 라임 · 네이비 · 글씨 굵기를 활용합니다.
+- 승인 창 · 정책 창 · 말 봉인 창과 `mux/` 화면은 소형 하드웨어 계측기(Teenage Engineering 류) 다크 카본 규격을 따릅니다(사용자 결정 · 2026-11-29). 표면과 글자는 카본 다크 무채색 계열만 쓰고, 유채색은 보류 · 차단 · 경고 · 가명 토큰을 알리는 단일 호박색(amber) 하나만 사용합니다. **빨강은 쓰지 않습니다.** 모서리 둥글기 · 그림자 · 그라데이션을 두지 않고 직선 구분선으로 구획하며, 문서 구성 원칙은 works의 [DESIGN.md](https://github.com/leebobegogigug-blip/Works/blob/13e56a0a5801da56dc18523363cd219ebf6d2e21/docs/DESIGN.md)를 참조합니다.
 - **예외 — README 대표 그림 한 장**(`docs/img/diode-banner.png`): 설명용 일러스트이므로 위 색상 규칙의 예외로 둡니다(사용자 결정 · 2026-11-06). 이 한 장에만 적용되는 예외이며, 승인 창 · 도표 · 새 그림은 규칙을 그대로 따릅니다. 그림을 교체할 때도 같은 위치를 쓰되 README의 "각 제품의 공식 그림이 아니다" 고지는 유지합니다.
-- 이 저장소의 문서는 색상 팔레트 값이나 원칙을 복사하지 않고 위 링크로만 참조합니다(고정 커밋 SHA 사용). 검사기는 색상을 판별하지 못하므로 리뷰 시 눈으로 확인합니다.
+- 이 저장소의 일반 문서는 works `DESIGN.md` 원문을 복사하지 않고 위 고정 커밋 링크로만 참조합니다. 자체 검증 스크립트는 색상을 판별하지 못하므로 화면 테스트와 리뷰에서 함께 확인합니다.
```

And in [AGENTS.md](../../../AGENTS.md#L25):
```diff
-- W-10 **디자인은 하나** — works `DESIGN.md` 준수 · 네이비 · 라임 · 회색 · 빨강 금지(예외: README 대표 그림 `docs/img/diode-banner.png` 한 장)
+- W-10 **디자인은 하나** — 다크 카본 무채색 + 단일 호박색 · 직선 0px · 빨강 금지 · 문서 구성은 works `DESIGN.md` 참조(예외: README 대표 그림 `docs/img/diode-banner.png` 한 장)
```

- [ ] **Step 4: Run `test_skeleton.py` and `diode_check.py --strict` to verify pass**

Run: `python3 -m unittest tests.test_skeleton -v && python3 tools/diode_check.py --strict`
Expected: `OK` and `위반 0` / `결과: OK`

- [ ] **Step 5: Commit constitutional amendment first**

```bash
git add RULES.md AGENTS.md tests/test_skeleton.py
git commit -m "diode: RULES W-10 · AGENTS 에 다크 카본 계측기 디자인 규격 반영"
```

---

### Task 2: Overhaul `Diode` Python `tkinter` Windows (`confirm.py` · `policy_window.py` · `speak.py`)

**Files:**
- Modify: [confirm.py](../../../diodelib/confirm.py#L55) and [confirm.py](../../../diodelib/confirm.py#L112-L122) and [confirm.py](../../../diodelib/confirm.py#L874-L1154)
- Modify: [policy_window.py](../../../diodelib/policy_window.py#L33) and [policy_window.py](../../../diodelib/policy_window.py#L65) and [policy_window.py](../../../diodelib/policy_window.py#L742-L746) and [policy_window.py](../../../diodelib/policy_window.py#L1002-L1356)
- Modify: [speak.py](../../../diodelib/speak.py#L40) and [speak.py](../../../diodelib/speak.py#L74) and [speak.py](../../../diodelib/speak.py#L110-L114) and [speak.py](../../../diodelib/speak.py#L679-L922)
- Test: [test_confirm.py](../../../tests/test_confirm.py#L1284-L1291), [test_policy_window.py](../../../tests/test_policy_window.py#L1615-L1622), [test_speak.py](../../../tests/test_speak.py#L750-L758)

**Interfaces:**
- Consumes: W-10 Carbon Dark rule from Task 1.
- Produces:
  - `confirm.PALETTE`: `{"carbon": "#0F0E12", "carbon1": "#17161C", "hairline": "#26252B", "black": "#000000", "dim": "#66656D", "graphite": "#B2B2B2", "mist": "#F6F8F7", "amber": "#F0A800", "amber_dim": "#332505"}` shared by `policy_window.PALETTE` and `speak.PALETTE`.
  - Updated `TkView` styling across all 3 windows with zero changes to `ConfirmSession`, `PolicySession`, `SpeakSession`, function signatures, or pinned Korean labels.

- [ ] **Step 1: Update color predicate & palette assertions in `test_confirm.py`, `test_policy_window.py`, and `test_speak.py`**

Replace `color_ok(r, g, b)` and token-tag color checks in all three test files so they require Carbon Dark neutrals (`sat < 0.22` when `val <= 0.18` for `#0F0E12`/`#17161C`/`#26252B`, or `(max - min) / 255 < 0.08` for grays/mist/black) OR the single amber hue (`36 <= hue <= 50`), explicitly rejecting red/pink/lime/navy hues, and testing `±1` RGB rounding tolerance (Review Focus #2):

```python
def color_ok(r, g, b):
    hi, lo = max(r, g, b), min(r, g, b)
    if (hi - lo) / 255.0 < 0.08:
        return True
    h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
    hue = int(round(h * 360)) % 360
    # Dark Carbon surfaces (#0F0E12, #17161C, #26252B) have subtle violet cast at very low luminance
    if v <= 0.20 and s <= 0.30 and 230 <= hue <= 285:
        return True
    # Sole chromatic accent: Teenage Engineering Amber (#F0A800 / #332505)
    return 35 <= hue <= 50
```

Also update:
- `test_confirm.py`: `self.assertEqual(text.tag_cget("token", "background").lower(), confirm.PALETTE["amber"].lower())` and add a check inside `test_colors_are_navy_lime_or_gray_never_red` (keep method names or add assertions so test count stays explicit; verify `not color_ok(220, 38, 38)` and `±1` channel Perturbation on every `confirm.PALETTE` entry passes `color_ok`).
- `test_policy_window.py`: update `color_ok` and assert `not color_ok(220, 38, 38)` and `set(pw.PALETTE) == {"carbon", "carbon1", "hairline", "black", "dim", "graphite", "mist", "amber", "amber_dim"}`.
- `test_speak.py`: update `color_ok` and `self.assertEqual(self.w["sealed"].tag_cget("token", "background").lower(), confirm.PALETTE["amber"].lower())`.

- [ ] **Step 2: Run the three test modules to verify they fail against the old navy/lime palette**

Run: `python3 -m unittest tests.test_confirm.TestNoWayAround.test_colors_are_navy_lime_or_gray_never_red tests.test_policy_window.TestNoWayAround.test_colors_are_navy_lime_or_gray_never_red tests.test_speak.TestNoWayAround.test_python38_syntax_colors_and_symbols -v`
Expected: FAIL on old `#002341` (`navy`) / `#6ABA23` (`lime`).

- [ ] **Step 3: Implement Carbon Dark `PALETTE` and `TkView` styling in `confirm.py`, `policy_window.py`, and `speak.py`**

> [!IMPORTANT]
> Preserve ALL security/AST invariants:
> - Zero `#RRGGBB` literals in `policy_window.py` and `speak.py` (all colors indexed via `c[...]` / `PALETTE[...]`).
> - Do NOT introduce any non-ASCII symbol outside `{"·", "›", "‼", "●", "○"}` in `policy_window.py` or `{"·", "›", "‼"}` in `speak.py`.
> - Keep `weight="normal"` for `"body"`, `"small"`, `"chip"`, `"button"`, `"title"` fonts (light/clean instrument register; `"strong"` may stay `bold=False` or `normal` except `confirm.py`'s `hidden` tag if needed — `test_confirm.py` line 1450 checks `w["title"].winfo_reqheight() > w["info"].winfo_reqheight()`, which holds because `title` pixel size `26`/`32` > `small` `13`/`16`).

Exact palette & mapping across the three files:
- **`diodelib/confirm.py`**:
  - `PALETTE` as defined in Interfaces above.
  - Root & content zone: `root.configure(bg=c["carbon"])`, `head` & `foot` `bg=c["carbon"]`, `zone` & `spec` `bg=c["carbon"]`, `tk.Text` & `tk.Listbox` `bg=c["black"]`, `fg=c["mist"]`, `highlightthickness=1`, `highlightbackground=c["hairline"]`, `highlightcolor=c["mist"]`, `selectbackground=c["amber_dim"]`, `selectforeground=c["mist"]`.
  - Scrollbars: `bg=c["carbon1"]`, `troughcolor=c["black"]`, `activebackground=c["graphite"]`.
  - Tags: `token` -> `background=c["amber"]`, `foreground=c["black"]`; `hidden` -> `background=c["mist"]`, `foreground=c["black"]`.
  - Chips (`_chip`): default `bg=c["carbon1"]`, `fg=c["graphite"]`; `out` direction header chip -> `(c["mist"], c["black"])`, `dispatch` -> `(c["carbon1"], c["mist"])`; `AUTO != "0"` and `V<Vth` -> `(c["amber"], c["black"])`.
  - Buttons (`_button`, `_style`): `highlightthickness=1`, `highlightbackground=c["hairline"]`, `highlightcolor=c["mist"]`. Enabled `accent=True` (`[보내기]`/`[넘기기]`/`[복사]`): `bg=c["mist"]`, `fg=c["black"]`, `activebackground=c["amber"]`, `activeforeground=c["black"]`. Enabled secondary (`[고치기]`, `[버리기]`): `bg=c["carbon1"]`, `fg=c["mist"]`, `activebackground=c["hairline"]`, `activeforeground=c["mist"]`. Disabled: `bg=c["carbon1"]`, `fg=c["dim"]`, `disabledforeground=c["dim"]`.
  - Check/notice/status text colors: `check_ok` -> `c["mist"]`, blocked/alert -> `c["amber"]`, subtitle/notes -> `c["graphite"]`, timer -> `c["graphite"]`.
- **`diodelib/policy_window.py`**:
  - `_CHIPS = {"": ("EDIT", "carbon1", "graphite"), "info": ("EDIT", "carbon1", "mist"), "ok": ("OK", "mist", "black"), "alert": ("ERR", "amber", "black"), "ask": ("ASK", "amber", "black")}`
  - `_STATUS_FG = {"": "graphite", "info": "mist", "ok": "mist", "alert": "amber", "ask": "amber"}`
  - Surfaces: `root`, `head`, `canvas`, `inner`, `zone`, `bar`, `foot` -> `c["carbon"]`; `tk.Text` & `tk.Entry` -> `bg=c["black"]`, `fg=c["mist"]`, `insertbackground=c["amber"]`, `highlightthickness=1`, `highlightbackground=c["hairline"]`, `highlightcolor=c["mist"]`, `selectbackground=c["amber_dim"]`, `selectforeground=c["mist"]`.
  - Tags: `hidden` -> `background=c["mist"]`, `foreground=c["black"]`; `bad` -> `background=c["amber"]`, `foreground=c["black"]`.
  - Toggles (`_toggle`, `_sync_toggle`): `bg=c["carbon1"]`, `selectcolor=c["black"]`, `highlightthickness=1`, `highlightbackground=c["hairline"]`, `highlightcolor=c["mist"]`, `fg=c["mist"] if on else c["graphite"]`.
- **`diodelib/speak.py`**:
  - `_CHIPS = {"": ("SPEAK", "carbon1", "graphite"), "info": ("SPEAK", "carbon1", "mist"), "ok": ("OK", "mist", "black"), "alert": ("ERR", "amber", "black"), "ask": ("ASK", "amber", "black")}`
  - `_STATUS_FG = {"": "graphite", "info": "mist", "ok": "mist", "alert": "amber", "ask": "amber"}`
  - Surfaces & boxes matching `confirm.py` (`carbon` frames, `black` `tk.Text` cutouts with `1px` `hairline` border, `amber` cursor & `token` tag, `amber` `V<Vth` `check_chip` when blocked).

- [ ] **Step 4: Run Python test suites and `diode_check.py --strict`**

Run: `python3 -m unittest tests.test_confirm tests.test_policy_window tests.test_speak tests.test_derive_flow tests.test_skeleton -v && python3 tools/diode_check.py --strict`
Expected: 0 failures, `위반 0`, `결과: OK` (if any new `test_*` method was added, update `README.md` `테스트 N` to match `count_tests`).

- [ ] **Step 5: Commit `Diode` `tkinter` Carbon Dark overhaul**

```bash
git add diodelib/confirm.py diodelib/policy_window.py diodelib/speak.py tests/test_confirm.py tests/test_policy_window.py tests/test_speak.py README.md
git commit -m "diode: 승인 · 정책 · 말 봉인 tkinter 창을 다크 카본 테마로 개편"
```

---

### Task 3: Overhaul `mux/web/` Browser UI & `mux/src/ws.rs` PTY Theme/Banners

**Files:**
- Modify: [index.html](../../../mux/web/index.html)
- Modify: [terminal.css](../../../mux/web/styles/terminal.css)
- Modify: [pty_pane.js](../../../mux/web/src/pty_pane.js)
- Modify: [diode_pane.js](../../../mux/web/src/diode_pane.js)
- Modify: [overview_pane.js](../../../mux/web/src/overview_pane.js)
- Modify: [app.js](../../../mux/web/src/app.js)
- Modify: [ws.rs](../../../mux/src/ws.rs#L186-L285)
- Modify: [README.md](../../../mux/README.md)
- Test: [frontend_check.mjs](../../../mux/web/tests/frontend_check.mjs)

**Interfaces:**
- Consumes: Spec tokens & layout rules in [2026-11-29-te-dark-ui-design.md](../../../mux/docs/superpowers/specs/2026-11-29-te-dark-ui-design.md#L106-L238); existing `mux_tree.js`, `keymap.js`, `b64.js`, and WebSocket JSON message schema (`hello`, `snapshot`, `attach`, `input`, `resize`, `spawn`, `respawn`, `kill`, `shutdown`, `telemetry`).
- Produces: Rebuilt `mux/web/dist/{index.html,app.css,app.js}` embedded by `mux/src/assets.rs` and updated `diode-mux` release binary (which also re-packages Task 1–2 `Diode` files via `mux/build.rs`).

- [ ] **Step 1: Add failing Teenage Engineering Carbon Dark tests to `mux/web/tests/frontend_check.mjs`**

Extend [frontend_check.mjs](../../../mux/web/tests/frontend_check.mjs) with `test_te_carbon_dark_tokens_and_anti_goals()` asserting:
1. `styles/terminal.css` defines exact TE tokens `--color-carbon: #0f0e12`, `--color-ink-black: #000000`, `--color-canvas-mist: #f6f8f7`, `--color-graphite: #b2b2b2`, `--color-hairline: #26252b`, `--color-amber: #f0a800`, `--font-weight-thin: 100`, `--font-weight-light: 300`, `--text-caption: 13px`, `--text-heading-lg: 40px`, `--spacing-15: 15px`, `--spacing-22: 22px`, `--spacing-33: 33px`, `--spacing-66: 66px`.
2. Zero banned neon/red tokens or styles in `styles/terminal.css`, `src/app.js`, `src/diode_pane.js`, `src/overview_pane.js`, `src/pty_pane.js`: no `--crimson`, `--cyan`, `--violet`, `--emerald`, `#fb7185`, `#22d3ee`, `#c084fc`, `#34d399`, no `linear-gradient` / `radial-gradient`, no `font-weight: 700` / `font-weight: bold`, no `<b>` tags, and no ASCII box corners (`╔`, `╗`, `╚`, `╝`, `┌──`, `└──`).
3. `index.html` mounts `<header class="te-nav" id="te-nav">`, `<main class="mux-stage" id="mux-stage">`, and `<footer class="tmux-bar" id="tmux-bar">`.
4. `renderDiodePane` renders an amber warning SVG callout (`class="te-amber-callout"`) when `mode === "confirm"` or `mode === "blocked"`, and omits `.te-amber-callout` when `mode === "forward"`.
5. `XTERM_THEME` in `pty_pane.js` uses `background: "#000000"`, `foreground: "#f6f8f7"`, `cursor: "#f0a800"`, and zero red hexes (`red` mapped to `#f0a800`).

- [ ] **Step 2: Run `frontend_check.mjs` to verify it fails**

Run: `node mux/web/tests/frontend_check.mjs`
Expected: FAIL on missing `--color-carbon: #0f0e12` / existing neon tokens.

- [ ] **Step 3: Implement `index.html`, `terminal.css`, `pty_pane.js`, `diode_pane.js`, `overview_pane.js`, `app.js`, and `ws.rs`**

Implement each file to match Section 5.1–5.2 of the spec:
- **[index.html](../../../mux/web/index.html)**: Add `<header class="te-nav" id="te-nav" aria-label="primary navigation"></header>` above `#mux-stage`; update `<title>` to `diode — mux`.
- **[terminal.css](../../../mux/web/styles/terminal.css)**:
  - Define `:root` tokens (`#0f0e12`, `#000000`, `#f6f8f7`, `#b2b2b2`, `#26252b`, `#17161c`, `#66656d`, `#f0a800`, `--font-te-20`, `--font-te-40`, `--font-mono`, weights `100`/`300`, type scale `13px`/`19px`/`24px`/`26px`/`40px`, spacing `15px`/`22px`/`33px`/`66px`, `0px` radii).
  - Add offline `@font-face` aliases mapping `'te-20'` and `'te-40'` (`font-weight: 100` -> `local("te-20 Thin"), local("Inter Thin"), local("Helvetica Neue Thin"), local("Segoe UI Light"), local("Apple SD Gothic Neo Thin")`; `font-weight: 300` -> `local("te-20 Light"), local("Inter Light"), local("Helvetica Neue Light"), local("Segoe UI Light"), local("Apple SD Gothic Neo Light")`).
  - Style `.te-nav` (`60px` height on `#0f0e12`, `1px solid #26252b` bottom border, `24px` `weight 300` wordmark left, `15px`-gapped `20×20px` `1px`-stroke SVG + `13px` `weight 100` nav buttons right), `.mux-divider` (`3px` hit target with `1px` `#26252b` hairline center rule; `#f0a800` on hover/drag), `.mux-pane` (`0px` internal padding, `1px solid #26252b` inactive top border, `1px solid #f6f8f7` focused top border), `.pane-bar` (`28px` `#0f0e12`, `13px` `weight 100`), `.diode-tui` (`#0f0e12` datasheet, `.diode-tui > * { flex-shrink: 0; }`, `40px`/`26px` `weight 300` `.rcell-val`, `.te-amber-callout` `#f0a800` background + `#000000` ink), `.overview-tui` (`max-width: 1200px`, `padding: 33px 66px`, `.te-grid-3` with `22px` column gap + `1px solid #26252b` vertical rules), `.te-shutdown-triangle` (`#f0a800` panel, `#000000` ink, text-only `cancel` + solid `#000000` `#f6f8f7` `shutdown` button), `.tmux-bar` (`33px` `#0f0e12` footer), and `@media (max-width: 720px)` / `body.vp-375` responsive rules (`padding: 15px`, single-column `.te-grid-3`, `2×2` `.readout-4`, compact wrap on `.te-nav` & `.tmux-bar` so `scrollWidth <= innerWidth`).
- **[pty_pane.js](../../../mux/web/src/pty_pane.js)**:
  - Set `XTERM_THEME` to `background: "#000000"`, `foreground: "#f6f8f7"`, `cursor: "#f0a800"`, `cursorAccent: "#000000"`, `selectionBackground: "rgba(246, 248, 247, 0.18)"`, monochrome neutrals (`#0f0e12`, `#66656d`, `#b2b2b2`, `#d4d6d8`, `#f6f8f7`) + amber (`red: "#f0a800"`, `brightRed: "#f5be41"`, `yellow: "#f0a800"`, `brightYellow: "#f5be41"`), `fontSize: 13`, `lineHeight: 1.35`.
- **[diode_pane.js](../../../mux/web/src/diode_pane.js)**:
  - Rebuild `SIM_SCENARIOS`, `buildViewModel`, and `renderDiodePane` using pure `13px` `weight 100` / `26px`–`40px` `weight 300` semantic HTML (`<span>`/`<div>`, zero `<b>`, zero ASCII box frames), `1px` ruled `01 pn-junction` 3-column diagram, `.te-amber-callout` warning triangle banner when `vm.confirm > 0 || vm.blocked || !vm.roomOk` (in `confirm` / `blocked` / degraded `live`), `02 mask & seal x-ray`, `03 d1–d8 gates & internal agent`, and `04 airlock audit`, preserving `scrollTop` across ticks.
- **[overview_pane.js](../../../mux/web/src/overview_pane.js)**:
  - Render the `1200px` TE industrial catalogue: `40px` `weight 300` `session overview` heading, `+ shell pty` / `+ opencode pty` / `+ claude gated pty` hairline buttons, `01 live pty multiplexer panes` 3-column `.te-grid-3` edge-to-edge `#000000` viewport cards with `22px` gutters and `1px` vertical dividers (`data-jump`, `data-respawn`), and `02 delegated internal agent sessions` ruled table.
- **[app.js](../../../mux/web/src/app.js)**:
  - Add `renderTopNav()` rendering `#te-nav` with `diode — mux` wordmark + 8 `20×20px` `1px`-stroke inline `<svg>` entries (`overview`, `workspace`, `split v`, `split h`, `diode`, `new win`, `help`, `shutdown`); ignore nav clicks (except closing/switching modal) when `state.modal === "stopped"`, blur clicked `<button>` and call `focusActivePane()` after workspace actions (Review Focus #3).
  - Update `renderNodeDom()`, `renderStatusBar()`, and `renderModal()` (`help` clean 2-column sheet on `#0f0e12`; `shutdown` `#f0a800` amber panel with `1px`-stroke black warning triangle + hand-stop SVG, `#sd-cancel` text button, and `#sd-yes` solid `#000000`/`#f6f8f7` button).
- **[ws.rs](../../../mux/src/ws.rs#L195-L280)** & **[mux/README.md](../../../mux/README.md)**:
  - Replace cyan `\033[1;36m` in `worker_fallback_shell_spec` with clean monochrome `\033[37m` / `\033[90m` (keeping `\033[33m` amber for `[GT-3 WARNING]` and `[DIODE GATE ...]`), and update `mux/README.md` theme note to Carbon Dark.

- [ ] **Step 4: Bundle `mux/web/dist/` and run frontend + Rust + `Diode` strict checks**

Run:
```bash
cd mux/web && npm run build && npm test
cd mux && cargo clippy --all-targets -- -D warnings && cargo test && cargo build --release
python3 tools/diode_check.py --strict
```
Expected: `ALL FRONTEND TESTS PASSED (8/8)`, `cargo clippy` 0 warnings, `cargo test` all pass (including `e2e_oneshot` verifying the newly embedded `Diode` archive!), and `diode_check.py --strict` `위반 0 · 결과: OK`.

- [ ] **Step 5: Commit `mux` Carbon Dark overhaul**

```bash
git add mux/
git commit -m "diode: mux 웹 화면 · 터미널 배너 · 내장 번들을 TE 다크 카본 테마로 개편"
```

---

### Task 4: Live Browser Visual Verification & Final Regression Gate

**Files:**
- Inspect (via visual verification subagent per `agy-fast` Rule 3): live `diode-mux` server on `127.0.0.1` across `overview`, `workspace` (`live`, `forward`, `confirm`, `blocked`), `help` modal, `shutdown` amber triangle modal, and `375px` mobile viewport.
- Update: [walkthrough.md](walkthrough.md) and [task.md](task.md)

**Interfaces:**
- Consumes: Built `mux/target/release/diode-mux` binary from Task 3 and `browser-testing` skill checklist.
- Produces: Verified screenshots stored in the artifact directory, text-only visual audit confirmation (zero layout clipping, zero horizontal overflow at `375px` and `1440px`, faithful TE Carbon Dark aesthetic), and full repository verification results for D-11 reporting.

- [ ] **Step 1: Read `browser-testing/SKILL.md` and run headless/browser visual inspection via a subagent**

Read `browser-testing/SKILL.md`, then dispatch a `self` subagent (so `.png` screenshots are NOT loaded into the main coding context per `agy-fast` Rule 3) that:
1. Starts `mux/target/release/diode-mux --no-browser` with isolated `LOCALAPPDATA`/`HOME` temp dirs.
2. Captures high-DPI screenshots at `1440×900` (`?win=overview&noanim=1`, `?scenario=forward&noanim=1`, `?scenario=confirm&noanim=1`, `?scenario=blocked&noanim=1`, `?help=1&noanim=1`, shutdown modal) and `375×812` (`?vp=375&scenario=confirm&noanim=1`) into ``.
3. Checks computed DOM metrics (`document.documentElement.scrollWidth <= window.innerWidth`, font weights `<= 300` outside `.xterm`, zero red computed colors, zero console/page errors) and visually inspects every screenshot against `2026-11-29-te-dark-ui-design.md`, returning a concise text-only report.

- [ ] **Step 2: Fix any visual or layout defects reported by the subagent (if any) and re-verify**

If the visual audit reports any contrast, alignment, truncation, or overflow defect, fix it in `mux/web/`, rebuild `npm run build && cargo build --release`, re-run the visual check until 0 defects remain, and amend/commit cleanly.

- [ ] **Step 3: Run full repository verification suite (`AGENTS.md` completion gate)**

Run:
```bash
cd <repo-root>
python3 tools/diode_check.py --strict
python3 kit/leak_rate.py --self-test --with-checker
python3 kit/bundle_corpus.py --self-test
cd mux && cargo test && node web/tests/frontend_check.mjs
```
Expected: All pass with 0 violations (`결과: OK`). Run `unittest` across all modules (noting the pre-existing untouched macOS `Library/Caches/com.apple.python` environment quirk in `test_speak.py:714` if applicable, while verifying `test_confirm`, `test_policy_window`, `test_skeleton`, `test_hook`, `test_setup` pass 100%).
