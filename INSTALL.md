# Diode 설치 가이드 — 에이전트용

> **개발 중 (v0.0) — 아직 synthetic data(가상 자료)로만 테스트했어요. 사내 자체 검증(Windows · 사내 CLI · [사내 점검표](docs/INHOUSE.md))을 마치기 전에는 real data(실데이터)에 사용하지 마세요.**
> 아래 절차는 합성 자료로 실제 Claude Code CLI에 연결해 테스트한 흐름(설치 → 설정 → 방 → hook · hub)을 옮긴 것입니다(`kit/run_install.py`, 기록은 [kit/results-linux.md](kit/results-linux.md)). Windows 사내 PC에서 직접 확인하지 못한 부분은 본문에 **[미확인]으로** 표시했습니다.
>
> **사용자용 한 줄 프롬프트:** Claude Code에 아래 문장을 그대로 붙여넣으면 이 문서 순서대로 설치를 진행합니다. "Diode를 설치해줘. 저장소를 `D:\claude\diode`에 이미 받아 두었으면 그 폴더의 INSTALL.md를, 아직이면 나한테 받는 방법을 물어본 뒤 받아서 그 INSTALL.md를 끝까지 읽고 순서대로만 진행해. 키 · 토큰 · 사내 단어는 출력하지 말고, [질문] 표시가 있는 곳에서는 나한테 물어봐."

아래 내용은 **에이전트가 순서대로 따라 해야 할 설치 절차**입니다. 여기서 에이전트는 사람 대신 컴퓨터에서 명령을 실행하는 AI 도우미를 뜻합니다.

## 0. 목표와 규칙

**목표**: 이 저장소를 `D:\claude\diode`에 두고, 이 PC 안의 폴더를 로컬 플러그인 마켓플레이스로 Claude Code에 등록한 뒤 `diode` 플러그인을 설치합니다. 이어서 초기 설정과 격리 작업 폴더(방) 생성을 마치고 점검을 통과시킵니다. 내부 실행 에이전트(opencode) 연결은 원할 때만 진행합니다(7단계).

**현재는 synthetic data로만 설치를 테스트하는 단계입니다(v0.0).** hook(도구 실행 직전에 검사하는 장치) · hub(Claude와 내부 사이의 창구) · 승인 창 · 정책 창 · 커맨드(`/diode:setup` · `:room` · `:dict` · `:status`)까지 모두 구현되어 있습니다. 다만 사내 자체 검증(Windows · 사내 CLI 버전 · 관리형 설정 · [사내 점검표](docs/INHOUSE.md))이 끝나기 전이므로 **실데이터에는 사용하지 않습니다**(`policy.real_data`는 기본적으로 꺼져 있습니다. 켜려면 사람이 정책 창에서 확인 문구를 직접 입력해야 하며, 에이전트는 절대 켜지 않습니다). 사내 확인 항목은 [kit/inhouse-questions.md](kit/inhouse-questions.md)에 있습니다.

**규칙 — 반드시 지켜야 할 사항**

