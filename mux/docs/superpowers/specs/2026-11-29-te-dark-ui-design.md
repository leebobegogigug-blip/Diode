# Diode × diode-mux — Teenage Engineering Carbon Dark UI 전면 개편 설계서

- **작성일:** 2026-11-29
- **범위:** `Diode/mux/` 브라우저 애플리케이션 + PTY 배너/ANSI 테마 + `Diode` 본체 Python `tkinter` 창(`confirm.py` · `policy_window.py` · `speak.py`) + 헌법 조항(`RULES.md` W-10 · `AGENTS.md`)

---

## 1. 의도와 이유 (Intent & Why)

사용자는 첨부한 `teenage engineering — Style Reference` 문서와 CSS 토큰(`theme.css` · `variables.css`)을 기준으로, **`mux` 브라우저 화면부터 `Diode`의 Python `tkinter` 창까지 가능한 모든 UI 요소를 100% 다크 테마(Teenage Engineering Carbon Dark)로 전면 재개편**하기를 원합니다.

기존 `mux/web/` 화면은 5색 네온 팔레트(시안 · 바이올렛 · 앰버 · 에메랄드 · 크림슨)와 ASCII 상자 테두리(`╔══╗`), 굵은 글씨(`font-weight: 700`)를 섞어 썼고, `Diode` 본체의 `tkinter` 창들은 이전 works `DESIGN.md`의 네이비 · 라임 팔레트를 썼습니다. 이번 개편의 목적은 두 계층의 시각 언어를 **하나의 절제된 하드웨어 계측기 문법(Teenage Engineering Carbon Dark)**으로 통일하는 것입니다.

핵심 미학은 다음과 같습니다:
- **어두운 진열장 평면(`#0f0e12` Carbon)과 깊은 터미널 컷아웃(`#000000` Ink Black)의 직선 단차**: 그림자 · 그라데이션 · 블러 · 둥근 모서리(`0px`)가 전혀 없습니다.
- **초세선(hairline) 타이포그래피와 1px 직선 구획선**: 장식 대신 `weight 100`(본문 · 라벨 · 표 · 메타)과 `weight 300`(`19px+` 제목 · 수치 계기 · 상단 워드마크), 그리고 `1px` 직선 테두리만으로 기술 도면처럼 화면을 나눕니다.
- **극도로 절제된 단일 유채색(`#f0a800` Amber)**: 평상시 화면은 순수 무채색 5단계만 쓰며, **유일한 유채색인 호박색(`#f0a800`)은 사람 승인 보류(`V < Vth`) · 권한 대기(`PERM`) · 역방향 차단(`R1–R6` · `U2` · `GT` 게이트 잠김) · 서버 종료 경고 삼각형**에만 배급합니다. 빨강은 어디에도 쓰지 않습니다(W-10).

---

## 2. 목표 · 비목표 · 안티 목표 (Goals, Non-Goals, Anti-Goals)

### 목표 (Goals)
1. **`mux/web/` 전면 재설계**:
   - 상단 내비게이션 바(`~60px`, 좌측 `diode — mux` `24px` `weight 300`, 우측 `20×20px` `1px` 선형 기하학 SVG 아이콘 + `13px` `weight 100` 라벨, `15px` 간격) 신설.
   - 분할 스테이지 · 패인 헤더 · 하단 Carbon 상태 푸터 · `00:overview` 카탈로그 화면(`max-width: 1200px`, 3열 수직 구획 그리드 + 세부 표) · `DIODE` 에어록 기술 데이터시트(`40px`/`26px` `weight 300` 수치 계기, `1px` 직선 회로도, `X-Ray` · `D1–D8` 행, 차단/보류 시 호박색 경고 삼각형 배너) · 도움말 및 종료 확인 모달(호박색 삼각형 + 검은 손바닥 정지 아이콘 SVG)을 모두 TE Carbon Dark 규격으로 재구축.
2. **터미널(`xterm.js` + `mux/src/ws.rs`) 테마 통일**:
   - `xterm.js` ANSI 16색 팔레트에서 네온 핑크/크림슨/시안을 제거하고 `#000000` 바탕 · `#f6f8f7` 기본 잉크 · `#b2b2b2` 보조 무채색 · `#f0a800` 커서 및 호박색 강조로 재구성.
   - `mux/src/ws.rs`의 게이트 대기/차단 배너 ANSI 이스케이프 코드도 무채색 + 호박색(`33m`) 조합으로 정리.
