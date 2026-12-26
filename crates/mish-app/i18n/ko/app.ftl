# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = 제목 없음

menu-file = 파일
menu-edit = 편집
menu-tools = 도구
menu-comp = 컴포지션
menu-layer = 레이어
menu-switches = 스위치
menu-layer-time = 시간
menu-anim = 애니메이션
menu-view = 보기
menu-time = 시간
menu-window = 창
menu-workspace = 작업 영역
menu-help = 도움말

a11y-stopwatch = { $name } 애니메이션
a11y-expression = { $name } 표현식
a11y-expression-value = { $name }, 표현식 값: { $value }
a11y-rename = { $name }의 새 이름
a11y-layer-control = { $what }: { $name }
a11y-marker = 프레임 { $frame }의 마커
a11y-expand = { $name }의 속성 표시
a11y-keyframe = { $name } 키프레임, 프레임 { $frame }
a11y-handle-in = { $name }의 들어오는 핸들, 프레임 { $frame }
a11y-handle-out = { $name }의 나가는 핸들, 프레임 { $frame }
a11y-resize = { $name } 크기 조정({ $where })
a11y-resize-box = { $name }의 텍스트 상자({ $where })
a11y-write-text = 뷰어의 텍스트
a11y-rotate = { $name } 회전({ $where })
a11y-path-key = { $name }의 패스 키프레임, 프레임 { $frame }
a11y-tangent-in = { $name }의 들어오는 접선, 프레임 { $frame }
a11y-tangent-out = { $name }의 나가는 접선, 프레임 { $frame }
a11y-vertex = { $name }의 꼭짓점 { $n }
a11y-vertex-in = { $name }의 꼭짓점 { $n }의 들어오는 접선
a11y-vertex-soft = { $name }의 꼭짓점 { $n }의 부드러움
a11y-vertex-out = { $name }의 꼭짓점 { $n }의 나가는 접선

tip-unsaved = 저장하지 않은 변경 사항

status-recovered = 저널에서 저장하지 않은 변경 사항 { $n }개를 복구했습니다{ $skipped ->
        [0] {""}
       *[other] {" "}({ $skipped }개는 적용할 수 없음)
    }
status-undone = 실행 취소됨: { $what }
status-redone = 다시 실행됨: { $what }
status-saved = { $path } 저장됨
status-save-failed = 저장할 수 없음: { $why }
status-saving = { $path } 저장 중…
status-save-in-use = 저장되지 않음: { $path }이(가) 다른 창에 열려 있습니다
status-journal-failed = 충돌 저널을 사용할 수 없음: { $why }
status-software-gpu = 소프트웨어 렌더링, GPU를 찾을 수 없음 · { $adapter }
status-no-gpu = GPU 렌더러 없음
status-no-sound = 소리 없이 재생 중: { $why }
status-no-media = 푸티지를 표시할 수 없음: 미디어 도우미가 없습니다
status-version = v{ $version }  pre-alpha
status-opening = { $path } 여는 중…
status-new-shape-layer = 새 모양 레이어: 그림 옆의 도구로 그리거나 타임라인에서 모양을 추가하세요
status-open-failed = { $path }을(를) 열 수 없음: { $why }
status-nothing-to-paste = 이 키프레임은 맞지 않습니다: 같은 속성이 있고 잠기지 않은 레이어를 선택하세요
status-all-locked = 변경된 것이 없음: 선택한 레이어가 잠겨 있습니다
status-nothing-to-split = 현재 프레임에 걸친 레이어를 선택한 다음 분할하세요
status-baking = 키프레임 계산 중…
status-bake-changed = 그사이 프로젝트가 변경되어 키프레임을 만들지 않았습니다: 다시 시도하세요
status-bake-failed = 키프레임을 만들지 못함: { $why }
status-looking = 가져올 파일을 찾는 중…
status-nothing-to-import = 가져올 항목이 없음: 비디오, 이미지, 오디오 파일이 없습니다
status-items-deleted = 항목 { $n }개를 삭제했습니다. 실행 취소하면 되돌아옵니다
status-importing = 파일 { $n }개 읽는 중…
status-imported = 파일 { $n }개를 가져왔습니다
status-import-failed = 파일 { $n }개를 가져올 수 없음: { $why }

drop-hint = 놓으면 가져오거나 프로젝트를 엽니다

button-close = 닫기
button-cancel = 취소
button-ok = 확인
button-save = 저장
button-replace = 바꾸기

size-kb = { $n } KB

ago-now = 방금
ago-minutes = { $n }분 전
ago-hours = { $n }시간 전
ago-days = { $n }일 전

dialog-open-title = 프로젝트 열기
dialog-save-title = 프로젝트 저장
dialog-import-title = 파일 가져오기
dialog-import-folder-title = 폴더 가져오기
dialog-export-title = 컴포지션 내보내기
dialog-filter-project = MISH 프로젝트
dialog-filter-media = 비디오, 이미지 및 오디오 파일
dialog-filter-all = 모든 파일

unit-seconds = {" "}초

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = 정사각형
size-vertical = 세로 9:16
size-4-5 = 세로형 4:5
size-custom = 사용자 지정

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = 파일 선택
dialog-find-title = 누락된 파일을 찾을 위치
dialog-table-title = LUT 선택
dialog-filter-table = LUT 파일
dialog-collect-title = 프로젝트 폴더를 둘 위치

status-replaced = 파일을 바꿨습니다
status-finding = 누락된 파일을 찾는 중…
status-found = 누락된 파일 { $all }개 중 { $n }개를 찾았습니다
status-collecting = 파일 복사 중: { $percent } %
status-collected = 파일 { $n }개 복사됨, { $size }: { $path }
status-collect-missing = 파일 { $n }개를 찾을 수 없습니다
status-collect-stopped = 복사를 중지하고 새 폴더를 제거했습니다
status-collect-failed = 프로젝트를 모으지 못함: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = 파일이나 폴더를 찾을 수 없습니다
why-denied = 접근 권한이 없습니다
why-disk-full = 디스크에 남은 공간이 없습니다
why-read-only = 디스크가 읽기 전용입니다
why-damaged = MISH 프로젝트가 아니거나 파일이 손상되었습니다 ({ $detail })
why-newer = 더 새로운 버전의 MISH Effects에서 저장되었습니다
why-too-large = 파일이 너무 큽니다
why-no-device = 소리 출력 장치가 없습니다
why-device-rate = 소리 장치의 { $rate } Hz는 지원되지 않습니다
why-helper-missing = 미디어를 읽는 프로그램 구성 요소가 없습니다. 프로그램을 다시 설치하세요
why-helper-other = 미디어를 읽는 프로그램 구성 요소의 버전이 다릅니다. 프로그램을 다시 설치하세요
why-helper-stopped = 미디어 읽기가 예기치 않게 중단되었습니다
why-file-crashes = 이 파일에서 디코더가 비정상 종료되어 건너뜁니다
why-too-slow = 읽는 데 { $secs }초 넘게 걸렸습니다
why-unsupported = 지원되지 않는 형식이거나 파일이 손상되었습니다
why-picture-too-large = { $w } × { $h }은(는) 그래픽 카드가 그릴 수 있는 크기를 넘습니다
why-too-deep = 컴포지션이 너무 깊게 중첩되어 있습니다
why-too-many-layers = 프레임에 레이어가 너무 많습니다
status-no-letters = 모양으로 만들 글자가 없습니다
text-shapes-name = { $name } 윤곽선