1. **명령은 이 문서에 적힌 것만** 실행합니다. 모든 명령은 Git Bash · cmd · PowerShell 어디서 실행해도 동일하게 동작하도록 작성했습니다(경로는 항상 큰따옴표로 감쌉니다). `.ps1` · `.cmd` · `.bat` 스크립트 파일은 새로 만들지 않습니다.
2. **비밀 정보 노출 금지**: 설정 파일의 키 · 토큰과 사내 단어 사전(`%LOCALAPPDATA%\diode\dictionary.json`)을 읽기 도구나 `cat` · `type` · `Get-Content`로 열거나 출력하지 않습니다. 사전 · 원자료 폴더 · 내부 에이전트 명령 · 사내 LLM 주소는 **사람이 정책 창에 직접 입력**해야 하며, 에이전트는 사내 단어를 묻지도, 받지도, 적지도 않습니다. 사용자가 키나 사내 단어를 채팅에 입력하려 하면 즉시 제지합니다(채팅에 쓴 글은 곧바로 Claude로 전송됩니다). 이미 입력했다면 그 내용은 이미 전송된 것이므로 되풀이하지 말고 사실만 알립니다.
3. **관리자 권한 사용 금지**: Claude Code에 마켓플레이스 · 플러그인을 추가하는 것은 사용자 범위(user scope) 설정 변경이므로 **[질문]으로** 동의를 받은 뒤에만 진행하고, [제거](#제거) 절에 되돌리는 방법이 있을 때만 실행합니다. 환경 변수 · PATH 역시 에이전트가 임의로 수정하지 않습니다.
4. **[질문]** 표시가 있는 곳에서는 반드시 멈추고 사용자에게 묻습니다. 사용자가 거절하면 해당 단계를 건너뛰지 말고 멈춘 지점을 보고합니다.
5. 출력이 예상과 다르면 추측해서 우회하지 말고, 출력을 그대로 보여 준 뒤 [문제 해결](#문제-해결) 표를 따릅니다. 표에 없는 오류라면 멈추고 보고합니다.
6. 명령은 한 번에 하나씩 실행하고, 결과를 확인한 뒤 다음 단계로 넘어갑니다. 각 단계는 `명령 → 확인(기대 출력) → 실패하면(조치)` 순서로 진행합니다.
7. `D:\claude`를 git 저장소로 만들지 않고 안내 파일(`CLAUDE.md` · `AGENTS.md`)도 두지 않습니다. 방 세션에 상위 폴더의 안내 파일이나 git 정보가 함께 실리지 않도록 하기 위함이며, 5단계에서 이 둘을 감지하면 생성을 거절합니다.
8. **슬래시 커맨드 대신 `python` CLI 형식으로 실행합니다.** `/diode:setup` · `/diode:room` · `/diode:status` · `/diode:dict`는 모두 `python "...\diode.py" ...` 명령을 감싼 래퍼입니다(슬래시 커맨드는 `--report`를 붙여 종료 코드를 항상 0으로 만든다는 점만 다릅니다). 플러그인은 설치 후 새로 여는 세션부터 적용되므로(현재 세션에 바로 반영되는지는 **[미확인]**), 이 문서는 종료 코드가 그대로 보이는 `python` CLI 형식을 사용합니다.
9. 종료 코드 규약: `0` OK · `1` 점검 실패 · `2` 사용법 오류(`room`에서는 방을 아직 만들지 않았다는 뜻으로도 사용) · `3` 사람 확인 필요. 점검 출력은 `결과: OK` · `결과: 확인 필요` · `결과: 점검 실패` 줄로 끝납니다.

**경로 구성**

| 경로 | 역할 | 이유 |
|---|---|---|
| `D:\claude\diode` | 이 저장소 위치입니다. 플러그인 원본이자 이 PC 안의 로컬 마켓플레이스 역할을 합니다. `git clone`으로 받거나 압축을 풀어 복사해 둡니다 | 프로그램과 업데이트(`git pull`)가 한곳에 모입니다 |
| `D:\claude\room` | 깨끗한 방(격리 작업 폴더)입니다. 회사 자료가 하나도 없는 Claude 전용 작업 폴더이며, `D:\claude\diode` 안에는 두지 않습니다 | 경로에 사용자 이름이 들어가지 않고, 방에서 일하는 Claude가 프로그램 소스를 볼 수 없습니다 |
| `%LOCALAPPDATA%\diode` | 설정, 단어 사전, 감사 기록을 저장하는 데이터 폴더입니다 | 프로그램과 사용자 데이터를 분리합니다. 플러그인을 지워도 데이터는 남습니다 |

이 경로를 사용할 수 없는 PC(예: `D:` 드라이브가 없음)라면 에이전트가 임의로 다른 경로를 정하지 않고, 멈춘 뒤 **[질문]합니다**.

## 1. Python 확인

hook · hub는 Python을 `python`이라는 **명령 이름 그대로** 호출합니다. 전체 경로를 적어 두면 hook이 고장 났을 때 사용자 이름이 포함된 경로가 Claude로 넘어갈 수 있기 때문입니다. 따라서 `python` 명령으로 3.8 이상 버전이 잡혀야 합니다. 또한 정책 창(4단계)을 띄우려면 `tkinter`(Python 기본 GUI 라이브러리)가 필요합니다.

```text
python --version
python -c "import sys; print(sys.version_info >= (3, 8))"
python -c "import tkinter"
```

- **확인**: 첫 번째 명령은 `Python 3.<8 이상>.<숫자>` 형식을 출력합니다. 두 번째는 `True`, 세 번째는 아무것도 출력하지 않고 정상 종료됩니다.
- **실패하면**: 아래 경우 중 하나라도 해당하면 **[질문]** "이 PC에서 `python`이 3.8 이상으로 잡히지 않습니다. Python 3.8 이상을 설치하거나 `python`이 PATH에 등록되도록 설정해 주시겠어요?"라고 안내하고 멈춥니다. 에이전트가 직접 Python을 설치하거나 PATH를 수정하지 않습니다.
  - 버전이 나오지 않고 `command not found` 또는 인식되지 않는 명령이라는 오류가 나옵니다.
  - Microsoft Store가 열리거나 설치 안내만 나옵니다(Windows의 `python` 앱 실행 별칭만 있고 실제 Python이 없는 경우 — 정확한 문구는 Windows 버전마다 달라 **[미확인]**).
  - 버전이 3.8 미만이거나 두 번째 명령 결과가 `False`입니다.
  - `py -3 --version`은 되지만 `python --version`이 안 됩니다 — **실패로 간주합니다.** hook이 `py`가 아니라 `python`을 호출하기 때문입니다.
  - 세 번째 명령에서 `ModuleNotFoundError: No module named 'tkinter'`가 나옵니다 — 정책 창을 열 수 없습니다(E-07). Python을 다시 설치할 때 `tcl/tk` 옵션을 포함해 달라고 요청합니다.
  - Git Bash에서는 되지만 Claude Code를 실행한 다른 셸에서는 안 될 수 있습니다(셸마다 PATH가 다름 — **[미확인]**). 6단계의 `python 명령 (훅 · 허브가 부름)` 줄에서 이 경로를 다시 확인합니다.

## 2. 코드 받기

```text
python "D:\claude\diode\diode.py" version
```

- **확인**: `Diode <버전>` 한 줄이 출력되면 이미 받아 둔 상태입니다 — **받기 단계를 건너뜁니다.** 이어서 git 저장소인지 확인합니다.

```text
git -C "D:\claude\diode" rev-parse --show-toplevel
```

- `D:/claude/diode`가 출력되면(대소문자 무시) git으로 받은 것입니다. 최신 버전으로 맞춥니다.

```text
git -C "D:\claude\diode" pull --ff-only
python "D:\claude\diode\diode.py" version
```

  `Already up to date.` 또는 변경된 파일 목록이 나오고, `version`이 다시 `Diode <버전>`을 출력하면 됩니다.
- `fatal: not a git repository`가 나오면 압축 파일이나 복사로 옮긴 상태입니다 — 그대로 진행합니다(새 버전 업데이트는 사용자가 직접 다시 옮겨야 합니다).
- `D:/claude/diode`가 아닌 다른 상위 폴더(예: `D:/claude`)가 출력되면 상위 폴더가 git 저장소라는 뜻이므로 규칙 7에 어긋납니다. **[질문]으로** 사용자에게 알리고 멈춥니다(`.git`을 에이전트가 삭제하지 않습니다).
- **받아 둔 코드가 없으면**(`python: can't open file ... [Errno 2] No such file or directory`):
  **[질문]** "Diode 코드를 어떻게 받으시겠어요? ① git으로 받기(저장소 주소를 알려 주세요) ② 압축 파일 · 복사로 `D:\claude\diode`에 직접 옮겨 두기"
  - ①을 선택하면:

```text
git --version
git clone "<저장소 주소>" "D:\claude\diode"
python "D:\claude\diode\diode.py" version
```

    주소는 사용자가 알려 준 값을 그대로 사용합니다(이 문서에는 주소를 적지 않습니다). `git --version`이 실패하면 ②로 바꿀지 **[질문]**합니다. 완료 후 `Diode <버전>`이 출력되면 됩니다.
  - ②를 선택하면: 옮겨 두었다고 알려 줄 때까지 대기합니다. 안내를 받으면 위의 `version` 명령부터 다시 확인합니다. 압축을 풀 때 폴더가 한 겹 더 생겨 `D:\claude\diode\diode\diode.py`처럼 되지 않도록 주의합니다 — `diode.py`가 `D:\claude\diode` 바로 아래에 있어야 합니다.
- **실패하면**:
  - `git clone` · `git pull`이 계정·비밀번호를 묻거나 권한 오류를 내면 사용자가 터미널에서 직접 입력하게 하고, 토큰을 채팅에 붙여넣지 않도록 안내합니다. 반복해서 막히면 ②로 바꿀지(또는 pull을 건너뛸지) **[질문]합니다**.
  - `pull`에서 `fatal: Not possible to fast-forward, aborting.`이나 로컬 변경으로 덮어쓸 수 없다는 오류가 나면 소스 폴더에 로컬 수정 사항이나 분기된 이력이 있는 상태입니다. **[질문]으로** 사용자에게 알리고 멈춥니다(`reset --hard` · `checkout --`로 되돌리지 않습니다).
  - git이 `fatal: detected dubious ownership in repository at ...` 오류를 내면 폴더 소유자가 현재 사용자와 달라 git이 거부한 것입니다(다른 계정으로 풀거나 복사한 폴더에서 발생). 사용자 git 설정을 바꾸는 작업이므로 에이전트가 `safe.directory`를 임의로 추가하지 않고 **[질문]** 후 멈춥니다.
  - `D:` 드라이브가 없거나 쓰기 권한이 없어 폴더를 만들지 못하면 멈추고 **[질문]합니다**(에이전트가 경로를 임의로 바꾸지 않습니다 — 0단계).
  - 받은 뒤에도 `version`이 `Diode <버전>`을 출력하지 못하면 출력을 그대로 보여 주고 멈춥니다.

## 3. 마켓플레이스 추가 · 플러그인 설치

Claude Code가 hook의 `onFailure: block`(hook이 고장 나면 열어 두지 않고 차단하는 설정)을 지원하는 버전이어야 합니다 — **2.1.295 이상**이 필요합니다(근거는 [docs/PLAN.md](docs/PLAN.md)의 `[문헌]` 표시이며, 이 저장소에서 직접 테스트하지는 못했습니다).

```text
claude --version
claude plugin list
```

- **확인**: `claude --version`의 첫 단어가 `2.1.295` 이상이어야 합니다. `claude plugin list`는 이미 설치된 플러그인을 출력합니다(`diode@diode`가 이미 있다면 `Read from:` 줄이 `D:\claude\diode`인지 확인합니다 — 다른 경로라면 **[질문]**).
- **실패하면**: `claude`가 없거나 `plugin` 명령을 인식하지 못하거나 버전이 낮으면 **[질문]** "Claude Code를 업데이트해 주시겠어요?"라고 요청하고 멈춥니다.

**[질문]** "Diode 플러그인을 이 PC의 Claude Code에 설치할까요? 설치하면 (1) Claude Code 사용자 설정(`~/.claude` 아래 `settings.json`)에 마켓플레이스 `diode`와 플러그인 `diode@diode`가 기록되고, (2) 이 PC의 모든 Claude Code 세션에 Diode의 hook(차단 장치)과 hub(MCP)가 적용됩니다. 4단계 설정을 마치기 전에는 보호 기능이 켜지지 않습니다. 되돌리는 방법은 '제거' 절에 있습니다." → 동의한 경우에만 아래로 진행합니다.

```text
claude plugin marketplace add "D:\claude\diode"
claude plugin install diode@diode
claude plugin list
claude plugin details diode
```

대화형 Claude Code 안에서는 같은 작업을 `/plugin marketplace add "D:\claude\diode"` · `/plugin install diode@diode`로 실행합니다(이 문서는 에이전트가 셸에서 바로 실행할 수 있는 `claude plugin ...` 형식을 사용합니다).

- **확인**:
  - `Successfully added marketplace: diode`와 `Successfully installed plugin: diode@diode (scope: user)`가 출력되고 종료 코드가 0입니다. 이미 설치되어 있다면 `already on disk` · `already installed`가 나오는데, 종료 코드 0이면 정상입니다.
  - `claude plugin list`에 `diode@diode`가 보이고, `Version:`이 2단계의 `diode.py version`과 같으며, `Read from:`이 `D:\claude\diode`, `Scope: user`, `Status:`가 `enabled`입니다.
  - `claude plugin details diode`(모델을 호출하지 않습니다)의 `Skills` 줄에 `dict` · `diode` · `room` · `setup` · `speak` · `status`, `Hooks` 줄에 `SessionStart` · `UserPromptSubmit` · `PreToolUse`, `MCP servers` 줄에 `hub`가 포함되어 있습니다.
  - 문구는 Claude Code 버전에 따라 조금 다를 수 있으므로 종료 코드 0과 위 항목 이름으로 판단합니다.
- **명령 동작 확인**: 슬래시 커맨드는 `python "${CLAUDE_PLUGIN_ROOT}/diode.py" ...`를 Git Bash로 실행합니다. `${CLAUDE_PLUGIN_ROOT}`는 Claude Code가 플러그인 폴더(`D:\claude\diode`)로 치환하는 변수이므로, 이 변수가 정상 치환되어야 명령이 실행됩니다(hook은 셸 없이 `python`을 직접 호출합니다). 현재 세션에는 플러그인이 아직 로드되지 않았을 수 있으므로 에이전트가 슬래시 커맨드를 직접 호출할 수 없습니다. 두 방법 중 하나로 확인합니다.
  - 사용자가 직접: 새 Claude Code 세션(또는 `/reload-plugins`)에서 `/diode:status`를 입력해 점검 결과가 나오는지 확인합니다.
  - 에이전트가 확인: **[질문]** "확인용으로 `claude -p "/diode:status"`를 한 번 실행해 볼까요? 요청 1건이 실제 Claude로 전송되며, 내용은 점검 결과(개수 · 참/거짓 여부)뿐입니다. 진행해도 될까요?" → 동의하면 해당 명령을 실행합니다.

  출력된 답(또는 화면)에 점검 결과(`결과:` 줄)가 있고 아래 오류 문구가 없으면 정상입니다. 4단계 전이므로 `결과: 확인 필요`가 나오는 것이 맞습니다. Linux에서는 이 흐름을 테스트했으나(`kit/run_install.py` I2), **Windows의 Git Bash에서 정상 치환되는지는 [미확인]입니다**(사내에서 [kit/inhouse-questions.md](kit/inhouse-questions.md) H6으로 확인합니다).
- **실패하면**:
  - `Path does not exist: ...` — 경로가 잘못되었거나 2단계가 완료되지 않았습니다. 2단계로 돌아갑니다.
  - `Failed to add marketplace: Marketplace file not found at ...\.claude-plugin\marketplace.json` — 폴더는 있으나 저장소 루트가 아닙니다(압축을 풀 때 한 겹 더 깊이 풀렸을 수 있습니다). `diode.py`가 `D:\claude\diode` 바로 아래에 있는지 확인하고, 아니면 **[질문]합니다**.
  - `Failed to install plugin "diode@diode": Plugin "diode" not found in marketplace "diode"` — `claude plugin marketplace update diode`를 한 번 실행한 뒤 다시 설치합니다. 같은 오류가 반복되면 출력을 보여 주고 멈춥니다.
  - 회사 보안 정책으로 마켓플레이스 추가나 설치가 막힌 PC라면 오류 문구가 다를 수 있습니다(**[미확인]**). 출력을 그대로 보여 주고 멈추며, 임의로 우회하지 않습니다.
  - `hook ... failed; blocking because onFailure is block` — hook 실행에 실패했습니다. 대부분 `python` 명령을 찾지 못하는 경우입니다 → 1단계 확인.
  - 슬래시 커맨드가 없다고 나오거나 `${CLAUDE_PLUGIN_ROOT}` 문자열이 그대로 보이거나 파일을 못 찾는다고 하면: `claude plugin list`의 `Status:`가 `enabled`인지 확인하고, 세션을 새로 열거나 `/reload-plugins`를 시도해 봅니다. 그래도 동일하면 출력을 보여 주고 멈춥니다.

설치는 사용자 범위(`Scope: user`)로 적용되므로, 앞으로 이 PC에서 새로 여는 모든 Claude Code 세션은 별도로 호출하지 않아도 Diode의 hook을 거칩니다([MANUAL › 매번 부르지 않아도 됩니다](docs/MANUAL.md#매번-부르지-않아도-됩니다--설치하면-늘-거칩니다)). 다만 설치만 마치고 4단계 설정을 끝내기 전까지는 보호가 동작하지 않습니다. 새 세션을 열었을 때 `DIODE: 아직 설정하지 않았습니다 ...` 알림이 보이는 것이 정상입니다([알려진 한계](docs/MANUAL.md#알려진-한계)).

## 4. 처음 설정

`/diode:setup`이 하는 일은 다음과 같습니다([commands/setup.md](commands/setup.md) · [diodelib/setup.py](diodelib/setup.py)). 데이터 폴더(`%LOCALAPPDATA%\diode`)를 만들고 점검한 뒤, **사내 LLM 설정(`06 llm`)이 비어 있으면 정책 창을 별도 프로세스로 띄웁니다**(창이 닫힐 때까지 기다리지 않습니다). `06 llm`이 이미 채워져 있다면 방이 없을 경우 방을 만들고 점검합니다. `06 llm` · 사전 · 원자료 폴더 · 내부 에이전트 명령은 **사람이 그 창에서 직접 입력**하고 [저장]을 눌러야 합니다 — 슬래시 커맨드도 에이전트도 단어나 키를 묻거나 받지 않습니다.

**Zero-Config 구조에서는 `06 llm`(사내 LLM 판정)만 필수입니다.** `01 사전`(가릴 사내 단어 목록)과 `02 원자료 폴더`는 선택 입력이므로 비워 두어도 설치와 점검(`setup --check`), 방 생성, `/diode:speak`가 그대로 동작합니다. 특히 `02 원자료 폴더`를 비워 두면 **방(`D:\claude\room`) 밖의 모든 폴더를 원자료로 보고 기본 차단**(인자 없는 `/diode:setup` · `/diode:status` 등만 허용)하며, 방 안에서는 `06 llm`이 프롬프트를 실시간 `D7`으로 검사하고 `/diode:speak`도 `06 llm`으로 민감 구절을 가려 줍니다. 반대로 `01 사전`이나 `02 원자료 폴더`를 직접 채우면 결정적 단어 검사(`D2`)와 개별 폴더 안전벨트가 함께 적용됩니다. `06 llm`을 채우기 전까지는 보내기와 방 안 무사전 프롬프트 통과가 차단되며, 아무것도 입력하지 않고 창을 닫으면 방 밖의 폴더가 보호되지 않습니다.

```text
python "D:\claude\diode\diode.py" setup
```

첫 실행에서 종료 코드 3(`결과: 확인 필요`)이 나오는 것은 정상입니다. 이미 `06 llm`이 채워진 PC(재설치하는 경우)는 창이 뜨지 않고 곧바로 방을 만들거나 `방이 이미 있고 ok 입니다`를 출력한 뒤 점검 결과를 보여 줍니다 — 이 경우 아래 창 안내는 건너뛰고 5단계에서 방 상태를 확인합니다.

- **확인**(화면이 있는 PC): 출력이 아래 세 줄로 시작하고 `결과: 확인 필요`로 끝납니다. 창은 별도로 띄워지므로 이 명령은 대기하지 않고 바로 종료됩니다.

  ```text
  사내 LLM 설정 (06 llm) 이 비어 있어 정책 창을 엽니다 — 창에서 06 llm 을 입력하고 [저장] 하세요 (01 사전 · 02 원자료 폴더는 비워 두어도 됩니다)
  단어는 이 대화로 보내지 않습니다 (입력하면 곧바로 Claude 로 나갑니다)
  저장한 뒤 /diode:setup 을 다시 실행하면 방을 만들고 점검합니다
  ```

  **[질문]** "정책 창 'Diode - 정책'이 열렸습니다. 창에서 직접 입력하고 [저장]을 눌러 주세요. `06 llm`(사내 LLM 판정)은 필수이며 JSON 객체 형식(`base_url` · `model` · 키가 필요하면 `{file:경로}` 참조)으로 적습니다. `01 사전`(사내 단어 한 줄에 하나)과 `02 원자료 폴더`(전체 경로 한 줄에 하나)는 선택 입력입니다 — 비워 두면 방 밖 모든 폴더를 기본 차단하고 사내 LLM(`06 llm`)이 민감 구절 가명화와 실시간 `D7` 검사를 전담합니다. 단어 · 폴더 이름 · 주소 · 키는 채팅창에 입력하지 마세요 — 입력하는 즉시 Claude로 전송됩니다. 저장하셨으면 '저장했어요'라고만 알려 주세요."

  사용자가 알려 주면 저장이 잘 되었는지 개수로만 확인합니다(읽기 전용).

  ```text
  python "D:\claude\diode\diode.py" setup --check
  ```

  `사전 <n>개 (선택) · 원자료 폴더 0개 (방 밖 전체 차단) · 안쪽 도구 이름 <k>개 (+ 기본 opencode)`(또는 `원자료 폴더 <m>개`) 줄에 이어 `일꾼 명령 ... · 사내 LLM 판정 (D7) 설정함`이 보여야 합니다. `01 사전`과 `02 원자료 폴더`는 0개여도 정상입니다. 같은 출력에 `실데이터 꺼짐 (기본)`이 보여야 하며, 만약 `실데이터 허용됨 (사내 자체 검증 뒤에만)`이 보이면 에이전트는 건드리지 않고 사용자에게 알린 뒤 **[질문]** "보안 부서의 승인이 있었습니까?"라고 확인합니다.
- **실패하면**:
  - `사내 LLM 판정 (D7) 없음 (보내기는 막힘)`으로 나옵니다 — `06 llm`이 비어 있거나 저장하지 않고 닫았거나, 창이 두 개 열려 나중에 저장한 쪽이 덮어썼을 수 있습니다. `python "D:\claude\diode\diode.py" dict`로 창을 다시 열어(`정책 창을 열었습니다 - ...` 출력) `06 llm` 입력을 요청합니다. 창에서 오류가 난 칸은 칸 이름과 줄 번호만 알려 주고 내용은 쓰지 않습니다 — 수정은 사용자가 창에서 직접 합니다.
  - 창이 열렸다고 하는데 화면에 보이지 않습니다 — 작업 표시줄이나 다른 모니터를 확인해 보도록 안내하고, 그래도 없으면 `dict`로 다시 엽니다(Windows에서 창이 뜨는 실제 모습은 직접 확인하지 못했습니다 — **[미확인]**).
  - 정책 창을 띄울 수 없다는 오류(`사내 LLM 설정 (06 llm) 이 비어 있는데 정책 창을 띄울 수 없습니다 (E-07) - 화면이 없거나 이 파이썬에 tkinter 가 없습니다`, `정책은 정책 창에서만 바뀌므로 화면이 있는 PC 에서 /diode:dict 를 여세요`) — 화면이 없는 환경이거나 `tkinter`가 없는 Python입니다. **[질문]** 화면이 있는 PC에서 실행하도록 안내하고 멈춥니다.
  - `설정을 읽지 못해 창을 열지 않았습니다 (broken)` · `(newer)` — [문제 해결](#문제-해결) 표를 따릅니다.
  - 사용자가 단어 · 폴더 이름 · 내부 에이전트 명령 · 주소를 채팅에 입력하려 하면 제지하고 창에서 입력하도록 안내합니다(0단계 규칙 2).

(저장한 뒤 `python "D:\claude\diode\diode.py" setup`을 다시 실행하면 5단계의 방 만들기까지 한 번에 처리됩니다. 이 문서에서는 설명을 위해 5단계를 분리해 두었습니다.)

## 5. 방 만들기

방은 원자료가 하나도 없는 Claude 전용 작업 폴더입니다. Claude는 이 폴더 안에서만 작업하게 됩니다. `/diode:room`은 방 폴더에 표지(`.diode-room`) · 방 설정(`.claude\settings.json`) · `outbox` · `inbox` · `work`를 생성합니다. 이미 존재하는 방은 덮어쓰지 않으며, 기본 위치는 `D:\claude\room`입니다.

```text
python "D:\claude\diode\diode.py" room
python "D:\claude\diode\diode.py" setup --check
```

- **확인**: `room`이 `방을 만들었습니다 (표지 · 방 설정 · outbox · inbox · work)`(최초 생성) 또는 `방이 이미 있고 ok 입니다`를 출력하고 종료 코드 0을 반환합니다. 이어서 `setup --check`에 `방 ok` 줄이 표시됩니다.
- **실패하면**: `방을 만들지 않았습니다: ...`(종료 코드 2)의 원인은 아래 표와 같으며, 검사 순서도 표의 위에서 아래 순입니다. 모두 **[질문]으로** 사용자에게 알리고 멈춥니다 — 에이전트가 사용자의 폴더 · 안내 파일 · `.git`을 임의로 지우거나 옮기지 않습니다.

| 출력 | 의미 | 조치 |
|---|---|---|
| `방 자리가 절대 경로가 아닙니다` | 설정에 적힌 방 경로가 `D:\...`처럼 드라이브부터 시작하는 전체 경로가 아닙니다 | 사용자가 정책 창의 `06 방 자리`를 전체 경로로 수정합니다 |
| `방 자리가 플러그인 소스 폴더 안이거나 위입니다 — 다른 자리를 쓰세요` | 방이 `D:\claude\diode` 내부이거나 그 상위 폴더(`D:\claude`, `D:\`)입니다 | 방 위치를 프로그램 폴더 밖의 다른 폴더로 지정합니다(기본 경로 `D:\claude\room`은 걸리지 않습니다) |
| `방 자리가 원자료 폴더와 겹칩니다 — 다른 자리를 쓰세요` | 원자료 폴더 목록에 있는 폴더가 방 안에 있거나 방의 상위 폴더입니다 | 에이전트는 해당 목록을 읽을 수 없으므로, 사용자가 정책 창의 `02 원자료 폴더`와 `06 방 자리`를 비교해 수정합니다 |
| `방 자리가 git 저장소 안입니다 — 저장소 밖에 만드세요` | 방 폴더나 그 상위 폴더에 `.git`이 있습니다(규칙 7) | `git -C "D:\claude" rev-parse --show-toplevel`이 출력하는 폴더가 git 저장소 최상단입니다. 해당 `.git`을 어떻게 처리할지는 사용자가 결정합니다(`D:\claude`를 git 저장소로 쓰지 않는 것이 전제입니다) |
| `방 자리나 그 위 폴더에 CLAUDE.md · AGENTS.md 가 있습니다 — 지우거나 다른 자리를 쓰세요` | 방 폴더나 그 상위 폴더(드라이브 루트까지)에 `CLAUDE.md` · `.claude\CLAUDE.md` · `AGENTS.md` 중 하나가 있습니다. Claude가 시작할 때 자동으로 읽어 가기 때문에 차단됩니다 | 어느 폴더의 어떤 파일인지 사용자가 직접 확인하고, 옮기거나 삭제하는 작업도 사용자가 진행합니다 |
| `방 자리가 비어 있지 않은 폴더입니다 — 빈 폴더나 새 자리를 쓰세요` | `D:\claude\room` 폴더가 이미 존재하고 안에 파일이 들어 있습니다 | 사용자가 폴더를 비우거나 다른 경로를 지정합니다 |

그 밖의 결과:

| 출력 | 의미 | 조치 |
|---|---|---|
| `방이 이미 있는데 설정이 바뀌었습니다 (changed) — 덮어쓰지 않습니다. 지우고 다시 만들거나 되돌리세요` (종료 코드 3) | 방 설정의 해시값이 방 표지에 기록된 값과 다르거나, 방 안에 `.claude\settings.local.json` 또는 `.mcp.json`이 새로 생겼습니다 | 사람이 방 폴더를 보고 결정합니다(에이전트는 방 안의 파일을 직접 고치지 않습니다). `.claude\settings.local.json`이나 `.mcp.json` 때문이라면 해당 파일만 치워도 `ok`로 돌아옵니다. 방 설정 자체가 수정되었다면 방을 지우고 `room`을 다시 실행합니다 |
| `diode.py room: 실패 (E-20)` (종료 코드 1) | 권한 부족, 읽기 전용, 없는 드라이브 등의 이유로 방 폴더를 만들 수 없습니다(구체적 사유는 출력되지 않습니다) | 사용자에게 알리고 다른 경로를 지정하도록 안내합니다(Windows에서 `D:`가 없을 때 동일하게 출력되는지는 **[미확인]이며**, 쓰기 불가 경로로만 테스트했습니다) |

방 위치를 다른 곳으로 변경하려면 사용자가 정책 창의 `06 방 자리`에 새 경로를 입력한 뒤 `room`을 다시 실행해야 합니다(`room --path`로만 만들면 `setup --check`가 기본 경로를 확인해 `방 없음`으로 표시합니다).

방이 생성되면 사용자에게 안내합니다: **"방 `D:\claude\room`에서 Claude Code를 새로 열어 주세요."** 방은 수동 권한 모드로 사용해야 합니다(`auto` 모드는 차단됩니다).

## 6. 점검

```text
python "D:\claude\diode\diode.py" check
python "D:\claude\diode\diode.py" setup --check
```

- **확인**: 두 명령 모두 마지막 줄이 `결과: OK`여야 합니다. `check`는 Python 버전과 데이터 폴더 위치만 확인하고(아무것도 생성하지 않음), `setup --check`가 전체 읽기 전용 점검입니다. 모두 채워진 정상 상태의 출력 형태는 다음과 같습니다.

  ```text
  파이썬 (이 점검) <판> · OK
  python 명령 (훅 · 허브가 부름) <판> · OK
  데이터 폴더 있음
  사전 <n>개 (선택) · 원자료 폴더 0개 (방 밖 전체 차단) · 안쪽 도구 이름 <k>개 (+ 기본 opencode)
  일꾼 명령 없음 (일 넘기기는 E-01) · 사내 LLM 판정 (D7) 설정함
  실데이터 꺼짐 (기본)
  방 ok
  훅 자체 시험 OK
  결과: OK
  ```

  `결과: OK`가 되려면 Python · hook 자체 테스트를 통과하고, 사내 LLM 판정(D7) 설정(`06 llm`)이 채워져 있으며, 방 상태가 `ok`여야 합니다. `01 사전`과 `02 원자료 폴더`는 선택 입력이므로 0개여도 `결과: OK`가 됩니다(`02 원자료 폴더`를 채우면 `원자료 폴더 <m>개`로 표시됩니다). 내부 에이전트 명령이 없는 것은 `확인 필요` 사유가 아닙니다(작업 넘기기만 `E-01` 상태가 됩니다).
- **실패하면**:
  - `결과: 확인 필요`(종료 코드 3) → 위의 `‼` 줄을 그대로 보여 주고 **[질문]합니다**. `‼ 사내 LLM 판정 (D7) 설정이 없음 — 보내기를 막습니다`가 남아 있으면 `06 llm`이 비어 있어 보내기와 방 안 무사전 보호를 켤 수 없는 상태이므로, 보고서의 `점검` 줄에 그대로 적고 정책 창(`/diode:dict`)에서 `06 llm`을 채우도록 안내합니다.
  - `결과: 점검 실패`(종료 코드 1) → 위의 `×` 줄을 그대로 보여 주고 [문제 해결](#문제-해결) 표를 따릅니다.

## 7. (선택) 내부 에이전트(opencode) 연결

여기서 말하는 '일꾼'은 회사 내부 작업을 대신 처리해 주는 사내 LLM 도구(opencode)입니다. **원할 때만 연결하면 됩니다** — 연결하지 않아도 방 · 점검 기능은 정상 동작하며, 작업 넘기기(`dispatch`)만 `E-01`(일꾼 없음)을 반환합니다.

**[질문]** "내부 에이전트(opencode)를 연결할까요? 연결하면 (1) Diode 정책 창의 `04 일꾼 명령` 칸에 사용자가 명령을 직접 입력하고, (2) opencode 설정에 전용 에이전트 `diode-worker`를 추가해 권한을 제한합니다(권한은 두 번째 방어층입니다). 두 항목 모두 '제거' 절을 통해 되돌릴 수 있습니다." → 거절하면 이 단계를 건너뛰고 보고서에 `일꾼: 연결 안 함 (선택)`으로 기록합니다.

```text
opencode --version
```

- **확인**: 숫자 버전이 출력됩니다.
- **실패하면**: 명령을 찾지 못하면 **[질문]으로** 사용자에게 알리고 이 단계를 건너뜁니다(opencode 설치는 에이전트가 진행하지 않습니다).

**7-1. 일꾼 명령(Diode 측).** 명령은 **정책 창에서 사용자가 직접** 입력합니다 — 에이전트는 실제 이름 · 경로 · 주소를 묻거나 적지 않습니다. 창은 `python "D:\claude\diode\diode.py" dict`로 엽니다. 수정 전에 설정을 백업하려면 사용자가 데이터 폴더의 `config.json`을 직접 복사해 둡니다(에이전트는 데이터 폴더를 열지 않습니다). 입력 형식 예시는 [docs/MANUAL.md](docs/MANUAL.md#알려진-한계)의 "일꾼은 설정 `worker.command` 가 있어야 됩니다" 항목에 있습니다.

Windows 환경에서 주의할 점을 사용자에게 쉽게 안내해 줍니다: npm으로 설치한 도구는 실제 실행 파일이 아니라 `.cmd` 래퍼(실행을 대신 넘겨주는 스크립트)인 경우가 많습니다. `.cmd` 래퍼는 전달받은 인자를 `cmd.exe`가 한 번 더 해석하므로, Claude가 작성한 지시문 안에 `&` · `|` · `^` · `%` 같은 문자가 섞여 있으면 의도치 않게 명령이 실행될 수 있습니다(명령 주입 위험). 그래서 Diode는 `.cmd` 래퍼에 `{prompt}`를 인자로 넘기는 설정을 거부하고(`일꾼 명령 문제: ...`), 지시문을 표준 입력(stdin)으로 넘기도록 합니다 — 명령에 `{prompt}`를 적지 않으면 됩니다. 창의 [예시 넣기] 버튼이 채워 주는 예시에는 `{prompt}`가 포함되어 있으니, `.cmd` 래퍼를 쓸 때는 해당 부분을 지우고 저장합니다([docs/MANUAL.md](docs/MANUAL.md#알려진-한계)의 Windows 항목 · [diodelib/worker.py](diodelib/worker.py) 상단 주석).

**7-2. 일꾼 전용 opencode 에이전트(opencode 측).** 평소 쓰는 opencode의 전역 권한은 건드리지 않고 `diode-worker` 에이전트에만 권한을 부여합니다. 권한 예시는 [docs/MANUAL.md](docs/MANUAL.md#알려진-한계)의 "일꾼 전용 opencode 에이전트를 하나 만들어 권한을 좁히세요" 항목에 있습니다 — 해당 JSON을 읽어 **한 글자도 바꾸지 말고** opencode 설정의 `agent` 항목에 합칩니다. 이미 `agent` 항목이 있다면 그 안에 `diode-worker`만 추가하고 다른 에이전트는 건드리지 않습니다. `opencode run --auto`(권한 자동 승인)는 사용하지 않습니다.

1. **[질문]** "opencode 설정 파일이 어디에 있고, 그중 어느 파일에 `diode-worker`를 추가할까요?" 에이전트가 설정 파일 위치를 추측해서 찾지 않습니다. 위치를 모르면 7-2를 건너뜁니다. 내부 에이전트가 실행되는 폴더에서 해당 설정이 정상적으로 읽히는지는 **[미확인]이며**, 8단계의 `kit/run_opencode.py`(H5)로 검증합니다.
2. **백업**: 수정 전에 같은 폴더에 `<설정 파일 이름>.diode-backup`으로 복사합니다. 백업 파일이 이미 있으면 덮어쓰지 않고 멈춥니다.

   ```text
   python -c "import os, shutil, sys; sys.exit('backup exists') if os.path.exists(sys.argv[2]) else shutil.copy2(sys.argv[1], sys.argv[2])" "<설정 파일>" "<설정 파일>.diode-backup"
   ```

   설정 파일이 아직 없다면 백업할 대상이 없으므로 새로 생성하고, 추후 제거 시 해당 파일을 지울지 사용자에게 묻습니다.
3. 설정을 합친 뒤 파일이 유효한 JSON으로 파싱되는지 확인합니다.

   ```text
   python -c "import json, sys; json.load(open(sys.argv[1], encoding='utf-8'))" "<설정 파일>"
   ```

   아무것도 출력하지 않고 종료되면 정상입니다. 파일에 주석이 포함되어 있으면 이 확인이 실패할 수 있는데(opencode 설정이 주석을 허용하는지는 **[미확인]**), 이 경우 사용자에게 파일을 직접 확인하도록 안내합니다.

- **확인**: `python "D:\claude\diode\diode.py" setup --check` 결과에 `일꾼 명령 설정함`이 있고 `일꾼 명령 문제:` 줄이 없어야 합니다. 권한이 의도대로 제한되었는지 검증하는 기준 테스트는 8단계의 `kit/run_opencode.py`(H5)입니다.
- **실패하면**:
  - `일꾼 명령 문제: 실행 파일을 PATH 에서 찾지 못함` — 명령의 첫 단어가 PATH에 없습니다. 사용자가 창에서 수정합니다.
  - `일꾼 명령 문제: Windows .cmd 껍데기에 {prompt} 를 인자로 줌 (명령 주입 길 - 표준 입력으로 받게 {prompt} 를 빼세요)` — 사용자가 창의 `04 일꾼 명령`에서 `{prompt}`를 제거합니다.
  - `일꾼 명령 문제: 설정을 읽지 못함` — 사용자가 창에서 `04 일꾼 명령`을 다시 입력합니다.
  - 모두 `‼ 일꾼 명령에 문제가 있음 (...) — 일 넘기기는 E-01`이 함께 출력됩니다. 안전하게 넘기기를 막아 둔 상태이므로, 고칠 때까지 일꾼 연결 없이 둡니다.

## 8. (선택) 사람이 직접 해 보는 테스트

실제 Claude Code CLI와 opencode를 모의 서버에 연결해 hook · 방 · 내부 에이전트가 처음부터 끝까지 제대로 동작하는지 검증하는 테스트가 `kit/`에 있습니다. **사람이 직접 실행하며**, 에이전트는 실행하지 않습니다. 어떤 명령을 실행하고 무엇을 전달해야 하는지는 [kit/inhouse-questions.md](kit/inhouse-questions.md#2부--사람이-직접-돌린다) 2부(H1~H7)에 정리되어 있으며, 여기에는 옮겨 적지 않습니다. 예를 들어 hook 테스트는 아래처럼 실행합니다.

```text
python "D:\claude\diode\kit\run_hooks.py"
```

**[질문]** "사람이 직접 돌려볼 수 있는 테스트가 있습니다(선택). 지금 진행하시겠어요? 진행하신다면 `kit/inhouse-questions.md` 2부를 참고해 주세요." → 거절하면 건너뜁니다.

- **확인**: 각 테스트가 `R` · `S` · `I`로 시작하는 줄들과 마지막 `결과: OK` 줄을 출력합니다.
- **실패하면**: 실패한 줄(번호와 한 줄 요약)만 사용자에게 보여 주고 멈춥니다. 에이전트가 임의로 수정하지 않습니다. `kit\out\` 폴더의 파일은 열지 않습니다(시스템 프롬프트 원문이 들어 있습니다).

## 9. 완료 보고

아래 형식으로 사용자에게 보고합니다. **키 값 · 사전 단어 · 폴더 이름은 절대 쓰지 않습니다.**

```text
Diode 설치 완료
- 위치     : D:\claude\diode (버전 · python "D:\claude\diode\diode.py" version)
- 파이썬   : (1단계 결과 — 3.8 이상인지 · tkinter 가 되는지)
- 코드     : (2단계 결과 — 이미 있었음 | git 으로 받음 | 사용자가 옮겨 둠)
- 플러그인 : (3단계 결과 — claude plugin list 의 diode@diode 와 Status · 명령 풀림: 확인함 | 사람이 새 세션에서 확인하기로 함 | 못 함)
- 설정     : (4단계 결과 — 사전 n개 (선택) · 원자료 폴더 m개 (또는 0개 방 밖 전체 차단) · 사내 LLM 판정 설정함 | 없음. 값은 쓰지 않는다)
- 방       : (5단계 결과 — ok | 만들지 못함 + 까닭)
- 일꾼     : (7단계 결과 — 연결 안 함 (선택) | 설정함 · 문제 없음 | 문제 있음 + 코드)
- 점검     : (6단계 결과 — check 와 setup --check 의 마지막 줄)
- 멈춘 곳  : 없음 | n단계 — 이유와 사용자에게 필요한 조치
- 쓰는 법  : `D:\claude\room` 에서 Claude Code 를 새로 여세요 (플러그인은 새로 여는 세션부터 실립니다 · 권한 모드는 기본, auto 는 막힙니다). 사내 일은 안쪽 일꾼에게 넘기고, 사람이 승인 창에서 [넘기기] · [보내기] 를 누를 때만 나갑니다. 지금은 합성 자료로만 쓰세요.
```

## 문제 해결

화면에 출력된 문구를 기준으로 찾습니다. 문구는 코드가 출력하는 원문 그대로입니다(`<n>` 같은 꺾쇠는 숫자가 들어가는 자리 표시입니다). 수정 후에는 항상 `check` → `결과: OK`와 `setup --check`를 다시 실행해 확인합니다. 방 만들기 거절 문구는 [5단계](#5-방-만들기) 표에 있습니다.

**`diode.py check`**

| 출력 문구 | 조치 |
|---|---|
| `파이썬 3.8 이상이 필요합니다` | **[질문]** 사용자에게 Python 설치를 요청하고 멈춥니다 |
| `DIODE_HOME 이 설정되어 있습니다` (`결과: 확인 필요`) | 테스트 시 사용하는 환경 변수입니다. **[질문]** 사용자에게 이 PC의 환경 변수에 등록되어 있는지 묻고, 평소 사용 시에는 삭제하도록 안내합니다(에이전트가 사용자의 환경 변수를 수정하지 않습니다) |
| `데이터 폴더 자리에 파일이 있습니다` | `%LOCALAPPDATA%\diode`가 폴더여야 하는데 파일로 존재합니다. **[질문]** 사용자에게 알리고 옮길지 삭제할지 묻습니다 |

**`diode.py setup` · `setup --check`**

| 출력 문구 | 조치 |
|---|---|
| `python 명령 (훅 · 허브가 부름) 못 찾음` 또는 `... <판> · 모자람` (`× python 명령`) | `python` 명령이 PATH에 없거나 3.8 미만입니다 → 1단계 확인. 3단계를 이미 마쳤다면 이 상태에서는 hook이 동작하지 않아 Claude Code가 차단되므로 사용자에게 알립니다 |
| `사전 · 설정을 읽지 못함 (broken)` (`× 설정` · `× 훅`) | 데이터 폴더의 설정 또는 사전 파일이 손상되었습니다. 에이전트는 해당 파일을 열지도 수정하지도 않습니다. **[질문]** 사용자가 `python "D:\claude\diode\diode.py" dict`로 창을 열어 다시 입력하고 [저장]을 누릅니다. 저장 시 깨진 파일은 `.broken` 이름으로 백업됩니다. 이때 `setup`은 창을 열지 않고 `설정을 읽지 못해 창을 열지 않았습니다 (broken)` 줄을 `결과:` 줄 **뒤에** 출력합니다(따라서 `결과:`가 마지막 줄이 아닐 수 있습니다) |
| `사전 · 설정을 읽지 못함 (newer)` | 현재 프로그램보다 최신 버전이 생성한 데이터이므로 덮어쓰지 않습니다. 프로그램이 구버전이라는 뜻이니 [업데이트](#업데이트)를 진행할지 **[질문]합니다** |
| `훅 자체 시험 실패` (`× 훅`) | 위에 `사전 · 설정을 읽지 못함`이 함께 있으면 그 문제부터 해결합니다. 없다면 출력을 그대로 보여 주고 멈춥니다. git으로 받았다면 `git -C "D:\claude\diode" status --short`로 프로그램 파일 변경 여부를 확인합니다 |
| `사전 <n>개 (선택) · 원자료 폴더 0개 (방 밖 전체 차단) · 안쪽 도구 이름 <k>개 (+ 기본 opencode)` | 오류가 아닙니다 — `02 원자료 폴더`가 비어 있어 방 밖 전체 기본 차단(Room-Only Default-Deny)이 켜진 정상 Zero-Config 상태입니다 |
| `‼ 사내 LLM 판정 (D7) 설정이 없음 — 보내기를 막습니다` | 정책 창의 `06 llm` 칸이 비어 있습니다. Zero-Config 구조에서 유일한 필수 설정이므로 **[질문]** 지금 `/diode:dict` 창에서 `06 llm`을 입력하고 [저장]하도록 안내합니다 |
| `사내 LLM 설정 (06 llm) 이 비어 있는데 정책 창을 띄울 수 없습니다 (E-07) - 화면이 없거나 이 파이썬에 tkinter 가 없습니다` (`정책은 정책 창에서만 바뀌므로 화면이 있는 PC 에서 /diode:dict 를 여세요`) | 화면이 있는 PC에서 `/diode:dict`를 열어야 합니다. **[질문]** 안내 후 멈춥니다 |
| `일꾼 명령 문제: 실행 파일을 PATH 에서 찾지 못함` · `일꾼 명령 문제: Windows .cmd 껍데기에 {prompt} 를 인자로 줌 (명령 주입 길 - 표준 입력으로 받게 {prompt} 를 빼세요)` · `일꾼 명령 문제: 설정을 읽지 못함` (`‼ 일꾼 명령에 문제가 있음 (...) — 일 넘기기는 E-01`) | 7단계의 "실패하면" 목록을 따릅니다 |
| `안내 파일 (사용자 범위 · 이 폴더와 위 폴더의 CLAUDE.md · AGENTS.md) 에 사전 단어가 <n>개 있음 — Claude 가 모든 요청에 읽어 갑니다` (`‼ 안내 파일에 사전 단어가 있음 (L-29) — 지우거나 옮기세요 · 그 전에는 프롬프트가 막힙니다`) | 안내 파일은 Claude로 보내는 모든 요청에 포함됩니다. 에이전트는 해당 파일을 열지 않습니다. **[질문]** 사용자가 단어를 지우거나 파일을 다른 곳으로 옮겨야 하며, 그 전에는 세션에서 프롬프트가 차단됩니다 |
| `‼ 안내 파일 (CLAUDE.md · AGENTS.md) 을 사전으로 검사하지 못함` | 안내 파일 검사에 실패했습니다. 출력을 그대로 보여 주고 **[질문]합니다** |
| `방 없음 (/diode:room)` (`‼ 방이 ok 가 아님 (missing)`) | 방이 아직 없습니다 → 5단계 진행 |
| `방 changed (방 설정이 바뀜 — 막힘)` (`‼ 방이 ok 가 아님 (changed)`) | 방 설정이 변경되었습니다 → 5단계 표의 `changed` 행 참조 |
| `diode.py setup: 실패 (E-20)` (표준 오류) | 프로그램 내부에서 예상치 못한 오류가 발생했습니다. 출력을 그대로 보여 주고 멈춥니다 |

**세션 안에서 Claude Code 화면에 보이는 알림** (hook 출력 문구)

| 화면 문구 | 의미 · 조치 |
|---|---|
| `DIODE: 아직 설정하지 않았습니다 - 이 세션은 지켜지지 않습니다 · /diode:setup` | 4단계를 마치기 전에는 정상입니다. 4단계를 진행합니다 |
| `DIODE V<Vth 막힘 · E-20 - 사전 · 설정을 읽지 못해 막았습니다 · /diode:setup` | 설정이나 사전이 손상되었거나 상위 버전이 만든 파일입니다 → 위의 `broken` · `newer` 행 참조 |
| `DIODE V<Vth: 방 설정이 바뀌었습니다 (changed) · 방의 .claude 설정을 되돌리거나 방을 지운 뒤 방 밖에서 /diode:room 을 다시 하세요` | 5단계 표의 `changed` 행과 같습니다. 이미 있는 방은 `/diode:room`이 덮어쓰지 않으므로, 사람이 먼저 방 설정을 되돌리거나 방을 삭제해야 합니다 |
| `DIODE V<Vth: 원자료 폴더에서 Claude 를 열었습니다 · 방에서 여세요` | 원자료 폴더 내부나 원자료 폴더를 포함하는 상위 폴더에서 Claude Code를 열었습니다. `D:\claude\room`에서 다시 엽니다 |
| `DIODE V<Vth: 방 밖에서 Claude 를 열었습니다 · 방에서 여세요 (/diode:setup · /diode:status 는 가능)` | `02 원자료 폴더`가 비어 있어 방 밖 전체 기본 차단(Room-Only Default-Deny)이 켜진 상태에서 방 밖 폴더로 Claude Code를 열었습니다. 인자 없는 `/diode:setup` · `/diode:status` · `/diode:room` · `/diode:dict` · `/diode:speak`만 통과하며 일반 프롬프트와 도구는 차단됩니다. `D:\claude\room`에서 다시 엽니다 |
| `DIODE V<Vth: 방은 수동 권한 모드로 쓰세요 (auto 막음)` | 방에서는 auto 권한 모드(자동 승인 모드)를 쓸 수 없습니다. 기본 권한 모드로 다시 엽니다 |
| `DIODE V<Vth 막힘 · D2 x<개수> @안내파일 - CLAUDE.md · AGENTS.md 에 사내 단어가 있어 Claude 가 읽어 갑니다 - 지우거나 옮기세요 (/diode:status)` | 위의 `안내 파일` 행과 같습니다 |
| `DIODE V<Vth: Diode 를 끄거나 Claude Code 설정을 바꾸는 일은 Claude 가 하지 않습니다 - 사람이 직접 하세요 (AL-12)` | Claude가 Claude Code 설정 파일(사용자 설정 · `plugins/` · `.claude.json` · 관리형 설정 · Diode를 끄는 내용의 프로젝트 설정)을 수정하거나, `claude plugin disable` · `claude plugin uninstall` · `claude --settings` 같은 명령을 실행하려 해서 hook이 막았습니다. 정상 동작입니다. 꼭 필요한 수정이면 사용자가 직접 합니다(제거 절의 1 · 2단계도 같습니다) |
| `hook ... failed; blocking because onFailure is block` (Claude Code 버전에 따라 문구가 다를 수 있음) | hook이 실행되지 못했습니다. 대부분 `python` 명령을 찾지 못하는 경우입니다 → 1단계 확인 |

## 업데이트

**[질문]** "Diode를 새 버전으로 업데이트할까요? 코드가 바뀌면 이 PC의 hook도 함께 바뀝니다." → 동의한 경우에만 진행합니다. git으로 받은 PC는 아래 첫 줄부터 실행합니다. 압축 파일 · 복사로 옮겨 둔 PC(2단계에서 `fatal: not a git repository`)는 사용자가 새 버전을 `D:\claude\diode`에 다시 덮어써 옮긴 뒤 둘째 줄(`version`)부터 실행합니다 — 에이전트가 폴더를 임의로 지우거나 덮어쓰지 않습니다.

```text
git -C "D:\claude\diode" pull --ff-only
python "D:\claude\diode\diode.py" version
claude plugin marketplace update diode
claude plugin update diode@diode
python "D:\claude\diode\diode.py" check
python "D:\claude\diode\diode.py" setup --check
```

- **확인**: `pull`이 `Already up to date.` 또는 변경된 파일 목록을 출력합니다. `claude plugin marketplace update diode`는 `Successfully updated marketplace: diode`, `claude plugin update diode@diode`는 `updated from <구버전> to <신버전> ... Restart to apply changes.`를 출력합니다(변경점이 없으면 문구가 다를 수 있음 — **[미확인]**). `claude plugin list`의 `Version:`이 `diode.py version`과 같고, 마지막 두 점검이 `결과: OK`면 완료입니다.
- **Claude Code 반영**: 플러그인은 `D:\claude\diode`에서 직접 읽히지만, 열려 있는 세션에는 다음 세션 시작이나 `/reload-plugins` 때 반영된다고 Claude Code가 안내합니다. 열려 있는 Claude Code를 모두 닫고 재시작하도록 사용자에게 안내합니다. `git pull`만 하고 위 두 `claude plugin` 명령을 건너뛰어도 되는지는 **[미확인]입니다**(`claude plugin list`의 버전은 `pull`만으로도 바뀌어 보였지만, hook이 새 코드로 실행되는 시점은 직접 확인하지 못했습니다).
- **실패하면**:
  - `fatal: Not possible to fast-forward, aborting.` 또는 로컬 변경으로 덮어쓸 수 없다는 오류 — 소스 폴더에 로컬 수정이나 분기된 이력이 있습니다. **[질문]으로** 사용자에게 알리고 멈춥니다(`reset --hard` · `checkout --`로 되돌리지 않습니다).
  - 네트워크 · 권한 오류 — 출력을 보여 주고 멈춥니다(원격 주소를 에이전트가 임의로 변경하지 않습니다).
  - 업데이트 후 `사전 · 설정을 읽지 못함 (...)` — [문제 해결](#문제-해결) 표를 따릅니다.

데이터(`%LOCALAPPDATA%\diode\`)는 저장소 밖에 있으므로 업데이트해도 바뀌지 않습니다. 설정이나 사전을 다시 입력할 필요는 없습니다.

## 제거

원래 상태로 되돌리는 순서입니다. 제거하면 이 PC에서 Diode hook의 보호가 사라진다는 점을 사용자에게 먼저 안내합니다.

Diode가 켜진 Claude Code 세션 안에서는 hook이 1 · 2단계 명령을 막습니다(`DIODE V<Vth: Diode 를 끄거나 Claude Code 설정을 바꾸는 일은 Claude 가 하지 않습니다 - 사람이 직접 하세요 (AL-12)`). Claude가 스스로 Diode를 끄지 못하게 하려는 장치입니다. 따라서 에이전트는 1 · 2단계 명령을 사용자에게 보여 주고, 사용자가 Claude Code 밖의 터미널에서 직접 실행하도록 안내합니다. 확인 명령(`claude plugin list` · `claude plugin marketplace list`)은 에이전트가 실행해도 됩니다.

0. (7단계를 설정했다면) **[질문]** "내부 에이전트(opencode) 연결을 되돌릴까요?" → opencode 설정에서 `diode-worker` 항목만 삭제합니다. 7-2에서 만든 백업(`<설정 파일 이름>.diode-backup`)이 있더라도 이후 사용자가 다른 설정을 바꿨을 수 있으므로 통째로 덮어쓰지 않습니다. 백업 파일은 사용자 확인 후 삭제합니다. Diode 측 `04 일꾼 명령`은 데이터 폴더를 지울 거면 따로 비울 필요가 없고, 데이터 폴더를 남길 거면 사용자가 정책 창에서 칸을 비우고 [저장]을 누릅니다(비운 칸은 설정에서 지워집니다).
1. 플러그인을 제거합니다: `claude plugin uninstall diode@diode` → `Successfully uninstalled plugin: diode (scope: user)`.
2. 마켓플레이스를 제거합니다: `claude plugin marketplace remove diode` → `Successfully removed marketplace: diode`.
   - **확인**: `claude plugin list`에 `diode@diode`가 없고, `claude plugin marketplace list`에 `diode`가 없어야 합니다. 사용자 설정에 빈 `enabledPlugins` · `extraKnownMarketplaces` 항목이 남거나 Claude Code 캐시에 설치 당시 복사본이 남을 수 있으나, Claude Code가 관리하는 영역이므로 손대지 않습니다.
   - **실패하면**: `Marketplace 'diode' not found`는 이미 제거된 상태라는 뜻입니다. 그 밖의 오류는 출력을 보여 주고 멈춥니다.
3. **[질문]** "방 `D:\claude\room`을 삭제할까요?" → 사용자 확인 후에만 안내합니다. 방의 상태줄 명령이 소스의 `diode.py`를 호출하므로, 소스를 지울 예정이라면 방도 함께 지우는 편이 좋습니다. 방 안의 `inbox` · `outbox`에 사용자가 아직 쓸 보고가 남아 있는지도 확인합니다.
4. **[질문]** "`%LOCALAPPDATA%\diode\`에는 감사 기록(보낸 내역)이 남아 있습니다. 백업할까요?" → 사용자 확인 후에만 데이터 폴더를 정리합니다. 플러그인을 지워도 이 폴더는 남습니다. 사전 파일에 사내 단어 평문이 들어 있으므로 백업 위치도 안전한 곳이어야 합니다. 플러그인이 활성화된 세션에서는 hook이 데이터 폴더를 가리키는 셸 명령을 차단하므로, 삭제 작업은 사용자가 직접 수행하도록 안내합니다.
5. **[질문]** "소스 폴더 `D:\claude\diode`도 삭제할까요?" → 확인 후에만 안내합니다.

3 · 5단계의 폴더 삭제 명령은 이 문서에 적지 않습니다 — 되돌릴 수 없는 작업이므로, 사용자가 확인한 폴더를 직접 삭제하도록 안내합니다. 사용자가 에이전트에게 삭제를 요청하면 폴더 이름을 한 번 더 확인받은 뒤에 실행합니다.

## 참고: 명령 모음

| 명령 | 설명 |
|---|---|
| `python "D:\claude\diode\diode.py" check` | 간단한 자가 점검입니다. Python 버전과 데이터 폴더 위치만 확인합니다(마지막 줄 `결과: ...`) |
| `python "D:\claude\diode\diode.py" setup --check` | 전체 점검입니다. 읽기 전용으로 상태만 확인합니다(마지막 줄 `결과: ...`) |
| `python "D:\claude\diode\diode.py" setup` | 초기 설정을 진행합니다(`/diode:setup`). 사내 LLM 설정(`06 llm`)이 비어 있으면 정책 창을 열고, 채워져 있으면 방을 만들고 점검합니다(`01 사전` · `02 원자료 폴더`는 선택) |
| `python "D:\claude\diode\diode.py" room` | 격리 작업 폴더(방)를 만듭니다(`/diode:room`). 이미 있는 방은 덮어쓰지 않습니다 |
| `python "D:\claude\diode\diode.py" dict` | 정책 창을 별도로 엽니다(`/diode:dict`) |
| `python "D:\claude\diode\diode.py" speak` | 문장 가명화 창입니다(`/diode:speak`). 사전 단어와 사내 LLM(`06 llm`)이 뽑은 민감 구절을 가명 토큰으로 바꿔 보여 주고, 사람이 확인한 뒤 복사할 수 있습니다. 사람용 창이라 에이전트는 열기만 합니다 |
| `python "D:\claude\diode\diode.py" version` · `help` | 버전과 도움말을 출력합니다 |
| `python "D:\claude\diode\diode.py" scan` | 표준 입력(stdin)으로 들어온 텍스트를 검사합니다. `0`이면 통과, `2`면 차단이며 사전과 `06 llm`이 모두 비어 있어도 `2`를 반환합니다 |
| `python "D:\claude\diode\diode.py" --status --json` | 현재 상태를 JSON 한 줄로 출력합니다(읽기 전용). `/diode:status`가 점검 결과와 함께 보여 줍니다 |

이 표에 없는 명령(`mcp` · `hook` · `propose` · `confirm` · `lib` · `project` 등)은 설치 시 호출하지 않습니다. 전체 목록은 [docs/MANUAL.md](docs/MANUAL.md#명령)에 있습니다. 설치가 끝난 뒤 파일을 가려서 Claude에게 보내려면 같은 문서의 [작업 묶음 절](docs/MANUAL.md#파일을-가려서-claude에게-보내기--작업-묶음-9판)을 보세요.
