# Fonts: the lists behind the status bar, the downloads of font sets, and the names of the sets.

# A font set's name takes its particle from its id (`$set`: sans-kr, serif-jp, base, ...): 명조 sets
# take the vowel form, every other set the consonant form.

## A list of slides, in the popovers and the confirmations
viewer-fonts-slides = 슬라이드 { $slides }

## Fonts neither the presentation nor the app holds
viewer-fonts-substituted-title = 프레젠테이션과 앱에 없는 글꼴
viewer-fonts-substituted-hint = 작성자가 글꼴 파일을 프레젠테이션의 fonts 폴더에 넣으면 다시 그립니다. 줄 바꿈과 글자 너비가 원래 글꼴과 다를 수 있습니다.

## Fonts the presentation holds that were not read, and why
viewer-fonts-unread-title = 프레젠테이션에 있지만 읽지 못한 글꼴
viewer-fonts-unread-missing = 프레젠테이션에 글꼴 파일이 없습니다.
viewer-fonts-unread-not-enabled = 글꼴 포함을 끄고 저장한 프레젠테이션이라 쓰지 않습니다.

## Fonts installed on this computer

## Where a font set is downloaded from: a domain only, never the path or the file

## Font sets the presentation needs and the app has not downloaded
viewer-fonts-download-message = 이 프레젠테이션의 슬라이드 { $slides }{ JOSA($slides, "를") } 그리려면 { $name }({ $size } MB){ $set ->
    [serif-kr] 를
    [serif-jp] 를
    [serif-sc] 를
    [serif-tc] 를
   *[other] 을
} 받아야 합니다. { $place }에서 받습니다.

## Before a show or a PDF starts with sets still missing
viewer-fonts-confirm-message = 슬라이드 { $slides }{ JOSA($slides, "를") } 그리려면 { $name }({ $size } MB){ $set ->
    [serif-kr] 가
    [serif-jp] 가
    [serif-sc] 가
    [serif-tc] 가
   *[other] 이
} 필요합니다. { $place }에서 받습니다.

## The list of font sets in Settings
viewer-fonts-installed-row = { $name } · { $slides }
viewer-fonts-missing-title = 글꼴이 없어 슬라이드 { $number }{ JOSA($number, "을") } 그리지 않았습니다
    .hint = { $place }에서 { $name }({ $size } MB){ $set ->
    [serif-kr] 를
    [serif-jp] 를
    [serif-sc] 를
    [serif-tc] 를
   *[other] 을
} 받으면 그립니다.
viewer-fonts-downloading-title = 글꼴을 받는 중입니다
    .hint = 받으면 슬라이드 { $number }{ JOSA($number, "을") } 그립니다.
viewer-fonts-confirm-hint = 받지 않고 시작하면 { $count ->
    [1] 한 슬라이드에는
    [2] 두 슬라이드에는
   *[other] 슬라이드 { $count }장에는
} 슬라이드 대신 글꼴이 없다는 안내를 보입니다.
