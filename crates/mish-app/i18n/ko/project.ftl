# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = { $name }의 변경 사항을 저장할까요?
unsaved-body = 저장하지 않으면 변경 사항이 사라집니다.
unsaved-save = 저장
unsaved-discard = 저장 안 함

copy-name = { $name } (복사본)

in-use-title = { $name }이(가) 다른 창에 열려 있습니다
in-use-body = 두 창이 서로의 작업을 덮어쓰게 됩니다. 마지막으로 저장한 상태의 복사본을 열 수 있으며, 프로젝트 자체는 그대로 유지됩니다.
in-use-copy = 복사본 열기

unsaved-found-title = 저장한 적이 없는 프로젝트
unsaved-found-body = 이 프로젝트를 저장하기 전에 프로그램이 종료되었습니다. 작업한 내용은 모두 여기에 있습니다.
unsaved-found-open = 열기
unsaved-found-delete = 삭제
unsaved-found-sure = 영구 삭제할까요?
unsaved-found-later = 나중에

versions-title = 이전 버전
versions-body = 버전은 복사본으로 열리고 프로젝트는 그대로 유지됩니다. 복사본은 원하는 곳에 저장하세요.
versions-none = 아직 없습니다. 저장할 때마다, 그리고 작업하는 동안 하나씩 보관됩니다.
versions-open = 복사본 열기

comp-title-new = 새 컴포지션
comp-title-edit = 컴포지션 설정
comp-name = 이름
comp-size = 크기
comp-width = 너비
comp-height = 높이
comp-rate = 프레임 속도
comp-duration = 지속 시간
comp-frames = { $n }프레임
comp-background = 배경
comp-start = 첫 프레임
comp-start-hint = 시:분:초:프레임
comp-blur = 동작 흐림
comp-blur-on = 동작 흐림이 켜진 레이어를 흐리게 합니다
comp-blur-angle = 셔터 각도
comp-blur-phase = 셔터 단계
comp-blur-samples = 최소 샘플 수

project-settings-title = 프로젝트 설정
project-depth = 색상 심도
project-depth-8 = 8비트
project-depth-16 = 16비트
project-depth-32 = 32비트
project-depth-8-note = 빠르고 대부분의 작업에 충분합니다.
project-depth-8-managed = 선형광에는 너무 거칩니다. 어두운 그라디언트에 계단이 보입니다. 16비트가 더 좋습니다.
project-depth-16-note = 그라디언트와 광선이 매끄럽습니다. 메모리를 두 배로 씁니다.
project-depth-32-note = 흰색보다 밝은 부분을 유지합니다. 메모리를 네 배로 씁니다.
project-colour = 색상 관리
project-colour-manage = 색상 관리 사용 (ACES 2.0)
project-colour-space = 작업 색상 공간
project-colour-on-note = 각 파일은 자체 색상 공간에서 이 공간으로, 마지막에는 화면의 색상 공간으로 변환됩니다. 켜거나 끄면 레이어의 색상도 변환됩니다.
project-colour-off-note = 색상을 파일에 있는 그대로 표시합니다.
project-mixing = 혼합
project-mixing-linear = 선형광으로 색상 혼합
project-mixing-note = 투명도, 광선, 흐림이 빛처럼 섞입니다. 이 설정 없이 만든 컴포지션은 다르게 보입니다.
project-mixing-managed = 색상 관리를 사용하면 항상 이렇게 됩니다.
comp-default-name = 컴포지션 { $n }

