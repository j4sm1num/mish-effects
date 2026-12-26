# SPDX-License-Identifier: GPL-3.0-only
# Settings, themes, shortcuts, the command palette, the first run, updates.

palette-hint = 명령 입력
palette-nothing = 일치하는 명령이 없습니다

settings-title = 설정
settings-language = 언어
settings-language-system = 시스템 ({ $name })
settings-theme = 테마
settings-scale = 인터페이스 배율
settings-scale-room = 이 창에는 최대 { $most } %까지 들어갑니다. 더 크게 하려면 창을 키우세요.
settings-scale-waits = { $n } %를 선택했지만 이 창에는 { $most } %까지만 들어갑니다. 창이 커지면 함께 커집니다.
settings-page-general = 일반
settings-page-look = 모양
settings-page-size = 크기 및 글꼴
settings-page-projects = 프로젝트
settings-page-cache = 캐시
settings-text-size = 텍스트 크기
settings-text-size-hint = 글자만 바뀝니다. 단추와 행까지 모두 키우려면 배율을 바꾸세요.
settings-font = 인터페이스 글꼴
settings-number-font = 숫자 및 타임코드 글꼴
settings-font-own = 기본 제공: { $name }
settings-font-missing = “{ $name }” 글꼴이 이 컴퓨터에 없어 { $own }을(를) 대신 사용합니다.
settings-sample = 예시
settings-sample-text = 다람쥐 헌 쳇바퀴에 타고파
settings-size-reset = 원래 크기와 글꼴로 되돌리기
settings-surround = 이미지 주변
settings-surround-theme = 테마에 맞춤
settings-surround-black = 검정
settings-surround-grey = 중간 회색
settings-surround-white = 흰색
settings-surround-hint = 뷰어에서만 보입니다. 완성된 영상에는 들어가지 않습니다.
settings-movement = 움직임 및 스크롤
settings-motion = 메뉴와 창을 서서히 표시
settings-scroll-bars = 스크롤 막대 항상 표시
settings-tips = 포인터 아래 도움말
settings-tips-at-once = 바로
settings-tips-soon = 0.5초 후
settings-tips-late = 1.5초 후
settings-start = 시작할 때
settings-reopen = 마지막 프로젝트 열기
status-scale = 인터페이스 배율 { $n } %
settings-keyboard = 키보드
settings-edit-shortcuts = 단축키 편집…
settings-versions = 프로젝트의 이전 버전
settings-versions-every = { $n ->
        [0] 저장할 때만
        [1] 1분마다
       *[other] { $n }분마다
    }
settings-versions-hint = 프로그램 폴더에 보관됩니다. 프로젝트 파일은 저장할 때만 바뀝니다.
settings-updates = 업데이트 확인
settings-cache = 완성된 프레임 캐시

cache-video = 비디오 메모리
cache-memory = 메모리
cache-disk = 디스크
cache-off = 끔
cache-taken = { $size } 사용됨
cache-disk-busy = 다른 창에서 사용 중
cache-disk-failed = 쓸 수 없음: { $why }
cache-hint = 한 번 그린 프레임은 바로 재생됩니다. 디스크에 있는 프레임은 다시 시작해도 남아 있습니다. 타임라인 위쪽에 표시됩니다.

theme-graphite = 그래파이트
theme-black = 검정
theme-light = 밝게
theme-festive = 기념일
theme-loud = 펑크
theme-new-year = 새해
theme-lunar-new-year = 음력설
theme-valentine = 밸런타인데이
theme-mimosa = 3월 8일
theme-halloween = 핼러윈
theme-serbia = 세르비아, 2월 15일
theme-pakistan = 파키스탄, 8월 14일
theme-india = 인도, 8월 15일
theme-ukraine = 우크라이나, 8월 24일
theme-proud = 프라이드와 페미니즘
theme-pride = 프라이드
theme-lesbian = 레즈비언
theme-gay = 게이
theme-bisexual = 양성애
theme-transgender = 트랜스젠더
theme-pansexual = 범성애
theme-nonbinary = 논바이너리
theme-asexual = 무성애
theme-feminism = 페미니즘
theme-zine = 팬진
theme-safety-pin = 옷핀
theme-acid = 애시드

shortcuts-title = 키보드 단축키
shortcuts-reset-all = 모두 초기화
shortcuts-physical-note = 단축키는 키의 위치를 따르므로 어떤 자판 배열에서도 똑같이 작동합니다.
shortcuts-search = 이름 또는 키로 검색
shortcuts-conflict = 다음에서도 사용: { $actions }
shortcuts-remove = 이 단축키 제거
shortcuts-press = 키를 누르세요… Esc로 취소
shortcuts-add = 단축키 추가
shortcuts-reset = 기본값 복원

welcome-title = MISH Effects에 오신 것을 환영합니다
welcome-subtitle = 시작하기 전에 세 가지를 묻습니다.
welcome-later = 모두 나중에 설정에서 바꿀 수 있습니다.
welcome-start = 시작
welcome-choose = 업데이트를 확인할 시점을 선택하세요

update-found = 버전 { $version }을(를) 사용할 수 있습니다
update-at-start = 프로그램을 시작할 때
update-manual = 내가 요청할 때만
update-privacy = 버전 목록을 GitHub에 요청합니다. 사용자나 프로젝트에 관한 정보는 보내지 않습니다.
update-check-now = 지금 확인
update-have = 현재 버전은 { $version }입니다
update-checking = 업데이트 확인 중…
update-newest = 최신 버전입니다
update-failed = 업데이트를 확인할 수 없습니다
update-no-connection = GitHub에 연결할 수 없습니다.
update-too-many = GitHub에서 기다리라고 합니다. 한 시간 뒤에 다시 시도하세요.
update-bad-answer = GitHub에서 예기치 않은 응답을 보냈습니다.
update-again = 다시 시도
update-open-page = 다운로드 페이지 열기
update-no-notes = 설명 없음
