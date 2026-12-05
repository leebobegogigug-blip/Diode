# Diode 10판 — Zero-Config (방 밖 전체 차단 · 사내 LLM 전담 마스킹) 설계

## 1. 배경 및 목적
실무 환경에서 수십·수백 개의 사내 고유명사(`01 사전`)와 사내 작업 폴더 경로(`02 원자료 폴더`)를 사람이 수동으로 입력·유지하는 것은 현실적으로 불가능하며 누락 위험이 크다. 따라서 **"방(`D:\claude\room`) 밖의 모든 데이터는 기본적으로 원자료(차단·마스킹 대상)로 간주하고, 민감 정보 식별·마스킹·판정은 사내 LLM(`06 llm` · `opencode`)에 전담시키는 Zero-Config 구조"로** 전환한다.

## 2. 목표 · 비목표 · 금지 사항
- **목표 (Goals):**
  1. `01 사전`(`dictionary.json` / `words`)과 `02 원자료 폴더`(`policy.raw_dirs`)가 **0개(빈 목록 또는 `dictionary.json` 미존재)여도** 설치·점검(`/diode:setup`)·방 생성·전송(`propose`/`seal`/`bundle`)·문장 가명화(`/diode:speak`)가 완결 동작한다.
  2. `02 원자료 폴더`가 비어 있으면 **방(`room`) 밖의 모든 폴더를 원자료(`raw`)로 간주(Room-Only Default-Deny)해** 일반 프롬프트와 파일/셸 도구를 전면 차단한다(단, 인자 없는 `/diode:*` 슬래시 명령만 프롬프트 훅에서 허용해 어디서든 `/diode:setup` · `/diode:status` · `/diode:room` · `/diode:dict` · `/diode:speak` 실행 가능).
  3. `06 llm`(사내 LLM 설정)을 유일한 필수 설정으로 삼는다(`config.ready(home)` 기준).
  4. 방 안에서 사용자가 Claude 채팅창에 직접 입력하는 프롬프트(`on_prompt`)도 `D3`(경로·주소) 외에 **실시간 `D7` 사내 LLM 프롬프트 검사(`kind="prompt"`)를** 거쳐, 사전이 0개여도 사내 고유명사·수치·코드 직접 입력 실수를 차단한다.
  5. `/diode:speak` 창도 사전이 비어 있을 때 사내 LLM(`extract_spans`)이 입력 문장 속 민감 부분 문자열을 찾아 `PH_xxxx` 메모리 가명 토큰으로 치환하고 `D7` 재검증 후 `[복사]`를 허용하며, `[되돌려 보기]`에서 원래 표현으로 복원한다.
  6. 사용자가 선택적으로 `01 사전` 단어나 `02 원자료 폴더` 경로를 입력하면 기존 결정적 검사(`D2`/`R2`)와 개별 폴더 안전벨트(`other` 모드)가 그대로 동작한다(하위 호환).
- **비목표 (Non-Goals):**
  - 외부 패키지(ML/NER 라이브러리) 추가 금지(`W-02` Python 3.8+ 표준 라이브러리만 사용).
  - `tkinter` 사람 승인 창(`W-07` / `AL-02`) 생략 금지 — 사내 LLM 판정 뒤에도 외부 반출과 내부 지시 전달의 최종 승인은 언제나 사람이 창에서 누른다.
- **금지 사항 (Anti-Goals):**
  - 사내 LLM이 사용자 문장을 자유롭게 재작성해 뜻을 바꾸는 방식 금지(`/diode:speak`는 반드시 원문에 실제로 존재하는 부분 문자열 `spans`만 받아 Python이 결정적으로 `PH_xxxx` 치환).
  - 사내 LLM 무응답·시간 초과·오류·설정 누락 시 통과(fail-open) 금지(`AL-03` fail-closed 엄수).
  - 차단 사유·로그·표준 출력에 사내 단어나 추출된 `span` 원문 노출 금지(`W-04` · `AL-11`).

## 3. 검토한 접근 방식
- **채택 (A): Room-Only Default-Deny + 사내 LLM 전담(`D7` 프롬프트 검사 + `extract_spans` 부분 문자열 토큰화) + 선택형 사전 하이브리드**
  - `raw_dirs == []`일 때 방 밖 전체를 기본 차단하므로 폴더 등록 누락 구멍이 사라지고, `raw_dirs`를 지정한 기존 테스트·특수 환경과도 호환된다.
  - `/diode:speak`에서 LLM은 민감 구절 목록(`{"spans": [...]}`)만 반환하고 치환·토큰 관리·복원은 기존 `PseudonymTable`(메모리 전용, `W-05`)이 맡아 문장 변조가 없다.
- **기각 (B): `/diode:speak`에서 LLM이 통째로 가명화 문장을 다시 쓰게 하는 방식** — 원문 왜곡 및 모르는 토큰 생성 위험이 있고 `[되돌려 보기]` 대응표를 정확히 만들 수 없다.
- **기각 (C): 프롬프트 훅에서 `D7`을 생략하고 `opencode`에만 맡기는 방식** — 사용자가 방 안 Claude 채팅창에 무심코 사내 단어를 타이핑할 때 사전이 0개면 유출을 막지 못한다.

