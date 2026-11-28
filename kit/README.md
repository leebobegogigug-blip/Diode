# kit/ — M0 정찰 키트

이 폴더는 M0 단계 (앱 코드 0줄 · 가상 자료만 쓰는 정찰 단계) 동안만 씁니다. M0가 끝나면 지웁니다 ([docs/PLAN.md](../docs/PLAN.md) › 10).

| 파일 | 무엇 |
|---|---|
| `security-brief.md` | 보안 부서에 보여 줄 한 장 (T4 · KIT-5) |
| `results-linux.md` | 리눅스에서 돌린 결과 (KIT-1 · KIT-2 · KIT-7) |
| `results-ci.md` | CI의 Windows · Linux에서 실제 Claude CLI로 돌린 테스트 결과 (I1–I6 · R01–R25 · S01–S18)와, 그 결과가 증명하지 않는 것 |
| `run_kit.py` | 시나리오 S01–S18을 돌립니다 (S18은 DISPLAY가 있을 때만). 지어낸 자리 · 모의 서버 · 빈 환경의 Claude CLI를 씁니다 |
| `corpus/` · `canary_variants.py` · `leak_rate.py` · `test_corpus.py` | KIT-3 합성 말뭉치 (지어낸 테스트 자료 묶음) 40과제 (plan 15 · ui 15 · lib 10 · 카나리아 361) · 카나리아 변형 · 검사기 전후 새는 비율 · 테스트. 사내에서 돌리는 절차와 G3 채점표는 `corpus/README.md` (T3)에 있습니다 |
| `run_opencode.py` | 실제 opencode로 내부 에이전트 부품 · 셸 권한을 테스트합니다 (가짜 로컬 모델 · 꼭 돌릴 필요는 없습니다 · `--opencode <경로>`) |
| `inhouse-questions.md` | **사내 확인 질문지** — 1부는 사내 Claude에게 붙여 넣습니다 (예 · 아니오 · 숫자 · 보기로만 답하게 해서 이름 · 주소 · 경로가 외부로 안 나오게 합니다). 2부는 사람이 직접 돌립니다 (옮겨 적을 줄이 정해져 있습니다) |
| `reid_sim.py` · `results-reid.md` | **L2 파생 표본 재식별 위험 시뮬레이션** (T3b · 방어 평가) — 지어낸 표로 "보조 열을 아는 공격자가 파생 행을 몇 % 가려내나"를 잽니다 (`--quick`은 CI 용). 숫자 · 쉬운 말 해석 · 제안 합격선 · 권고 표는 `results-reid.md` |
| `statusline_keys.py` | statusLine (화면 아래 상태줄) 입력 JSON의 **필드 이름만** 찍는 도구 (값은 찍지 않습니다 · 질문지 H4) |
| `run_install.py` | **처음부터 끝까지** — 마켓플레이스로 설치 → 정책 입력 → `/diode:setup`이 방을 만듦 → 방 안 세션이 hook · hub 아래에서 도는지 확인 (I1–I6 · 임시 HOME · 모의 서버) |
| `run_global.py` | **전역 확인** — 마켓플레이스로 설치한 diode를 사람 · 프로젝트가 흔히 끄는 길 (G2 프로젝트 settings.json · G3 settings.local.json · G4 disableAllHooks · G5 명령줄 --settings · G6 사용자 설정)로 꺼 보고 사전 단어가 그래도 막히는지 봅니다 (임시 HOME · 모의 서버). 관리형 설정이 없으면 `결과: 확인 필요` (2026-11-28 · 2.1.318 · G2–G6 모두 꺼짐) · IT가 관리형 설정을 건 뒤에는 `--expect locked` |
| `run_hooks.py` | 실제 hook (저장소의 `hooks/hooks.json` · `diode.py hook`)으로 KIT-2를 다시 테스트합니다 R01–R33 (T12 · T19 — hook · hub · 슬래시 명령 · 데이터 폴더 보호 · 가린 묶음의 outbox 읽기 · inbox · Claude가 Diode를 끄는 길 막기) |
| `bundle_corpus.py` | **가린 묶음 코퍼스** (SP-20) — 합성 묶음 (good 38 · leaky 103 · known-miss 21)을 결정적으로 만들어 실제 금고 (임시 데이터 폴더) · 정책으로 `bundle.build_bundle`에 돌립니다. good은 통과 · 왕복 일치, leaky는 막힘 (범주마다 잡은 검사), known-miss는 지나간 수만 셉니다. 출력은 개수 · 비율 · 범주뿐 (`--self-test`는 `tests/test_corpus_gate.py`가 부릅니다 · 결과는 `results-linux.md`) |
| `run_tui.py` | 대화형 (TUI) 세션을 한 번 돌립니다 — 의사 터미널 (리눅스 · macOS) · statusLine 입력 필드 · `safeguards` 필드 |
| `fake_anthropic.py` | 가짜 Anthropic Messages API 서버 (127.0.0.1 · 받은 요청을 파일로 덤프 · 키는 남기지 않습니다) |
| `probe_plugin/` | 아주 작은 테스트용 플러그인 — hub (`hub_min.py` · 표준 입출력 MCP) · hook (`hook_min.py` · 모드 셋) |

## 돌리기

```text
python run_kit.py                      리눅스 (python3)
python run_kit.py --python python      Windows — 훅 · 허브를 돌릴 Python 명령 이름
python run_kit.py --only S05,S14       일부만
```

- Claude CLI (`claude`)와 Python 3.8 이상이 있어야 합니다. 그 밖에 깔 것은 없습니다.
- 실제 Anthropic으로는 아무것도 가지 않습니다. Claude CLI를 빈 환경 (허용한 것만 있는 환경) · 임시 HOME · 임시 `CLAUDE_CONFIG_DIR`로 띄우고, `ANTHROPIC_BASE_URL`을 127.0.0.1의 모의 서버로 돌려 둡니다. 이 PC의 Claude 설정 · 로그인 · 기록은 건드리지 않습니다.
- 결과는 이렇게 남습니다: `out/report.md` · `out/report.json` · 시나리오별 덤프 (`out/S01/001.json` …). `out/`은 커밋하지 않습니다 (Claude Code 시스템 프롬프트 원문이 들어 있기 때문입니다).
- 사내에서 돌린 결과를 공개 저장소로 가져올 때는 판정과 숫자만 옮깁니다. 덤프 · 사내 경로 · 사내 모델 이름은 옮기지 않습니다.
