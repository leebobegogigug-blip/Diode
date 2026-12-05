# -*- coding: utf-8 -*-
"""Claude Code 훅 (SP-11) — 방 · 원자료 폴더 · 그 밖 세 모드 (표준 라이브러리 · Python 3.8).

플러그인 hooks/hooks.json 이 부른다: python diode.py hook <session|prompt|tool> (표준 입력 = 훅 입력 JSON).

모드 (프로젝트 폴더 = CLAUDE_PROJECT_DIR · 없으면 입력의 cwd)
  raw    원자료 폴더 (policy.raw_dirs) 와 겹친다 — 그 아래이거나, 그것을 품는다. 프롬프트 · 도구를 모두 막는다
  room   표지가 있는 방. 상태가 changed 면 raw 처럼 막는다
  other  그 밖 (안전벨트) — 사전 · 꼴에 걸리는 프롬프트, 원자료 폴더를 가리키는 도구를 막는다

출력 규칙 (AL-11)
  - 막은 까닭은 고정 문구 · 검사 번호 · 개수 · 줄 번호만. 사전 단어 · 경로 · 원자료 폴더 이름을 쓰지 않는다.
  - prompt: 막으면 종료 코드 2 + 표준 오류 (사람에게만 보인다). 통과면 아무것도 쓰지 않는다
    (표준 출력은 Claude 의 맥락에 붙으므로 쓰지 않는다).
  - tool: 막으면 표준 출력에 permissionDecision deny JSON (까닭은 Claude 가 본다). 통과면 아무것도 쓰지 않는다.
  - session: 알릴 것이 있으면 systemMessage JSON (사람에게 보인다) 만.
  - 이 모듈 안의 예외는 막는 쪽으로 끝난다. 모듈 밖의 고장은 hooks.json 의 onFailure: block 이 막는다.
"""

import codecs
import html
import json
import os
import re
import sys

from . import judge, scan
from .room import PLUGIN_ROOT, default_data_dir, inside, is_protected, norm, overlaps, room_state, sha256_file

PROMPT_CHECKS = ("D2", "D3")
PROMPT_LLM_TIMEOUT_SEC = 8.0
FILE_TOOLS = ("Read", "Write", "Edit", "MultiEdit", "NotebookEdit", "Glob", "Grep", "LS")
WRITE_TOOLS = ("Write", "Edit", "MultiEdit", "NotebookEdit")
# 방에서 쓸 수 있는 도구 (이 밖은 막는다 — 새 도구가 생겨도 막는 쪽)
ROOM_TOOLS = frozenset(FILE_TOOLS + (
    "WebSearch", "ToolSearch", "TodoWrite", "TaskCreate", "TaskUpdate", "TaskList", "TaskGet",
    "Task", "Agent", "AskUserQuestion", "EnterPlanMode", "ExitPlanMode", "Skill"))
DIODE_MCP_PREFIX = "mcp__plugin_diode_"
# 방에서 받는 권한 모드. auto 는 요청에 HOME 경로 · 권한 규칙 · git 상태를 싣는다 [실험 T01 · T02]
ROOM_PERMISSION_MODES = frozenset(["default", "plan", "acceptEdits", "dontAsk"])

MSG = {
    "raw_prompt": "DIODE V<Vth: 원자료 폴더에서 Claude 를 열었습니다 · 방에서 여세요",
    "outside_room": "DIODE V<Vth: 방 밖에서 Claude 를 열었습니다 · 방에서 여세요 (/diode:setup · /diode:status 는 가능)",
    "raw_tool": "DIODE V<Vth: 원자료 폴더 - 모든 도구를 막습니다",
    "changed": "DIODE V<Vth: 방 설정이 바뀌었습니다 (changed) · 방의 .claude 설정을 되돌리거나 방을 지운 뒤 방 밖에서 /diode:room 을 다시 하세요",
    "auto": "DIODE V<Vth: 방은 수동 권한 모드로 쓰세요 (auto 막음)",
    "room_outside": "DIODE V<Vth: 방 밖 (AL-06)",
    "room_tool": "DIODE V<Vth: 방에서 쓰지 않는 도구 (AL-06)",
    "room_protected": "DIODE V<Vth: 방 설정 · 표지 · outbox 는 고치지 않습니다 (SP-10)",
    "outbox": "DIODE V<Vth: 승인되지 않은 outbox (AL-13)",
    "belt_tool": "DIODE V<Vth: 원자료 폴더 (안전벨트)",
    "inner": "DIODE V<Vth: 안쪽 도구는 허브 (dispatch) 로만 쓴다 (AL-01)",
    "data": "DIODE V<Vth: 사전 · 설정 · 기록이 든 데이터 폴더는 Claude 가 읽거나 고치지 않는다 (AL-12)",
    "guide": "DIODE V<Vth 막힘 · D2 x%d @안내파일 - CLAUDE.md · AGENTS.md 에 사내 단어가 있어 Claude 가 읽어 갑니다 - 지우거나 옮기세요 (/diode:status)",
    "read_big": "DIODE V<Vth: 파일이 너무 커서 검사하지 못해 읽지 않는다 - 줄이거나 원자료 폴더 목록에 넣으세요",
    "plugin": "DIODE V<Vth: 플러그인 소스는 Claude 가 고치지 않는다 (AL-12)",
    "switch": "DIODE V<Vth: Diode 를 끄거나 Claude Code 설정을 바꾸는 일은 Claude 가 하지 않습니다 - 사람이 직접 하세요 (AL-12)",
    "read_binary": "DIODE V<Vth: 이진 파일은 사전 검사를 할 수 없어 읽지 않는다 (이미지 · PDF 는 제외 - 알려진 한계)",
    "mention_raw": "DIODE V<Vth 막힘 · @파일 - 원자료 폴더 안의 파일을 끌어오려 합니다 (안전벨트)",
    "mention_data": "DIODE V<Vth 막힘 · @파일 - 데이터 폴더의 파일은 끌어오지 않는다 (AL-12)",
    "loopback": "DIODE V<Vth: 내부 에이전트 · mux 루프백 포트(127.0.0.1)는 Claude 가 직접 부르지 않습니다 (AL-01 · AL-12)",
    "e20": "DIODE V<Vth 막힘 · E-20 - 사전 · 설정을 읽지 못해 막았습니다 · /diode:setup",
    "unset": "DIODE: 아직 설정하지 않았습니다 - 이 세션은 지켜지지 않습니다 · /diode:setup",
    "hint": " - 사내 말은 /diode:speak 말 봉인 창을 쓰세요",
}


