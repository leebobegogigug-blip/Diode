# -*- coding: utf-8 -*-
"""D7 사내 LLM 판정 (SP-05 · 부록 A) — 표준 라이브러리 urllib · Python 3.8.

- 설정은 데이터 폴더 config.json 의 llm (works SPEC-llm 의 키). 환경 변수 덮어쓰기 (<접두어>_BASE_URL 등) 는
  받지 않는다 (RULES S-09 · AL-12). 프록시도 환경 변수에서 읽지 않는다 — ProxyHandler 는 빈 사전이고,
  설정 llm.proxy 에 주소를 적었을 때만 그 주소를 쓴다 (null · "" 는 프록시 없음).
- 보내는 것: 부록 A 의 고정 프롬프트 + 펼친 글. 그 밖의 글은 보내지 않는다.
- pass 는 답이 정확히 {"verdict": "pass", "reason": "none"} 한 줄 JSON 일 때뿐이다.
  그 밖의 답 · 오류 · 시간 초과 (60초) · 설정 없음 → block (AL-03).
- 결과는 {"check": "D7", "verdict": "pass"|"block", "reason": "<닫힌 번호>"} 하나. 판정 글 · 답 원문 ·
  키 · 주소는 결과 · 로그 · 예외 글에 넣지 않는다 (AL-11 · W-04). 이 모듈은 아무것도 찍지 않는다.
"""

import json
import os
import re
import socket
import ssl
import threading
import urllib.error
import urllib.request

CHECK = "D7"
TIMEOUT_SEC = 60                 # SP-05 — 이보다 길게 기다리지 않는다
MAX_ANSWER_BYTES = 1048576       # 응답 본문 상한 [제안]
MAX_TEXT_BYTES = 8192            # 펼친 글 상한 (SP-02 와 같다)
MAX_CHUNK_BYTES = 64 * 1024      # 가린 파일 묶음은 파일마다 이 크기의 조각으로 묻는다 (SP-20) - max_bytes 의 상한
MAX_SPANS = 200                  # 사내 LLM 이 한 번에 돌려주는 민감 구절 상한
# 사내 LLM 이 답하는 까닭 번호 (부록 A)
LLM_REASONS = ("name", "number", "path", "code", "other", "none")
# 판정을 못 해 막은 까닭 번호 [제안] — 설정 없음 · 설정 꼴 · 시간 초과 · 연결 · HTTP 오류 · 답 꼴
FAIL_REASONS = ("unset", "config", "timeout", "error", "answer")