project-open-comp = 열기
project-add-to-comp = 컴포지션에 추가
project-comp-from-footage = 푸티지로 새 컴포지션 만들기
project-rename = 이름 바꾸기
project-add = 프로젝트에 추가
project-search = 검색
project-search-clear = 검색 지우기
project-nothing-found = 찾은 항목 없음
project-folder-name = 새 폴더
drawing-shape = 모양
drawing-clip = 클립
drawing-picture = 그림
drawing-pattern = 패턴
drawing-parts = 부분
drawing-not-footage = 이 파일은 레이어가 있는 컴포지션이 되므로 푸티지를 대신할 수 없습니다. 가져오기를 사용하세요
drawing-missed-title = 모두 옮겨지지는 않았습니다
drawing-missed-body = 여기의 레이어는 파일에 있는 것을 모두 담을 수 없습니다. 나머지는 컴포지션에 있습니다.
drawing-missed-times = { $n }번.
drawing-missed-at = 처음 위치: ‘{ $name }’.
drawing-left-text = 텍스트가 윤곽선으로 들어왔습니다. 텍스트 레이어로는 배치가 달라졌을 것입니다
drawing-left-font = 이 컴퓨터에 없는 글꼴이 있어 해당 텍스트가 다른 글꼴의 윤곽선으로 들어왔습니다
drawing-left-picture = 파일 안에 없거나 읽을 수 없는 그림은 빠졌습니다
drawing-left-pattern = 부분이 너무 많은 패턴으로 칠한 것은 빠졌습니다
drawing-left-mask = 마스크를 유지할 수 없어 마스크가 가리던 부분이 보입니다
drawing-left-filter = 여기의 효과로 재현할 수 없는 필터는 빠졌습니다
drawing-left-light = 파일에서는 빛처럼 섞이는 색이 여기서는 일반적인 방식으로 섞여 조금 다릅니다
drawing-left-group-opacity = 투명한 그룹이 여러 레이어가 되었고, 각 레이어가 따로 투명합니다
drawing-left-group-blend = 혼합 모드가 있는 그룹이 여러 레이어가 되었고, 각 레이어가 따로 혼합됩니다
drawing-left-isolation = 그룹 안에서만 혼합되던 것이 이제 그룹 아래에 있는 것과도 혼합됩니다
drawing-left-focal-point = 빛이 가운데에서 벗어난 방사형 그라디언트가 이제 가운데에서 시작합니다
drawing-left-spread = 반복되는 그라디언트가 이제 마지막 색으로 이어집니다
drawing-left-stretched-line = 선 위의 타원형 그라디언트가 이제 원형입니다
drawing-left-dashes = 길이가 여러 가지인 대시는 첫 대시와 첫 간격만 반복됩니다
drawing-left-clip = 클립을 유지할 수 없어서 클립이 잘라내던 부분이 보입니다
drawing-left-pages = 첫 페이지만 가져왔습니다
drawing-left-shading = 여기 모양에는 없는 종류의 그라디언트는 그림으로 들어왔습니다
drawing-left-knockout = 그룹 안에서 아래에 있는 것을 도려내던 것이 이제 그 위에 놓입니다
drawing-left-adjustment = 아래 레이어의 색을 바꾸는 레이어는 빠졌습니다
drawing-left-style = 그림자와 획 같은 레이어 스타일은 빠졌습니다
drawing-left-range = 어둡거나 밝은 부분 위에서만 보이던 것이 이제 어디서나 보입니다
drawing-left-through = 안의 레이어가 아래에 있는 것과 혼합되던 그룹이 이제 통째로 혼합됩니다
drawing-left-inside = 레이어의 칠이 옅게 되어 있는데, 그 혼합 모드에서는 여기서 다르게 보입니다
drawing-left-lettering = 텍스트가 그림으로 들어왔습니다. 텍스트 레이어라면 다르게 배치되었을 것입니다
drawing-left-typeface = 글꼴이 이 컴퓨터에 없어 그 텍스트가 그림으로 들어왔습니다
drawing-left-painted = 색이 둘 이상인 모양이나 칠이 그림으로 들어왔습니다
drawing-left-unpainted = 파일에 픽셀이 없는 칠은 빠졌습니다
project-sequences-title = 번호가 매겨진 그림
project-sequences-body = { $n ->
        [1] 이 그림들은 한 비디오의 프레임처럼 보입니다.
       *[other] 이 그림들은 비디오 { $n }개의 프레임처럼 보입니다.
    }
project-sequences-more = 외 { $n }개
project-sequences-join = { $n ->
       *[other] 시퀀스로 가져오기
    }
project-sequences-separate = 개별 그림으로
project-delete-title = 항목 { $n }개를 삭제할까요?
project-delete-body = 삭제할 항목을 표시하는 레이어 { $n }개도 함께 삭제됩니다. 실행 취소하면 모두 되돌아옵니다.
project-delete-all = 모두 삭제

project-missing = 누락된 파일 { $n }개
project-missing-find = 찾기…
project-fonts-missing = 누락된 글꼴 { $n }개
project-fonts-show = 표시
project-file-missing = 누락됨
project-proxy = 프록시
project-proxy-off = 원본 사용

footage-title = 푸티지 설정
footage-many = 파일 { $n }개
footage-many-hint = 여기서 바꾼 것만 모두에 적용됩니다
footage-rate-file = 파일에서 ({ $rate })
footage-rate-set = 지정
footage-loops = 재생 횟수
footage-sounds = 사운드 트랙
footage-sound-track = 트랙 { $n }
footage-sound-mono = 모노
footage-sound-stereo = 스테레오
footage-sound-channels = { $n }채널
footage-sound-unreadable = 읽을 수 없음
footage-sounds-heard = 들리는 사운드 트랙: { $all }개 중 { $n }개
footage-layer = 파일의 레이어
footage-layer-usual = 기본 그림
footage-alpha = 투명도
footage-alpha-straight = 스트레이트
footage-alpha-premultiplied = 미리 곱하기
footage-alpha-ignore = 무시
footage-fields = 비월 주사 비디오
footage-fields-off = 아니요
footage-fields-upper = 위쪽 필드 먼저
footage-fields-lower = 아래쪽 필드 먼저
footage-film = 비디오 속 필름(풀다운)
footage-film-off = 그대로 두기
footage-film-from = 제거, 프레임 { $n }부터 시작
footage-pixels = 픽셀 모양
footage-pixels-square = 정사각형
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC 와이드
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL 와이드
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = 애너모픽
footage-colour = 색상 공간
footage-colour-project = 프로젝트와 같게
footage-proxy = 프록시
footage-proxy-none = 작업용 가벼운 복사본입니다. 선택하지 않음
footage-proxy-choose = 선택…
footage-proxy-remove = 제거
