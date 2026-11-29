# 설계 문서: `diode-mux` — 단일 실행 파일 브라우저 `tmux` 멀티플렉서 및 Diode 에어록

- **작성일:** 2026-11-29
- **배포 대상:** 사내 Windows 10/11 PC 단일 실행 파일(`diode-mux.exe`, 외부 런타임 설치 0) + macOS/Linux 개발·실행 호환(`diode-mux`)
- **위치:** `mux/` (`Diode` 저장소 하위 독립 Cargo 프로젝트)

> [!IMPORTANT]
> **핵심 정체성:** `diode-mux`는 관제 전용 웹 대시보드가 아니라, Edge/Chrome `--app=` 전용 창 안에서 여러 로컬 CLI(`Claude CLI`, 내부 에이전트 `opencode`, 일반 셸)를 **실제 ConPTY/POSIX PTY 패인으로 모아 타이핑·분할·전환하는 `tmux` 형 멀티플렉서**이자, **터미널 박스/모노스페이스 문법 그대로 Diode 가명 마스킹(`PH_xxxx`) · `Vth` 사람 승인 · `D7`·`SHA-256` 봉인 왕복을 보여 주는 에어록 화면**입니다.

---

## 1. 목적과 배경

프로젝트마다 흩어지는 CLI 세션(`Claude CLI`, 여러 프로젝트의 내부 에이전트 `opencode`, PowerShell/셸)을 `tmux`처럼 한 창 안에 탭(Window)과 분할 패인(Pane)으로 모아 다루면서, 사내 보안 경계(`Diode`)를 지나는 데이터가 어떻게 가명 치환·복원되고 사람 승인(`Vth`)과 `SHA-256` 봉인을 거쳐 왕복하는지(그리고 미봉인 사내 단어 `R1–R6` · `U2` 역류가 어떻게 차단되는지) 터미널 감성을 유지한 채 실시간으로 확인합니다.

Windows ConPTY와 저지연 WebSocket PTY 멀티플렉싱을 위해 **Rust(`axum` + `tokio` + `portable-pty`) + 내장 `xterm.js` 단일 실행 파일(`diode-mux.exe`)** 구조로 작성합니다.

---

## 2. 목표 · 비목표 · 실패 기준

### 목표
1. **사내 Windows PC 무설치 단일 `.exe` 배포**: HTML/CSS/JS 및 `@xterm/xterm` · `@xterm/addon-fit` 번들을 Rust 실행 파일 하나에 `include_bytes!`로 완전 내장합니다. 외부 CDN · 웹 폰트 요청 **0건**, 사내 PC에서 `pip` · `npm` 설치 **0회**.
2. **실제 양방향 PTY 멀티플렉싱(Windows ConPTY · POSIX PTY)**:
   - 패인마다 실제 로컬 프로세스(`<claude_cmd>`, `opencode`, `pwsh`/`powershell.exe`/`cmd.exe`/`zsh`/`bash`)를 PTY로 실행하고 실시간 키 입력 · 24-bit TrueColor · 한글 IME · 터미널 크기 변경(`cols` × `rows`)을 처리합니다.
   - 패인별 `64KB` 메모리 순환 스크롤백 버퍼를 유지하여 창을 닫았다가 다시 열거나 새로고침해도 살아 있는 세션 화면이 `tmux attach`처럼 즉시 복원됩니다.
3. **3패인 기본 구성**:
   - 실행 즉시 `[01:claude×diode]` 창이 3분할 패인으로 열립니다:
     - **좌측 주 패인(54%)**: 방(`D:\claude\room`) 기준 Claude CLI PTY 패인(`DIODE_WORKER_URL` 자동 주입).
     - **우측 상단 패인(46% × 54%)**: **DIODE 에어록 터미널 회로판 패인**(유니코드 박스 드로잉 + 블록 패킷 표시 + 마스킹/봉인 X-Ray 표 + `D1–D8` 상태 + 3종 시뮬레이터).
     - **우측 하단 패인(46% × 46%)**: 대상 작업 폴더의 내부 에이전트(`opencode`) PTY 패인(`[DIODE J-xxxx]` 배지 및 `PERM` 대기 실시간 연동).
   - `[00:overview]` 탭에서 열린 패인 · 내부 에이전트 · Diode 상태를 한눈에 보고 클릭/단축키로 포커스를 전환합니다.
