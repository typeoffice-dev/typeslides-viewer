# The animation display: the order tags on the slide and the animation pane (viewer.md 「보기」
# 애니메이션 표시).

viewer-animations-pane-name = 애니메이션
viewer-animations-play-all = 모두 재생
viewer-animations-play-from = 재생 시작
viewer-animations-stop = 재생 중지
viewer-animations-left-out = 이 효과는 그리지 못해 빼고 그립니다.
viewer-animations-row-left-out = { $name } · 그리지 못해 빼고 그립니다.
viewer-animations-close = 애니메이션 창 닫기
# The name of a shape that carries none: its number in the slide.
viewer-animations-shape = 도형 { $number }
viewer-animations-empty = 이 슬라이드에는 애니메이션이 없습니다.
# The name of an order tag: the click step its effect belongs to and the shape's name.
viewer-animations-tag = 애니메이션 { $number }단계 · { $name }
viewer-animations-tag-auto = 애니메이션 자동 시작 · { $name }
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
