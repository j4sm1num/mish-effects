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
menu-select-keys = 키프레임 선택

a11y-stopwatch = { $name } 애니메이션
a11y-expression = { $name } 표현식
a11y-expression-value = { $name }, 표현식 값: { $value }
a11y-rename = { $name }의 새 이름
a11y-layer-control = { $what }: { $name }
a11y-marker = 프레임 { $frame }의 마커
a11y-expand = { $name }의 속성 표시
a11y-keyframe = { $name } 키프레임, 프레임 { $frame }
a11y-key-before = { $name }의 이전 키프레임
a11y-key-here = 여기에 { $name } 키프레임
a11y-key-after = { $name }의 다음 키프레임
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
status-version = v{ $version }  alpha
status-opening = { $path } 여는 중…
status-new-shape-layer = 새 모양 레이어: 그림 옆의 도구로 그리거나 타임라인에서 모양을 추가하세요
status-open-failed = { $path }을(를) 열 수 없음: { $why }
status-nothing-to-paste = 이 키프레임은 맞지 않습니다: 같은 속성이 있고 잠기지 않은 레이어를 선택하세요
status-all-locked = 변경된 것이 없음: 선택한 레이어가 잠겨 있습니다
status-nothing-to-split = 현재 프레임에 걸친 레이어를 선택한 다음 분할하세요
status-baking = 키프레임 계산 중…
status-lottie = 애니메이션 쓰는 중…
status-lottie-done = 저장됨: { $name }, { $size } KB
status-lottie-failed = 애니메이션을 쓸 수 없습니다: { $why }
status-bake-changed = 그사이 프로젝트가 변경되어 키프레임을 만들지 않았습니다: 다시 시도하세요
status-bake-failed = 키프레임을 만들지 못함: { $why }
status-looking = 가져올 파일을 찾는 중…
status-nothing-to-import = 가져올 항목이 없음: 비디오, 이미지, 오디오 파일이 없습니다
status-items-deleted = 항목 { $n }개를 삭제했습니다. 실행 취소하면 되돌아옵니다
status-deleted = 삭제됨: { $names }. 실행 취소하면 되돌아옵니다
status-importing = 파일 { $n }개 읽는 중…
status-imported = 파일 { $n }개를 가져왔습니다
status-imported-sounds = 사운드 트랙이 여러 개입니다. 들을 트랙은 ‘{ $where }’에서 고릅니다
status-imported-film = 필드에서 필름을 찾아 풀다운을 제거했습니다. ‘{ $where }’에서 바꿀 수 있습니다
status-imported-layers = 파일에 레이어가 여러 개입니다. 표시할 레이어는 ‘{ $where }’에서 고릅니다
status-imported-multiplied = 색상에 투명도가 미리 곱해진 것 같습니다. ‘{ $where }’에서 바꿀 수 있습니다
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
dialog-filter-picture = 그림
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
status-proxy = 프록시 만드는 중: { $percent } %
status-proxy-more = 대기 중: { $n }
status-proxy-made = 이제 { $name }을(를) 프록시로 표시합니다. 렌더링은 원본 파일로 합니다
status-proxy-lost = 읽을 수 없는 프레임: { $n }
status-proxy-stopped = 프록시 만들기를 중지하고 완성되지 않은 것을 제거했습니다
status-proxy-failed = { $name }의 프록시를 만들 수 없습니다: { $why }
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
why-drawing-large = 드로잉이 { $n }MB보다 큽니다
why-drawing-packed = 압축된 SVG입니다. 먼저 압축을 푸세요
why-drawing-damaged = SVG 파일이 아니거나 손상되었습니다({ $why })
why-drawing-no-size = 드로잉에 크기가 없습니다
why-drawing-wide = 드로잉의 한 변이 { $n }픽셀보다 큽니다
why-drawing-shapes = 드로잉에 모양이 { $n }개보다 많습니다
why-drawing-empty = 모양으로 담을 수 있는 것이 없습니다
why-drawing-pdf = PDF 파일이 아니거나 손상되었습니다({ $why })
why-drawing-locked = 파일이 암호로 잠겨 있습니다
why-drawing-postscript = 파일 안에 PDF가 없습니다. PDF 내용을 포함해 다시 저장하세요
why-drawing-slow = 페이지를 읽는 데 시간이 너무 오래 걸립니다
why-drawing-layers = 파일의 레이어가 { $n }개를 넘습니다
why-drawing-psd = PSD 파일이 아니거나 손상되었습니다({ $why })
why-drawing-lottie = Lottie 애니메이션이 아니거나 손상되었습니다({ $why })
why-picture-too-large = { $w } × { $h }은(는) 그래픽 카드가 그릴 수 있는 크기를 넘습니다
why-too-deep = 컴포지션이 너무 깊게 중첩되어 있습니다
why-too-many-layers = 프레임에 레이어가 너무 많습니다
why-no-comp = 컴포지션이 더 이상 프로젝트에 없습니다
why-kept = { $why }. 렌더링 결과는 { $file }에 있습니다
status-no-letters = 여기에는 글자가 없습니다
text-shapes-name = { $name } 윤곽선
text-masks-name = { $name } 마스크
status-masks-plain = 마스크는 한 가지 색만 가집니다. 글자의 선, 다른 색 또는 텍스트의 마스크는 빠졌습니다

hint-select = 클릭: 레이어 선택. 드래그: 이동. 오른쪽 클릭: 할 수 있는 작업
hint-pen = 클릭: 모서리. 드래그: 매끄러운 점. 첫 점을 클릭하면 패스가 닫힙니다
hint-pick = 클릭: 그곳의 색상 가져오기. Esc: 그대로 두기
hint-pick-objects = 클릭: 오브젝트 추가 또는 제외. Esc: 선택 끝내기
hint-figure = 드래그해서 그립니다. 이미지가 있는 레이어를 선택했다면 마스크가 됩니다
hint-text = 클릭: 텍스트 줄 또는 기존 텍스트 편집. 드래그: 텍스트 상자
hint-ruler = 클릭 또는 드래그: 다른 시간으로 이동. Shift: 키프레임과 마커에 스냅
hint-bar = 드래그: 레이어를 시간에서 이동. 끝을 드래그: 자르기, Alt와 함께: 키프레임과 같이 늘이기. Shift: 키프레임과 마커에 스냅
hint-key = 드래그: 옮기기. Shift: 다른 키프레임에 스냅. Alt: 선택한 것 늘이기. Ctrl 또는 Cmd: 사본 남기기. 오른쪽 클릭: 더 보기
hint-ground = 드래그: 사각형으로 키프레임 선택. Shift: 선택에 추가
hint-property = 클릭: 선택. 두 번 클릭: 이 속성의 키프레임 선택
hint-row = 클릭: 선택. 드래그: 순서 변경. 두 번 클릭: 이름. 오른쪽 클릭: 더 보기
hint-navigator = 드래그: 보이는 부분 이동
hint-number = 옆으로 드래그: 숫자 변경. 클릭: 입력
hint-comp = 클릭: 열기. 오른쪽 클릭: 더 보기
hint-footage = 두 번 클릭: 컴포지션에 추가. 오른쪽 클릭: 더 보기
