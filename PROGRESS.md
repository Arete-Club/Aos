# Aos 진행 기록

## 완료된 것

- 빈 디렉터리에서 신규 프로젝트를 시작했다. 작업 브랜치는 `design/desktop-mvp`다.
- 사용자는 Mac에 설치하는 독립 Aos 앱과 Docker로 구동하는 워크스페이스 실행 환경을 선택했다.
- [MVP 기획](docs/PRD.md)과 [창 관리자 SDD](docs/SDD/sdd-phase1-window-lifecycle.v1.md)에 따라 첫 구현을 진행했다.
- Mac용 Tauri 앱, React 데스크톱, 독립 창 6종, Dock과 메뉴, 이동·크기 조절·포커스·최소화·최대화·닫기·복원, 배경 설정과 워크스페이스 전환을 구현했다. 첫 실행에는 작업실과 서재 두 폴더가 있다.
- Rust가 워크스페이스별 창 소속과 입력을 검증하고 배치를 원자적으로 저장한다. 늦게 도착한 쓰기와 저장 실패 후 재시도를 테스트했다.
- 실제 Aos.app에서 이동·리사이즈·최대화·최소화·Dock 복원·포커스·종료 후 배경과 배치 복원을 확인했다.
- 사용자가 Phase 2~4를 일괄 승인했다. [실행 환경](docs/SDD/sdd-phase2-workspace-runtime.v1.md)은 로컬 Docker Desktop과 고정된 Python 3.13 slim 이미지를 사용한다. Mac 폴더 공유로 인한 호스트 파일 노출을 피하기 위해 공간마다 별도 볼륨을 사용한다. 실행 사용자는 비루트이며 컨테이너 외부 네트워크는 꺼져 있다.
- [파일 창](docs/SDD/sdd-phase3-workspace-files.v1.md)과 [터미널](docs/SDD/sdd-phase4-workspace-terminal.v1.md)을 같은 `/workspace`에 연결했다. 창을 숨기거나 공간을 바꾸면 셸을 유지하고 닫거나 앱을 종료하면 정리한다. W07의 다른 공간 파일 접근 거절을 확인했다.
- 별도 식별자로 빌드한 Mac 앱과 실제 Docker에서 파일 창의 폴더 생성 → 터미널 한글 파일 작성 → 파일 창 미리보기 → 서재 격리 → 작업실 재시작 후 보존을 확인했다. 앱 종료 시 메인 스레드가 대기하던 문제를 수정하고 ⌘Q 후 셸 종료를 재확인했다. 임시 컨테이너, 볼륨과 QA 앱을 정리했다.
- TypeScript 테스트 6개, Playwright 6개, Rust 일반 테스트 8개, 실제 Docker 통합 테스트 6개가 통과했다. ESLint, Clippy, rustfmt 검사와 Apple Silicon용 `Aos.app` 빌드도 통과했다.

## 진행 중인 것

- Phase 2~4 구현과 통합 검증을 마쳤다. 브라우저·편집기·어시스턴트의 내부 기능은 이번 범위에 포함되지 않았다.
- 엔진 시간 초과·이미지 다운로드 실패는 오류를 주입해 검증했다. Docker Desktop은 테스트 전에 CLI로 시작했으므로 종료된 Desktop을 Aos가 직접 띄우는 경로는 실측하지 않았다.

## 다음 단계

- 실행은 `npm run tauri dev`, 배포용 Mac 번들은 `npm run tauri build`를 사용한다. 프로젝트 의존성 설치는 `npm ci`로 재현한다.
- 실제 Docker 통합 검증은 Docker Desktop이 설치된 Mac에서 `cargo test --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol docker_ -- --ignored`로 재현한다. UI 테스트는 `npm run test:ui`를 사용하며 이때는 Tauri 명령 응답을 모의한다.

## 미결 결정사항

- 내장 브라우저의 직접 개발 범위와 엔진. Chromium·CEF 채택은 합의되지 않았다.
- AI 제공자와 공유 가능한 앱 문맥.
- W04의 실제 AI 세션 보존은 AI 연동 시 검증한다.
