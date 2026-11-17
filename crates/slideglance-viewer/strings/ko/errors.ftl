# Why something failed, one sentence for each kind of failure. A message that reports a
# failure holds one of these as its $reason; the apps never show an error's own text.

## A PPTX file
viewer-reason-asset = 프레젠테이션의 그림이나 다른 파일을 불러오지 못했습니다.

## A presentation folder
viewer-reason-folder-unreadable = 폴더가 있는지, 읽을 수 있는지 확인하세요.
viewer-reason-folder-watch = 이후의 변경은 표시하지 않습니다.
viewer-reason-locked = 다른 프로그램이 프레젠테이션을 쓰는 중입니다.

## Hiding a slide
viewer-reason-hide-unbuilt = 프레젠테이션의 원문에 문제가 있어 슬라이드를 찾을 수 없습니다.
viewer-reason-hide-shared = 슬라이드 { $number }{ JOSA($number, "은") } 다른 슬라이드와 같은 코드로 만들어 따로 바꿀 수 없습니다.
viewer-reason-hide-written = 슬라이드 { $number }의 숨김 여부는 코드가 계산하므로 여기서 바꿀 수 없습니다.
viewer-reason-hide-package = PPTX 파일에 쓰지 못했습니다.

## Keeping or changing ink
viewer-reason-ink-written = 슬라이드 { $number }의 잉크가 원문에 쓰인 곳을 찾을 수 없어 바꿀 수 없습니다.
viewer-reason-ink-package = PPTX 파일에 잉크를 쓰지 못했습니다.
viewer-reason-unverified = 이 파일은 열 때 무결성 확인에 실패했으므로 변경을 새 봉인으로 써 넣지 않습니다.
viewer-reason-no-random = 브라우저가 난수를 주지 않아 파일을 암호로 다시 보호하지 못했습니다.
viewer-reason-ink-authored = 슬라이드 { $number }{ JOSA($number, "은") } PPTX에서 가져오지 않고 직접 작성한 슬라이드라 잉크를 저장할 수 없습니다.

## A slide

## Fonts
viewer-reason-deck-font = 프레젠테이션의 글꼴을 읽을 수 없습니다.
viewer-reason-download = 글꼴 파일을 받지 못했습니다. 네트워크 연결을 확인하세요.
viewer-reason-download-missing = 서버에서 글꼴 파일을 찾을 수 없습니다.
viewer-reason-download-corrupt = 받은 글꼴 파일이 손상되었습니다.

## The PDF
viewer-reason-pdf-no-slides = 내보낼 슬라이드가 없습니다.
viewer-reason-pdf-slide = 슬라이드 { $number }{ JOSA($number, "을") } 그리지 못했습니다. { $reason }
viewer-reason-pdf-page = { $number }쪽에 PDF에 담을 수 없는 그림이나 링크가 있습니다.
viewer-reason-write = 파일을 쓰지 못했습니다. 폴더가 있는지, 쓸 수 있는지 확인하세요.
viewer-reason-write-denied = 이 폴더에는 쓸 수 없습니다. 다른 폴더를 고르세요.
