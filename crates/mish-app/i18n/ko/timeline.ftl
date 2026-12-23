# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count = 레이어 { $n }개

timeline-layer-name = 레이어 이름
timeline-type = 유형
timeline-search = 레이어 및 속성 찾기
timeline-split-how = 현재 프레임에 걸친 레이어를 선택하세요
timeline-snap-on = 스냅 켜짐(기본 키를 누르고 있으면 자유롭게 끌기)
timeline-snap-off = 스냅 꺼짐(기본 키를 누르고 있으면 스냅)
timeline-waveform = 파형
timeline-work-area = 작업 구간: 끌어서 미리 보고 렌더링할 범위를 정합니다
timeline-keyframes = 키프레임 { $n }개
timeline-hide-shy = 감춘 레이어를 목록에서 숨기기
timeline-motion-blur = 동작 흐림(켜져 있는 레이어)
timeline-show-switches = 레이어 스위치 표시
timeline-show-modes = 혼합 모드, 매트, 상위 표시
timeline-show-times = 레이어마다 그리는 데 걸리는 시간 표시
profile-ms = { $n } ms
profile-cpu = 준비(디코딩, 텍스트, 패스): { $time }
profile-gpu = 그리기: { $time }
profile-total = 모든 레이어, 캐시 사용 안 함: { $time }
profile-error = 측정되지 않음: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = 애니메이션: 여기에 키프레임을 추가하거나 모두 제거
timeline-graph-on = 그래프 편집기 표시
timeline-graph-off = 레이어 막대 표시

graph-value = 값
graph-speed = 속도
graph-fit = 맞추기
graph-fit-tip = 선택한 키프레임 또는 전체를 보기에 맞춥니다
graph-auto-height = 자동 높이
graph-auto-height-tip = 모든 곡선을 보이게 유지합니다(스크롤하면 값이 이동하고, Alt와 함께 스크롤하면 확대/축소됩니다)
graph-empty = 곡선을 보려면 속성이나 키프레임이 있는 레이어를 선택하세요

null-default-name = 널 { $n }

adjustment-default-name = 조정 레이어 { $n }

solid-default-name = 단색 { $n }
shape-default-name = 모양 레이어 { $n }
shape-numbered = { $name } { $n }
shape-group = 그룹
shape-rectangle = 사각형
shape-ellipse = 타원
shape-polygon = 다각형
shape-star = 별
shape-path = 패스
shape-fill = 칠
shape-stroke = 선
shape-visible = 표시
shape-corners = 형태
shape-paint = 페인트
shape-paint-color = 색상
shape-paint-linear = 선형 그라디언트
shape-paint-radial = 방사형 그라디언트
shape-rule = 겹치는 부분
shape-rule-non-zero = 칠함
shape-rule-even-odd = 하나 걸러 칠함
shape-cap = 끝 모양
shape-cap-butt = 단면
shape-cap-round = 원형
shape-cap-square = 사각형
shape-join = 모퉁이
shape-join-miter = 연귀
shape-join-round = 원형
shape-join-bevel = 경사
shape-width = 폭
shape-width-even = 균일
shape-width-taper = 점점 가늘게
shape-width-wave = 물결
shape-width-both = 점점 가늘게 및 물결
shape-trim = 패스 자르기
shape-trim-order = 패스
shape-trim-each = 각각 따로
shape-trim-row = 하나씩 차례로
shape-repeat = 반복
shape-copies = 복사본 위치
shape-copies-below = 원본 아래
shape-copies-above = 원본 위
shape-merge = 패스 병합
shape-merge-mode = 결과
shape-merge-add = 합치기
shape-merge-subtract = 첫 번째에서 나머지 빼기
shape-merge-intersect = 모두 겹치는 부분
shape-merge-exclude = 겹치지 않는 부분
shape-merge-merge = 있는 그대로 함께
shape-offset = 패스 오프셋
shape-round-corners = 모퉁이 둥글게
shape-zig-zag = 지그재그
shape-new-points = 새 점
shape-new-corner = 모퉁이
shape-new-smooth = 매끄럽게
shape-pucker = 오목과 볼록
shape-twist = 비틀기
shape-wiggle-path = 패스 흔들기
shape-wiggle-transform = 변형 흔들기

mask-name = 마스크
mask-new = 새 마스크
mask-mode = 마스크 모드
mask-inverted = 반전됨
mask-none = 없음
mask-add = 더하기
mask-subtract = 빼기
mask-intersect = 교차
mask-lighten = 밝게
mask-darken = 어둡게
mask-difference = 차이

