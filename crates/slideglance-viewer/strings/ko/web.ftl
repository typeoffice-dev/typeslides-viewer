# The web page around the viewer.

# The page bar's 「열기」 and the menu it opens: the browser picks a folder or a file, not both.
viewer-web-open = 프레젠테이션 열기…
viewer-web-open-folder = 폴더 열기…
viewer-web-open-file = 파일 열기…
viewer-web-no-deck-title = 열린 프레젠테이션이 없습니다
    .hint = 프레젠테이션 폴더나 PPTX 파일을 고르거나 이 페이지에 끌어 놓으면 이 브라우저 안에서만 읽습니다. 파일은 어디에도 올리지 않습니다.
# What the empty page says on a browser that picks no folders (iPadOS).
viewer-web-file-only-hint = PPTX 파일을 고르거나 이 페이지에 끌어 놓으면 이 브라우저 안에서만 읽습니다. 파일은 어디에도 올리지 않습니다.
# What the empty page says on a phone, which takes no drop from another app.
viewer-web-phone-hint = PPTX 파일을 고르면 이 브라우저 안에서만 읽습니다. 파일은 어디에도 올리지 않습니다.
viewer-web-fonts-progress = 앱 글꼴을 { $place }에서 받는 중 · { $number }/{ $count }
viewer-web-fonts-failed-message = 앱 글꼴을 { $place }에서 받지 못했습니다. { $reason }
viewer-web-fonts-failed-title = 글꼴이 없어 프레젠테이션을 그릴 수 없습니다
    .hint = 네트워크를 확인한 뒤 다시 시도합니다.
viewer-web-retry = 다시 시도
viewer-web-slow-origin = 이 주소에서는 브라우저가 뷰어를 느리게 실행해 프레젠테이션을 여는 데 몇 분이 걸릴 수 있습니다. HTTPS 주소로 여세요.

## The page while it loads the viewer, before the viewer runs (index.html; scripts/build-web.sh
## writes these into the page for every language).
viewer-web-loading-download = 뷰어를 내려받는 중
viewer-web-loading-prepare = 뷰어를 준비하는 중
viewer-web-loading-start = 곧 시작합니다.
viewer-web-loading-amount = { $received }/{ $total } MB · { $percent }%
viewer-web-loading-received = { $received } MB 내려받음
viewer-web-loading-bar = 뷰어 내려받기 진행
viewer-web-startup-failed-title = 이 브라우저에서 SlideGlance Viewer를 시작하지 못했습니다
    .hint = iPadOS 16.4 이상의 Safari나 최신 Chrome · Edge · Firefox에서 엽니다.
viewer-web-startup-failed-reason = 이유
