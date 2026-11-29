# `diode-mux` — 단일 실행 파일 `tmux` 멀티플렉서 및 Diode 에어록

사내 Windows PC에 별도 런타임(`pip` · `npm` · Node · Python 웹 서버) 설치 없이 **단일 실행 파일(`diode-mux.exe`) 하나**로 배포해 사용하는 터미널 멀티플렉서 겸 Diode 상태 화면입니다. 상위 폴더의 `Diode` 플러그인을 실행 파일 안에 내장하고 있어 원샷 설치(`--install`)도 지원합니다.

## 핵심 특징

- **단일 실행 파일(`Single Binary`) + 원샷 설치**: Rust(`axum` + `tokio` + `portable-pty`) 실행 파일 안에 `@xterm/xterm` 번들과 `Diode` 플러그인 아카이브(SHA-256 검증)가 함께 내장되어 외부 CDN · 웹 폰트 요청 **0건**으로 동작합니다.
- **양방향 PTY 멀티플렉서(`tmux` 조작 체계)**:
  - Windows **ConPTY**(`pwsh` / `powershell` / `cmd` / `claude` / `opencode`) 및 macOS/Linux **POSIX PTY**를 지원합니다.
  - 패인별 `64KB` 순환 스크롤백 버퍼와 `runtime.json` 단일 인스턴스 감지로, 창을 닫았다가 `diode-mux.exe`를 다시 실행하면 살아 있는 CLI 세션에 `tmux attach`처럼 재접속합니다.
  - Edge / Chrome `--app=` 독립 앱 창으로 실행됩니다.
- **DIODE 에어록 데이터시트 패인**:
  - 카본 다크 규격(`#0f0e12` · `#000000` · `#f6f8f7` · 단일 호박색 `#f0a800` · `0px` 직선) 위에 가명 치환(`PH_xxxx`) · `Vth` 사람 승인 · `D7` 판정 · `SHA-256` 봉인 왕복 및 사내 단어 역류 차단(`R1–R6` · `U2`) 상태를 표시합니다(`[1]` `[2]` `[3]` 시뮬레이터 내장).
  - 승인은 언제나 **Diode의 `tkinter` 승인 창**에서만 진행합니다(`diode-mux`는 승인을 대신하지 않습니다).
- **제로트러스트 경계(`W-03` · `W-04` · `AL-14` · `M-A` · `M-B`)**:
  - `127.0.0.1` 전용 바인딩 + 256-bit 일회용 토큰(`HttpOnly; SameSite=Strict` 쿠키) + `Host`/`Origin` 검증.
  - 실행할 때마다 256-bit 무작위 비밀번호를 생성해 내부 에이전트(`opencode`) 서버와 `DiodeBridge`에만 전달하며, Claude 패인 환경에서는 항상 제거합니다. 비밀번호 없이 열린 `opencode` 서버가 감지되면 Claude 자동 실행을 막습니다(`GT-6`).

## 사용법

```powershell
# 원샷 설치 (Diode 배치 + Claude 플러그인 등록 + diode.py setup)
.\diode-mux.exe --install

# 사내 Claude 명령 등록 (선택 — 명령 이름은 외부에 적지 않습니다)
.\diode-mux.exe claude-cmd "<사내 명령>"

# 실행 (이미 실행 중이면 기존 세션 창에 재접속)
.\diode-mux.exe

# 백그라운드 서버 및 모든 자식 PTY 종료
.\diode-mux.exe --stop

# 내장된 Diode 버전 · 커밋 · SHA-256 확인 / 업데이트 / 제거
.\diode-mux.exe --bundle-info
.\diode-mux.exe --update
.\diode-mux.exe --uninstall
```

### 주요 `tmux` 단축키(`Ctrl+B` 프리픽스)
- `Ctrl+B %` : 현재 패인 좌우 분할(새 셸 PTY)
- `Ctrl+B "` : 현재 패인 상하 분할(새 셸 PTY)
- `Ctrl+B d` : DIODE 에어록 패인 분할 추가
- `Ctrl+B 방향키` / `o` : 패인 포커스 전환
- `Ctrl+B z` : 현재 패인 전체화면 Zoom 전환
- `Ctrl+B c` / `0..9` : 새 창 생성 / 하단 창 탭 전환(`0` = `overview`)
- `Ctrl+B x` : 현재 패인 종료
- `Ctrl+B Q` : 서버 및 전체 PTY 종료 확인
- `Ctrl+B ?` : 단축키 도움말 열기

## 빌드 및 테스트

```powershell
# Windows (PowerShell — Node.js 불필요)
.\build.ps1

# macOS / Linux
cargo test && node web/tests/frontend_check.mjs && cargo build --release
```