# ---------------------------------------------------------------- 설정 읽기

# 안쪽 도구 (사내 LLM · opencode) — Claude 가 직접 부르면 그 결과가 Claude 로 되돌아간다. 허브로만 닿게 모든 모드에서 막는다.
INNER_TOOLS_DEFAULT = ("opencode",)
# 로컬 내부 에이전트(opencode: 4096–4195) · diode-mux(8795–8814) 포트 범위 — mux/src/ws.rs · mux/src/runtime.rs 와 같은 상수
LOOPBACK_GUARD_PORTS = (
    (4096, 4195),
    (8795, 8814),
)
SIBLING_DATA_APPS = ("diode-mux", "terminal-1")


class Settings(object):
    """훅이 쓰는 설정. state: "unset" (데이터 폴더에 사전 · 설정이 없음) · "ok" · "broken"."""

    def __init__(self, state, policy=None, raw_dirs=(), web_search=True, home=None, inner_tools=INNER_TOOLS_DEFAULT,
                 user_dir=None, user_home=None, local_appdata=None, llm=None):
        self.user_dir = user_dir
        self.user_home = user_home
        self.local_appdata = local_appdata
        self.state = state
        self.policy = policy
        self.raw_dirs = tuple(raw_dirs)
        self.web_search = web_search
        self.home = home
        self.inner_tools = tuple(inner_tools)
        self.llm = llm


def load_settings(home):
    dict_path = os.path.join(home, "dictionary.json")
    cfg_path = os.path.join(home, "config.json")
    if not os.path.exists(dict_path) and not os.path.exists(cfg_path):
        return Settings("unset", home=home)
    try:
        raw_dirs = []
        web_search = True
        llm = None
        if os.path.exists(cfg_path):
            with open(cfg_path, "r", encoding="utf-8") as f:
                cfg = json.load(f)
            if not isinstance(cfg, dict) or isinstance(cfg.get("format"), bool) or cfg.get("format") != 1:
                raise ValueError("설정 꼴")
            raw_pol = cfg.get("policy")
            if raw_pol is not None and not isinstance(raw_pol, dict):
                raise ValueError("설정 꼴")
            pol = raw_pol or {}
            raw_dirs = pol.get("raw_dirs", [])
            if not isinstance(raw_dirs, list) or not all(isinstance(x, str) and x for x in raw_dirs):
                raise ValueError("raw_dirs")
            web_search = pol.get("web_search", True) is not False
            extra = pol.get("inner_tools", [])
            if not isinstance(extra, list) or not all(isinstance(x, str) and x.strip() for x in extra):
                raise ValueError("inner_tools")
            inner = tuple(sorted(set(INNER_TOOLS_DEFAULT) | set(x.strip().lower() for x in extra)))
            llm = scan.valid_llm(cfg.get("llm"))
        else:
            inner = INNER_TOOLS_DEFAULT
        policy = scan.policy_from_home(home, require_rule=False)
        return Settings("ok", policy=policy, raw_dirs=raw_dirs, web_search=web_search,
                        home=home, inner_tools=inner, llm=llm)
    except Exception:
        return Settings("broken", home=home)


GUIDE_NAMES = ("CLAUDE.md", "CLAUDE.local.md", "AGENTS.md", os.path.join(".claude", "CLAUDE.md"))
MAX_GUIDES = 64
GUIDE_MAX_BYTES = 1024 * 1024


def user_home(env):
    """사용자의 홈 폴더 (Claude Code 가 .claude · .claude.json 을 두는 곳): USERPROFILE → HOME → ~."""
    return env.get("USERPROFILE") or env.get("HOME") or os.path.expanduser("~")


def user_claude_dir(env):
    """Claude Code 의 사용자 폴더: CLAUDE_CONFIG_DIR → 없으면 홈 아래 .claude."""
    d = env.get("CLAUDE_CONFIG_DIR")
    if d:
        return d
    return os.path.join(user_home(env), ".claude")


def guide_files(project_dir, user_dir):
    """Claude 가 모든 요청에 싣는 안내 파일들: 사용자 범위 (CLAUDE.md · rules) + 작업 폴더에서 위로 올라가며 (CLAUDE.md ·
    CLAUDE.local.md · AGENTS.md · .claude/CLAUDE.md · .claude/rules/*.md). 한 번에 64개까지."""
    files, seen = [], set()

    def add(p):
        if len(files) < MAX_GUIDES and p not in seen and os.path.isfile(p):
            seen.add(p)
            files.append(p)

    def rules(base):
        d = os.path.join(base, "rules")
        if os.path.isdir(d):
            for fn in sorted(os.listdir(d)):
                if fn.lower().endswith(".md"):
                    add(os.path.join(d, fn))
    if user_dir:
        add(os.path.join(user_dir, "CLAUDE.md"))
        rules(user_dir)
    cur = norm(project_dir)
    while True:
        for n in GUIDE_NAMES:
            add(os.path.join(cur, n))
        rules(os.path.join(cur, ".claude"))
        parent = os.path.dirname(cur)
        if parent == cur:
            break
        cur = parent
    return files


def guide_hits(project_dir, user_dir, policy):
    """안내 파일들에 든 사전 단어 수 (파일마다 서로 다른 단어 수의 합 · 단어는 내지 않는다). 검사하지 못하면 1 (막는 쪽)."""
    n = 0
    for f in guide_files(project_dir, user_dir):
        try:
            if os.path.getsize(f) > GUIDE_MAX_BYTES:
                n += 1
                continue
            with open(f, "rb") as fh:
                raw = fh.read()
            hits = _content_hits(raw, policy)
            n += 1 if hits is None else hits               # 이진 파일이면 검사하지 못한 것 - 막는 쪽
        except Exception:
            n += 1
    return n


# 이미지 · PDF 는 내용을 보지 않는다 (알려진 한계) - 그 밖의 이진 파일은 막는다
_MEDIA_MAGIC = (b"\x89PNG", b"\xff\xd8\xff", b"GIF87a", b"GIF89a", b"%PDF-", b"RIFF", b"\x00\x00\x01\x00")
_UNICODE_ESC = re.compile(r"\\u([0-9a-fA-F]{4})|\\x([0-9a-fA-F]{2})")


