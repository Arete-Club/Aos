# SDD 4 · Docker 워크스페이스 터미널

```yaml
artifact:
  type: sdd
  version: 1
  task: workspace-terminal
  status: implemented
based_on:
  roadmap: 미작성
  reference:
    - docs/PRD.md
    - docs/SDD/sdd-phase1-window-lifecycle.v1.md
    - docs/SDD/sdd-phase2-workspace-runtime.v1.md
    - docs/SDD/sdd-phase3-workspace-files.v1.md
decisions_carried_in:
  - 터미널은 Dock에서 여는 독립 창
  - 현재 워크스페이스의 Docker 안에서 명령 실행
```

## 목적과 범위

**터미널 창이 해당 워크스페이스의 컨테이너에서 시작한 대화형 셸에 연결되어 사용자가 파일 창에서 보는 파일을 직접 다루게 한다.**

PRD A02·A05·A08·A09의 터미널 동작을 다룬다. 워크스페이스마다 기존 터미널 창 하나에 셸 하나를 연결한다. AI 명령 실행과 다중 터미널 탭은 이번 범위 밖이다.

## 입출력과 세션 수명

1. 사용자가 Dock 또는 메뉴에서 터미널을 열면 Rust가 Phase 2 연결을 확인한 뒤 해당 컨테이너의 `/workspace`에서 비루트 사용자로 `/bin/sh`를 시작한다. Docker의 대화형 입출력과 가상 터미널(PTY)을 연결한다. [Docker exec 문서](https://docs.docker.com/reference/cli/docker/container/exec/)
2. 화면은 터미널 에뮬레이터로 키 입력·붙여넣기·출력·크기 변경을 처리한다. Rust가 세션별 바이트 스트림을 전달한다. 창 안에서 선택된 터미널만 키 입력을 받고, Ctrl+C는 실행 중인 컨테이너 명령에 전달된다.
3. `src/DesktopView.tsx`는 최소화하거나 다른 공간으로 전환할 때 터미널을 숨기고 셸과 출력 버퍼를 유지한다. 복원하면 같은 세션에서 현재 디렉터리와 화면을 이어 간다. xterm의 스크롤 이력은 2,000줄로 제한한다.
4. 터미널 창을 닫거나 앱을 종료하면 해당 셸과 연결 프로세스를 정리한다. 컨테이너가 멈추거나 셸이 종료되면 종료 상태와 다시 연결 동작을 표시한다. 앱을 다시 열거나 컨테이너가 재시작된 경우 동일 볼륨에서 새 셸을 연다. 이전 입력은 재전송하지 않는다.

## 입출력 인터페이스

컨테이너 안에서 Python 표준 라이브러리로 PTY와 셸을 연결한다. Rust는 Docker의 표준 입출력을 관리한다. 화면에서 직전 출력 처리를 마치면 `read_terminal`로 다음 블록을 요청한다. 블록은 최대 16 KiB이고 빈 응답은 종료를 뜻한다. 이 방식으로 렌더링이 느릴 때 메모리에 대기 출력이 계속 쌓이는 것을 방지한다.

```ts
type TerminalScope = { workspaceId: WorkspaceId; bindingId: string; windowId: string };
type TerminalSize = { cols: number; rows: number };
declare function attachTerminal(scope: TerminalScope, size: TerminalSize): Promise<string>;
declare function readTerminal(scope: TerminalScope, sessionId: string): Promise<ArrayBuffer>;
declare function writeTerminal(scope: TerminalScope, sessionId: string, data: number[]): Promise<void>;
declare function resizeTerminal(scope: TerminalScope, sessionId: string, size: TerminalSize): Promise<void>;
declare function closeTerminal(scope: TerminalScope, sessionId: string): Promise<void>;
```

## 기술적 비변경 조건

| # | 조건 | 사유 |
| --- | --- | --- |
| 1 | Rust가 실행할 Docker 대상과 셸을 결정하고 입력을 해당 PTY에만 전달한다. | 입력이 Mac에서 실행되는 것을 막는다. |
| 2 | 입력·출력·크기 변경·종료에 연결과 세션 소속을 대조한다. | 전환 직후 다른 공간의 셸을 조작하거나 출력을 노출하는 것을 막는다. |
| 3 | 셸 종료와 볼륨 수명을 분리한다. | 터미널을 닫은 뒤에도 파일 관리자에서 데이터를 사용할 수 있어야 한다. |
| 4 | 터미널 출력은 에뮬레이터 데이터로만 처리한다. | 셸 출력이 앱 명령이나 HTML로 실행되는 것을 막는다. |

## 테스트 전략

| ID | 통과 조건 |
| --- | --- |
| T01 | 실제 컨테이너에서 최초 `pwd`가 `/workspace`다. `cd` 후 다음 입력에 위치가 유지되며 크기 변경과 Ctrl+C가 동작한다. |
| T02 | 최소화·작업실→서재→작업실 전환 후 기존 셸이 유지된다. 서재의 세션으로 작업실의 입출력이나 종료를 요청하면 거절된다. |
| T03 | 창 닫기·셸 종료·컨테이너 중단 후 연결 프로세스가 정리된다. 다시 열면 새 셸에서 기존 파일을 볼 수 있다. |
| T04 / F04 | 실제 앱의 파일 창에서 새 폴더를 만든다. 터미널에서 그 안에 한글 텍스트 파일을 작성한다. 파일 창에서 새로고침하면 내용이 일치한다. 서재에서는 이 파일이 보이지 않고 작업실 컨테이너 중지 후 다시 열면 내용이 보존된다. |

## 완료 판정

- [x] `cargo test --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol docker_terminal_live -- --ignored`에서 T01·T02·T03을 실제 Docker로 실행해 통과
- [x] `npm run test:ui`에서 포커스·최소화·전환 후 입력 대상 검증 통과
- [x] `npm run lint`와 `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` 각각 통과
- [x] `npm run tauri build`로 만든 Mac 앱에서 T04 / F04를 실행한 결과 기록

## Mac 앱에서 확인한 결과

사용자 데이터와 분리한 테스트 앱에서 작업실 파일 창으로 `shared-check`를 만들었다. 터미널에서 그 안에 작성한 `proof.txt`를 파일 창으로 열어 “한글 연동 확인”을 읽었다. 서재의 루트는 비어 있었다. 최소화와 공간 전환 후 셸의 `pwd`는 `/workspace/shared-check`였다. 작업실 컨테이너를 중지하고 폴더를 다시 열자 동일한 파일 내용이 보였다.

앱 재실행 후 새 셸의 `pwd`를 파일로 써서 파일 창에서 `/workspace`를 확인했다. 터미널이 활성화된 상태에서 ⌘Q로 종료한 뒤 `docker top`에 컨테이너의 초기 프로세스와 대기용 sleep만 남았다.
