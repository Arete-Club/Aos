# SDD 3 · Docker 워크스페이스 파일 관리자

```yaml
artifact:
  type: sdd
  version: 1
  task: workspace-files
  status: implemented
based_on:
  roadmap: 미작성
  reference:
    - docs/PRD.md
    - docs/SDD/sdd-phase1-window-lifecycle.v1.md
    - docs/SDD/sdd-phase2-workspace-runtime.v1.md
decisions_carried_in:
  - 워크스페이스를 열면 파일 관리자가 루트를 표시
  - Rust가 파일 접근 권한을 검사
```

## 목적과 범위

**파일 창에서 활성 워크스페이스의 실제 디렉터리를 탐색하고, 같은 볼륨을 사용하는 터미널과 파일을 주고받는다.**

PRD A04·A08·A09의 파일 탐색 및 W07의 파일 접근 검사를 다룬다. 목록, 하위 폴더 이동, 상위 경로 이동, 새로고침, 빈 파일·폴더 생성과 텍스트 미리보기를 제공한다. 문서 편집·저장과 파일 삭제는 이번 범위 밖이다.

## 파일 창과 접근 계약

`src/Files.tsx`가 파일 창에 경로와 목록을 표시한다. 폴더 더블클릭이나 Enter로 이동한다. 루트에서는 상위 이동을 비활성화한다. 새로고침과 창 재활성화 시 디스크에서 다시 읽는다. 빈 디렉터리, 로딩, 권한 오류와 연결 끊김은 서로 다른 상태로 표시한다.

```ts
type FileScope = { workspaceId: WorkspaceId; bindingId: string; windowId: string };
type Entry = { name: string; kind: 'directory' | 'file' | 'link' | 'other'; size: number };
type FileRequest = { scope: FileScope; action: 'list' | 'file' | 'directory' | 'preview'; path: string[] };
type FileResult = Entry[] | null | { text: string; truncated: boolean };
```

Rust의 `workspace_files` 명령은 Phase 2의 연결과 파일 창 소속을 검사한 후 컨테이너 안에서 고정된 파일 작업만 요청한다. 경로는 루트부터의 이름 배열로 표현한다. 루트는 빈 배열이다. 생성 시 마지막 요소가 새 이름이다. 각 이름은 별도 데이터로 전송하고 공백·한글·따옴표·줄바꿈을 보존한다. 텍스트는 UTF-8 일반 파일의 앞 64 KiB까지만 일반 텍스트로 표시한다. 바이너리와 특수 파일은 미리보기 대상에서 제외한다.

## 기술적 비변경 조건

| # | 조건 | 사유 |
| --- | --- | --- |
| 1 | 빈 이름, 절대 경로, 점·상위 경로, 슬래시와 NUL을 포함한 이름을 거절한다. | 파일 창의 접근을 워크스페이스 루트로 제한한다. |
| 2 | 컨테이너 내부에서 디렉터리 핸들을 기준으로 한 단계씩 열고 심볼릭 링크를 따라가지 않는다. | 터미널에서 경로를 교체하는 도중에도 루트 밖 파일이 열리는 것을 막는다. |
| 3 | 새 파일은 배타적으로 생성하고 동명 파일은 오류로 반환한다. | 터미널에서 만든 파일이 덮어써지는 것을 막는다. |
| 4 | 목록과 미리보기의 응답을 요청한 공간·경로·요청 순서와 대조한다. | 늦은 결과가 다른 공간의 파일 창에 나타나는 것을 막는다. |

## 테스트 전략

F01은 실제 볼륨에서 새 폴더·파일 생성, 중복 거절과 한글·공백 이름 탐색을 확인한다. F02는 다른 공간의 연결과 창 ID 조합, 루트 이탈, 심볼릭 링크 및 특수 파일을 거절하고 원본이 보존되는지 검사한다. F03은 빈 목록, 경로 이동과 늦은 응답 처리를 검사한다. F04는 터미널에서 변경한 파일이 새로고침 후 나타나는지 확인한다.

## 완료 판정

- [x] `cargo test --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol docker_files_live -- --ignored`에서 실제 볼륨을 사용한 F01·F02 통과
- [x] `npm run test:ui`에서 F03과 기존 창 조작 시나리오 통과
- [x] `npm run tauri build`로 생성한 앱에서 [Phase 4 통합 시나리오](sdd-phase4-workspace-terminal.v1.md)의 F04 결과 확인