def _esc_char(m):
    cp = int(m.group(1) or m.group(2), 16)
    return m.group(0) if 0xD800 <= cp <= 0xDFFF else chr(cp)


def _unescape(text):
    """JSON \\uXXXX · \\xHH 이스케이프와 HTML 엔티티를 푼 글 (.ipynb · .json · .html 안의 단어를 본다)."""
    return html.unescape(_UNICODE_ESC.sub(_esc_char, text))


def _utf16_guess(head):
    """BOM 없는 UTF-16 이면 ("utf-16-le" | "utf-16-be"), 아니면 None - NUL 이 한 칸 걸러 나오는 모양으로 본다."""
    if len(head) < 4:
        return None
    even, odd = head[0::2].count(0), head[1::2].count(0)
    half = len(head) // 2
    if odd >= half * 0.3 and even <= half * 0.05:
        return "utf-16-le"
    if even >= half * 0.3 and odd <= half * 0.05:
        return "utf-16-be"
    return None


def _text_variants(raw):
    """파일 바이트 → 사전 검사에 쓸 글 후보들 (BOM 의 UTF-16/32 · BOM 없는 UTF-16 · UTF-8 · CP949 · 이스케이프를 푼 꼴).
    알려진 이미지 · PDF 면 [] (보지 않는다) · 읽을 수 없는 이진 파일이면 None (검사하지 못함 - 막는 쪽)."""
    head = raw[:8192]
    texts = []
    if raw.startswith(codecs.BOM_UTF8):
        raw = raw[3:]
    if raw.startswith(codecs.BOM_UTF32_LE):
        texts.append(raw[4:].decode("utf-32-le", "replace"))
    elif raw.startswith(codecs.BOM_UTF32_BE):
        texts.append(raw[4:].decode("utf-32-be", "replace"))
    elif raw.startswith(codecs.BOM_UTF16_LE):
        texts.append(raw[2:].decode("utf-16-le", "replace"))
    elif raw.startswith(codecs.BOM_UTF16_BE):
        texts.append(raw[2:].decode("utf-16-be", "replace"))
    elif b"\x00" in head:
        if any(raw.startswith(m) for m in _MEDIA_MAGIC):
            return []
        enc = _utf16_guess(head)
        if enc is None:
            return None
        texts.append(raw.decode(enc, "replace"))
    if not texts:
        t8 = raw.decode("utf-8", "replace")
        texts.append(t8)
        if "\ufffd" in t8:
            texts.append(raw.decode("cp949", "replace"))       # 한글 윈도우의 기본 인코딩
    out = list(texts)
    for t in texts:
        u = _unescape(t)
        if u != t:
            out.append(u)
    return out


def _content_hits(raw, policy):
    """파일 바이트 속 사전 단어 수 (후보 중 가장 많은 것). 검사할 수 없는 이진 파일이면 None."""
    variants = _text_variants(raw)
    if variants is None:
        return None
    return max([scan.policy_dict_hits(t, policy) for t in variants] or [0])


def mode_of(project_dir, settings):
    """("raw" | "room" | "other", 방 상태)."""
    for r in settings.raw_dirs:
        if overlaps(project_dir, r):
            return "raw", None
    st = room_state(project_dir)
    if st == "ok":
        return "room", st
    if st == "changed":
        return "raw", st
    if settings.state == "ok" and not settings.raw_dirs and (
            settings.llm is not None or bool(settings.policy and settings.policy.word_keys)):
        return "raw", "outside"
    return "other", None


# ---------------------------------------------------------------- 출력

def _deny(reason):
    return 0, json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse",
                                                 "permissionDecision": "deny",
                                                 "permissionDecisionReason": reason}}, ensure_ascii=False), ""


def _block(msg):
    return 2, "", msg + "\n"


ALLOW = (0, "", "")


# ---------------------------------------------------------------- 사건마다

_DIODE_CMD = re.compile(r"^\s*/diode:[a-z-]+\s*$")
_AT = re.compile(r"""(?:^|[\s(\[{,;])@(?:"([^"\n]{1,400})"|'([^'\n]{1,400})'|([^\s"'`<>|]{1,400}))""")
_AT_TRIM = ".,;:!?)]}"
_POSIX_DRIVE = re.compile(r"^/(?:cygdrive/|mnt/)?([A-Za-z])(/.*)?$")


def _from_posix_drive(p):
    """Windows 에서 Git Bash 꼴 (/d/x) 의 경로를 드라이브 경로 (d:/x) 로 - 다른 OS 에서는 그대로."""
    if os.name == "nt":
        m = _POSIX_DRIVE.match(p)
        if m:
            return "%s:%s" % (m.group(1), m.group(2) or "/")
    return p


def _at_candidates(prompt):
    out = []
    for m in _AT.finditer(prompt):
        p = m.group(1) or m.group(2) or m.group(3)
        if not p:
            continue
        out.append(p)
        t = p.rstrip(_AT_TRIM)
        if t and t != p:
            out.append(t)
        if len(out) >= 128:
            break
    return out


def _mention_problem(prompt, project_dir, cwd, settings):
    """프롬프트의 `@경로` 가 가리키는 파일 - Claude Code 가 도구 호출 없이 내용을 요청에 싣는다. 막는 까닭 글 (없으면 None).

    원자료 폴더 · 데이터 폴더 안이면 막고, 그 밖의 파일은 읽기 도구와 같은 내용 검사 (사전 단어) 를 한다.
    """
    if "@" not in prompt:
        return None
    bases = [b for b in dict.fromkeys([cwd, project_dir]) if b]
    data_dirs = protected_data_dirs(settings)
    for tok in _at_candidates(prompt):
        if _DATA_NAMES.search(tok.replace("\\", "/")):
            return MSG["mention_data"]
        p = os.path.expandvars(os.path.expanduser(_from_posix_drive(tok)))
        cands = [p] if os.path.isabs(p) else [os.path.join(b, p) for b in bases]
        for c in cands:
            try:
                if not os.path.exists(c):
                    continue
                if any(inside(c, r) for r in settings.raw_dirs):
                    return MSG["mention_raw"]
                if any(inside(c, d) for d in data_dirs):
                    return MSG["mention_data"]
                if os.path.isfile(c):
                    why = _file_problem(c, settings.policy)
                    if why:
                        return why
            except (OSError, ValueError):
                return MSG["e20"]                                  # 검사하지 못하면 막는다
    return None


