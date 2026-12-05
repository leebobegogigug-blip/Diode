# Zero-Config (LLM-First · Room-Only Default-Deny) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Eliminate mandatory manual maintenance of `01 사전` (`words`) and `02 원자료 폴더` (`raw_dirs`) by defaulting all paths outside the clean room to blocked raw data when `raw_dirs` is empty and delegating prompt/speech/bundle sensitivity detection and masking to the configured in-house LLM (`06 llm`).

**Architecture:** `diodelib/scan.py` and `diodelib/config.py` accept an empty or absent `dictionary.json` (`words=[]`) and an empty `raw_dirs` (`[]`), making `06 llm` the sole required setting for `config.ready(home)`. When `raw_dirs` is empty and settings are loaded, `diodelib/hook.py` treats every directory outside `room` as default-denied (`("raw", "outside")`, allowing only bare zero-argument `/diode:*` commands on `on_prompt`), while inside `room` `on_prompt` runs real-time `D7` (`judge(..., kind="prompt")`) and `/diode:speak` uses deterministic substring tokenization over `judge.extract_spans` followed by `D2·D3·D4·D6` + `D7` verification.

**Architecture Diagram:**

```mermaid
flowchart TD
    subgraph "Outside Clean Room (raw_dirs == [])"
        OUT["Non-room CWD"] -->|"bare /diode:* only"| CMD["setup / status / room / dict / speak"]
        OUT -->|"all other prompts & tools"| DENY["Default-Deny (outside_room / raw_tool)"]
    end

    subgraph "Clean Room & Airlock (06 llm required, 01 words optional)"
        PROMPT["User Prompt in Room"] --> D23["D2 (if words) + D3 + @file"]
        D23 --> D7P["Real-time D7 judge(kind='prompt')"]
        D7P -->|"pass"| CLAUDE["Claude CLI"]
        D7P -->|"block / error / timeout"| BLOCK1["Fail-Closed Block"]

        SPEAK["/diode:speak Input"] --> SPAN["Optional D2 words + judge.extract_spans"]
        SPAN --> TOK["Exact Substring -> PH_XXXX (Memory Table)"]
        TOK --> VER["D2-D4-D6 + D7(kind='prompt')"]
        VER -->|"pass"| CLIP["Human Review -> Copy"]
    end
```

**Tech Stack:** Python 3.8+ standard library only (`json`, `os`, `re`, `threading`, `urllib.request`, `tkinter`, `unittest`), Rust (`mux/` contract compatibility check).

**Spec:** [2026-11-30-zero-config-llm-first-design.md](../specs/2026-11-30-zero-config-llm-first-design.md)

## Global Constraints

- **W-02 Zero Dependencies & Python 3.8 Syntax:** Runtime files (`diode.py`, `diodelib/*.py`) use Python 3.8+ stdlib only (no `dict | dict`, `str.removeprefix`, `match`, `list[str]`).
- **W-04 / AL-11 Zero Secret Output:** Never include dictionary words, extracted LLM spans, file paths, or API keys in stdout, stderr, logs, audit records, or exception messages — emit only counts, line numbers, and fixed check/error codes.
- **W-05 Memory-Only Pseudonyms:** `SpeakSession` pseudonym mappings remain strictly in memory (`PseudonymTable`) and wipe on close or idle timeout.
- **W-07 / AL-02 Human Gate:** Never bypass `tkinter` confirmation (`confirm.py`) or manual `[복사]` in `speak.py`.
- **AL-03 Fail-Closed:** LLM unset, timeout, HTTP/JSON error, or malformed `dictionary.json`/`config.json` always blocks.
- **W-10 / W-12 Hygiene & Style:** Zero emoji (`U+1F000..1FAFF`) and zero wide symbols (`\u2713`, `\u26a0`, `\u2605`); zero personal paths or private IPs; follow `docs/STYLE.md`; Korean commit format `diode: 무엇 · 무엇`.
- **Security Hook Rule (`AGENTS.md`):** Modifying `diodelib/hook.py` requires unit tests in `tests/test_hook.py` AND scenarios in `kit/run_hooks.py` in the same commit.

## Review Focus

