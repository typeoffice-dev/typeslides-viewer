# The viewer's window, views, navigation and the messages the apps around it show.

viewer-window-title = SlideGlance Viewer

## Navigation and zoom
viewer-slide-position = 슬라이드 { $number }/{ $count }
viewer-slide-hidden = { $number } (숨김)
viewer-hide-failed = 슬라이드를 숨기거나 표시하지 못했습니다. { $reason }
viewer-signature-dropped = 이 파일은 디지털 서명이 있고, 이 변경으로 서명 대상 파트가 바뀌어 서명을 제거했습니다.
viewer-hide-memory = 이 프레젠테이션은 파일에 저장되지 않으므로 숨긴 슬라이드는 이 창을 닫으면 원래대로 돌아갑니다.
viewer-ink-failed = 잉크를 저장하지 못했습니다. { $reason }
viewer-ink-memory = 이 프레젠테이션은 파일에 저장되지 않으므로 잉크는 이 창을 닫으면 사라집니다.
viewer-ink-full = 이 슬라이드에는 잉크를 더 그릴 수 없습니다.
viewer-zoom-percent = { $percent }%
viewer-zoom-slider = 확대/축소
viewer-find-hit = { $index }/{ $count }
viewer-find-count = { $count }개 찾음
viewer-find-none = 결과 없음

## Slide show, reading and presenter views
viewer-show-notes = 발표자 노트
viewer-show-at-end = 쇼 끝
viewer-show-ended = 슬라이드 쇼를 마쳤습니다. 클릭하면 끝냅니다.
    .touch = 슬라이드 쇼를 마쳤습니다. 화면을 누르면 끝냅니다.

## What the status line says
viewer-deck-problem = 프레젠테이션을 만들지 못했습니다. { $reason }
viewer-deck-faces = 프레젠테이션의 글꼴을 읽지 못했습니다.
viewer-slide-failed = 슬라이드 { $number }{ JOSA($number, "을") } 그리지 못했습니다. { $reason }
viewer-slide-partial = 슬라이드 { $number }에서 효과를 그리지 못한 요소는 빼고 그렸습니다.
viewer-watch-failed = 프레젠테이션 폴더를 지켜볼 수 없습니다. { $reason }
viewer-fonts-unread = 앱 글꼴을 읽지 못했습니다.
viewer-fonts-no-face = 앱 글꼴에 쓸 수 있는 글꼴이 없습니다.
viewer-fonts-installed-only = 앱 글꼴을 읽지 못해 이 컴퓨터에 설치된 글꼴로 슬라이드를 그립니다.

## The apps: opening a presentation and fetching the fonts
viewer-open-failed = 프레젠테이션을 열 수 없습니다.
viewer-fetching-fonts = 앱 글꼴을 { $place }에서 받는 중
viewer-fetching-faces = 프레젠테이션이 요청한 글꼴을 { $place }에서 받는 중({ $count }개)
viewer-fonts-unfetched = 앱 글꼴 일부를 { $place }에서 받지 못했습니다. 받지 못한 파일: { $files }

## Changes made to the open presentation from outside
viewer-refresh-changed = 파일이 수정되었습니다.
viewer-refresh-reload = 새로 고침
viewer-refresh-updated = 파일이 수정되어 최신 내용으로 다시 표시했습니다.
viewer-refresh-failed = 수정된 파일을 열 수 없어 이전 내용을 표시합니다.
viewer-refresh-details = 자세히
viewer-refresh-details-ok = 확인
viewer-locator-invalid = 붙여 넣은 텍스트는 슬라이드나 요소의 위치가 아닙니다.
viewer-locator-not-found = 붙여 넣은 위치에 맞는 슬라이드나 요소가 이 프레젠테이션에 없습니다.
viewer-locator-changed = 위치를 복사한 뒤 슬라이드 { $number }의 내용이 바뀌었습니다.
viewer-draw-more = 더 보기
viewer-draw-touch = 터치로 그리기
viewer-draw-area-pen = 슬라이드 { $number }, 펜, 잉크 획 { $count }개
viewer-draw-area-pencil = 슬라이드 { $number }, 연필, 잉크 획 { $count }개
viewer-draw-area-highlighter = 슬라이드 { $number }, 형광펜, 잉크 획 { $count }개
viewer-draw-area-eraser = 슬라이드 { $number }, 지우개, 잉크 획 { $count }개
viewer-draw-area-part-eraser = 슬라이드 { $number }, 부분 지우개, 잉크 획 { $count }개
viewer-draw-area-select = 슬라이드 { $number }, 잉크 선택, 잉크 획 { $count }개
viewer-draw-area-segment-eraser = 슬라이드 { $number }, 세그먼트 지우개, 잉크 획 { $count }개