3. **`Diode` Python `tkinter` 3개 창 다크 테마 개편**:
   - `diodelib/confirm.py`(승인 창), `diodelib/policy_window.py`(정책 편집 창), `diodelib/speak.py`(말 봉인 창)의 `PALETTE` · 상태 칩(`_CHIPS`, `_STATUS_FG`) · 단추 · 입력 칸 · 목록 상자 · 스크롤바를 Carbon Dark(`#0f0e12` · `#000000` · `#f6f8f7` · `#b2b2b2` · `#26252b` + `#f0a800`)로 전환하고, `mux` 재빌드를 통해 원샷 실행 파일 내장 아카이브에도 반영.
4. **헌법 및 자동 검증 일치**:
   - `RULES.md` W-10과 `AGENTS.md` 헌법 요약을 먼저 개정하고, 단위 테스트(`test_confirm.py` · `test_policy_window.py` · `test_speak.py` · `frontend_check.mjs`)와 `tools/diode_check.py --strict`가 새 팔레트와 반칙 금지 조항을 자동 검증하게 합니다.

### 비목표 (Non-Goals)
- `README.md`의 대표 일러스트(`docs/img/diode-banner.png`) 교체 — W-10에 명시된 예외 그림 한 장은 그대로 유지합니다.
- `Diode`의 보안 판정 논리(`ConfirmSession`, `PolicySession`, `SpeakSession`, `hook.py`, `hub.py`)나 CLI 프로토콜 변경 — 논리와 입출력 계약은 건드리지 않습니다.
- `mux`의 WebSocket 프로토콜 · `TmuxKeymap` 단축키(`Ctrl+B` 프리픽스, 한글 `Ctrl+ㅠ` 포함) · 분할 트리 자료구조 변경 — 기능 동작은 100% 그대로 유지합니다.

### 안티 목표 (Anti-Goals — 작동하더라도 실패로 간주하는 것)
- `border-radius > 0px`, `box-shadow`, `text-shadow`, `backdrop-filter`, CSS `linear-gradient` / `radial-gradient` 사용.
- 빨강 계열(`#fb7185`, `crimson`, `red`, `salmon` 등) 또는 장식용 다중 네온 색상(시안 · 바이올렛 · 에메랄드 무지개 배지) 잔류.
- `mux/web/` UI 크롬에서 `font-weight: 400` 이상의 굵은 글씨(`<b>`, `font-weight: 700`) 사용, 혹은 본문 글씨 크기를 `13px` 미만으로 축소.
- 본문 문단 가운데 정렬(`text-align: center`) 또는 ASCII 테두리 문자(`╔══╗`, `┌──┐`)로 구획을 꾸미는 것.
- 외부 웹 폰트 CDN(`fonts.googleapis.com` 등) 호출(W-03 위반).
- `STYLE.md` §6 및 `test_skeleton.py`가 고정한 `tkinter` 창 제목 · 단추 이름 · 필드 라벨 변경.

---

## 3. 제약 사항 (Constraints)

1. **헌법 우선 개정(`RULES.md` 등급 규칙)**: W-10을 바꾸려면 `RULES.md`와 `AGENTS.md`를 수정하는 커밋이 먼저 나가야 합니다. 이때 `test_skeleton.py`의 `test_w10_exception_names_the_one_banner`(`docs/img/diode-banner.png` 정확히 1회 언급 및 `한 장에만 적용되는 예외` 문구 유지)와 `test_agents_summary_matches_the_rules`를 통과해야 합니다.
2. **완전 오프라인(`W-03`) 및 라이선스(`W-12`)**: 외부 CDN/웹 폰트 요청은 금지됩니다. `mux` 웹 UI는 로컬 폰트 스택(`'te-20', 'Inter', 'Helvetica Neue', 'Segoe UI', -apple-system, system-ui, sans-serif`)에 더해 오픈소스 `Inter` Thin(`100`)/Light(`300`) 서브셋 WOFF2(또는 시스템 Thin/Light 산세리프 + 한글 `'Apple SD Gothic Neo'`, `'Malgun Gothic'`, `'Noto Sans CJK KR'` Light/Thin 폴백 — 아래 6절 빌더 결정 참조)를 쓰며, 폰트 파일을 포함할 경우 `OFL.txt` 라이선스를 함께 둡니다.
3. **`tkinter` 보안 · AST 불변식 보존**:
   - `diodelib/confirm.py`: `os` 호출 0건, 파일 쓰기 0건, `DISPLAY`/`WAYLAND_DISPLAY` 외 환경 변수 읽기 0건, `SEND_DELAY_S = 2.0`, 기본 초점 `[버리기]`, `Enter` 전송 불가, 묶음(`bundle`) 모든 항목 열람 강제.
   - `diodelib/policy_window.py`: `TkView`에서 `config` 직접 참조 금지, `PALETTE`는 `confirm.PALETTE` 공유(소스 내 직접 `#RRGGBB` 하드코딩 0건), 허용 기호 집합(`· › ‼ ● ○`) 준수.
   - `diodelib/speak.py`: `PALETTE`는 `confirm.PALETTE` 공유(소스 내 직접 `#RRGGBB` 하드코딩 0건), `restored` 칸 복사/선택 내보내기 차단, 허용 기호 집합(`· › ‼`) 준수.
   - 이모지 및 2칸 폭 기호(`\u2713` `✓`, `\u26a0` `⚠`, `\u2605` `★`, `U+1F000..U+1FAFF`) 절대 금지(`√` `\u221a`는 `confirm.py` 목록 표시용 기존 기호 유지).
