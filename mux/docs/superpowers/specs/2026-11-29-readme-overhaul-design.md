# Diode × diode-mux README 통합 및 레이아웃 도식 설계

## 1. 목적
루트 `README.md`에 기존 `Diode`의 서사·커버(`docs/img/diode-banner.png`)와 `diode-mux`·TE Carbon Dark UI의 실제 화면 캡처 및 아키텍처·레이아웃 도식을 결합하고, `mux/README.md`도 같은 시각 자산으로 보강한다.

## 2. 검토한 접근 방식
- **채택 (A): 오프라인 TE Carbon Dark SVG 도식 2장 + W-12 중립 경로로 촬영한 2x 실화면 PNG 5종 (`mux/docs/img/`)**
  - 한글·고정폭 계측기 라벨(`D1–D8`, `R1–R6`, `V>Vth`, `PH_K7Q2`)이 흐려지지 않고, TE Carbon Dark 팔레트(`#0f0e12`, `#000000`, `#f6f8f7`, `#b2b2b2`, `#26252b`, 단일 호박색 `#f0a800`) 및 `0px` 직각 규격을 픽셀 단위로 지킨다.
  - `docs/img/`는 기존 `diode-banner.png` 1장만 유지하므로 `RULES.md` W-10 다색 배너 예외 조항과 `test_w10_exception_names_the_one_banner`를 그대로 지킨다.
  - `mux/build.rs`가 `mux/` 전체를 내장 아카이브 대상에서 제외하므로 실행 파일 크기 증가가 0이다.
- **기각 (B): Mermaid 다이어그램** — GitHub 기본 테마와 한글 줄바꿈으로 TE Carbon Dark 계측기 문법 유지가 어렵다.
- **기각 (C): 생성형 래스터 다이어그램** — 기술 용어·고정폭 코드 라벨 가독성과 색상 정확도가 떨어진다.

## 3. 제약 및 기준
- **W-03 (오프라인):** SVG/Markdown 내 외부 CDN·원격 이미지·웹 폰트 URL 0건 (`http://www.w3.org/2000/svg` 표준 네임스페이스만 허용).
- **W-10 (디자인·문체):** 카본 다크 무채색 + 단일 호박색 `#f0a800`, 적색 0, `rx/ry = 0`, 그림자·그라데이션 0. 문체는 `docs/STYLE.md` 준수. 이모지 및 폭 2칸 기호(`U+2713`, `U+2605`, `U+26A0`) 금지.
- **W-12 (공개 위생):** 실화면 캡처 시 `/tmp/diode-demo` 및 중립 사용자명(`diode`)을 사용해 개인 경로(`/Users/...`)나 사용자명이 화면에 남지 않게 한다.
- **W-11 / `test_skeleton.py`:** 루트 `README.md`의 `테스트 <N>` 표기는 사양 줄 1곳에만 두고 `unittest` 총수와 맞춘다. `test_readme_promises` 및 `test_mux_readme_and_dark_svg_assets`로 이미지·링크·SVG 규격을 검증한다.