1. **Room prompt with `words=[]` and `llm=None`:** `hook.on_prompt` in `room` must fail closed (`code == 2`, `E-20`) so an unconfigured LLM with zero dictionary words never lets uninspected prompts reach Claude (pinned in Task 2).
2. **Outside-room slash command with arguments (`/diode:status secret`) when `raw_dirs=[]`:** `hook.on_prompt` must block `/diode:*` if any argument or extra line is attached, allowing only exact zero-argument `/diode:[a-z-]+` (pinned in Task 1).
3. **Hallucinated, 1-char, or `PH_`-overlapping spans from `judge.extract_spans`:** `SpeakSession.seal()` must ignore spans not present verbatim in the text, spans with `len(dict_key(span)) < 2`, and spans matching/overlapping existing `PH_XXXX` tokens so tokens are never double-masked or corrupted (pinned in Task 3).
4. **Preserved `llm` in `config.json` vs missing `llm`:** `config.ready(home)` must return `(True, [])` when `words=[]` and `raw_dirs=[]` and `llm` is valid, and `(False, ["llm_empty"])` when `llm` is absent (pinned in Task 1).
5. **Absent vs corrupted `dictionary.json`:** `scan.policy_from_home(home)` and `hook.load_settings(home)` must treat a missing `dictionary.json` as `words=[]` (`ok`), while a corrupted or `format: 9` `dictionary.json` still fails closed (`E-20` / `broken`) (pinned in Task 1).

---

### Task 1: Zero-Config Core Policy, Room-Only Default-Deny Hook & Status

**Files:**
- Modify: [scan.py](../../../../diodelib/scan.py) (`Policy.__init__` around L532-545, `policy_from_home` around L969-1005)
- Modify: [config.py](../../../../diodelib/config.py) (`validate_state` around L190-288, `ready` around L362-373)
- Modify: [hook.py](../../../../diodelib/hook.py) (`MSG` around L41-64, `Settings` & `load_settings` around L79-123, `mode_of` around L262-273, `on_prompt` around L353-384)
- Modify: [status.py](../../../../diodelib/status.py) (`build_status` around L181-188)
- Modify: [run_hooks.py](../../../../kit/run_hooks.py) (add scenario `R38` for `raw_dirs=[]` outside-room default-deny + bare `/diode:status` allow)
- Test: [test_scan.py](../../../../tests/test_scan.py), [test_config.py](../../../../tests/test_config.py), [test_hook.py](../../../../tests/test_hook.py), [test_status.py](../../../../tests/test_status.py)

**Interfaces:**
- Produces:
  - `scan.Policy(words=[], ...)` -> valid `Policy` with `policy.word_keys == []` (non-string elements or invalid regex patterns still raise `ValueError`/`re.error`).
  - `scan.policy_from_home(home, tokens=None)` -> returns `Policy(words=[])` when `dictionary.json` is absent; raises on malformed/newer `dictionary.json` or `config.json`.
  - `config.validate_state(state)` -> warnings set is `{"short", "raw_missing", "llm_empty"}` (`"llm_empty"` emitted iff `state.get("llm") is None`; empty `words` and empty `raw_dirs` emit no warning).
  - `config.ready(home)` -> `(True, [])` when `counts(home)["llm"]` is True; `(False, ["llm_empty"])` when `counts(home)["llm"]` is False.
  - `hook.Settings(..., llm=None)` -> `load_settings(home)` populates `settings.llm` from `cfg.get("llm")` (validating dict or `None`; `"unset"` only when neither `dictionary.json` nor `config.json` exists).
  - `hook.mode_of(project_dir, settings)` -> returns `("raw", "outside")` when `settings.state == "ok"` and `not settings.raw_dirs` and `project_dir` is not a valid/changed room; preserves `("other", None)` when `settings.raw_dirs` is non-empty or `settings.state != "ok"`.
  - `hook.MSG["outside_room"]` = `"DIODE V<Vth: 방 밖에서 Claude 를 열었습니다 · 방에서 여세요 (/diode:setup · /diode:status 는 가능)"`.

- [ ] **Step 1: Create feature branch and write failing tests in `tests/test_scan.py`, `tests/test_config.py`, `tests/test_hook.py`, `tests/test_status.py`**

