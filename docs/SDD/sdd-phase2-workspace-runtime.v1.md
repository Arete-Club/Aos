# SDD 2 · 워크스페이스별 Docker 실행 환경

```yaml
artifact:
  type: sdd
  version: 1
  task: workspace-runtime
  status: implemented
based_on:
  roadmap: 미작성
  reference:
    - docs/PRD.md
    - docs/SDD/sdd-phase1-window-lifecycle.v1.md
decisions_carried_in:
  - Mac에 설치한 Aos에서 로컬 Docker 사용
  - 폴더를 더블클릭하면 환경을 준비하고 파일 창을 열기
  - Rust가 실행 대상과 권한을 결정
```

## 목적과 범위

**작업실과 서재를 열 때 Rust가 각각의 Docker 환경을 시작하거나 복원하고, 파일 창과 터미널이 쓸 동일한 작업 루트를 준비한다.**

PRD A04·A05·A08을 다룬다. 파일 탐색과 대화형 셸은 이 계약을 사용하는 별도 구현 단위다. AI·브라우저 연동, 워크스페이스 추가와 삭제는 이번 범위 밖이다.

## 승인된 기본값

| 항목 | 동작과 이유 |
| --- | --- |
| 실행 대상 | 로컬 Docker Desktop의 Linux 엔진을 사용한다. 엔진이 응답하지 않으면 사용자가 폴더나 파일·터미널 앱을 여는 시점에 Docker Desktop 시작을 한 번 요청한다. 엔진 응답을 최대 90초 기다리고 실패 원인과 재시도 동작을 보여준다. |
| 파일 보관 | 기존 ID인 `studio`와 `library`에 전용 컨테이너와 이름 있는 Docker 볼륨을 하나씩 연결한다. 각 볼륨을 해당 컨테이너의 `/workspace`에 읽기·쓰기로 마운트한다. Mac의 기존 폴더는 공유하지 않는다. |
| 이미지 | Apple Silicon에서 검증한 공식 Python 3.13 slim 이미지 `python@sha256:168d3a5d10f2152f8e8d77b6843ac82c22a846cfefeef7afdf9aa630404e82a7`를 사용한다. 로컬에 없을 때만 내려받는다. |
| 권한 | 새 볼륨은 초기화 시점에만 작업 사용자 소유로 설정한다. 이후 작업은 비루트 사용자로 실행한다. 컨테이너의 외부 네트워크는 끄고 Docker 소켓, 호스트 디렉터리와 추가 권한을 제공하지 않는다. 이미지 다운로드는 호스트의 Docker가 담당한다. |
| 복원 | 실행 중인 컨테이너에는 다시 연결하고 중지된 컨테이너는 시작한다. 컨테이너만 사라졌으면 검증한 기존 볼륨으로 다시 만든다. 작업 공간을 전환하거나 앱을 닫아도 파일을 보존한다. 실행 중인 셸의 메모리와 프로세스는 컨테이너 재시작 시 복원 대상에서 제외한다. |

## 진입점과 상태 전이

1. `src/DesktopView.tsx`의 폴더 더블클릭과 Enter는 같은 준비 요청을 보낸다. 파일 또는 터미널을 Dock과 Aos 메뉴에서 처음 열 때도 같은 경로를 사용한다. 단순 포커스 변경과 최소화 복원은 기존 연결을 재사용한다.
2. 준비 중에는 대상 이름과 단계(엔진 시작, 이미지 준비, 작업 공간 열기)를 표시한다. 기존 창은 계속 사용할 수 있다. Rust는 워크스페이스별로 진행 중인 시작 작업을 합치고 엔진 시작도 공유한다. 이미지 다운로드와 컨테이너 시작에는 각각 유한한 시간 제한을 둔다.
3. Rust는 대상의 소유 표식, 컨테이너 ID, 볼륨 출처·대상, 사용자와 실행 정책을 확인한 뒤 실제 사용자로 루트 읽기와 쓰기 권한을 검사한다. 동명 외부 리소스나 기존 작업 공간의 볼륨 유실은 충돌로 보고한다. 기존 파일을 지우거나 빈 공간으로 대체하지 않는다.
4. 마지막으로 선택한 대상만 활성화한다. 이전 요청이 늦게 끝나도 화면과 입력 대상은 바뀌지 않는다. 준비 성공 후 기존 `switch` 동작으로 대상 배치를 표시하고 폴더 진입이면 루트를 파일 창에 연다. 메뉴 전환은 기존 배치를 복원한다. 실패 시 기존 활성 공간을 유지하고 재시도할 수 있다.
5. 앱을 다시 열면 저장된 배치를 먼저 표시한다. 이미 열려 있는 파일·터미널 창은 해당 공간의 런타임에 다시 연결한다. Docker가 중단되면 해당 연결을 무효화하고 재시도 시 같은 볼륨을 사용한다.

