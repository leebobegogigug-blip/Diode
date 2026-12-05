> 상위 저장소의 [Diode 소개](../README.md)와 [사내 검증 체크리스트](../docs/CHECKLIST.md)를 함께 참고하세요. 사내 자체 검증 전까지는 synthetic data(가상 자료)로만 사용합니다.

# `diode-mux` — 단일 실행 파일 `tmux` 멀티플렉서 및 Diode 에어록

<p align="center">
<img src="../docs/img/diode-banner.png" alt="왼쪽 Claude (outside)에서 instruction이 Diode를 지나 오른쪽 opencode (inside)로 흐르고, 거꾸로 나가려는 raw data는 Diode에서 막히는 Diode 기본 흐름 그림" width="100%">
<br>
<sub>Diode의 단방향 정보 경계(outside Claude · junction Diode · inside in-house LLM)를 한 브라우저 창으로 묶은 선택형 동반 도구입니다.<br>
그림 속 Claude · Opencode는 이해를 돕기 위한 표현이며, 각 제품의 공식 이미지가 아닙니다.</sub>
</p>

사내 Windows PC에 별도 런타임(`pip` · `npm` · Node · Python 웹 서버) 설치 없이 **단일 실행 파일(`diode-mux.exe`) 하나로** 배포해 사용하는 터미널 멀티플렉서 겸 Diode 상태 화면입니다. 상위 폴더의 `Diode` 플러그인을 실행 파일 안에 내장하고 있어 원샷 설치(`--install`)도 지원합니다.

## 화면 레이아웃 구조

TE Carbon Dark 계측기 규격(`#0f0e12` Carbon · `#000000` Ink Black · `#f6f8f7` Canvas Mist · `#26252b` 헤어라인 · 단일 호박색 `#f0a800` · `0px` 직각 모서리 · 빨강 0)을 따르며 외부 CDN이나 웹 폰트를 전혀 부르지 않습니다(`W-03`).

<p align="center">
<img src="docs/img/layout-workspace.svg" alt="상단 내비게이션, 왼쪽 01 claude 패인, 오른쪽 위 02 diode 에어록, 오른쪽 아래 03 opencode 패인, 하단 tmux 상태 바로 구성된 diode-mux 레이아웃 도식" width="100%">
</p>

| 번호 | 구역 | 설명 |
|---|---|---|
| `[01]` | **상단 내비게이션 (`#te-nav`)** | `overview` / `workspace` 전환, `split v` / `split h`, `diode` 패인 추가, `new win`, `help`, `shutdown` 실행 |
| `[02]` | **`01 / claude` (outside PTY)** | 깨끗한 방(`D:\claude\room`)에서 실행되는 Claude 패인 (`raw data` · `OPENCODE_SERVER_PASSWORD` 0) |
| `[03]` | **`02 / diode` (Airlock Datasheet)** | 봉인 왕복(`V>Vth`), 승인 대기(`V<Vth`), 역류 차단(`R1–R6` · `U2`) 실시간 판정과 `[l] [1] [2] [3]` 시연 |
| `[04]` | **`03 / opencode` (inside PTY)** | 작업 폴더에서 실행되는 내부 에이전트 패인 (`256-bit` 무작위 비밀번호 인증 전용) |
| `[05]` | **하단 `tmux` 상태 바 (`#tmux-bar`)** | 창 탭 전환(`0:overview`, `1:main*`), `ws:ok`, `diode:ok`, `wrk:online` 상태 표시 |

### 에어록 마스코트 `Diod` (`02 / diode` 실시간 OLED 스테이지)

`02 / diode` 에어록 패인의 중앙 카드(`.diod-stage`)에는 TE Carbon Dark 규격의 `20×14` 도트 마스코트 **Diod**가 올라갑니다. `[l] [1] [2] [3]` 시뮬레이터 전환과 실시간 텔레메트리에 맞춰 `ARMED` · `FORWARD` · `V<Vth HOLD` · `BLOCKED` 4가지 상태를 2프레임(`F0` · `F1`) 인라인 `<svg shape-rendering="crispEdges">`로 애니메이션하며, 승인 대기(`V<Vth`)와 역류 차단 상태에서는 호박색(`#f0a800`) 테두리로 경고를 알립니다.

<p align="center">
<img src="docs/img/diod-mascot.svg" alt="Clawd와 Diod와 opencode 경계 흐름 아래에 ARMED, FORWARD V>Vth, V<Vth HOLD, BLOCKED 4가지 Diod 픽셀 액션 포즈 카드가 TE Carbon Dark OLED 뷰포트로 나란히 배치된 도식" width="100%">
<br>
<sub><b><code>02 / diode</code> 실시간 연동:</b> <code>ARMED</code>(대기) · <code>FWD V&gt;Vth</code>(순방향 통과) · <code>V&lt;Vth HOLD</code>(호박색 승인 대기) · <code>R-BLOCK</code>(캐소드 방패 역류 차단 · 유출 0B) 포즈가 <code>mux/web/src/diode_sprite.js</code>와 <code>diodelib/sprite.py</code>에서 동일하게 동작합니다.</sub>
</p>

## 실제 화면 (TE Carbon Dark)