part-rename = 이름 바꾸기
part-up = 위로
part-down = 아래로
part-top = 맨 위로
part-bottom = 맨 아래로
part-add = 추가
part-closed = 닫힌 패스
part-corner = 모퉁이
part-smooth = 매끄럽게
part-delete-vertices = 꼭짓점 삭제

layer-solid = 단색
layer-footage = 푸티지
layer-comp = 컴포지션
layer-null = 널
layer-shape = 모양
layer-text = 텍스트
layer-camera = 카메라
layer-light = 조명
layer-model = 3D 모델

switch-video = 비디오
switch-sound = 소리
switch-solo = 솔로: 솔로 레이어만 보이고 들립니다
switch-shy = 감추기: 위의 단추로 이런 레이어를 목록에서 숨깁니다
switch-collapse = 축소: 안쪽 레이어가 품질을 유지하며 바깥 레이어와 혼합됩니다
switch-motion-blur = 동작 흐림
switch-adjustment = 조정 레이어: 아래를 덮지 않고 변화시킵니다
switch-guide = 안내선 레이어: 여기서는 보이지만 내보내기에는 포함되지 않습니다
switch-lock = 잠금

stretch-title = 시간 늘이기
stretch-factor = 늘이기 비율
stretch-length = 길이 { $n }초
stretch-hold = 제자리에 유지할 지점
stretch-hold-start = 레이어의 시작
stretch-hold-now = 현재 프레임
stretch-hold-end = 레이어의 끝
stretch-ok = 늘이기

precompose-default-name = 사전 구성 { $n }
precompose-title = 사전 구성
precompose-what = 새 컴포지션에 넣을 내용
precompose-layers = 레이어와 모든 설정
precompose-layers-hint = 키프레임, 모드, 매트가 함께 이동합니다. 새 컴포지션의 크기와 길이는 이 컴포지션과 같습니다.
precompose-source = 소스만
precompose-source-hint = 한 레이어용: 키프레임과 설정은 여기에 남습니다. 새 컴포지션의 크기와 길이는 소스와 같습니다.
precompose-open = 새 컴포지션 열기
precompose-ok = 사전 구성

marker-comment = 주석
marker-length = 길이
marker-delete = 마커 삭제

column-none = 없음
column-blend = 혼합 모드
column-matte = 트랙 매트
column-parent = 상위
column-source = 소스 바꾸기

source-none = 선택할 푸티지나 컴포지션이 없습니다

column-label = 레이블

blend-preserve = 아래쪽 투명도 유지
blend-preserve-tip = 아래 레이어가 불투명한 곳에만 레이어가 보입니다

matte-alpha = 알파
matte-luma = 루마
matte-inverted = 반전됨
matte-alpha-inverted = 알파, 반전됨
matte-luma-inverted = 루마, 반전됨

label-none = 레이블 없음
label-red = 빨강
label-orange = 주황
label-yellow = 노랑
label-green = 녹색
label-teal = 청록
label-blue = 파랑
label-purple = 보라
label-pink = 분홍
label-select = 이 레이블의 레이어 선택

blend-normal = 표준
blend-dissolve = 디졸브
blend-dancing-dissolve = 다이내믹 디졸브
blend-darken = 어둡게 하기
blend-multiply = 곱하기
blend-color-burn = 색상 번
blend-classic-color-burn = 클래식 색상 번
blend-linear-burn = 선형 번
blend-darker-color = 더 어두운 색상
blend-add = 더하기
blend-lighten = 밝게 하기
blend-screen = 스크린
blend-color-dodge = 색상 닷지
blend-classic-color-dodge = 클래식 색상 닷지
blend-linear-dodge = 선형 닷지
blend-lighter-color = 더 밝은 색상
blend-overlay = 오버레이
blend-soft-light = 소프트 라이트
blend-hard-light = 하드 라이트
blend-linear-light = 선형 라이트
blend-vivid-light = 선명한 라이트
blend-pin-light = 핀 라이트
blend-hard-mix = 하드 혼합
blend-difference = 차이
blend-classic-difference = 클래식 차이
blend-exclusion = 제외
blend-subtract = 빼기
blend-divide = 나누기
blend-hue = 색조
blend-saturation = 채도
blend-color = 색상
blend-luminosity = 광도
blend-stencil-alpha = 스텐실 알파
blend-stencil-luma = 스텐실 루마
blend-silhouette-alpha = 실루엣 알파
blend-silhouette-luma = 실루엣 루마
blend-alpha-add = 알파 추가
blend-luminescent-premul = 광도 미리 곱하기