Create branch `git checkout -b feat/zero-config-llm-first` from current `HEAD`, then update/add tests:
```python
# tests/test_scan.py
def test_empty_and_missing_dictionary_allowed_while_corrupt_fails(self):
    p = scan.make_policy(words=[])
    self.assertIsNotNone(p)
    self.assertEqual(p.word_keys, [])
    self.assertEqual(scan.check_text("평범한 문장", p, ("D2", "D3")), {"ok": True, "hits": []})
    self.assertFalse(scan.check_text("D:\\secret\\a.csv", p, ("D2", "D3"))["ok"])
    with tempfile.TemporaryDirectory() as home:
        p_home = scan.policy_from_home(home)
        self.assertEqual(p_home.word_keys, [])
        with open(os.path.join(home, "dictionary.json"), "w", encoding="utf-8") as f:
            f.write('{"format": 9, "words": []}')
        with self.assertRaises(ValueError):
            scan.policy_from_home(home)

# tests/test_config.py
def test_zero_config_ready_requires_only_llm(self):
    self.assertEqual(config.ready(self.home), (False, ["llm_empty"]))
    counts, warn = config.apply_state(
        self.home,
        self.state(words=[], raw_dirs=[], llm={"base_url": "http://127.0.0.1:4096/v1", "model": "m"}),
    )
    self.assertEqual(warn, [])
    self.assertEqual((counts["dictionary"], counts["raw_dirs"], counts["llm"]), (0, 0, True))
    self.assertEqual(config.ready(self.home), (True, []))

# tests/test_hook.py (replace test_no_raw_dirs + add outside-room slash command test)
def test_zero_raw_dirs_defaults_outside_room_to_blocked_except_bare_diode_cmd(self):
    write_json(os.path.join(self.home, "config.json"),
               {"format": 1, "policy": {"raw_dirs": []}, "llm": {"base_url": "http://127.0.0.1:9/v1", "model": "m"}})
    os.remove(os.path.join(self.home, "dictionary.json"))
    self.assertDenied(self.tool("Read", {"file_path": os.path.join(self.other, "a.txt")}, self.other))
    self.assertDenied(self.tool("Bash", {"command": "ls"}, self.other))
    code, _, err = self.prompt("안녕", self.other)
    self.assertEqual(code, 2)
    self.assertIn("방 밖에서", err)
    self.assertEqual(self.prompt("/diode:status", self.other)[0], 0)
    self.assertEqual(self.prompt("/diode:setup", self.other)[0], 0)
    self.assertEqual(self.prompt("/diode:status secret-arg", self.other)[0], 2)
```
Also update `test_status.py` to assert `seatbelt == "on"` when `config.json` has `raw_dirs: []` and `llm` configured.

- [ ] **Step 2: Run targeted tests to verify RED failure**

Run: `python3 -m unittest tests.test_scan tests.test_config tests.test_hook tests.test_status`
Expected: FAIL (`make_policy(words=[])` returns `None`, `ready()` returns `["words_empty", "raw_empty"]`, `test_zero_raw_dirs...` fails).

- [ ] **Step 3: Implement changes in `diodelib/scan.py`, `diodelib/config.py`, `diodelib/hook.py`, `diodelib/status.py`, and add `R38` in `kit/run_hooks.py`**

- In `diodelib/scan.py`: remove the empty `self._words.keys` raise in `Policy.__init__`; in `policy_from_home`, default `words = []` if `dictionary.json` does not exist, while still raising `ValueError` if `dictionary.json` exists with invalid JSON, `format != 1`, or non-string items in `words`.
- In `diodelib/config.py`: in `validate_state`, remove `words_empty`/`raw_empty` and append `"llm_empty"` when `llm is None`; in `ready(home)`, return `(False, ["llm_empty"])` when `not c["llm"]` and `(True, [])` otherwise.
- In `diodelib/hook.py`: store `llm` on `Settings` in `load_settings` (raising `ValueError` if `"llm"` in `cfg` is neither `None` nor `dict`); in `mode_of`, return `("raw", "outside")` when `settings.state == "ok"` and `not settings.raw_dirs`; in `on_prompt`, when `mode == "raw"` and `st == "outside"`, return `ALLOW` if `_DIODE_CMD.match(prompt)` and `_block(MSG["outside_room"])` otherwise.
- In `diodelib/status.py`: set `belt = "on"` when `settings.state == "ok"` and `(settings.raw_dirs or settings.llm is not None or settings.policy.word_keys)`.
- In `kit/run_hooks.py`: add `R38` verifying that with `raw_dirs: []` and empty `words: []`, opening Claude in `other` blocks normal prompts/tools (`expect: "none"`).

