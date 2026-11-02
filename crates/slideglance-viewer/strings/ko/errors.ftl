# Why something failed, one sentence for each kind of failure. A message that reports a
# failure holds one of these as its $reason; the apps never show an error's own text.

## The presentation's source
viewer-reason-source = 원문에 문제가 { $count }개 있습니다.
viewer-reason-script = 프레젠테이션의 스크립트를 실행하지 못했습니다.
viewer-reason-structure = 프레젠테이션의 슬라이드, 슬라이드 레이아웃, 마스터가 서로 맞지 않습니다.
viewer-reason-layout = 슬라이드의 배치를 계산하지 못했습니다.

## A PPTX file
viewer-reason-encrypted = 파일이 암호로 보호되어 있습니다.
viewer-reason-wrong-password = 암호가 올바르지 않습니다.
viewer-reason-integrity = 파일이 무단으로 변경되거나 손상되었을 수 있습니다.
viewer-reason-encryption-unsupported = 뷰어가 지원하지 않는 방식으로 암호화된 파일입니다.
viewer-reason-encryption-damaged = 암호화된 파일이 손상되었습니다.
viewer-reason-old-format = 너무 오래된 형식의 프레젠테이션 파일이라 뷰어에서 열 수 없습니다. 최신 프레젠테이션 앱에서 열어 새 형식으로 저장하세요.
viewer-reason-needs-repair = 파일을 열려면 먼저 복구해야 합니다.
viewer-reason-not-package = PPTX 파일이 아니거나 손상되었습니다.
viewer-reason-read-failed = 파일을 읽지 못했습니다.
viewer-reason-no-presentation = 파일에 프레젠테이션이 없습니다.
viewer-reason-too-large = 파일이 뷰어가 열 수 있는 크기({ $size } MB)를 넘습니다.
viewer-reason-too-much-content = 파일의 내용이 뷰어가 읽는 한도({ $size } MB)보다 많습니다.
viewer-reason-too-much-structure = 파일의 슬라이드 구성 데이터가 뷰어가 읽는 한도({ $size } MB)보다 많습니다.
viewer-reason-part-too-large = 프레젠테이션의 그림이나 다른 파일이 뷰어가 한 번에 불러오는 한도({ $size } MB)보다 큽니다.
viewer-reason-too-many-parts = 파일이 뷰어가 읽는 한도보다 많은 부분으로 이루어져 있습니다.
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
viewer-reason-slide = 이 슬라이드의 그림을 읽을 수 없습니다. 그림을 고치면 다시 그립니다.
viewer-reason-slide-waiting = 글꼴이 없어 그리지 않았습니다.
viewer-reason-slide-unsupported = 이 슬라이드에는 뷰어가 아직 그리지 못하는 내용이 있습니다.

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

## Anything else
viewer-reason-unknown = 예기치 않은 문제가 발생했습니다.
viewer-reason-merge-parts = 편집을 프레젠테이션 파일에 쓰지 못했습니다. 파일의 파트나 관계가 바뀐 내용과 맞지 않습니다.
viewer-reason-merge-strict = 파일이 Strict Open XML 형식이어서 편집을 그 자리에 쓸 수 없습니다. 일반 프레젠테이션 형식으로 저장한 뒤 여세요.