def on_prompt(data, settings, project_dir, judge_fn=None):
    mode, st = mode_of(project_dir, settings)
    prompt = data.get("prompt")
    if mode == "raw":
        if st == "outside":
            if not isinstance(prompt, str):
                return _block(MSG["e20"])
            if _DIODE_CMD.match(prompt):
                return ALLOW
            return _block(MSG["outside_room"])
        return _block(MSG["changed"] if st == "changed" else MSG["raw_prompt"])
    if not isinstance(prompt, str):
        return _block(MSG["e20"])
    if mode == "room":
        pm = data.get("permission_mode")
        if pm is not None and pm not in ROOM_PERMISSION_MODES:
            return _block(MSG["auto"])
    if settings.state == "unset":
        if mode == "room":
            return _block(MSG["e20"])
        return ALLOW
    if settings.state != "ok":
        if _DIODE_CMD.match(prompt) and mode == "other":        # 인자가 없는 정확한 명령만 (인자는 Claude 에게 붙어 간다)
            return ALLOW
        return _block(MSG["e20"])
    if mode == "room" and settings.llm is None and not (settings.policy and settings.policy.word_keys):
        return _block(MSG["e20"])
    res = scan.check_text(prompt, settings.policy, PROMPT_CHECKS)
    if not res.get("ok"):
        return _block(scan.format_line(res) + MSG["hint"])
    cwd = data.get("cwd") if isinstance(data.get("cwd"), str) and data.get("cwd") else project_dir
    mp = _mention_problem(prompt, project_dir, cwd, settings)     # @파일 은 도구를 거치지 않고 내용이 실려 간다
    if mp:
        return _block(mp)
    if mode == "other":                      # 안내 파일은 모든 요청에 실린다 — 사내 단어가 있으면 이 프롬프트를 보내지 않는다
        n = guide_hits(project_dir, settings.user_dir, settings.policy)
        if n:
            return _block(MSG["guide"] % n)
    if settings.llm is not None and not _DIODE_CMD.match(prompt):
        verdict = (judge_fn or judge.judge)(prompt, settings.llm, timeout=PROMPT_LLM_TIMEOUT_SEC, kind="prompt")
        d7_res = judge.as_result(verdict)
        if not d7_res.get("ok"):
            return _block(scan.format_line(d7_res) + MSG["hint"])
        if not isinstance(verdict, dict) or verdict.get("reason") != "none":
            return _block(scan.format_line(judge.as_result(None)) + MSG["hint"])
    return ALLOW


def _tool_paths(tool, ti, cwd):
    """도구 입력에서 경로 (절대 경로로). 꼴이 수상하면 None (막음)."""
    out = []
    for k in ("file_path", "path", "notebook_path"):
        v = ti.get(k)
        if v is None:
            continue
        if not isinstance(v, str):
            return None
        if v:
            v = os.path.expandvars(os.path.expanduser(_from_posix_drive(v)))      # ~ · $HOME · %VAR% · Git Bash 꼴 (이중 방어 - Claude Code 가 먼저 풀어 주기도 한다)
            out.append(v if os.path.isabs(v) else os.path.join(cwd, v))
    # Glob · Grep 의 무늬로 방을 벗어나는 것 (../ · 절대 경로 · ~)
    for k in ("pattern", "glob"):
        if tool in ("Glob", "Grep") and k in ti:
            v = ti.get(k)
            if tool == "Grep" and k == "pattern":
                continue            # Grep 의 pattern 은 찾을 글 (경로가 아니다)
            if not isinstance(v, str):
                return None
            if ".." in v.replace("\\", "/").split("/") or os.path.isabs(v) or v.startswith("~") \
                    or re.match(r"^[A-Za-z]:", v) or v.startswith("\\\\"):
                return None
    if not out:
        out.append(cwd)
    return out


def _confirmed_hashes(home):
    """감사 기록 (SP-14) 에서 사람이 승인해 보낸 글의 sha256 — 정본은 audit.confirmed_hashes."""
    from . import audit
    return audit.confirmed_hashes(home)


def inner_denied(tool, ti, entries):
    """안쪽 도구를 Claude 가 직접 부르는가 — 도구 이름 (MCP) · 하위 에이전트 · 스킬 · 셸 명령의 낱말. 대소문자 무시."""
    name = tool.lower()
    for e in entries:
        es = _squash(e)                       # open_code · open-code 처럼 구분자를 넣은 이름도 같은 도구로 본다
        if name.startswith("mcp__") and (e in name or (es and es in _squash(name))):
            return True
        for key in ("subagent_type", "skill", "name"):
            v = ti.get(key)
            if isinstance(v, str) and tool in ("Agent", "Task", "Skill", "SlashCommand") \
                    and (e in v.lower() or (es and es in _squash(v))):
                return True
        if tool in ("Bash", "PowerShell"):
            cmd = ti.get("command")
            if not isinstance(cmd, str):
                return True
            low = cmd.lower()
            for text in (low, re.sub(r"[\"'\\`]", "", low)):          # o"pen"code · open\code 처럼 따옴표 · 역슬래시로 쪼갠 꼴
                if re.search(r"(?<![\w-])%s(?![\w-])" % re.escape(e), text):
                    return True
    return False


def _squash(text):
    return re.sub(r"[^a-z0-9]", "", text.lower())


READ_SCAN_MAX = 2 * 1024 * 1024         # 이보다 큰 파일은 검사하지 못하므로 막는다 (막는 쪽으로 실패) - 인코딩마다 풀어 보므로 훅 시간 10초 안에 [제안]


def _file_problem(p, policy):
    """파일 하나를 Claude 가 읽어 가도 되는가 (사전 D2 · 이름이 아니라 내용) → 막는 까닭 글 (없으면 None)."""
    if os.path.getsize(p) > READ_SCAN_MAX:
        return MSG["read_big"]
    with open(p, "rb") as f:
        raw = f.read()
    n = _content_hits(raw, policy)
    if n is None:
        return MSG["read_binary"]
    if n:
        return "DIODE V<Vth 막힘 · D2 x%d @파일 - 사내 단어가 든 파일은 읽지 않는다 (원자료 폴더 목록에 넣으세요)" % n
    return None