<p align="center">
<img src="docs/img/ui-workspace-forward.png" alt="diode-mux 데스크톱 3패인 기본 작업 화면으로 claude 패인, V>Vth 통과 상태의 DIODE 데이터시트, opencode 패인이 나란히 열린 모습" width="100%">
</p>

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/img/ui-workspace-confirm.png" alt="diode-mux에서 사람 승인 대기를 알리는 호박색 V<Vth 경고 막대가 표시된 데스크톱 화면" width="100%">
<br><sub><b>사람 승인 대기 (`confirm` · V&lt;Vth):</b> <code>tkinter</code> 승인 창 대기 중에는 호박색 경고 막대로 표시합니다.</sub>
</td>
<td width="50%" valign="top">
<img src="docs/img/ui-workspace-blocked.png" alt="diode-mux에서 R1-R6 잔여 검사와 U2 역유입 차단이 호박색 경고를 띄운 데스크톱 화면" width="100%">
<br><sub><b>사내 단어 역류 차단 (`blocked` · R1–R6 · U2):</b> 가린 파일 내 사내 단어나 역유입이 감지되면 즉시 차단합니다.</sub>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/img/ui-overview.png" alt="diode-mux의 00:overview 화면으로 활성 PTY 패인 카드, 실행 상태, 해상도와 DIODE 요약을 보여 주는 모습" width="100%">
<br><sub><b>세션 전체 보기 (`00:overview`):</b> 열려 있는 모든 패인과 DIODE 상태를 카탈로그 카드로 확인합니다.</sub>
</td>
<td width="50%" valign="top">
<img src="docs/img/ui-mobile-375.png" alt="폭 375px 좁은 창에서 상단 내비, 3개 패인, 호박색 DIODE 경고 배너, 하단 상태 바가 세로 1열로 정돈된 화면" width="100%">
<br><sub><b>좁은 창 · 모바일 폭 (`375px`):</b> 패인과 상태 바가 가로 스크롤 없이 세로 1열로 정렬됩니다.</sub>
</td>
</tr>
</table>

## 보안 경계 및 아키텍처

<p align="center">
<img src="docs/img/architecture-flow.svg" alt="Anode(Claude CLI)와 Cathode(opencode) 사이의 PN 접합 장벽, 256-bit 비밀번호 격리(M-A), hook 차단(M-B·M-C) 구조를 나타낸 도식" width="100%">
</p>

- **단일 실행 파일 + 원샷 설치:** Rust(`axum` + `tokio` + `portable-pty`) 실행 파일 안에 `@xterm/xterm` 번들과 `Diode` 플러그인 아카이브(SHA-256 검증)가 내장되어 외부 CDN · 웹 폰트 요청 **0건**으로 동작합니다.
- **양방향 PTY 멀티플렉서 (`tmux` 조작 체계):** Windows ConPTY(`pwsh` / `powershell` / `cmd` / `claude` / `opencode`) 및 macOS/Linux POSIX PTY를 지원하며, 창을 닫았다가 다시 실행해도 `runtime.json`과 `64KB` 순환 스크롤백으로 기존 CLI 세션에 재접속합니다. Edge / Chrome `--app=` 독립 창으로 실행됩니다.
- **사람 승인 전담 경계 (`W-07`):** `diode-mux`는 상태 확인과 화면 전환만 맡고, 최종 전송 승인은 반드시 **Diode의 `tkinter` 승인 창**에서만 진행합니다.
- **제로트러스트 경계 (`W-03` · `W-04` · `AL-14` · `M-A` · `M-B` · `M-C`):**
  - `127.0.0.1` 전용 바인딩 + 256-bit 일회용 토큰(`HttpOnly; SameSite=Strict` 쿠키) + `Host`/`Origin` 검증.
  - 실행 시 256-bit 무작위 비밀번호를 생성해 `opencode` 서버와 `DiodeBridge`에만 전달하고, Claude 패인 환경에서는 항상 제거합니다(`M-A`). 비밀번호 없이 열린 `opencode` 서버가 감지되면 Claude 자동 실행을 막습니다(`GT-6`).
  - Diode hook이 `%LOCALAPPDATA%\diode-mux\runtime.json` 읽기(`M-B`)와 루프백 `opencode`/`mux` 포트 접근(`M-C`)을 차단합니다.
  - **Zero-Config LLM-First 모드:** `06 llm`(사내 LLM)만 필수 설정이며 `01 사전` · `02 원자료 폴더`는 선택 입력입니다. `raw_dirs`가 비어 있으면 방(`D:\claude\room`) 밖의 모든 폴더를 기본 차단(인자 없는 `/diode:*` 명령만 통과)하고, 방 안 프롬프트(`D7`)와 `/diode:speak` 가명화를 사내 LLM이 실시간 담당합니다.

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

### 주요 `tmux` 단축키 (`Ctrl+B` 프리픽스)

- `Ctrl+B %` : 현재 패인 좌우 분할 (새 로컬 셸 PTY)
- `Ctrl+B "` : 현재 패인 상하 분할 (새 로컬 셸 PTY)
- `Ctrl+B d` : DIODE 에어록 패인 분할 추가
- `Ctrl+B 방향키` / `o` : 패인 포커스 전환
- `Ctrl+B z` : 현재 패인 전체화면 Zoom 전환
- `Ctrl+B c` / `0..9` : 새 창 생성 · 하단 창 탭 전환 (`0` = `overview`)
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

더 자세한 사내 PC 검증 절차는 [CHECKLIST.md](../docs/CHECKLIST.md), 저장소 규칙은 [RULES.md](../RULES.md), 전체 플러그인 설치 안내는 [INSTALL.md](../INSTALL.md)에 있습니다.
