# The font sets a presentation needs and the app has not downloaded: the bar that asks before a set
# is downloaded, the card in the place of a slide that waits, the question before a show or an
# export, and the rows of the settings.

# A font set's name takes its particle from its id (`$set`: sans-kr, serif-jp, base, ...): 명조 sets
# take the vowel form, every other set the consonant form.

## The bar that asks before a set is downloaded
viewer-fonts-download-message = 이 프레젠테이션의 슬라이드 { $pages }{ JOSA($pages, "를") } 그리려면 { $name }({ $size } MB){ $set ->
    [serif-kr] 를
    [serif-jp] 를
    [serif-sc] 를
    [serif-tc] 를
   *[other] 을
} 받아야 합니다. { $place }에서 받습니다.

## The question before a show or an export starts with sets still missing
viewer-fonts-confirm-message = 슬라이드 { $pages }{ JOSA($pages, "를") } 그리려면 { $name }({ $size } MB){ $set ->
    [serif-kr] 가
    [serif-jp] 가
    [serif-sc] 가
    [serif-tc] 가
   *[other] 이
} 필요합니다. { $place }에서 받습니다.
viewer-fonts-confirm-hint = 받지 않고 시작하면 { $count ->
    [1] 한 슬라이드에는
    [2] 두 슬라이드에는
   *[other] 슬라이드 { $count }장에는
} 슬라이드 대신 글꼴이 없다는 안내를 보입니다.

## The card in the place of a slide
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

## The rows of the settings
viewer-settings-fetch-all = 모두 받기
    .description = 앱에 없는 글꼴을 모두 받습니다. 인터넷에 연결되지 않는 곳에서 발표하기 전에 받아 둡니다.
viewer-settings-installed-fonts = 컴퓨터에 설치된 글꼴 사용
    .description = 포함한 글꼴과 프레젠테이션의 fonts 폴더 다음에, 앱 글꼴보다 먼저 이 컴퓨터에 설치된 글꼴을 씁니다. 다른 컴퓨터에서는 같은 프레젠테이션의 배치가 다르게 보일 수 있습니다.

## Why a font the presentation supplies was not read
viewer-fonts-unread-missing = 프레젠테이션에 글꼴 파일이 없습니다.
viewer-fonts-unread-not-enabled = 글꼴 포함을 끄고 저장한 프레젠테이션이라 쓰지 않습니다.

## 앱 글꼴을 읽지 못했을 때
viewer-fonts-installed-only = 앱 글꼴을 읽지 못해 이 컴퓨터에 설치된 글꼴로 슬라이드를 그립니다.