4. **고정 문구 보존(`docs/STYLE.md` §6)**:
   - 창 제목: `Diode - 승인`, `Diode - 정책`, `Diode - 말 봉인`
   - 단추 및 필드 라벨: `보내기`, `넘기기`, `고치기`, `버리기`, `복사`, `저장`, `닫기`, `폴더 고르기`, `예시 넣기`, `봉인`, `비우기`, `되돌려 보기`, `01 사전`, `02 원자료 폴더`, `04 일꾼 명령`, `06 방 자리`, `06 llm` 등 테스트가 검사하는 모든 한국어 문자열을 글자 그대로 유지합니다.

---

## 4. 검토한 접근안과 사용자 결정 (Approaches)

대화에서 세 가지 범위를 비교했고, 사용자가 **접근안 C**를 선택했습니다(`"가능한 모든 요소들 다 te ui 다크테마로"`):

| 접근안 | 범위 | 장단점 | 채택 여부 |
|---|---|---|---|
| **A. `mux/web/` 브라우저 UI 한정 개편** | `mux/web/`의 HTML/CSS/JS만 TE Carbon Dark로 교체 | 변경 범위가 작지만, 승인 창(`tkinter`)이 열릴 때 네이비 · 라임 창이 떠서 시각적 단절 발생 | 기각 |
| **B. `mux/web/` + PTY 터미널/배너 개편** | 브라우저 UI + `xterm.js` 테마 + `ws.rs` 배너까지 통일 | `mux` 내부는 일관되나, `Diode` 본체 창(`confirm` · `policy` · `speak`)은 기존 테마로 남음 | 기각 |
| **C. 전 계층 통합 개편 (`mux` 웹 + PTY + `Diode` `tkinter` 창 + W-10 개정)** | 브라우저 UI, `xterm.js` 및 PTY 배너, `Diode`의 3개 `tkinter` 창, `RULES.md` W-10까지 모두 단일 TE Carbon Dark 디자인 시스템으로 통일 | 헌법 조항 · 단위 테스트 · 내장 번들 재빌드까지 함께 다뤄야 하지만, 사용자가 마주하는 모든 창과 터미널이 하나의 하드웨어 계측기처럼 완전히 일관됨 | **채택 (사용자 결정)** |

---

## 5. 상세 설계 명세 (Design Specification)

### 5.1 공통 디자인 토큰 (All-Dark Carbon Inversion)

첨부된 `variables.css` / `DESIGN.md`의 5개 무채색을 올-다크 모드로 반전하고, 단일 상태 색(`#f0a800`)만 추가합니다:

| 토큰 이름 | 값 | 역할 |
|---|---|---|
| `--color-carbon` (`carbon`) | `#0f0e12` | 기본 다크 캔버스 · 상단 바 · 하단 바 · 데이터시트 표면 · 모달 바탕 (미세한 보랏빛 기운이 감도는 기계식 다크 평면) |
| `--color-ink-black` (`black`) | `#000000` | 터미널 컷아웃 바탕 · 입력/코드 우물 · 반전 단추 바탕 (`#0f0e12`와의 직선 단차로 깊이 표현) |
| `--color-canvas-mist` (`mist`) | `#f6f8f7` | 기본 전경 본문 · 주요 수치 · 활성 포커스 선 · 기본 강조 단추 바탕 |
| `--color-graphite` (`graphite`) | `#b2b2b2` | 보조 캡션 · 메타데이터 · 비활성 라벨 ("금속판 각인" 질감) |
| `--color-hairline` (`hairline`) | `#26252b` | 기본 `1px` 구조 구획선 (첨부 `#e5e5e5` Steel Gray의 Carbon 다크 대응선; 보조 어두운 표면 `carbon_raised`: `#17161c`, 비활성 잉크 `dim`: `#66656d`) |
| `--color-amber` (`amber`) | `#f0a800` | **유일한 유채색**: `V < Vth` 승인 대기 · `PERM` 대기 · `R1–R6` / `U2` / `GT` 차단 · 종료 경고 삼각형 · 터미널 블록 커서 |