def _read_scan(tool, ti, cwd, settings):
    """`Read` 가 사내 단어가 든 파일을 읽지 않게 — 원자료 폴더 목록 밖의 파일도 내용으로 본다 (사전 D2 만 · 이름이 아니라 내용).

    본 것은 개수만 알린다 (단어 · 경로 없음). 인코딩 (BOM 의 UTF-16/32 · CP949) 과 JSON/HTML 이스케이프를 풀어서 본다.
    못 보는 것: 이미지 · PDF (알려진 한계) · 셸의 `cat`. 읽을 수 없는 이진 파일은 막는다.
    """
    if tool != "Read" or settings.state != "ok":
        return None
    p = ti.get("file_path")
    if not isinstance(p, str) or not p:
        return None
    p = p if os.path.isabs(p) else os.path.join(cwd, p)
    if not os.path.isfile(p):
        return None                                   # 도구가 스스로 오류를 낸다
    why = _file_problem(p, settings.policy)
    return _deny(why) if why else None


_DRIVE = re.compile(r"^([a-z]):(/.+)$")
_DRIVE_PREFIXES = ("/", "/cygdrive/", "/mnt/")        # Git Bash (/d/..) · Cygwin (/cygdrive/d/..) · WSL (/mnt/d/..)


def _path_forms(path):
    """셸 명령 글에서 이 폴더가 나올 수 있는 꼴 (소문자 · 슬래시). Windows 드라이브 경로는 Git Bash · Cygwin · WSL 꼴도 센다.

    사내 셸이 Git Bash 라서 `D:\\data\\raw` 를 `/d/data/raw` 로도 부른다 - 이 꼴을 못 보면 `cat /d/data/raw/x` 가 벨트를 지난다.
    """
    forms = set()
    for form in (os.path.abspath(path), norm(path), path):
        f = form.replace("\\", "/").lower().rstrip("/")
        if not f:
            continue
        forms.add(f)
        m = _DRIVE.match(f)
        if m:
            for pre in _DRIVE_PREFIXES:
                forms.add("%s%s%s" % (pre, m.group(1), m.group(2)))
    return forms


_DATA_NAMES = re.compile(
    r"diode[/\\]+(?:dictionary|config|audit|queue|work|usage|tmp|libnames|jobs|vault)"
    r"|diode-mux[/\\]+(?:runtime\.json|settings\.json|bundle-receipt\.json)"
    r"|terminal-1[/\\]+(?:server-password|instances\.json|settings\.json)"
    r"|(?:appdata[/\\]+local|\.local[/\\]+share|%localappdata%|\$env:localappdata|\$\{?localappdata\}?)"
    r"[/\\]+(?:diode-mux|terminal-1)(?:[/\\]|$)",
    re.I,
)
_LOOPBACK_HOST_PORT = re.compile(r"(?<![\w.-])(?:127\.0\.0\.1|localhost|\[::1\])\s*:\s*(\d{1,5})(?!\d)", re.I)


def protected_data_dirs(settings):
    """Claude 가 읽거나 고치지 못하는 데이터 폴더들: diode 기본 자리 + diode-mux · terminal-1 데이터 폴더 (M-B · AL-12)."""
    out = []

    def add(p):
        if p and p not in out:
            out.append(p)

    add(settings.home)
    if settings.home and os.path.basename(norm(settings.home)).lower() == "diode":
        parent = os.path.dirname(settings.home)
        for app in SIBLING_DATA_APPS:
            add(os.path.join(parent, app))
    if getattr(settings, "local_appdata", None):
        for app in SIBLING_DATA_APPS:
            add(os.path.join(settings.local_appdata, app))
    if getattr(settings, "user_home", None):
        for app in SIBLING_DATA_APPS:
            add(os.path.join(settings.user_home, "AppData", "Local", app))
            add(os.path.join(settings.user_home, ".local", "share", app))
    return out


_SHELL_TOK = re.compile(r"""[^\s;&|<>()"'`]+""")
_SHELL_QUOTED = re.compile(r"""\"([^"\n]+)\"|'([^'\n]+)'""")


def _shell_paths(cmd, cwd):
    """셸 명령의 낱말들을 경로로 푼다 - 상대 경로 · ~ · 환경 변수 · Git Bash 드라이브 꼴. (셸은 벽이 아니다 - 흔한 꼴만)"""
    toks = _SHELL_TOK.findall(cmd)[:400]
    toks += [a or b for a, b in _SHELL_QUOTED.findall(cmd)][:100]
    out = []
    for raw in toks:
        for tok in ((raw,) + ((raw.split("=", 1)[1],) if "=" in raw else ())):
            if not tok or (tok.startswith("-") and "/" not in tok and "\\" not in tok):
                continue
            t = os.path.expandvars(os.path.expanduser(_from_posix_drive(tok)))
            full = t if os.path.isabs(t) else os.path.join(cwd, t)
            pathlike = ("/" in t or "\\" in t or t.startswith((".", "~")))
            try:
                if pathlike or os.path.exists(full):
                    out.append(full)
            except (OSError, ValueError):
                continue
    return out


def _mentions_data(cmd, home, cwd):
    """셸 명령이 데이터 폴더 (사전 · 설정 · 기록 · mux 토큰 · 내부 에이전트 비밀번호) 를 건드리는가 — 경로 · 폴더 이름 · cwd."""
    data_dirs = (home,) if isinstance(home, str) else tuple(d for d in (home or ()) if d)
    if any(inside(cwd, d) for d in data_dirs):
        return True
    c = cmd.replace("\\", "/").lower()
    if any(f in c for d in data_dirs for f in _path_forms(d)):
        return True
    if any(inside(p, d) for p in _shell_paths(cmd, cwd) for d in data_dirs):
        return True
    return bool(_DATA_NAMES.search(cmd.replace("\\", "/")))


