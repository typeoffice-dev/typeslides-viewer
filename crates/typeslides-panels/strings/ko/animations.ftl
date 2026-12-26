# The animation pane's shared texts (viewer.md 「애니메이션 창」): the rows, the order tags,
# the edit controls and the effect components the add list offers.

viewer-animations-row-left-out = { $name } · 그리지 못해 빼고 그립니다.

# The name of a shape that carries none: its number in the slide.
viewer-animations-shape = 도형 { $number }

# The name of an order tag: the click step its effect belongs to and the shape's name.
viewer-animations-tag = 애니메이션 { $number }단계 · { $name }
viewer-animations-tag-auto = 애니메이션 자동 시작 · { $name }
viewer-animations-tag-trigger = 트리거로 시작하는 애니메이션 · { $name }

# A row of the pane: its place in the order, how it starts, its class and the shape's name.
viewer-animations-row = { $number }번째 효과 · { $code ->
        [click] 클릭할 때
        [with] 이전 효과와 함께
       *[after] 이전 효과 다음에
    } · { $area ->
        [entrance] 나타내기
        [emphasis] 강조
        [exit] 끝내기
        [path] 이동 경로
        [media] 미디어
       *[other] 효과
    } · { $name }

# The heading above the effects a click on a shape starts, with the shape's name.
viewer-animations-triggered = 시작 옵션: { $name }
# The heading above the effects a bookmark of a media starts: the media and the bookmark.
viewer-animations-triggered-bookmark = 시작 옵션: { $name } - { $bookmark }

# The edit controls: the buttons at the header and the folded sections of the selected effect.
viewer-animations-delete = 삭제
viewer-animations-earlier = 앞으로 이동
viewer-animations-later = 뒤로 이동
viewer-animations-add = 애니메이션 추가
viewer-animations-options = 효과 옵션
viewer-animations-timing = 타이밍
viewer-animations-start = 시작
    .description = 효과를 시작하는 시점입니다.
viewer-animations-start-click = 클릭할 때
viewer-animations-start-with = 이전 효과와 함께
viewer-animations-start-after = 이전 효과 다음에
viewer-animations-delay = 지연(초)
    .description = 시작 시점부터 재생할 때까지 기다리는 시간입니다.
viewer-animations-duration = 기간(초)
    .description = 효과를 한 번 재생하는 시간입니다.
viewer-animations-from = 방향
    .description = 효과가 시작되는 쪽입니다.
viewer-animations-side-top = 위에서
viewer-animations-side-right = 오른쪽에서
viewer-animations-side-bottom = 아래에서
viewer-animations-side-left = 왼쪽에서

# The other options of an effect, each with what it does, and the values of a closed list.
viewer-animations-target = 대상
    .description = 효과를 재생하는 도형입니다.
viewer-animations-trigger = 트리거
    .description = 클릭하면 효과를 시작하는 도형, 또는 소리나 비디오에서 그 시각을 재생하면 효과를 시작하는 책갈피입니다.
# What starts the effects selected: their turn in the slide's order, a click on a shape, or a
# media reaching a bookmark, each with the list of the slide's own.
viewer-animations-trigger-starts = 효과 시작
viewer-animations-trigger-own = 마우스 클릭 시
viewer-animations-trigger-click = 클릭할 때
viewer-animations-trigger-play = 재생될 때
viewer-animations-trigger-shape = { $name }
viewer-animations-trigger-bookmark = { $name } - { $bookmark }
viewer-animations-repeat = 반복
    .description = 효과를 재생하는 횟수나 반복을 마치는 시점입니다.
viewer-animations-repeat-none = (없음)
viewer-animations-repeat-times = { $times }
viewer-animations-repeat-next-click = 다음 클릭할 때까지
viewer-animations-repeat-slide-end = 슬라이드가 끝날 때까지
viewer-animations-auto-reverse = 거꾸로 이어 재생
    .description = 한 번 재생할 때마다 이어서 거꾸로 재생합니다.
viewer-animations-rewind = 재생이 끝나면 되감기
    .description = 재생이 끝나면 도형을 효과 전 모습으로 되돌립니다.
viewer-animations-accel = 가속
    .description = 한 번 재생하는 시간에서 점점 빨라지는 구간의 비율입니다.
viewer-animations-decel = 감속
    .description = 한 번 재생하는 시간에서 점점 느려지는 구간의 비율입니다.
viewer-animations-speed = 속도
    .description = 원래 빠르기를 100%로 한 재생 속도입니다.
viewer-animations-build = 재생 단위
    .description = 대상을 한 번에 재생하거나 텍스트를 문단, 단어, 글자로 나누어 재생합니다.
viewer-animations-build-object = 한 개체로
viewer-animations-build-paragraph = 문단별로
viewer-animations-build-word = 단어 단위로
viewer-animations-build-letter = 문자 단위로
viewer-animations-gap = 재생 단위 간격
    .description = 나눈 텍스트가 차례로 시작하는 시간 간격입니다.
viewer-animations-by = 회전 각도
    .description = 도형을 돌리는 각도입니다. 음수를 입력하면 시계 반대 방향으로 돌립니다.
viewer-animations-size = 크기
    .description = 원래 크기를 100%로 한 크기입니다. 시점마다 크기를 정할 수도 있습니다.
viewer-animations-amount = 투명도
    .description = 도형이 투명해지는 정도입니다.
viewer-animations-color = 색
    .description = 효과가 적용하는 색입니다.
viewer-animations-path = 이동 경로
    .description = 도형이 따라 움직이는 경로입니다.
viewer-animations-preset = 경로 종류
    .description = 파일에서 가져온 이동 경로의 종류 번호입니다.
viewer-animations-marks = 경로 편집 정보
    .description = 파일에서 가져온 그대로 보존한 이동 경로 편집 정보입니다.
viewer-animations-kept = 가져온 효과
    .description = 파일에서 가져온 그대로 보존한 효과의 내용입니다.

# The effect components the add list offers, by their names in a deck's source.
viewer-animations-effect-appear = 나타내기
viewer-animations-effect-fade = 밝기 변화
viewer-animations-effect-flyin = 날아오기
viewer-animations-effect-wipe = 닦아내기
viewer-animations-effect-zoom = 확대/축소
viewer-animations-effect-split = 나누기
viewer-animations-effect-floatin = 떠오르기
viewer-animations-effect-fillcolor = 채우기 색
viewer-animations-effect-fontcolor = 글꼴 색
viewer-animations-effect-growshrink = 크게/작게
viewer-animations-effect-linecolor = 선 색
viewer-animations-effect-spin = 회전
viewer-animations-effect-transparency = 투명
viewer-animations-effect-fadeout = 밝기 변화 끝내기
viewer-animations-effect-motionpath = 이동 경로

# The mark on the row of an effect kept as the file wrote it, which no command changes.
viewer-animations-preserved = 보존된 효과
