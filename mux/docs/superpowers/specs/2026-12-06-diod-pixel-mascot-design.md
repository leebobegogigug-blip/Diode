# Diode 픽셀 마스코트 `Diod` 설계

## 1. 의도와 배경
바깥쪽 Claude에는 미니멀 도트 마스코트 **Clawd**가 있고, 안쪽 `opencode`에도 블록 도트 로고가 있습니다. 두 영역 사이의 경계를 지키는 **Diode**가 현재 에어록 동작(대기 · 순방향 통과 · `V < Vth` 승인 대기 · 사내어 역류 차단)을 도트 캐릭터의 몸짓으로 직접 보여주면, 사용자는 숫자나 상태 코드만 읽을 때보다 경계 상태와 차단 원인을 한눈에 파악할 수 있습니다.

## 2. 캐릭터 조형 및 4가지 액션 (`Diod`, 20×14 도트)
- **조형(혼합형):** `1N400x` 축방향 원통 다이오드 캡슐 몸통(어두운 몸체 + 오른쪽 밝은 세로 **캐소드 띠**)에 `Clawd`풍의 세로 도트 눈 2개 · 짧은 4다리 · 양옆 금속 리드선 팔을 결합했습니다. 역류 차단 시에는 다이오드 회로 기호(`►|`)의 수직 막대(`|`)인 호박색 **캐소드 방패**를 세웁니다.
- **색상 팔레트 (`W-10` TE Carbon Dark 준수):**
  - `.`: 투명 (`#000000` OLED 배경)
  - `K`: `#0f0e12` (`carbon` — 깊은 그림자 · 눈 감음)
  - `D`: `#26252b` (`hairline` — 원통 몸통 채움 · 바닥 레일)
  - `G`: `#b2b2b2` (`graphite` — 외곽선 · 리드선 팔 · 4다리)
  - `M`: `#f6f8f7` (`mist` — 캐소드 띠 · 도트 눈 · 마스킹 펄스)
  - `A`: `#f0a800` (`amber` — `Vth` 문턱 막대 · 캐소드 방패 `|` · 역류 경보 스파크)
- **4가지 액션 상태 (`STATES = ("armed", "forward", "hold", "blocked")`, 상태별 2프레임 `0` · `1`):**
  1. `armed` (**대기 · ARMED**): 리드선 양팔을 내리고 경계 근무하며 눈을 깜빡입니다 (`M` 캐소드 띠 + `G` 4다리).
  2. `forward` (**순방향 통과 · FORWARD**): 왼쪽(`Claude` 쪽) 지시 도트를 받아 오른쪽(`opencode` 쪽)으로 밝은 `►` 마스킹 펄스를 흘려보냅니다.
  3. `hold` (**승인 대기 · VTH HOLD**): 양팔을 위로 들어 정지 자세를 취하고 머리 위에 호박색(`#f0a800`) `[Vth]` 문턱 막대를 띄워 사람 클릭을 기다립니다.
  4. `blocked` (**역류 차단 · BLOCKED**): 오른쪽에 호박색(`#f0a800`) 수직 **캐소드 방패(`|`)**를 내려찍어 오른쪽에서 밀려오는 사내어 유출 스파크를 튕겨냅니다.

## 3. 접근 방식 비교 및 선택
- **선택 (A): 선언적 ASCII 도트 매트릭스(`".KDGMA"`) → 웹 인라인 `<svg shape-rendering="crispEdges">` · Tk `Canvas` · 정적 SVG 자산**
  - 외부 이미지 · 웹 폰트 · 서드파티 패키지 의존이 전혀 없고(`W-02` · `W-03`), 정수 배율에서 도트 경계가 선명하며, `diode-mux` 단일 실행 파일에도 그대로 포함됩니다.
- **기각 (B): 래스터 PNG/GIF 스프라이트 시트:** `tkinter` 표준 라이브러리만 쓰는 환경(Pillow 미포함)에서 배율 · 색상 치환이 어렵습니다.
- **기각 (C): 유니코드 블록 문자(`█▀▄`):** 폰트마다 행간이 달라 틈이 생기고, [diodelib/speak.py](../../../../diodelib/speak.py)의 문자 제한 및 [mux/web/tests/frontend_check.mjs](../../../web/tests/frontend_check.mjs)의 ASCII 아트 금지 규칙에 걸립니다.

## 4. 적용 위치 및 제약 (Constraints & Anti-Goals)
- **적용 위치 (3곳):**
  1. **Python `tkinter` 창:** [diodelib/sprite.py](../../../../diodelib/sprite.py)를 추가해 [diodelib/confirm.py](../../../../diodelib/confirm.py)(승인 창)와 [diodelib/speak.py](../../../../diodelib/speak.py)(말 봉인 창) 상단 `head` 우측에 `tk.Canvas`(`takefocus=0`)로 실시간 상태에 맞는 `Diod`를 그립니다.
  2. **`diode-mux` 에어록 패인:** `mux/web/src/diode_sprite.js`와 [mux/web/src/diode_pane.js](../../../web/src/diode_pane.js)를 연결해 중앙 `diode airlock` 카드 안에 실시간 `tick` 기반 2프레임 OLED 스테이지를 렌더링하고 `mux/web/dist/` 번들을 갱신합니다.
  3. **문서 일러스트:** `mux/docs/img/diod-mascot.svg`에 `Clawd` ↔ `Diod` ↔ `opencode` 구성과 4가지 액션 포즈 카드를 담고, [README.md](../../../../README.md) · [mux/README.md](../../../README.md)에 연결합니다.
- **제약:**
  - `W-10`: 다크 카본 무채색 + 단일 호박색(`#f0a800`)만 사용합니다(빨강 · 그라데이션 · 둥근 모서리 금지).
  - `W-02` · AST 불변식: `diodelib/sprite.py`는 모듈 임포트 시 `tkinter`를 불러오지 않으며, `confirm.py` · `speak.py`는 기존 AST 보안 검사(임포트 화이트리스트 · 금지어 · `#RRGGBB` 직접 기재 금지 · `Tab` 초점 순서)를 깨지 않습니다.
  - `docs/img/` 단일 예외 유지: [docs/img/diode-banner.png](../../../../docs/img/diode-banner.png) 외 그림은 모두 `mux/docs/img/`에만 둡니다([tests/test_skeleton.py](../../../../tests/test_skeleton.py) 불변식).
  - CLI 텍스트 출력(`setup` · `status` · `hook` stdout/stderr)에는 픽셀 아트를 넣지 않습니다.
