# The PDF export: its dialog, the question when the file exists, the progress, the bar that
# says where the file went or why there is none.

## The dialog
viewer-pdf-dialog = PDF로 내보내기
viewer-pdf-file-name = 파일 이름
viewer-pdf-location = 위치
viewer-pdf-location-value = { $folder }
viewer-pdf-location-choose = 폴더 선택
viewer-pdf-hidden = 숨긴 슬라이드 포함 (슬라이드 { $count }개)
viewer-pdf-hint = 슬라이드 { $count }장을 한 쪽에 한 장씩 내보냅니다. 글자는 PDF에서 선택하고 찾을 수 있습니다.
viewer-pdf-cancel = 취소
viewer-pdf-variant = 보는 문서 변형으로 내보냅니다({ $names }).
viewer-pdf-installed = 슬라이드 { $slides }{ JOSA($slides, "은") } 이 컴퓨터에 설치된 글꼴({ $name }) 기준으로 배치했습니다. 다른 컴퓨터에서 열면 배치가 다를 수 있습니다.
viewer-pdf-run = 내보내기

## The question when the file exists
viewer-pdf-exists-title = 같은 이름의 파일이 있습니다
viewer-pdf-exists = 「{ $file }」 파일이 { $folder } 폴더에 이미 있습니다. 바꾸시겠습니까?
    .hint = 바꾸면 이전 파일은 되돌릴 수 없습니다. 이전 파일을 두려면 취소하고 파일 이름을 바꿉니다.
viewer-pdf-replace = 바꾸기

## The status line while it runs
viewer-pdf-progress = PDF로 내보내는 중 · { $done }/{ $total }

## The bar after it ended
viewer-pdf-done = 「{ $file }」 파일을 { $folder } 폴더에 저장했습니다.
viewer-pdf-done-partly = 「{ $file }」 파일을 { $folder } 폴더에 저장했습니다. { $reason }
viewer-pdf-page = { $number }쪽
viewer-pdf-left-out-text = { $pages }의 일부 글자는 윤곽선으로만 그려 PDF에서 선택하거나 찾을 수 없습니다.
viewer-pdf-left-out-svg = { $pages }의 SVG 그림은 일부를 그리지 못했습니다.
viewer-pdf-left-out-both = { $text_pages }의 일부 글자는 윤곽선으로만 그려 PDF에서 선택하거나 찾을 수 없습니다. { $svg_pages }의 SVG 그림은 일부를 그리지 못했습니다.
viewer-pdf-failure = PDF를 만들지 못했습니다. { $reason }
viewer-pdf-reveal = Finder에서 보기
viewer-pdf-open = 열기
viewer-pdf-retry = 다시 시도
viewer-pdf-close = 닫기
viewer-pdf-open-failed = 「{ $file }」 파일을 열 수 없습니다.

## Why an export failed
viewer-pdf-cause-no-slides = 내보낼 슬라이드가 없습니다.
viewer-pdf-cause-not-built = 프레젠테이션을 아직 빌드하지 못했습니다.
viewer-pdf-cause-fonts = 프레젠테이션의 글꼴을 읽을 수 없습니다.
viewer-pdf-cause-slide = 슬라이드 { $number }의 내용을 그리지 못했습니다.
viewer-pdf-cause-picture = 슬라이드 { $number }의 그림을 읽을 수 없습니다.
viewer-pdf-cause-effect = 슬라이드 { $number }의 효과를 그리지 못했습니다.
viewer-pdf-cause-link = 슬라이드 { $number }의 링크를 문서에 넣을 수 없습니다.
viewer-pdf-cause-face = 슬라이드 { $number }의 글꼴을 읽을 수 없습니다.
viewer-pdf-cause-document = PDF 문서를 구성하지 못했습니다.
viewer-pdf-cause-write-denied = 이 폴더에 쓸 권한이 없습니다.
viewer-pdf-cause-folder-missing = 폴더를 찾을 수 없습니다.
viewer-pdf-cause-disk-full = 저장 공간이 부족합니다.
viewer-pdf-cause-write-failed = 파일을 쓰지 못했습니다.
viewer-pdf-cause-appeared = 내보내는 동안 같은 이름의 파일이 생겼습니다.
viewer-pdf-cause-unstarted = 내보내기를 시작하지 못했습니다.
viewer-pdf-cause-interrupted = 내보내기가 중단되었습니다.

## The web page: the PDF goes to the browser's downloads
viewer-pdf-downloaded = 「{ $file }」 파일을 내려받았습니다.
viewer-pdf-download-failed = PDF를 내려받지 못했습니다.