**타이포그래피 및 간격 토큰 (`mux/web/`):**
- `--font-te-20`: `'te-20', 'Inter', 'Helvetica Neue', 'Segoe UI', 'Apple SD Gothic Neo', 'Malgun Gothic', system-ui, -apple-system, sans-serif`
- `--font-te-40`: `'te-40', 'Inter', 'Helvetica Neue', 'Segoe UI', 'Apple SD Gothic Neo', 'Malgun Gothic', system-ui, -apple-system, sans-serif`
- `--font-mono`: `'JetBrains Mono', 'Cascadia Mono', 'Consolas', 'SF Mono', 'D2Coding', ui-monospace, monospace` (오직 `xterm.js` PTY 내부와 고정폭 해시/코드 표시에만 사용)
- 웨이트: `--font-weight-thin: 100` (기본 본문 · 캡션 · 표 · 링크 · 단추), `--font-weight-light: 300` (`19px+` 부제목 · `24px` 워드마크 · `26px`/`40px` 계기 수치). **UI 크롬에서 `font-weight > 300` 사용 금지.**
- 크기 스케일:
  - `--text-caption`: `13px` / `line-height: 1.5` (최소 본문 바닥선 — 러닝 카피에 `13px` 미만 사용 금지)
  - `--text-subheading`: `19px` / `line-height: 1.15` (`weight 300`)
  - `--text-heading-sm`: `24px` / `line-height: 1.15` (`weight 300`, 상단 워드마크)
  - `--text-heading`: `26px` / `line-height: 1.15` (`weight 300`, 중간 계기 수치 · 모달 제목)
  - `--text-heading-lg`: `40px` / `line-height: 1.11` (`weight 300`, 주요 데이터시트 계기판 수치)
- 간격 스케일: `--spacing-15: 15px`, `--spacing-22: 22px`, `--spacing-33: 33px`, `--spacing-66: 66px`.
- 모서리 반경 및 그림자: 모든 요소 `border-radius: 0px`, `box-shadow: none`.

---