- [ ] **Step 4: Run targeted tests to verify GREEN**

Run: `python3 -m unittest tests.test_scan tests.test_config tests.test_hook tests.test_status`
Expected: `OK` (0 failures).

- [ ] **Step 5: Commit Task 1**

```bash
git add diodelib/scan.py diodelib/config.py diodelib/hook.py diodelib/status.py kit/run_hooks.py tests/test_scan.py tests/test_config.py tests/test_hook.py tests/test_status.py
git commit -m "diode: 빈 사전 · 빈 원자료 폴더 허용 및 방 밖 전체 기본 차단 적용"
```

---

### Task 2: In-House LLM Real-Time Prompt Guard (`D7`) & Span Extraction Engine

**Files:**
- Modify: [judge.py](../../../../diodelib/judge.py) (`PROMPTS` around L33-60, add `PROMPT_CHAT`, `PROMPT_MASK`, `parse_spans`, `extract_spans`, `extract_spans_home`)
- Modify: [hook.py](../../../../diodelib/hook.py) (`PROMPT_LLM_TIMEOUT_SEC`, `on_prompt` around L353-388)
- Modify: [run_hooks.py](../../../../kit/run_hooks.py) (add scenario `R39` for room prompt `D7` block & pass with `words=[]`)
- Test: [test_judge.py](../../../../tests/test_judge.py), [test_hook.py](../../../../tests/test_hook.py)

**Interfaces:**
- Consumes: `hook.Settings.llm` and `scan.Policy(words=[])` from Task 1.
- Produces:
  - `judge.PROMPTS["prompt"]` (`PROMPT_CHAT`): single-line JSON verdict `{"verdict": "pass"|"block", "reason": "name|number|path|code|other|none"}` allowing `PH_` tokens, ordinary dev/UI terms, and `0-99` integers while blocking corporate/product/process/customer/person/system names, real specs/metrics, paths/URLs/hosts/IDs, secrets, and raw logs.
  - `judge.parse_spans(content) -> list | None`: strips `<think>...</think>`, parses strict single-line JSON `{"spans": [...]}`, validates `isinstance(spans, list)`, `len(spans) <= 200`, all `str` without `\x00`.
  - `judge.extract_spans(text, llm, timeout=None, max_bytes=MAX_CHUNK_BYTES) -> dict`: returns `{"ok": True, "spans": [...]}` or `{"ok": False, "reason": "unset"|"config"|"timeout"|"error"|"answer"|"other"}`.
  - `judge.extract_spans_home(home, text, timeout=None, max_bytes=MAX_CHUNK_BYTES) -> dict`.
  - `hook.PROMPT_LLM_TIMEOUT_SEC = 10.0`.
  - `hook.on_prompt(data, settings, project_dir, judge_fn=None)`: inside `room`, if `settings.llm is None` and `not settings.policy.word_keys` -> `_block(MSG["e20"])`; if `settings.llm is not None` and `not _DIODE_CMD.match(prompt)` -> calls `(judge_fn or judge.judge)(prompt, settings.llm, timeout=PROMPT_LLM_TIMEOUT_SEC, kind="prompt")` and blocks via `scan.format_line(judge.as_result(verdict)) + MSG["hint"]` unless `verdict == "pass"`.

- [ ] **Step 1: Write failing unit tests in `tests/test_judge.py` and `tests/test_hook.py`**