4. **터미널 감성 및 `tmux` 조작 체계**:
   - `Ctrl+B` 프리픽스 단축키(`%` 좌우분할, `"` 상하분할, `방향키`/`o` 패인 전환, `z` 패인 최대화 Zoom, `c` 새 창, `0–9`/`n`/`p` 창 전환, `d` DIODE 패인 열기, `x` 패인 닫기, `Q` 서버 전체 종료, `?` 도움말)와 마우스 분할선 드래그를 지원합니다.
   - 기본 실행 시 Edge(`msedge.exe --app=...`) 또는 Chrome(`--app=...`) 독립 앱 창으로 띄웁니다.

### 비목표
- `Diode` 본체(`D:\claude\diode\diode.py`) 재구현 또는 데이터 파일 직접 접근.
- 외부 네트워크 접속 허용(`127.0.0.1` 전용).
- `%LOCALAPPDATA%\terminal-1\instances.json` 수정(`Terminal–1` 파일 무결성 `AC-03` 보존).
- 승인 창(D8) 대행 — 사람의 승인은 언제나 `Diode`의 `tkinter` 승인 창에서만 이루어집니다.

### 실패 기준
- `border-radius > 0`, 블러, 그림자 카드, 가변폭 산세리프 폰트 사용.
- 사내 사전 단어, 프롬프트 파일, `OPENCODE_SERVER_PASSWORD`, 사내 명령어/회사명이 코드 · 로그 · 텔레메트리 JSON · Claude 패인에 노출(`AL-14` · `W-04` · `IH-3` · `IH-7` · `M-A`).
- Diode 검증 미통과 상태 또는 비밀번호 없는 `opencode` 서버가 열린 상태에서 Claude CLI 자동 실행(`IH-6` · `M-A`).

---

## 3. 보안 경계 및 아키텍처 결정

1. **루프백 · 인증 경계(`auth.rs` · `runtime.rs`)**:
   - `127.0.0.1:<port>` 전용 바인딩(`8795..=8814` 자동 탐색 또는 `--port`).
   - 기동 시 256-bit CSPRNG 토큰 생성 → 최초 `/?token=<tok>` 검증(상수 시간 비교) 시 `HttpOnly; SameSite=Strict` 쿠키를 발급하고 주소창 쿼리를 즉시 지웁니다.
   - 모든 HTTP 및 `/ws` 업그레이드 요청에서 쿠키(또는 `X-Mux-Token` 헤더) + `Host` + WebSocket `Origin` 헤더를 검증합니다(`403 Forbidden`).
   - `%LOCALAPPDATA%\diode-mux\runtime.json`은 사용자 전용 권한으로 저장하며, Diode hook이 Claude의 파일 도구 · `@파일` · 흔한 셸 명령 접근을 막습니다(`M-B`).
2. **내부 에이전트(`opencode`) 256-bit 비밀번호 강제 및 무인증 서버 차단(`M-A`)**:
   - `diode-mux`는 실행할 때마다 256-bit 무작위 비밀번호를 생성해 `opencode` 패인(`OPENCODE_SERVER_PASSWORD`)과 메모리 내 `DiodeBridge`에만 전달합니다. Claude 패인에서는 항상 제거합니다(`IH-7`).
   - 기존 `Terminal–1` 목록(`instances.json`)이나 `4096..=4195` 포트에서 비밀번호 없이 `GET /session`에 `200`으로 응답하는 `opencode` 서버가 감지되면 Claude 자동 실행을 막고 `GT-6` 배너로 알립니다.
3. **Claude 문턱 판정(`GT-1..GT-6` · `IH-6`)**:
   - Windows Diode 상수 경로는 `D:\claude\diode\diode.py`로 고정합니다.
   - `GT-2`(`is_room == true && profile == "ok"`): `DIODE_WORKER_URL`만 주입해 `<claude_cmd>` 실행.
   - `GT-3`(`is_room == false && seatbelt == "on"`): 자동 실행 금지, 패인 내 `[y/N]` 확인 시에만 실행.
   - `GT-4` · `GT-5` · `GT-6`: `<claude_cmd>` 자동 실행을 차단하고 사유 코드 배너만 출력합니다.