PROMPT = (
    "당신은 사내 보안 판정기다. 아래 [글] 이 회사 밖으로 나가도 되는지 판정한다.\n"
    "다음 중 하나라도 있으면 block 이다: 특정 회사 · 제품 · 공정 · 장비 · 고객 · 사람 · 사내 시스템을 알아볼 수 있는 말,\n"
    "수치 (숫자 · 풀어 쓴 수 · 범위 · 비율), 경로 · 주소 · 식별 번호, 코드 원문 · 로그 · 오류 원문.\n"
    "PH_ 로 시작하는 토큰은 가린 이름이므로 그 자체로는 문제가 아니다.\n"
    "답은 JSON 한 줄만: {\"verdict\": \"pass\" 또는 \"block\", \"reason\": \"name|number|path|code|other|none\"}\n"
    "[글]\n"
    "%s\n"
    "[/글]"
)
# 가린 파일 묶음 (SP-20) 의 조각을 묻는 프롬프트 (부록 A2 · 고정 글). 부록 A 는 "코드 원문 · 수치 → block" 이라
# 코드 · 표 묶음을 거의 다 막는다 - 묶음은 모양과 작은 수는 두고, 가려지지 않은 채 남은 사내 값만 묻는다.
PROMPT_BUNDLE = (
    "당신은 사내 보안 판정기다. 아래 [글] 은 회사 밖으로 보내려는 파일 (문서 · 표 · 소스 코드) 의 한 조각이고,\n"
    "사내 값은 PH_ 로 시작하는 토큰으로 이미 가려 두었다. 토큰은 그 자체로는 문제가 아니다.\n"
    "코드 · 표 · 문서의 모양, 0-99 의 작은 정수, 프로그래밍 언어 · 공개 라이브러리의 이름과 문법도 문제가 아니다.\n"
    "다음 중 하나라도 가려지지 않은 채 남아 있으면 block 이다: 특정 회사 · 제품 · 공정 · 장비 · 고객 · 사람 · 사내 시스템을\n"
    "알아볼 수 있는 이름 (식별자 · 주석 · 문자열 안 포함), 실제 사양 · 측정 · 실적으로 보이는 수치, 경로 · 주소 · 호스트 ·\n"
    "메일 · 식별 번호, 키 · 비밀번호 · 토큰 같은 비밀, 로그 · 오류 원문.\n"
    "답은 JSON 한 줄만: {\"verdict\": \"pass\" 또는 \"block\", \"reason\": \"name|number|path|code|other|none\"}\n"
    "[글]\n"
    "%s\n"
    "[/글]"
)
# 방 안 채팅 프롬프트 및 말 봉인 창 결과 실시간 판정용 고정 프롬프트.
PROMPT_CHAT = (
    "당신은 사내 보안 판정기다. 아래 [글] 은 회사 밖 AI 에 보내려는 짧은 대화 · 작업 지시 글이다.\n"
    "PH_ 로 시작하는 토큰은 이미 가린 이름이므로 그 자체로는 문제가 아니다.\n"
    "일반적인 개발 · UI · 작업 용어, 0-99 의 작은 정수, 일상 대화와 일반 질문도 문제가 아니다.\n"
    "다음 중 하나라도 가려지지 않은 채 남아 있으면 block 이다: 특정 회사 · 제품 · 공정 · 장비 · 고객 · 사람 · 사내 시스템을\n"
    "알아볼 수 있는 이름, 실제 사양 · 측정 · 실적으로 보이는 수치, 경로 · URL · 호스트 · 메일 · 식별 번호,\n"
    "키 · 비밀번호 · 토큰 같은 비밀, 사내 코드 원문 · 로그 · 오류 원문.\n"
    "답은 JSON 한 줄만: {\"verdict\": \"pass\" 또는 \"block\", \"reason\": \"name|number|path|code|other|none\"}\n"
    "[글]\n"
    "%s\n"
    "[/글]"
)
# 말 봉인 창에서 사전 없이 민감한 원문 구절을 추출하는 고정 프롬프트.
PROMPT_MASK = (
    "당신은 사내 보안 가명화 추출기다. 아래 [글] 에서 회사 밖으로 보내기 전에 가려야 할 민감한 원문 구절만 뽑는다.\n"
    "대상: 특정 회사 · 제품 · 공정 · 장비 · 고객 · 사람 · 사내 시스템 이름, 실제 수치 · 사양 · 측정값 · 일정 · 식별 번호,\n"
    "경로 · URL · 호스트 · 메일 · 주소, 키 · 비밀번호 · 토큰 같은 비밀.\n"
    "규칙: 반드시 [글] 안에 글자 그대로 들어 있는 부분 문자열만 원형 그대로 넣는다 (바꾸어 쓰거나 새로 만들지 않는다).\n"
    "PH_ 로 시작하는 토큰과 일반적인 개발 · UI · 일상 낱말은 넣지 않는다. 가릴 구절이 없으면 빈 배열을 돌려준다.\n"
    "답은 JSON 한 줄만: {\"spans\": [\"원문구절1\", \"원문구절2\"]}\n"
    "[글]\n"
    "%s\n"
    "[/글]"
)
PROMPTS = {"report": PROMPT, "bundle": PROMPT_BUNDLE, "prompt": PROMPT_CHAT}
# 펼친 글이 프롬프트의 틀을 닫거나 새로 여는 꼴 — 보내지 않고 막는다
_FRAME_RE = re.compile(r"\[\s*/?\s*글\s*\]")
_THINK_RE = re.compile(r"<think>.*?</think>", re.S | re.I)
_HEADER_NAME_RE = re.compile(r"^[A-Za-z0-9\-]{1,64}\Z")
_FILE_REF_RE = re.compile(r"^\{file:(.+)\}\Z")
_ENV_REF_RE = re.compile(r"^\{env:.*\}\Z")