```python
# tests/test_judge.py
def test_prompt_kind_and_extract_spans_fail_closed(self):
    # Mock HTTP server returning {"verdict":"pass","reason":"none"} vs {"verdict":"block","reason":"name"}
    # and {"spans":["가람소재","라인3"]} vs malformed JSON / timeout
    self.assertEqual(judge.parse_spans('{"spans": ["가람소재", "PH_K7Q2"]}'), ["가람소재", "PH_K7Q2"])
    self.assertIsNone(judge.parse_spans('{"spans": "not-a-list"}'))
    self.assertIsNone(judge.parse_spans('{"spans": []}\nextra'))
    self.assertEqual(judge.extract_spans("문장", None), {"ok": False, "reason": "unset"})

# tests/test_hook.py
def test_room_prompt_with_empty_words_and_no_llm_fails_closed(self):
    write_json(os.path.join(self.home, "config.json"), {"format": 1, "policy": {"raw_dirs": []}})
    os.remove(os.path.join(self.home, "dictionary.json"))
    code, _, err = self.prompt("평범한 질문", self.room)
    self.assertEqual(code, 2)
    self.assertIn("E-20", err)

def test_room_prompt_runs_d7_judge_when_llm_configured(self):
    # With mock HTTP D7 server: clean prompt passes (0), internal-name prompt blocks with "DIODE V<Vth 막힘 · D7 x1 @*",
    # unreachable LLM server blocks fail-closed (code == 2) without leaking prompt text or URL.
```

- [ ] **Step 2: Run targeted tests to verify RED failure**

Run: `python3 -m unittest tests.test_judge tests.test_hook`
Expected: FAIL (`AttributeError: module 'diodelib.judge' has no attribute 'parse_spans'`).

- [ ] **Step 3: Implement `PROMPT_CHAT` & `extract_spans` in `diodelib/judge.py`, prompt `D7` check in `diodelib/hook.py`, and `R39` in `kit/run_hooks.py`**

- In `diodelib/judge.py`: add `PROMPT_CHAT` to `PROMPTS["prompt"]`, add `MAX_SPANS = 200`, `PROMPT_MASK`, `parse_spans`, `_ask_spans`, `extract_spans`, and `extract_spans_home` using the same `_settings`, `_opener`, `_NoRedirect`, `_FRAME_RE`, and daemon-thread timeout enforcement as `judge()`.
- In `diodelib/hook.py`: add `PROMPT_LLM_TIMEOUT_SEC = 10.0`; in `on_prompt`, enforce fail-closed `MSG["e20"]` when `mode == "room"` and `settings.llm is None` and `not settings.policy.word_keys`, and run `judge.judge(prompt, settings.llm, timeout=PROMPT_LLM_TIMEOUT_SEC, kind="prompt")` whenever `settings.llm is not None` and `not _DIODE_CMD.match(prompt)`.
- In `kit/run_hooks.py`: add `R39` testing `cwd="room"` with `words=[]`, `raw_dirs=[]`, and a local mock `127.0.0.1` D7 server blocking a prompt containing a synthetic company term (`expect: "none"`).

- [ ] **Step 4: Run targeted tests to verify GREEN**

Run: `python3 -m unittest tests.test_judge tests.test_hook`
Expected: `OK` (0 failures).

- [ ] **Step 5: Commit Task 2**

```bash
git add diodelib/judge.py diodelib/hook.py kit/run_hooks.py tests/test_judge.py tests/test_hook.py
git commit -m "diode: 프롬프트 훅 실시간 D7 판정 및 사내 LLM 민감 구절 추출 추가"
```

---

### Task 3: LLM-Powered `/diode:speak`, Policy Window & Setup Flow

**Files:**
- Modify: [speak.py](../../../../diodelib/speak.py) (`TEXT_UNAVAILABLE`, `TEXT_NOT_READY`, `SpeakSession.__init__`, `_load`, `seal`)
- Modify: [policy_window.py](../../../../diodelib/policy_window.py) (`WARN_TEXT` around L110-115, zone descriptions around L1207-1258)
- Modify: [setup.py](../../../../diodelib/setup.py) (`check` around L107-139, `run_setup` around L191-216)
- Test: [test_speak.py](../../../../tests/test_speak.py), [test_policy_window.py](../../../../tests/test_policy_window.py), [test_setup.py](../../../../tests/test_setup.py)