### 5.2 `mux/web/` 컴포넌트별 설계

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│ diode — mux                               [□]        [⊞]      [◫]     [▷│]   [?]    [△]  │ ← #0f0e12 Carbon Top Nav (60px)
│                                         overview  workspace  split   diode  help  stop   │   24px w300 좌측 · 20x20 1px SVG + 13px w100 우측
├──────────────────────────────────────────────┬───────────────────────────────────────────┤ ← 1px #26252b 직선 구획
│ 01 / claude                     claude-room  │ 02 / diode                 airlock sheet  │ ← 28px 패인 바 (#0f0e12 · 포커스 시 상단 1px #f6f8f7)
├──────────────────────────────────────────────┼───────────────────────────────────────────┤
│ #000000 Ink Black PTY (0px 여백 · 직선 컷)    │ #0f0e12 Carbon 데이터시트                  │
│                                              │ [live] [01 fwd] [02 hold] [03 block]      │
│ $ claude                                     │ ───────────────────────────────────────── │
│ ▊ (#f0a800 커서)                              │ 01 confirm   02 outbox  03 inbox  04 cap  │
│                                              │ 00           01         02        14%     │ ← 40px / 26px weight 300 수치 리드아웃
│                                              │ ───────────────────────────────────────── │
│                                              │ pn-junction · x-ray · d1–d8 (13px w100)   │
│                                              ├───────────────────────────────────────────┤
│                                              │ 03 / opencode               opencode:4096 │
│                                              ├───────────────────────────────────────────┤
│                                              │ #000000 Ink Black PTY                     │
├──────────────────────────────────────────────┴───────────────────────────────────────────┤
│ 0:overview   1:claude×diode*   [+]                ^b:ready · ws:live · room:ok · vth:00  │ ← #0f0e12 Carbon Footer (33px 리듬)
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **상단 내비게이션 바 (`<header class="te-nav" id="te-nav">` in `index.html` + `app.js`)**:
   - 바탕 `#0f0e12`, 높이 `60px`(모바일 `vp-375`에서는 컴팩트 래핑), 좌우 패딩 `22px` (`overview` 전체 폭에서는 내부 정렬 조화), 하단 `1px solid #26252b`.
   - 좌측: 소문자 워드마크 `diode — mux` (`24px`, `weight 300`, `#f6f8f7`) + 현재 상태 캡션(`13px`, `weight 100`, `#b2b2b2`).
   - 우측: `15px` 간격(`--spacing-15`)으로 배열된 아이콘+라벨 엔트리(`overview`, `workspace`, `split v`, `split h`, `diode`, `new win`, `help`, `shutdown`).
   - 각 아이콘은 `20×20px` 정사각형 `svg`(`stroke="currentColor"`, `stroke-width="1"`, `fill="none"`, `stroke-linecap="butt"`, `stroke-linejoin="miter"`)로 그려 선 굵기가 `weight 100` 서체와 일치하게 합니다. 활성 뷰는 `#f6f8f7` + 하단 `1px` 직선, 비활성은 `#b2b2b2`, `shutdown` 호버 시에만 `#f0a800`.

2. **분할 스테이지 및 패인 크롬 (`renderNodeDom` in `app.js`, `terminal.css`)**:
   - 분할 구분선(`.mux-divider`): 평소 `1px`(`3px` 히트 영역 내 `1px` `#26252b` 선), 드래그/호버 시 `#f0a800` 호박색 직선.
   - 패인 컨테이너(`.mux-pane`): `0px` 내부 패딩, `border: 0`, 비활성 패인 상단 `1px solid #26252b`, **포커스된 패인은 역할별 무지개 색 대신 선명한 `1px solid #f6f8f7` 상단 직선과 `#f6f8f7` 타이틀**로 표시(단, 패인이 종료/오류 대기 상태일 때만 `#f0a800` 호박색 표시).
   - 패인 바(`.pane-bar`): 높이 `28px`, 바탕 `#0f0e12`, 하단 `1px solid #26252b`, 좌측 정렬 `13px` `weight 100`:
     - 좌측: `01 / claude` (`#b2b2b2`), 패인 제목 (`#f6f8f7`), 작업 경로 (`#b2b2b2`).
     - 우측: 상태 표기(`pty · live` `#b2b2b2` 또는 `exit(N)` `#f0a800`) 및 미니멀 텍스트 액션(`split v` · `split h` · `zoom` · `close`, `13px` `weight 100`, 호버 시 밑줄).
   - 프로세스 종료 스트립(`.pty-exit-strip`): `#0f0e12` 바탕, 상단 `1px solid #f0a800`, `#f0a800` 안내 문구 + 반전 단추(`#f6f8f7` 바탕 `#000000` 글씨 `respawn`).

3. **`xterm.js` 터미널 및 `mux/src/ws.rs` 배너**:
   - `XTERM_THEME` (`pty_pane.js`):
     - `background: "#000000"`, `foreground: "#f6f8f7"`, `cursor: "#f0a800"`, `cursorAccent: "#000000"`, `selectionBackground: "rgba(246, 248, 247, 0.18)"`.
     - ANSI 16색에서도 빨강 슬롯(`red`, `brightRed`)을 빨강 대신 호박색(`#f0a800`, `#f5be41`)으로 매핑하고, 나머지 슬롯은 `#f6f8f7` / `#d4d6d8` / `#b2b2b2` / `#7a7982` 무채색 계조로 두어 터미널 출력에서도 빨강이나 네온 무지개가 뜨지 않게 합니다(W-10 준수).
     - 터미널 글씨 크기 `13px`, `lineHeight: 1.35`, 셀 내부 여백 최소화(`0px` 카드 패딩 원칙에 맞춰 가장자리까지 밀착).
   - `ws.rs` 폴백/게이트 배너: 시안(`36m`)을 제거하고 무채색(`0m`/`90m`)과 호박색 경고(`33m`)만 사용합니다.

4. **`DIODE` 에어록 데이터시트 패인 (`diode_pane.js`, `terminal.css`)**:
   - 모든 ASCII 상자(`╔`, `╠`, `╗`, `┌──`)와 `font-weight: 700`, `10.5px` 소형 텍스트, 5색 칩을 제거합니다.
   - 바탕 `#0f0e12`, 좌우 여백 `22px`, 상하 섹션 구분은 `1px solid #26252b` 수평선과 `15px` 요소 간격으로 구성합니다.
   - **상단 모드 전환 바**: `live` · `01 forward` · `02 vth hold` · `03 reverse block` 및 단계 `s1–s5`를 `13px` `weight 100` 플랫 탭(활성 시 `#f6f8f7` 바탕 `#000000` 글씨, 보류/차단 활성 시 `#f0a800` 바탕 `#000000` 글씨)으로 배치.
   - **상태 콜아웃 배너**:
     - 정상(`live` 정상 / `forward`): `#000000` 평면 위 `1px solid #26252b`, `#f6f8f7` `13px` `weight 100` 텍스트.
     - **보류(`confirm`) 또는 차단(`blocked` / `live` 비정상)**: TE 시그니처 **호박색 경고 블록(`#f0a800` 바탕, `#000000` 잉크)** 안에 `20×20px` 검은 경고 삼각형 SVG 아이콘과 `13px` `weight 100` `#000000` 설명문을 좌측 정렬로 배치.
   - **4열 핵심 수치 리드아웃(`.readout-4`)**:
     - `1px solid #26252b` 수직 구획선으로 나뉜 4열(`01 confirm vth`, `02 sealed out`, `03 claude in`, `04 budget`).
     - 라벨은 `#b2b2b2` `13px` `weight 100`, 숫자는 `--font-te-40` `26px`~`40px`(`clamp(26px, 2.6vw, 40px)`, `line-height: 1.11`, `weight 300`)로 크게 표시합니다. 평소 색상은 `#f6f8f7`이며, `confirm > 0`이거나 `blocked`인 항목만 `#f0a800`으로 점등합니다.
   - **`01 pn-junction` 3열 기술 도면**:
     - `anode / claude` — `junction / diode` — `cathode / internal agent` 3열이 `22px` 거터와 `1px solid #26252b` 수직선으로 나뉘며, 모든 설명은 `13px` `weight 100` 좌측 정렬입니다.
     - 하단 신호 흐름 레일(`inbound` / `outbound`)은 순수 단선 기하학 문자(`───▶│───▶`, 차단 시 `───×│───`)와 무채색/호박색 상태 표기만 씁니다.
   - **`02 mask & seal x-ray` · `03 d1–d8 gates & internal agent` · `04 airlock audit`**:
     - `1px solid #26252b` 행 구분선으로 정돈된 좌측 정렬 `13px` `weight 100` 기술 명세표.
     - `D1–D8` 8개 게이트 중 정상 항목은 `#f6f8f7` / `#b2b2b2` 무채색으로 조용히 앉히고, `WAIT` / `HOLD` / `BLOCK` / `REJECT` / `FROZEN` / `ERR` 상태인 게이트만 `#f0a800` 호박색으로 드러냅니다.

5. **`00:overview` 카탈로그 화면 (`overview_pane.js`, `terminal.css`)**:
   - TE 레퍼런스의 레이아웃 규격(`max-width: 1200px`, 좌우 `66px` 패딩 — 좁은 창에서는 `22px` 반응형 축소, 섹션 간격 `66px`, 열 간격 `22px` + `1px solid #26252b` 수직선)을 그대로 적용합니다.
   - 상단 헤더: `40px` `weight 300`(`line-height: 1.11`) 제목 `session overview` + 우측 스폰 액션 링크(`+ shell pty`, `+ opencode pty`, `+ claude gated pty` — `13px` `weight 100`, `1px solid #f6f8f7` 직선 버튼).
   - **01 live pty multiplexer panes**: 3열 카탈로그 그리드(`.te-grid-3`, 각 타일은 `0px` 카드 패딩, 상단 `#000000` 터미널 상태 뷰포트 블록 + 하단 `13px` `weight 100` 패인 메타데이터 + `jump to pane` / `respawn` 액션 링크, 열 사이 `22px` 거터와 `1px solid #26252b` 수직 구획선).
   - **02 delegated internal agent sessions**: `1px solid #26252b` 수평선으로 구획된 `13px` `weight 100` 좌측 정렬 데이터 테이블.

6. **도움말 모달 및 호박색 삼각형 종료 확인 모달 (`renderModal` in `app.js`)**:
   - **도움말(`help`)**: 어두운 디밍 평면(`rgba(0, 0, 0, 0.78)`, 블러 없음) 위 `#0f0e12` 직각 시트(`border: 1px solid #f6f8f7`, 패딩 `33px`). 제목 `26px` `weight 300` `keybindings & airlock guide`, 키 표는 `13px` `weight 100` 2열 직선 목록.
   - **서버 종료 확인(`shutdown`)**: 첨부 레퍼런스의 **Cookie Consent Triangle / Warning Overlay**를 재해석합니다. `#f0a800` 호박색 경고 패널 안에 검은색 정삼각형 + 손바닥 정지(hand-stop) `1px` 기하학 SVG와 `13px` `weight 100` `#000000` 안내문을 담고, 하단에 두 개의 직각 버튼을 둡니다:
     - `cancel (n)` (`id="sd-cancel"`): 텍스트 전용(`background: transparent`, `color: #000000`, `weight 100`, `padding: 8px 16px`).
     - `shutdown all (y)` (`id="sd-yes"`): 솔리드 `#000000` 바탕 + `#f6f8f7` 텍스트(`0px` 반경, `padding: 8px 16px`).

7. **하단 Carbon 상태 푸터 (`#tmux-bar` in `app.js`, `terminal.css`)**:
   - 바탕 `#0f0e12`, 상단 `1px solid #26252b`, 높이 `33px`(`--spacing-33` 리듬), 좌우 패딩 `22px`, 모든 항목 `13px` `weight 100`.
   - 좌측 윈도우 탭(`0:overview`, `1:claude×diode`, `+`): 활성 탭은 `#f6f8f7`, 비활성은 `#b2b2b2`.
   - 우측 상태 지표(`^b:tmux`, `ws:live`, `room:ok`, `belt:on`, `vth:00`, `wrk:online`): 평소 `#b2b2b2`, `^b` 프리픽스 장전(`prefixArmed`)이나 `vth > 0` 또는 오류 시에만 `#f0a800` 호박색(`#f0a800` 바탕 `#000000` 텍스트 또는 `#f0a800` 잉크)으로 표시.

---

### 5.3 `Diode` 본체 Python `tkinter` 3개 창 설계 (`confirm.py` · `policy_window.py` · `speak.py`)

세 모듈이 공유하는 `confirm.PALETTE`를 Carbon Dark 무채색 + 단일 호박색(`#f0a800`)으로 교체합니다:

```python
PALETTE = {
    "carbon": "#0F0E12",        # 기본 창 · 헤더 · 푸터 표면 (Carbon)
    "carbon1": "#17161C",       # 구역 셀 · 비활성 키캡 어두운 표면
    "hairline": "#26252B",      # 1px 직선 구획선 · 기본 테두리
    "black": "#000000",         # 입력 칸 · 보낼 바이트 우물 (Ink Black)
    "dim": "#66656D",           # 꺼진 단추 · 비활성 글자
    "graphite": "#B2B2B2",      # 보조 설명 · 메타데이터 · 이미 열람한 항목 (Graphite)
    "mist": "#F6F8F7",          # 주 본문 · 제목 · 활성 테두리 · 기본 강조 바탕 (Canvas Mist)
    "amber": "#F0A800",         # 유일한 유채색: V<Vth 보류/차단 · 토큰/오류줄 강조 · 경고 칩
    "amber_dim": "#332505",     # 선택/활성 보조 어두운 호박 바탕 (동일 42도 색상각)
}
```

1. **색상 검증 함수(`color_ok` in `test_confirm.py` · `test_policy_window.py` · `test_speak.py`)**:
   - 무채색/저채도 Carbon 계조(`(max - min) / 255 < 0.18`이고 밝기/무채색 조건 충족) 또는 호박색 단일 색상각(`38 <= hue <= 48`, 예: `#F0A800`은 `hue = 42°`)만 허용하고, **빨강(`hue < 25` 또는 `hue > 335`에서 채도 `>= 0.15`)은 명시적으로 거부**하도록 테스트를 강화합니다.
2. **글꼴 및 위젯 스타일(`TkView`)**:
   - 모든 제목 · 단추 · 칩에서 불필요한 `bold=True` 남용을 걷어내고 `weight="normal"` 기본으로 정돈하여 얇고 정밀한 계측기 인상을 맞춥니다(`hidden` 문자 태그나 핵심 경보만 대비 색상으로 구분).
   - 창 루트 · 헤더(`head`) · 푸터(`foot`) 바탕은 `c["carbon"]`(`#0F0E12`), 텍스트/코드 뷰포트(`tk.Text`, `tk.Entry`, `tk.Listbox`) 바탕은 `c["black"]`(`#000000`), 테두리는 `highlightthickness=1`, `highlightbackground=c["hairline"]`(`#26252B`), 포커스 시 `highlightcolor=c["mist"]`(`#F6F8F7`)로 직선 컷을 만듭니다.
   - **가명 토큰(`token` 태그) 및 경고(`V<Vth`, `ERR`, `ASK`, `bad` 줄)**: `#F0A800` 호박색 바탕 + `#000000` 검은 글씨로 선명하게 표시합니다(기존 테스트의 `test_tokens_are_highlighted_in_...` 단언도 `PALETTE["amber"]` 기준으로 갱신).
   - **단추(`_button`, `_style`)**: `bd=0`, `relief="flat"`, `highlightthickness=1`.
     - 기본 활성 보조 단추(`[고치기]`, `[버리기]`, `[닫기]`, `[비우기]`, `[폴더 고르기]`, `[예시 넣기]`): `bg=c["carbon1"]`, `fg=c["mist"]`, `highlightbackground=c["hairline"]`.
     - 주요 실행 단추(`accent=True`: `[보내기]`, `[넘기기]`, `[복사]`, `[저장]`, `[봉인]`, `[되돌려 보기]`): 켜졌을 때 `bg=c["mist"]`(`#F6F8F7`), `fg=c["black"]`(`#000000`) 고대비 반전 솔리드 버튼(TE 레퍼런스의 솔리드 반전 버튼 문법); 꺼졌을 때(`disabled`)는 `bg=c["carbon1"]`, `fg=c["dim"]`.
   - 모든 기존 위젯 키(`self.widgets[...]`), 콜백, 단축키 바인딩, 고정 문구, 창 크기 자동 맞춤(`_fit_height`, `_fit_width`)은 그대로 유지합니다.

---

### 5.4 헌법 개정 명세 (`RULES.md` W-10 · `AGENTS.md`)

- `RULES.md` 채택표 W-10 및 `### W-10 디자인은 하나`:
  - 승인 창 · 정책 창 · 말 봉인 창과 `mux/` 화면은 소형 하드웨어 계측기 문법(Teenage Engineering 류 다크 카본 규격: `#0f0e12` 카본 · `#000000` 검정 · `#f6f8f7` 밝은 회백색 · `#b2b2b2` 회색 · `#26252b` 구분선 무채색 5종과 경고 · 보류 · 토큰 표시용 단일 호박색 `#f0a800`)을 따르며, **빨강은 쓰지 않습니다.** 문서의 레이아웃과 말투 기준은 기존 works `DESIGN.md`(고정 커밋 링크)와 `docs/STYLE.md`를 계속 참조합니다.
  - `docs/img/diode-banner.png` 예외 조항 문구(`한 장에만 적용되는 예외`)는 글자 그대로 유지합니다(`test_skeleton.py` 호환).
- `AGENTS.md` 헌법 요약 W-10 줄도 동일하게 갱신합니다.

---

## 6. 빌더에게 위임하는 세부 결정 (Builder's Calls)

1. **오프라인 `weight 100` / `weight 300` 폰트 처리**:
   - 외부 CDN은 W-03으로 금지되어 있으므로, CSS `@font-face`는 로컬에 설치된 `'te-20'` / `'Inter'` / `'Helvetica Neue'`(macOS 기본 Thin `100` · Light `300` 내장) / `'Segoe UI'`(Windows 10/11 기본 `Segoe UI Light` `300` 내장)와 한글 `'Apple SD Gothic Neo'`(Thin `100` / Light `300` 내장) · `'Malgun Gothic'`을 우선 매핑하여 추가 바이너리 비대화 없이 100% 오프라인 동작과 `weight 100`/`300` 렌더링을 보장합니다(`Segoe UI Light`를 `@font-face` 로컬 별칭으로 `font-weight: 100`에도 연결해 Windows에서도 굵어지지 않게 처리).
2. **`20×20px` 상단 아이콘 기하학 도형**:
   - `overview`(3열 격자 사각형), `workspace`(분할 창 프레임), `split v`(수직 이등분 사각형), `split h`(수평 이등분 사각형), `diode`(다이오드 기호 `▷│` 직선 도형), `new win`(`+` 사각형), `help`(직각 물음표/안내 기호), `shutdown`(정삼각형 경고 기호) 8종을 순수 인라인 `<svg width="20" height="20" viewBox="0 0 20 20">` `1px` 선으로 구현합니다.
3. **모바일/좁은 폭(`vp-375`) 대응**:
   - `375px` 뷰포트에서는 상단 내비게이션과 `overview` 패딩(`66px → 15px`), `3열 그리드 → 1열 스택`, `readout-4 → 2×2 격자`로 접어 가로 넘침(`scrollWidth > innerWidth`)이 0이 되게 합니다.