def _guard_data(tool, ti, cwd, settings):
    """데이터 폴더 · 플러그인 소스 보호 (AL-12 · M-B) — 모든 모드. 정책은 사람이 창에서만 바꾼다."""
    data_dirs = protected_data_dirs(settings)
    if tool in FILE_TOOLS:
        for k in ("file_path", "path", "notebook_path"):
            raw_v = ti.get(k)
            if isinstance(raw_v, str) and _DATA_NAMES.search(raw_v.replace("\\", "/")):
                return _deny(MSG["data"])
        paths = _tool_paths(tool, ti, cwd)
        for p in paths or []:
            names_only = tool in ("Glob", "LS")           # 이름만 보는 도구는 데이터 폴더 안일 때만 (위 폴더는 통과)
            for d in data_dirs:
                if inside(p, d) or (not names_only and overlaps(p, d)):
                    return _deny(MSG["data"])
            if tool in WRITE_TOOLS and overlaps(p, PLUGIN_ROOT):
                return _deny(MSG["plugin"])
    elif tool in ("Bash", "PowerShell"):
        cmd = ti.get("command")
        if isinstance(cmd, str) and _mentions_data(cmd, data_dirs, cwd):
            return _deny(MSG["data"])
    return None


def _has_guarded_loopback_port(text):
    low = text.lower()
    for variant in (low, re.sub(r"[\"'`]", "", low), re.sub(r"[\"'`\\]", "", low)):
        for m in _LOOPBACK_HOST_PORT.finditer(variant):
            port = int(m.group(1))
            if any(lo <= port <= hi for lo, hi in LOOPBACK_GUARD_PORTS):
                return True
    return False


def _guard_loopback(tool, ti):
    """Claude 가 내부 에이전트(4096–4195) · diode-mux(8795–8814) 루프백 포트를 직접 부르지 못하게 (M-C · AL-01 · AL-12)."""
    if tool in ("Bash", "PowerShell"):
        cmd = ti.get("command")
        if isinstance(cmd, str) and _has_guarded_loopback_port(cmd):
            return _deny(MSG["loopback"])
    elif tool == "WebFetch":
        for v in ti.values():
            if isinstance(v, str) and _has_guarded_loopback_port(v):
                return _deny(MSG["loopback"])
    return None


# ---------------------------------------------------------------- Diode 끄기 막기 (L-28 · AL-12)
#
# 사용자 범위로 설치한 diode@diode 는 프로젝트 .claude/settings(.local).json 의 한 줄 ("enabledPlugins": {"diode@diode": false}
# 또는 "disableAllHooks": true) 이나 명령줄 --settings 만으로 그 세션에서 통째로 꺼진다 [실험 2026-11-28 · Claude Code 2.1.318].
# 사람이 그렇게 하는 것은 관리형 설정만 막는다. 여기서는 Claude 가 (프롬프트 주입 등으로) 도구를 써서 그 길을 여는 것을 막는다.

SWITCH_SETTINGS_NAMES = ("settings.json", "settings.local.json")       # <폴더>/.claude/ 아래 · 사용자 범위 폴더 바로 아래
SWITCH_STATE_NAME = ".claude.json"                                      # Claude Code 의 사용자 상태 파일 (홈 · CLAUDE_CONFIG_DIR)
SWITCH_MANAGED_NAMES = ("managed-settings.json", "managed-mcp.json", "managed-settings.d")   # 관리형 설정 - 어디에 있든
SWITCH_PLUGINS_DIR = "plugins"                                          # 사용자 범위의 설치 기록 · 마켓플레이스 · 캐시
# 프로젝트 설정 파일에 쓰는 글에 이 낱말이 있으면 막는다 (대소문자 무시 · JSON \uXXXX 를 푼 꼴도)
SWITCH_WORDS = ("disableallhooks", "enabledplugins", "diode", "claude_code_simple", "claude_code_safe_mode")
SWITCH_READ_MAX = 1024 * 1024           # Write 가 덮을 기존 설정 파일을 읽어 보는 한도 - 넘으면 막는다 (막는 쪽)
_SWITCH_PATH_KEYS = ("file_path", "path", "notebook_path")

# 셸 (Bash · PowerShell) - 셸은 벽이 아니다. 흔한 꼴만 본다 (변수 · 명령 치환 · 스크립트 파일로 돌려 말하면 지나간다).
_SWITCH_SHELL_WORDS = ("disableallhooks", "enabledplugins", "claude_code_simple", "claude_code_safe_mode")
_CLAUDE_CONFIG_SET = re.compile(r"claude_config_dir\s*=")             # 다른 사용자 폴더로 띄운 claude 에는 Diode 가 없다
_CLAUDE_CLI = r"(?<![\w.-])claude(?:-code)?(?:\.exe|\.cmd|\.ps1)?(?![\w.\\/-])"   # .claude 폴더 · claude\ 폴더는 아니다
_CLAUDE_OFF = re.compile(
    _CLAUDE_CLI + r"[^\n;&|]*?(?<![\w-])plugins?(?![\w-])[^\n;&|]*?(?<![\w-])(?:disable|uninstall|remove|rm)(?![\w-])"
    r"|" + _CLAUDE_CLI + r"[^\n;&|]*?(?<![\w-])--(?:settings|setting-sources|bare|safe-mode|restricted)(?![\w-])")
_SWITCH_MENTION = re.compile(
    r"\.claude[/\\]+(?:settings|plugins)|\.claude\.json|managed-settings|managed-mcp|known_marketplaces|installed_plugins"
    r"|\.claude(?![\w.-]).*settings(?:\.local)?\.json|claude_config_dir[}\"')]*[/\\]+(?:settings|plugins)")
_CMD_START = r"(?<![^\s;&|(/\\])"                                       # 명령 낱말의 앞 (줄 처음 · 빈칸 · 구분자 · 경로의 끝)
_CMD_END = r"(?=[\s;&|)]|$)"
_SHELL_WRITE = re.compile(
    _CMD_START + r"(?:tee|cp|mv|rm|del|erase|echo|copy|move|ren|rename|ln|touch|truncate|sponge|unlink|xcopy|robocopy"
    r"|set-content|out-file|add-content|remove-item|new-item|copy-item|move-item|rename-item|clear-content"
    r"|sc|ac|ni|ri|rd|rmdir)" + _CMD_END +
    r"|(?<![\w-])sed(?![\w-])[^\n;&|]*?\s(?:-[a-z]*i|--in-place)"
    r"|(?<![\w-])perl(?![\w-])[^\n;&|]*?\s-[a-z]*i"
    r"|\.write\s*\(|write_?text|writefile|json\.dump|os\.(?:remove|rename|replace)|shutil\.|rmsync|renamesync|copyfile"
    r"|>")
# 읽기에도 흔히 붙는 되돌림 (2>&1 · >/dev/null · > $null · 2>nul) 은 쓰기 꼴로 세지 않는다
_HARMLESS_REDIR = re.compile(r"\d*>&\d|&?\d*>>?\s*(?:/dev/null|\$null|nul)(?![\w./\\-])|[<>=-]=|=>|->")