## Rust와 화면 사이의 계약

```ts
type RuntimeBinding = { workspaceId: WorkspaceId; bindingId: string; root: '/workspace' };
type RuntimeFailure = {
  code: 'unavailable' | 'timeout' | 'image' | 'conflict' | 'permission' | 'disconnected';
  message: string;
};
declare function prepareWorkspace(workspaceId: WorkspaceId): Promise<RuntimeBinding>;
```

바인딩은 Rust가 발급하고 메모리에 보관하는 연결 식별자다. Rust는 호출 창, 등록된 워크스페이스와 연결 세대, 대상 앱과 자원 소속을 확인한다. 화면은 Docker 옵션, 이미지, 호스트 경로, 컨테이너 이름을 지정할 수 없다. 창 배치 저장과 런타임 준비를 분리하고 기존 배치 파일을 그대로 읽는다.

## 기술적 비변경 조건

| # | 조건 | 사유 |
| --- | --- | --- |
| 1 | 로컬 Tauri 기본 창에 필요한 명령만 허용한다. | 웹 미리보기와 다른 출처가 Mac 프로세스를 실행하지 못하게 한다. |
| 2 | Rust가 검증한 로컬 엔진과 리소스만 사용한다. | 원격 컨텍스트나 동명 프로젝트에 작업이 전달되는 것을 막는다. |
| 3 | 타임아웃과 재시도 시 생성된 리소스를 다시 검사한다. | 중복 실행과 파일 유실을 막는다. |
| 4 | 연결 실패 시 Mac 셸과 Mac 파일 시스템으로 대체하지 않는다. | 작업 범위를 Docker 안으로 제한한다. |

## 테스트 전략

R01은 최초 생성, 연속 더블클릭, 실행 중 재연결, 중지 후 시작을 실제 Docker에서 확인한다. R02는 테스트용 컨테이너만 제거한 뒤 기존 볼륨과 파일이 복원되는지 확인한다. R03은 엔진 미응답·이미지 실패·리소스 충돌·재시도·역순 응답을 재현한다. R04는 기존 창 배치와 이전 버전 저장 파일의 호환성을 검증한다. 실제 Docker 테스트는 임시로 발급한 전용 이름과 표식을 사용하고 소유권을 재확인한 테스트 자원만 정리한다.

## 완료 판정

- [x] `cargo test --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol`에서 R03 오류 공유·재시도·소유권 검사와 R04 기존 배치 호환성 및 저장소 테스트 통과
- [x] `npm run test:ui`에서 폴더·Dock 진입과 준비 실패·빠른 전환 시나리오 통과
- [x] `cargo test --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol docker_runtime_live -- --ignored`에서 R01·R02를 실제 엔진으로 실행해 두 시나리오 모두 통과

## 검증 범위

실제 엔진에서 동시 생성, 중지 후 재시작, 컨테이너 재생성, 볼륨 유실 감지, 연결 무효화·재연결을 확인했다. R03의 엔진 시간 초과와 다운로드 실패는 오류 응답을 주입해 검증했다. 테스트 전에 Docker Desktop을 CLI로 시작했으므로 Aos가 종료된 Docker Desktop을 직접 띄우는 경로는 실측하지 않았다.

Docker 동작 근거는 [볼륨 수명](https://docs.docker.com/engine/storage/volumes/), [Desktop 시작](https://docs.docker.com/reference/cli/docker/desktop/start/), [네트워크 격리](https://docs.docker.com/engine/network/drivers/none/) 문서를 따른다.
