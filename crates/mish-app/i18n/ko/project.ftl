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
comp-blur-samples = 샘플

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
footage-alpha = 투명도
footage-alpha-straight = 스트레이트
footage-alpha-premultiplied = 미리 곱하기
footage-alpha-ignore = 무시
footage-fields = 비월 주사 비디오
footage-fields-off = 아니요
footage-fields-upper = 위쪽 필드 먼저
footage-fields-lower = 아래쪽 필드 먼저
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