def _user_scopes(settings):
    """사용자 범위 폴더 후보: CLAUDE_CONFIG_DIR (있으면) · 홈의 .claude (CLAUDE_CONFIG_DIR 없이 여는 다음 세션의 것)."""
    out = []
    for d in (settings.user_dir, os.path.join(settings.user_home, ".claude") if settings.user_home else None):
        if d and d not in out:
            out.append(d)
    return out


def _name_parts(path):
    return [x.lower() for x in re.split(r"[\\/]+", path) if x]


def switch_target(path, settings):
    """경로가 Claude Code 설정 파일인가 → "user" (내용과 상관없이 막는다) · "project" (쓰는 글을 본다) · None.

    글자 그대로의 경로와 진짜 경로 (심볼릭 링크를 푼 것) 를 둘 다 본다. 파일 이름은 대소문자를 가리지 않는다 (막는 쪽).
    """
    forms = (os.path.abspath(path), norm(path))
    for f in forms:
        parts = _name_parts(f)
        if any(x in SWITCH_MANAGED_NAMES for x in parts) or (parts and parts[-1] == SWITCH_STATE_NAME):
            return "user"
    for d in _user_scopes(settings):
        if inside(path, os.path.join(d, SWITCH_PLUGINS_DIR)):
            return "user"
        if any(norm(path) == norm(os.path.join(d, n)) for n in SWITCH_SETTINGS_NAMES):
            return "user"
    for f in forms:
        parts = _name_parts(f)
        if len(parts) >= 2 and parts[-2] == ".claude" and parts[-1] in SWITCH_SETTINGS_NAMES:
            return "project"
    return None


def _switch_texts(ti):
    """쓰기 도구가 쓰려는 글: 경로 칸 밖의 모든 문자열 (Write 의 content · Edit 의 old_string · new_string ·
    MultiEdit 의 edits 전부 · NotebookEdit 의 new_source · 모르는 새 칸도)."""
    out = []

    def walk(v, key):
        if isinstance(v, str):
            if key not in _SWITCH_PATH_KEYS:
                out.append(v)
        elif isinstance(v, dict):
            for k, x in v.items():
                walk(x, k)
        elif isinstance(v, list):
            for x in v:
                walk(x, key)
    walk(ti, None)
    return out


def _has_switch_word(text):
    for t in (text, _unescape(text)):
        low = t.lower()
        if any(w in low for w in SWITCH_WORDS):
            return True
    return False


def _old_has_switch_word(path):
    """Write 가 통째로 덮을 기존 파일에 그 낱말이 있었나 (있었다면 새 글에서 빠진다). 읽지 못하면 참 (막는 쪽)."""
    try:
        if not os.path.lexists(path):
            return False
        if not os.path.isfile(path) or os.path.getsize(path) > SWITCH_READ_MAX:
            return True
        with open(path, "rb") as f:
            raw = f.read()
    except (OSError, ValueError):
        return True
    variants = _text_variants(raw)
    if variants is None:
        return True
    return any(_has_switch_word(t) for t in variants)


def _shell_switches_off(cmd, cwd, settings):
    """셸 명령이 Diode 를 끄는 꼴인가 (흔한 꼴만 - 셸은 벽이 아니다).

    - 설정 낱말 (disableAllHooks · enabledPlugins · CLAUDE_CODE_SIMPLE · CLAUDE_CODE_SAFE_MODE) · CLAUDE_CONFIG_DIR= 이 있다
    - claude 의 plugin disable|uninstall|remove · plugin marketplace remove|rm (이름과 상관없이) ·
      --settings · --setting-sources · --bare · --safe-mode · --restricted (Diode 없는 claude 를 띄운다)
    - 설정 자리 (.claude/settings · .claude/plugins · .claude.json · managed-settings …) 를 말하면서 쓰기 꼴이 있다
    따옴표 · 역따옴표 · 역슬래시로 쪼갠 꼴 (cl"aude") 도 본다.
    """
    low = cmd.lower()
    variants = (low, re.sub(r"[\"'`]", "", low), re.sub(r"[\"'`\\]", "", low))
    for v in variants:
        if any(w in v for w in _SWITCH_SHELL_WORDS) or _CLAUDE_CONFIG_SET.search(v) or _CLAUDE_OFF.search(v):
            return True
    mention = any(_SWITCH_MENTION.search(v) for v in variants) \
        or any(switch_target(p, settings) for p in _shell_paths(cmd, cwd))
    return bool(mention) and any(_SHELL_WRITE.search(_HARMLESS_REDIR.sub(" ", v)) for v in variants)


def _guard_switch(tool, ti, cwd, settings):
    """Claude 가 도구로 다음 세션의 Diode 를 끄지 못하게 (L-28 · AL-12) — 모든 모드 · 설정 전에도 · 데이터 폴더 보호보다 먼저.

    파일 쓰기 도구: 사용자 범위 설정 · plugins/ · .claude.json · 관리형 설정은 내용과 상관없이 막는다.
    어느 폴더든 .claude/settings(.local).json 은 쓰려는 글에 SWITCH_WORDS 가 있으면 막고, Write 는 덮을 기존 파일에
    그 낱말이 있어도 막는다 (통째로 다시 쓰면 빠지므로). 그 밖 (권한 규칙 고치기 등) 은 통과 - 헛걸림을 줄이려고.
    """
    if tool in WRITE_TOOLS:
        for p in _tool_paths(tool, ti, cwd) or []:
            where = switch_target(p, settings)
            if where == "user":
                return _deny(MSG["switch"])
            if where == "project":
                if any(_has_switch_word(t) for t in _switch_texts(ti)):
                    return _deny(MSG["switch"])
                if tool == "Write" and _old_has_switch_word(p):
                    return _deny(MSG["switch"])
    elif tool in ("Bash", "PowerShell"):
        cmd = ti.get("command")
        if isinstance(cmd, str) and _shell_switches_off(cmd, cwd, settings):
            return _deny(MSG["switch"])
    return None


