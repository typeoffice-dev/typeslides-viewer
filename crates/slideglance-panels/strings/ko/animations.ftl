# The animation pane's shared texts (viewer.md 「애니메이션 창」): the rows, the order tags,
# the edit controls and the effect components the add list offers.

viewer-animations-row-left-out = { $name } · 그리지 못해 빼고 그립니다.

# The name of a shape that carries none: its number in the slide.
viewer-animations-shape = 도형 { $number }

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

# The edit controls: the buttons at the header and the folded sections of the selected effect.
viewer-animations-delete = 삭제
viewer-animations-earlier = 앞으로 이동
viewer-animations-later = 뒤로 이동
viewer-animations-add = 애니메이션 추가
viewer-animations-options = 효과 옵션
viewer-animations-timing = 타이밍
viewer-animations-start = 시작
viewer-animations-start-click = 클릭할 때
viewer-animations-start-with = 이전 효과와 함께
viewer-animations-start-after = 이전 효과 다음에
viewer-animations-delay = 지연(초)
viewer-animations-duration = 기간(초)
viewer-animations-from = 방향
viewer-animations-side-top = 위에서
viewer-animations-side-right = 오른쪽에서
viewer-animations-side-bottom = 아래에서
viewer-animations-side-left = 왼쪽에서

# The effect components the add list offers, by their names in a deck's source.
viewer-animations-effect-appear = 나타내기
viewer-animations-effect-fade = 밝기 변화
viewer-animations-effect-flyin = 날아오기
viewer-animations-effect-wipe = 닦아내기
viewer-animations-effect-zoom = 확대/축소
viewer-animations-effect-split = 나누기
viewer-animations-effect-floatin = 떠오르기
viewer-animations-effect-fadeout = 밝기 변화 끝내기

# The mark on the row of an effect kept as the file wrote it, which no command changes.
viewer-animations-preserved = 보존된 효과