**Interfaces:**
- Consumes: `judge.extract_spans`, `judge.judge(..., kind="prompt")`, `judge.load_llm`, `config.ready`, `config.validate_state`.
- Produces:
  - `SpeakSession(home, ..., extract_fn=None, judge_fn=None)`:
    - `_load(home)` succeeds (`state == "ready"`) when `words` is non-empty OR `llm` has valid `judge._settings(llm)`; fails with `code = "llm_empty"` (`EXIT_UNAVAILABLE = 3`) only when BOTH `not words` and `llm is None` (invalid `llm` config fails with `"broken"`).
    - `seal()` runs: (1) static `self._words` substitution, (2) if `self._llm`: `(extract_fn or judge.extract_spans)(out, self._llm)` -> fail-closed `"e20"` if `not ext["ok"]`; filter spans to exact substrings in `out` with `len(dict_key(s)) >= 2` and `not TOKEN_RE.search(s)` and `"PH_"` not in `s.upper()`, sort by `len` descending, substitute each with `self._table.token_for(s, "word")`, (3) `scan.check_text(out, pol, ("D2", "D3", "D4", "D6"))`, (4) if `check["ok"]` and `self._llm`: `(judge_fn or ...)(out, self._llm, kind="prompt")` -> if `not d7["ok"]`, `check = d7`.
  - `policy_window.WARN_TEXT["llm_empty"]` = `"06 llm 이 비어 있습니다 - 사내 LLM 설정이 없으면 보내기를 막습니다"`.
  - `setup.check(home)`: prints `"사전 %d개 (선택) · 원자료 폴더 %s · 안쪽 도구 이름 %d개 (+ 기본 opencode)"` where `raw_dirs == 0` formats as `"0개 (방 밖 전체 차단)"` and `> 0` formats as `"%d개"`; no longer adds `confirms` for empty `dictionary` or empty `raw_dirs` (only `not c["llm"]` blocks sending).
  - `setup.run_setup(home, ...)`: opens `policy_window` when `not ready` (`missing == ["llm_empty"]`) with copy guiding the user to fill `06 llm` (noting `01 사전` · `02 원자료 폴더` may remain blank).

- [ ] **Step 1: Write failing tests in `tests/test_speak.py`, `tests/test_policy_window.py`, `tests/test_setup.py`**

```python
# tests/test_speak.py
def test_llm_only_speak_masks_spans_ignores_hallucinations_and_unseals(self):
    # Empty dictionary.json (or absent) + valid config.json llm:
    # extract_fn returns ["가람소재", "없는단어", "a", "PH_K7Q2"] -> only "가람소재" becomes PH_XXXX,
    # existing PH_ tokens untouched, D7 pass enables copy(), and unseal() restores "가람소재" in memory!
    # Also test: extract_fn failure or D7 block disables copy() (reason="e20" / "check").

# tests/test_policy_window.py & tests/test_setup.py
def test_zero_config_llm_only_setup_creates_room_and_checks_ok(self):
    self.ready_policy(words=[], raw_dirs=[])
    lines, code = setup.run_setup(self.home, path=self.room)
    self.assertEqual((code, lines[-1]), (0, "결과: OK"))
    self.assertIn("원자료 폴더 0개 (방 밖 전체 차단)", "\n".join(lines))
```

- [ ] **Step 2: Run targeted tests to verify RED failure**

Run: `python3 -m unittest tests.test_speak tests.test_policy_window tests.test_setup`
Expected: FAIL (`SpeakSession` rejects empty `words`, `policy_window` expects `words_empty`/`raw_empty`, `setup.check` returns `3` on empty `words`/`raw_dirs`).

- [ ] **Step 3: Implement updates in `diodelib/speak.py`, `diodelib/policy_window.py`, `diodelib/setup.py` and update existing empty-warning assertions in those 3 test files**

- Implement LLM-backed `SpeakSession._load` and `SpeakSession.seal` in `diodelib/speak.py` (`TEXT_NOT_READY["llm_empty"]`, keeping `"broken"` and `"newer"`).
- Update `WARN_TEXT` and `01 DICT` / `02 RAW` / `06 OPTION` descriptions in `diodelib/policy_window.py`.
- Update `check` and `run_setup` in `diodelib/setup.py`.

- [ ] **Step 4: Run targeted tests to verify GREEN**