## 4. 세부 아키텍처 및 컴포넌트 변경
1. **`diodelib/scan.py`:**
   - `Policy.__init__`: `words`가 빈 목록이거나 유효 열쇠가 0개여도 예외를 내지 않고 빈 열쇠 목록(`[]`)을 허용한다(단, 문자열이 아닌 원소나 잘못된 정규식은 기존대로 예외 → `E-20`).
   - `policy_from_home(home)`: `dictionary.json`이 없으면 `words = []`로 읽는다(파일이 존재하는데 손상되었거나 상위 `format`이면 기존대로 예외).
   - `seal` · `bundle` · `unseal`은 `policy.derive(extra_words=...)`로 해당 작업의 가명 표/금고 실제 값을 동적으로 추가하므로, 정적 사전이 0개여도 `D2` · `R2` · `U2` 역유입 탐지가 그대로 작동한다.
2. **`diodelib/config.py` · `diodelib/setup.py` · `diodelib/policy_window.py`:**
   - `config.validate_state`: `words_empty` · `raw_empty` 경고를 제거하고 `llm is None`일 때 `"llm_empty"` 경고를 반환한다.
   - `config.ready(home)`: `c["llm"]`이 설정되어 있으면 `dictionary == 0`, `raw_dirs == 0`이어도 `(True, [])`, 미설정이면 `(False, ["llm_empty"])`를 반환한다.
   - `setup.check` / `setup.run_setup`: 빈 사전·빈 원자료 폴더를 차단 사유(`confirms`)로 삼지 않으며, `raw_dirs == 0`일 때 `"원자료 폴더 0개 (방 밖 전체 차단)"`으로 표시한다. `06 llm`이 없을 때만 정책 창을 띄운다.
   - `policy_window`: `01 사전` · `02 원자료 폴더` 안내문을 선택 입력(비우면 사내 LLM 전담 · 방 밖 전체 차단)으로 고치고 `WARN_TEXT["llm_empty"]`를 표시한다.
3. **`diodelib/judge.py`:**
   - `PROMPTS["prompt"]` (`PROMPT_CHAT`): 채팅 프롬프트 및 말 봉인 결과 검증용 고정 프롬프트. `PH_` 토큰·일반 개발 용어·0~99 작은 정수는 허용(`pass`)하고, 회사·제품·공정·장비·고객·사람·사내 시스템명·실제 수치·경로/주소/식별자·비밀·로그는 차단(`block`)한다.
   - `PROMPT_MASK` + `parse_spans(content)` + `extract_spans(text, llm, timeout=None)` + `extract_spans_home(home, text, timeout=None)`: 입력 글에서 가려야 할 원문 부분 문자열 배열 `{"spans": [...]}`만 JSON 한 줄로 추출한다. 실패 시 `{"ok": False, "reason": ...}`로 닫힌다.
4. **`diodelib/hook.py` · `diodelib/status.py`:**
   - `Settings`가 `config.json`의 `llm` 설정도 함께 읽는다.
   - `mode_of(project_dir, settings)`: `raw_dirs`와 겹치면 `("raw", None)`, `room_state == "ok"`면 `("room", "ok")`, `room_state == "changed"`면 `("raw", "changed")`, **`settings.state == "ok"`이고 `not settings.raw_dirs`이면 `("raw", "outside")`를** 반환한다.
   - `on_prompt`: `mode == "raw"`이고 `st == "outside"`일 때 인자 없는 `_DIODE_CMD`(`^\s*/diode:[a-z-]+\s*$`)만 통과시키고 그 밖의 프롬프트는 `MSG["outside_room"]`으로 막는다. 방(`mode == "room"`)에서 `settings.llm`과 `settings.policy.word_keys`가 둘 다 비어 있으면 `MSG["e20"]`으로 막고, `settings.llm`이 있으면 `D2` · `D3` · `@파일` 통과 후 `judge.judge(prompt, settings.llm, timeout=PROMPT_LLM_TIMEOUT_SEC, kind="prompt")`로 실시간 `D7` 검사를 수행하며, `hooks/hooks.json`의 `10s` hook 예산 안에서 `PROMPT_LLM_TIMEOUT_SEC = 8.0`과 `8 KiB`(`MAX_TEXT_BYTES`) 상한을 유지한다(더 긴 글은 `/diode:speak` 또는 깨끗한 방 안 파일을 사용한다).
   - `status.build_status`: `settings.state == "ok"`이고 `(settings.raw_dirs or settings.llm is not None or settings.policy.word_keys)`이면 `seatbelt = "on"`을 돌려준다.
5. **`diodelib/speak.py`:**
   - `SpeakSession._load`: `words`와 `llm` 중 하나라도 유효하면 `"ready"`, 둘 다 없으면 `"llm_empty"`(`EXIT_UNAVAILABLE = 3`)로 거부한다.
   - `SpeakSession.seal`: ① 정적 사전 단어(`self._words`) 치환 → ② `self._llm`이 있으면 `extract_spans(..., max_bytes=judge.MAX_CHUNK_BYTES)`(`64 KiB`, `MAX_SEALED_BYTES` `64 KiB`와 일치)로 받은 원문 내 민감 부분 문자열(길이 긴 순, `dict_key` 2자 이상, 기존 `PH_` 토큰 제외)을 `self._table.token_for(span, "word")`로 치환 → ③ `D2 · D3 · D4 · D6` 결정적 검사 → ④ `self._llm`이 있으면 `judge(..., kind="prompt", max_bytes=judge.MAX_CHUNK_BYTES)`(`64 KiB`)로 `D7` 재검증까지 통과해야 `copyable = True`가 된다.
6. **문서 및 불변식 동기화:**
   - `docs/PLAN.md`(`AL-03` · `AL-12`), `docs/SPEC.md`(`SP-05` · `SP-09` · `SP-11` · `SP-15`), `docs/MANUAL.md`, `docs/CHECKLIST.md`, `INSTALL.md`, `README.md`(`테스트 N`), `tests/test_skeleton.py`를 코드와 일치시킨다.
