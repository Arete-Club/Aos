# Aos

**Aos는 바탕화면의 폴더마다 독립된 Docker 작업 환경을 연결하는 macOS용 가상 데스크톱 앱입니다.**

**작업실**을 더블클릭하면 Aos가 해당 컨테이너를 시작하거나 다시 연결하고 파일 창을 엽니다. Dock에서 터미널을 열면 파일 창과 같은 `/workspace`에서 명령을 실행할 수 있습니다. **서재**로 전환하면 파일, 셸, 창 배치가 따로 유지됩니다.

장기적으로는 AI 어시스턴트가 허용된 앱의 작업 내용을 참고하고, 워크스페이스마다 이전 대화를 이어갈 수 있도록 만드는 것이 목표입니다.

![Aos 바탕화면 웹 미리보기. 오른쪽에 작업실과 서재 폴더가 있고 하단 Dock에 앱 6개가 있습니다.](docs/images/desktop.png)

## 빠른 시작

Apple Silicon Mac에서 빌드와 Docker 연동을 확인했습니다. 소스에서 앱을 실행하려면 다음 도구가 필요합니다.

- Xcode Command Line Tools 또는 Xcode
- Node.js와 npm (Node.js 22.12 이상 권장)
- Rust 안정 버전과 Cargo
- `/Applications/Docker.app`에 설치한 Docker Desktop

Mac 터미널에서 실행합니다.

```sh
git clone https://github.com/Arete-Club/Aos.git
cd Aos
npm ci
npm run tauri dev
```

처음 워크스페이스를 열 때 Aos는 로컬 Docker 엔진을 확인합니다. 엔진이 응답하지 않으면 Docker Desktop 시작을 요청하고 최대 90초간 기다립니다. 고정된 Python 3.13 slim 이미지가 로컬에 없으면 Docker가 내려받으므로 이때는 인터넷 연결이 필요합니다.

> `npm run dev`는 브라우저에서 화면만 미리 봅니다. 워크스페이스의 파일과 터미널을 사용하려면 `npm run tauri dev`로 Mac 앱을 실행하세요.

## 파일 창과 터미널 함께 써 보기

1. 바탕화면에서 **작업실**을 더블클릭합니다.
2. 파일 창의 **새 폴더** 버튼으로 `notes`를 만듭니다.
3. Dock에서 **터미널**을 열고 아래 명령을 실행합니다.

   ```sh
   cd /workspace/notes && printf '안녕하세요, Aos!\n' >> hello.txt
   pwd
   ```

4. 파일 창에서 `notes`를 열고 **새로고침**을 누릅니다. `hello.txt`를 더블클릭하면 `안녕하세요, Aos!`가 보입니다.
5. **서재**를 열어 작업실에서 만든 파일이 보이지 않는지 확인합니다. 상단 메뉴에서 **작업실**로 돌아와 같은 터미널에 `pwd`를 입력하면 `/workspace/notes`가 출력됩니다.

## 현재 지원하는 기능

| 기능 | 동작 |
| --- | --- |
| 데스크톱 | 창 이동, 크기 조절, 포커스 전환, 최소화, 최대화, 닫기, Dock에서 복원 |
| 워크스페이스 | 작업실과 서재 전환, 컨테이너 시작·재연결, 공간별 창 배치 복원 |
| 파일 | 폴더 탐색, 파일·폴더 생성, 새로고침, UTF-8 텍스트 앞 64 KiB 미리보기 |
| 터미널 | 공간별 대화형 `/bin/sh`, 붙여넣기, 창 크기 반영, `Ctrl+C`로 명령 중단 |
| 시스템 설정 | 배경화면 변경과 저장 |

브라우저, 편집기, AI 어시스턴트는 독립 창으로 열립니다. 웹 탐색, 문서 편집·저장, AI 대화는 아직 지원하지 않습니다. `Control + Option + A`로 어시스턴트 창을 열 수 있습니다.

## 저장과 복원

| 동작 | 유지되는 상태 |
| --- | --- |
| 터미널 최소화 또는 워크스페이스 전환 | 실행 중인 셸, 현재 디렉터리, 터미널 화면 |
| 터미널 창 닫기 또는 Aos 종료 | 파일은 유지됩니다. 다음 터미널은 `/workspace`에서 새 셸로 시작합니다. |
| Aos 재실행 | 배경화면, 마지막 활성 공간, 공간별 창의 위치·크기·겹침 순서 |
| 컨테이너 중지 또는 삭제 | 기존 볼륨이 유효하면 같은 파일로 컨테이너를 다시 시작하거나 생성합니다. |

**작업 파일은 Docker 전용 볼륨에 저장됩니다.** Mac의 기존 폴더를 마운트하지 않습니다. Aos는 `~/Library/Application Support/club.arete.aos/`에 창 배치와 각 볼륨을 식별하는 정보를 보관합니다. Docker 볼륨을 삭제하면 이 정보만으로 파일을 복구할 수 없습니다.

워크스페이스의 셸은 비루트 사용자로 실행되며 외부 네트워크가 차단됩니다. 셸에서 인터넷을 통해 패키지를 내려받을 수 없습니다.

## 빌드와 테스트

개발 중인 Aos를 종료한 뒤 프로젝트 루트에서 Mac용 앱을 빌드하고 실행합니다.

```sh
npm run tauri build
open src-tauri/target/release/bundle/macos/Aos.app
```

개발 서버와 UI 테스트는 모두 `127.0.0.1:1420`을 사용합니다. UI 테스트를 실행하기 전에 개발 서버를 종료하세요.

| 명령 | 검증 대상 |
| --- | --- |
| `npm test` | 창 상태와 배치 저장 순서 |
| `npm run test:ui` | Google Chrome에서 Playwright로 창 조작, 파일 탐색, 터미널 포커스 검증. Tauri 응답은 모의합니다. |
| `npm run lint` | TypeScript와 React 코드 |
| `cargo test --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol` | Rust 저장소, 워크스페이스 소유권, 경로 검증 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Rust 정적 분석 |

실제 Docker 통합 테스트는 별도로 실행합니다. 테스트마다 임시 컨테이너와 볼륨을 만들고, 종료 시 소유권을 확인한 테스트 자원만 정리합니다.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol docker_ -- --ignored
```

## 코드와 설계

React와 TypeScript가 하나의 Tauri 창 안에서 가상 창을 관리합니다. Rust는 워크스페이스와 창의 소속을 검증하고 Docker 실행, 파일 접근, 터미널 세션과 배치 저장을 담당합니다.

| 설계 문서 | 주요 코드 |
| --- | --- |
| [가상 창의 수명 주기](docs/SDD/sdd-phase1-window-lifecycle.v1.md) | [데스크톱](src/DesktopView.tsx) · [창 상태](src/desktop.ts) · [배치 저장](src-tauri/src/layout.rs) |
| [Docker 실행 환경](docs/SDD/sdd-phase2-workspace-runtime.v1.md) | [워크스페이스 전환](src/useRuntime.ts) · [컨테이너와 볼륨](src-tauri/src/docker.rs) |
| [파일 관리자](docs/SDD/sdd-phase3-workspace-files.v1.md) | [파일 창](src/Files.tsx) · [파일 요청 처리](src-tauri/src/files.rs) |
| [대화형 터미널](docs/SDD/sdd-phase4-workspace-terminal.v1.md) | [터미널 화면](src/TerminalView.tsx) · [셸 세션 관리](src-tauri/src/terminal.rs) |

전체 제품 목표는 [MVP 기획서](docs/PRD.md), 구현과 검증 이력은 [진행 기록](PROGRESS.md)에서 확인할 수 있습니다.
