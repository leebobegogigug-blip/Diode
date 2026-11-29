# 설계 문서: `diode-mux` 원샷 자가 설치기 (`Diode` 통합 내장)

- **작성일:** 2026-11-29
- **배포 대상:** 사내 Windows 10/11 PC 단일 실행 파일(`diode-mux.exe`, 외부 런타임 · OpenSSL · C 라이브러리 의존성 0) + macOS/Linux 호환(`diode-mux`)
- **위치:** `mux/` (`Diode` 저장소 하위 독립 Cargo 프로젝트 · 상위 `..` `Diode` 파일 직접 내장)

---

## 1. 목적

사내 Windows PC에서 `diode-mux`와 Claude Code용 `Diode` 플러그인을 따로 내려받아 설치하는 번거로움을 줄이고, **`diode-mux.exe` 실행 파일 하나**로 `Diode` 배치(`D:\claude\diode`), Claude Code 마켓플레이스 · 플러그인 사용자 범위 등록, `diode-mux.exe` 배치 · 바로가기 생성, `diode.py setup`(정책 창 및 `D:\claude\room` 생성)까지 한 번에 수행합니다.

---

## 2. 핵심 설계 결정

1. **중복 없는 상위 `Diode` 직접 패키징(`mux/build.rs` + `mux/src/diode_bundle.rs`)**:
   - 별도 복사본 폴더를 두지 않고 `mux/build.rs`가 상위 폴더(`..`)의 `Diode` 파일 허용 목록(`diode.py`, `diodelib/`, `.claude-plugin/`, `.mcp.json`, `hooks/`, `commands/`, `skills/`, `schema/`, `docs/`, `kit/`, `tools/`, `tests/`)을 직접 읽어 순수 Rust `flate2`(`rust_backend`) 압축 아카이브와 파일별 SHA-256 매니페스트를 생성합니다(`mux/`, `docs/img/`, `kit/out/` 제외).
   - 내장된 `D:\claude\diode`만으로 `claude plugin validate`와 사내 검증 체크리스트(`docs/CHECKLIST.md`의 `kit\run_*.py` 포함)를 바로 실행할 수 있습니다.
2. **설치 · 업데이트 · 제거 명령(`mux/src/installer.rs` + `mux/src/main.rs`)**:
   - `diode-mux --install [--yes] [--from-git] [--no-self-copy] [--no-shortcut] [--skip-claude] [--skip-setup] [--claude-cmd <CMD>]`
   - `diode-mux --update [--yes] [--no-self-copy] [--skip-claude] [--claude-cmd <CMD>]`
   - `diode-mux --uninstall [--yes] [--claude-cmd <CMD>]`
   - `diode-mux --bundle-info`
3. **안전 경계(`W-04` · `W-08` · `AL-11` · `IH-3`)**:
   - 관리자 권한(UAC)을 사용하지 않습니다.
   - 설치 영수증은 `D:\claude\diode` 밖인 `%LOCALAPPDATA%\diode-mux\bundle-receipt.json`에 원자적으로 기록하여 플러그인 폴더를 오염시키지 않습니다.
   - 기존 `.git` 저장소가 있으면 덮어쓰지 않고 보존하며, `--from-git` 실패 시 내장 아카이브로 몰래 전환하지 않고 즉시 중단합니다.
   - `diode.py setup`이 종료 코드 `3`(정책 창 열림)을 반환하면 대화형 터미널에서는 저장 후 Enter를 받아 2차 `setup`(방 생성 · 점검 완료)까지 마칩니다.
   - `--uninstall`은 영수증 해시가 일치하는 파일만 지우며, `%LOCALAPPDATA%\diode`(감사 기록 · 사전 · 금고)와 `D:\claude\room`은 삭제하지 않습니다.