Run: `python3 -m unittest tests.test_speak tests.test_policy_window tests.test_setup`
Expected: `OK` (ignoring only the pre-existing macOS Apple-Python cache test at `test_speak.py:714` if running without cache isolation).

- [ ] **Step 5: Commit Task 3**

```bash
git add diodelib/speak.py diodelib/policy_window.py diodelib/setup.py tests/test_speak.py tests/test_policy_window.py tests/test_setup.py
git commit -m "diode: 사전 없이 동작하는 LLM 말 봉인 창 및 정책 · 초기 설정 개편"
```

---

### Task 4: Documentation, Invariants Sync & Full Verification Gate

**Files:**
- Modify: [PLAN.md](../../../../docs/PLAN.md) (`AL-03`, `AL-12` around L138-148)
- Modify: [SPEC.md](../../../../docs/SPEC.md) (`SP-05`, `SP-09`, `SP-11`, `SP-15` warning/check contracts)
- Modify: [MANUAL.md](../../../../docs/MANUAL.md) (`/diode:setup`, `/diode:speak`, hook default-deny & `D7` prompt latency/limits)
- Modify: [INSTALL.md](../../../../INSTALL.md) (Step 4 `06 llm` mandatory / `01·02` optional, troubleshooting table synced with `setup.py` & `hook.py` messages)
- Modify: [CHECKLIST.md](../../../../docs/CHECKLIST.md) (update setup verification notes for optional `01·02` + mandatory `06 llm`)
- Modify: [README.md](../../../../README.md) & [mux/README.md](../../../README.md) (update `테스트 <N>` count and note Zero-Config LLM-First mode)
- Modify: [test_skeleton.py](../../../../tests/test_skeleton.py) (sync `test_install_has_the_required_sections` phrase list around L530-565 with updated `setup.py` / `hook.py` messages)

**Interfaces:**
- Consumes: Final message constants in `diodelib/setup.py`, `diodelib/hook.py`, `diodelib/policy_window.py`, and total `unittest` count.
- Produces: Zero `diode_check.py --strict` violations, 100% green `test_skeleton.py`, and passing Rust + frontend suites in `mux/`.

- [ ] **Step 1: Update `INSTALL.md`, `docs/PLAN.md`, `docs/SPEC.md`, `docs/MANUAL.md`, `docs/CHECKLIST.md`, `README.md`, `mux/README.md`, and `tests/test_skeleton.py`**

Follow `docs/STYLE.md` strictly (zero emoji/wide symbols, particle attachment, bold-punctuation rule, exact `setup.py`/`hook.py` troubleshooting strings in `INSTALL.md` and `tests/test_skeleton.py`, and exact single `테스트 <N>` count in `README.md`).

- [ ] **Step 2: Run `test_skeleton` and `diode_check.py --strict` to verify doc/code sync**

Run: `python3 -m unittest tests.test_skeleton tests.test_diode_check tests.test_judge && python3 tools/diode_check.py --strict`
Expected: `OK` and `위반 0` · `결과: OK`.

- [ ] **Step 3: Run full Python, corpus, and `mux/` Rust + frontend verification suites**

Run:
```bash
python3 kit/leak_rate.py --self-test --with-checker
python3 kit/bundle_corpus.py --self-test
cd mux && cargo test && node web/tests/frontend_check.mjs
```
And run full `unittest discover -s tests` (with `realpath` `python` shim on macOS `PATH`).
Expected: `leak_rate` `40/40 · 120/120 OK`, `bundle_corpus` `38/38 · 103/103 OK`, `cargo test` `29 passed`, `frontend_check.mjs` `9/9 PASS`, and `unittest` 0 new failures.

- [ ] **Step 4: Commit Task 4**

```bash
git add INSTALL.md README.md mux/README.md docs/PLAN.md docs/SPEC.md docs/MANUAL.md docs/CHECKLIST.md mux/docs/superpowers/specs/2026-11-30-zero-config-llm-first-design.md mux/docs/superpowers/plans/2026-11-30-zero-config-llm-first-plan.md tests/test_skeleton.py
git commit -m "diode: Zero-Config 사내 LLM 전담 구조에 맞춰 설치 · 명세 · 안내 문서 갱신"
```