def on_tool(data, settings, project_dir):
    mode, st = mode_of(project_dir, settings)
    if mode == "raw":
        return _deny(MSG["changed"] if st == "changed" else MSG["raw_tool"])
    tool = data.get("tool_name")
    ti = data.get("tool_input")
    if not isinstance(tool, str) or not isinstance(ti, dict):
        return _deny(MSG["e20"])
    cwd = data.get("cwd") if isinstance(data.get("cwd"), str) and data.get("cwd") else project_dir

    # 어느 폴더에서 열었든 안쪽 도구는 허브로만 (settings 가 없어도 기본 목록은 적용)
    if not tool.startswith(DIODE_MCP_PREFIX) and inner_denied(tool, ti, settings.inner_tools):
        return _deny(MSG["inner"])

    if not tool.startswith(DIODE_MCP_PREFIX):
        g = _guard_switch(tool, ti, cwd, settings) or _guard_data(tool, ti, cwd, settings) or _guard_loopback(tool, ti)
        if g is not None:
            return g

    if mode == "room":
        if settings.state != "ok":
            return _deny(MSG["e20"])
        if tool.startswith(DIODE_MCP_PREFIX):
            return ALLOW
        if tool not in ROOM_TOOLS:
            return _deny(MSG["room_tool"])
        if tool == "WebSearch" and not settings.web_search:
            return _deny(MSG["room_tool"])
        if tool == "Skill":
            name = ti.get("skill") if isinstance(ti.get("skill"), str) else ti.get("name")
            if not isinstance(name, str) or not re.match(r"^diode(?::[A-Za-z0-9_-]+)?\Z", name):
                return _deny(MSG["room_tool"])
            return ALLOW
        if tool in FILE_TOOLS:
            paths = _tool_paths(tool, ti, cwd)
            if paths is None:
                return _deny(MSG["room_outside"])
            for p in paths:
                if not inside(p, project_dir):
                    return _deny(MSG["room_outside"])
                if tool in WRITE_TOOLS and is_protected(p, project_dir):
                    return _deny(MSG["room_protected"])
                if tool != "Glob" and tool != "Grep" and inside(p, os.path.join(project_dir, "outbox")) \
                        and norm(p) != norm(os.path.join(project_dir, "outbox")):
                    if not os.path.isfile(p) or sha256_file(p) not in _confirmed_hashes(settings.home):
                        return _deny(MSG["outbox"])
                if tool == "Grep" and overlaps(p, os.path.join(project_dir, "outbox")):
                    return _deny(MSG["outbox"])     # Grep 은 내용을 읽는다 (Glob 은 이름만)
        return ALLOW

    # other — 안전벨트
    r = _read_scan(tool, ti, cwd, settings)
    if r is not None:
        return r
    if not settings.raw_dirs:
        return ALLOW
    if tool in FILE_TOOLS:
        paths = _tool_paths(tool, ti, cwd)
        if paths is None:
            return _deny(MSG["belt_tool"])
        for p in paths:
            if any(overlaps(p, r) for r in settings.raw_dirs):
                return _deny(MSG["belt_tool"])
        return ALLOW
    if tool in ("Bash", "PowerShell"):
        cmd = ti.get("command")
        if not isinstance(cmd, str):
            return _deny(MSG["belt_tool"])
        if _mentions_raw(cmd, settings.raw_dirs, cwd):
            return _deny(MSG["belt_tool"])
    return ALLOW


def _mentions_raw(cmd, raw_dirs, cwd):
    """셸 명령에 원자료 폴더 경로 (\\ · / 어느 쪽이든 · 대소문자 무시) 가 있는가. cwd 가 원자료 폴더면 참."""
    if any(overlaps(cwd, r) for r in raw_dirs):
        return True
    c = cmd.replace("\\", "/").lower()
    if any(f in c for r in raw_dirs for f in _path_forms(r)):
        return True
    return any(inside(p, r) for p in _shell_paths(cmd, cwd) for r in raw_dirs)


def on_session(data, settings, project_dir):
    mode, st = mode_of(project_dir, settings)
    if st == "changed":
        return 0, json.dumps({"systemMessage": MSG["changed"]}, ensure_ascii=False), ""
    if st == "outside":
        return 0, json.dumps({"systemMessage": MSG["outside_room"]}, ensure_ascii=False), ""
    if mode == "raw":
        return 0, json.dumps({"systemMessage": MSG["raw_prompt"]}, ensure_ascii=False), ""
    if settings.state == "unset":
        return 0, json.dumps({"systemMessage": MSG["unset"]}, ensure_ascii=False), ""
    if settings.state != "ok":
        return 0, json.dumps({"systemMessage": MSG["e20"]}, ensure_ascii=False), ""
    if mode == "other":
        n = guide_hits(project_dir, settings.user_dir, settings.policy)
        if n:
            return 0, json.dumps({"systemMessage": MSG["guide"] % n}, ensure_ascii=False), ""
    return ALLOW


EVENTS = {"prompt": on_prompt, "tool": on_tool, "session": on_session}


def run(event, stdin_bytes, home=None, env=None):
    """(종료 코드, 표준 출력, 표준 오류). 예외는 막는 쪽으로 (prompt 2 · tool deny · session 알림)."""
    env = os.environ if env is None else env
    try:
        if event not in EVENTS:
            return 2, "", "DIODE: 모르는 훅 사건\n"
        data = json.loads(stdin_bytes.decode("utf-8") or "{}")
        if not isinstance(data, dict):
            raise ValueError("입력 꼴")
        project_dir = env.get("CLAUDE_PROJECT_DIR") or data.get("cwd") or os.getcwd()
        settings = load_settings(home or default_data_dir())
        settings.user_dir = user_claude_dir(env)
        settings.user_home = user_home(env)
        settings.local_appdata = env.get("LOCALAPPDATA") or ""
        return EVENTS[event](data, settings, project_dir)
    except Exception:
        if event == "tool":
            return _deny(MSG["e20"])
        if event == "session":
            return 0, json.dumps({"systemMessage": MSG["e20"]}, ensure_ascii=False), ""
        return _block(MSG["e20"])


def main(argv, stdin=None, stdout=None, stderr=None):
    stdin = stdin or getattr(sys.stdin, "buffer", sys.stdin)
    stdout = stdout or sys.stdout
    stderr = stderr or sys.stderr
    event = argv[0] if argv else ""
    data = stdin.read()
    if isinstance(data, str):
        data = data.encode("utf-8")
    code, out, err = run(event, data)
    if out:
        stdout.write(out)
    if err:
        stderr.write(err)
    return code