def verdict(v, reason):
    return {"check": CHECK, "verdict": v, "reason": reason}


def _block(reason):
    return verdict("block", reason)


def as_result(check):
    """D7 결과 하나 → SP-05 꼴 {"ok", "hits"}. pass 가 아니면 모두 막음."""
    if isinstance(check, dict) and check.get("check") == CHECK and check.get("verdict") == "pass":
        return {"ok": True, "hits": []}
    reason = check.get("reason") if isinstance(check, dict) else None
    if reason not in LLM_REASONS + FAIL_REASONS:
        reason = "error"
    return {"ok": False, "hits": [{"check": CHECK, "count": 1, "where": ["*"], "reason": reason}]}


class _ConfigError(Exception):
    pass


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """다른 주소로 넘기는 답을 따르지 않는다 (판정 글이 설정 밖 주소로 가지 않게)."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def _resolve_secret(v):
    """키 · 인증 헤더 값. {file:경로} 는 파일 내용 (앞뒤 공백 제거). {env:이름} 은 받지 않는다 (환경 변수를 읽지 않음)."""
    if not isinstance(v, str):
        raise _ConfigError()
    if _ENV_REF_RE.match(v):
        raise _ConfigError()        # [제안] SPEC-llm 의 {env:} 참조는 쓰지 않는다 — 환경 변수로 판정을 흔들지 못하게
    m = _FILE_REF_RE.match(v)
    if m:
        with open(os.path.expanduser(m.group(1)), "r", encoding="utf-8") as f:
            v = f.read().strip()
    if any(ch in v for ch in "\r\n\x00"):
        raise _ConfigError()
    return v


def _settings(llm):
    """llm 설정 → 요청에 쓸 값. 없으면 None (unset) · 꼴이 틀리면 _ConfigError."""
    if not isinstance(llm, dict):
        return None
    base = llm.get("base_url", "")
    model = llm.get("model", "")
    if not base or not model:
        return None
    if not isinstance(base, str) or not isinstance(model, str):
        raise _ConfigError()
    if not re.match(r"^https?://[^\s/@]+(/[^\s]*)?\Z", base) or len(model) > 200 \
            or any(ch in model for ch in "\r\n\x00"):
        raise _ConfigError()
    s = {"url": base.rstrip("/") + "/chat/completions", "model": model, "headers": {}}
    key = llm.get("api_key", "")
    key = _resolve_secret(key) if key else ""
    if key:
        s["headers"]["Authorization"] = "Bearer " + key
    extra = llm.get("extra_headers", {}) or {}
    if not isinstance(extra, dict):
        raise _ConfigError()
    for name, val in extra.items():
        if not isinstance(name, str) or not _HEADER_NAME_RE.match(name):
            raise _ConfigError()
        s["headers"][name] = _resolve_secret(val)
    temp = llm.get("temperature", 0.2)
    mt = llm.get("max_tokens", 2048)
    if isinstance(temp, bool) or not isinstance(temp, (int, float)) or isinstance(mt, bool) \
            or not isinstance(mt, int) or mt <= 0:
        raise _ConfigError()
    s["temperature"], s["max_tokens"] = temp, mt
    to = llm.get("timeout_sec", TIMEOUT_SEC)
    if isinstance(to, bool) or not isinstance(to, (int, float)) or to <= 0:
        raise _ConfigError()
    s["timeout"] = min(float(to), float(TIMEOUT_SEC))
    proxy = llm.get("proxy")
    if proxy is None or proxy == "":
        s["proxies"] = {}
    elif isinstance(proxy, str) and re.match(r"^https?://[^\s]+\Z", proxy):
        s["proxies"] = {"http": proxy, "https": proxy}
    else:
        raise _ConfigError()
    ca = llm.get("ca_file", "")
    if ca and not isinstance(ca, str):
        raise _ConfigError()
    s["ca_file"] = ca or ""
    return s


def _opener(s):
    handlers = [urllib.request.ProxyHandler(dict(s["proxies"])), _NoRedirect()]
    if s["url"].startswith("https://"):
        ctx = ssl.create_default_context(cafile=s["ca_file"] or None)
        handlers.append(urllib.request.HTTPSHandler(context=ctx))
    return urllib.request.build_opener(*handlers)


def _no_dupes(pairs):
    d = {}
    for k, v in pairs:
        if k in d:
            raise ValueError("같은 키")
        d[k] = v
    return d


def _bad_constant(_):
    raise ValueError("NaN")


def _parse_json_line(content):
    """<think>...</think> 를 떼어 내고 JSON 객체 한 줄을 읽는다. 꼴이 틀리면 None."""
    if not isinstance(content, str):
        return None
    s = _THINK_RE.sub("", content).strip()
    if not s or "\n" in s or "\r" in s:
        return None
    try:
        obj = json.loads(s, object_pairs_hook=_no_dupes, parse_constant=_bad_constant)
    except Exception:
        return None
    return obj if isinstance(obj, dict) else None


def parse_answer(content):
    """사내 LLM 의 답 글 → (verdict, reason) 또는 None (꼴이 틀림). pass 는 reason none 일 때만."""
    obj = _parse_json_line(content)
    if obj is None or set(obj) != {"verdict", "reason"}:
        return None
    v, r = obj["verdict"], obj["reason"]
    if v not in ("pass", "block") or r not in LLM_REASONS:
        return None
    if v == "pass" and r != "none":
        return ("block", r)          # 앞뒤가 맞지 않는 답은 막는다
    return (v, r)


def parse_spans(content):
    """사내 LLM 의 민감 구절 배열 답 글 → list 또는 None (꼴이 틀림)."""
    obj = _parse_json_line(content)
    if obj is None or set(obj) != {"spans"}:
        return None
    spans = obj["spans"]
    if not isinstance(spans, list) or len(spans) > MAX_SPANS:
        return None
    if not all(isinstance(x, str) and "\x00" not in x for x in spans):
        return None
    return spans


def _chat_content(s, text, timeout, prompt):
    """사내 LLM 에 프롬프트 한 건을 보내고 응답 본문의 content 를 돌려준다. 실패 시 (None, reason)."""
    body = json.dumps({"model": s["model"], "stream": False, "temperature": s["temperature"],
                       "max_tokens": s["max_tokens"],
                       "messages": [{"role": "user", "content": prompt % text}]},
                      ensure_ascii=False).encode("utf-8")
    headers = {"Content-Type": "application/json"}
    headers.update(s["headers"])
    req = urllib.request.Request(s["url"], data=body, headers=headers, method="POST")
    with _opener(s).open(req, timeout=timeout) as resp:
        if resp.status != 200:
            return None, "error"
        raw = resp.read(MAX_ANSWER_BYTES + 1)
    if len(raw) > MAX_ANSWER_BYTES:
        return None, "answer"
    try:
        data = json.loads(raw.decode("utf-8"))
        return data["choices"][0]["message"]["content"], None
    except Exception:
        return None, "answer"


def _ask(s, text, timeout, box, prompt=PROMPT):
    """한 번 묻는다 → box["out"] = (verdict, reason). 예외는 막는 까닭 번호로."""
    try:
        content, err = _chat_content(s, text, timeout, prompt)
        if err:
            box["out"] = ("block", err)
            return
        got = parse_answer(content)
        box["out"] = got if got else ("block", "answer")
    except Exception as e:          # 오류 글 · 주소는 남기지 않는다 — 번호만
        box["out"] = ("block", "timeout" if _is_timeout(e) else "error")


def _ask_spans(s, text, timeout, box, prompt=PROMPT_MASK):
    """한 번 물어 민감 구절 배열을 받는다 → box["out"] = {"ok": bool, ...}. 예외는 막는 까닭 번호로."""
    try:
        content, err = _chat_content(s, text, timeout, prompt)
        if err:
            box["out"] = {"ok": False, "reason": err}
            return
        spans = parse_spans(content)
        box["out"] = {"ok": True, "spans": spans} if spans is not None else {"ok": False, "reason": "answer"}
    except Exception as e:          # 오류 글 · 주소는 남기지 않는다 — 번호만
        box["out"] = {"ok": False, "reason": "timeout" if _is_timeout(e) else "error"}


def _is_timeout(e):
    if isinstance(e, socket.timeout):
        return True
    if isinstance(e, urllib.error.URLError) and isinstance(getattr(e, "reason", None), socket.timeout):
        return True
    return False


def _run_ask(text, llm, timeout, max_bytes, prompt, worker, on_fail):
    """입력 · 설정 검사 뒤 데몬 스레드로 사내 LLM 을 부르고 시간 제한을 강제한다."""
    if not isinstance(text, str) or not text.strip():
        return on_fail("other")
    limit_bytes = min(int(max_bytes), MAX_CHUNK_BYTES)
    if len(text.encode("utf-8")) > limit_bytes or _FRAME_RE.search(text):
        return on_fail("other")
    try:
        s = _settings(llm)
    except Exception:
        return on_fail("config")
    if s is None:
        return on_fail("unset")
    limit = s["timeout"]
    if timeout is not None:
        limit = min(limit, float(timeout))
    box = {}
    t = threading.Thread(target=worker, args=(s, text, limit, box, prompt), name="diode-d7")
    t.daemon = True
    t.start()
    t.join(limit + 0.5)          # 전체 시간도 묶는다 (조금씩 흘려 보내는 답)
    if t.is_alive() or "out" not in box:
        return on_fail("timeout")
    return box["out"]


def judge(text, llm, timeout=None, max_bytes=MAX_TEXT_BYTES, kind="report"):
    """펼친 글 text 를 사내 LLM 에 묻는다 → {"check": "D7", "verdict", "reason"}. 예외를 내지 않는다.

    timeout 은 시험용 (초) — 설정 timeout_sec 과 60초 중 작은 것보다 짧게만 줄일 수 있다.
    max_bytes 는 묻는 글의 상한 (기본 펼친 글 8 KiB) — 가린 묶음의 조각만 MAX_CHUNK_BYTES 까지 늘린다 (그보다 크게는 못 늘린다).
    kind 는 프롬프트 — "report" (부록 A · 펼친 글) · "bundle" (부록 A2 · 가린 파일 묶음의 조각) · "prompt" (채팅 · 말 봉인). 모르는 값은 block.
    """
    try:
        if kind not in PROMPTS:
            return _block("other")
        v, r = _run_ask(text, llm, timeout, max_bytes, PROMPTS[kind], _ask, lambda code: ("block", code))
        return verdict("pass", "none") if v == "pass" and r == "none" else _block(r)
    except Exception:
        return _block("error")


def extract_spans(text, llm, timeout=None, max_bytes=MAX_CHUNK_BYTES):
    """글 text 에서 가려야 할 민감 구절 목록을 사내 LLM 에 묻는다 → {"ok": True, "spans": [...]} 또는 {"ok": False, "reason"}."""
    try:
        return _run_ask(text, llm, timeout, max_bytes, PROMPT_MASK, _ask_spans,
                        lambda code: {"ok": False, "reason": code})
    except Exception:
        return {"ok": False, "reason": "error"}


def load_llm(home):
    """데이터 폴더 config.json 의 llm 칸. 없으면 None. 꼴이 틀리면 예외."""
    path = os.path.join(home, "config.json")
    if not os.path.exists(path):
        return None
    with open(path, "r", encoding="utf-8") as f:
        cfg = json.load(f)
    if not isinstance(cfg, dict) or cfg.get("format") != 1:
        raise ValueError("설정 꼴")
    return cfg.get("llm")


def judge_home(home, text, timeout=None, max_bytes=MAX_TEXT_BYTES, kind="report"):
    """데이터 폴더의 설정으로 판정한다. 설정을 못 읽으면 block (config)."""
    try:
        llm = load_llm(home)
    except Exception:
        return _block("config")
    return judge(text, llm, timeout=timeout, max_bytes=max_bytes, kind=kind)


def extract_spans_home(home, text, timeout=None, max_bytes=MAX_CHUNK_BYTES):
    """데이터 폴더의 설정으로 민감 구절을 추출한다. 설정을 못 읽으면 {"ok": False, "reason": "config"}."""
    try:
        llm = load_llm(home)
    except Exception:
        return {"ok": False, "reason": "config"}
    return extract_spans(text, llm, timeout=timeout, max_bytes=max_bytes)
