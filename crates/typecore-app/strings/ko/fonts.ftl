viewer-fonts-replacement-row = { $name } → { $replacement }

viewer-fonts-not-drawn = 그리지 않음

viewer-fonts-unread-row = { $name } · { $reason }

viewer-fonts-unread-hint = 이 글꼴로 지정한 글자는 앱의 글꼴로 그립니다.

viewer-fonts-unread-compressed = 앱이 풀 수 없는 방식으로 압축된 글꼴입니다.

viewer-fonts-unread-malformed = 글꼴 파일이 손상되었습니다.

viewer-fonts-unread-not-a-font = 글꼴 파일이 아닙니다.

viewer-fonts-unread-bare = 포함 글꼴 형식으로 저장되지 않아 쓰지 않습니다.

viewer-fonts-installed-title = 이 컴퓨터에 설치된 글꼴로 그렸습니다

viewer-fonts-installed-hint = 이 글꼴이 없는 컴퓨터에서는 다른 글꼴로 그려 배치가 다르게 보일 수 있습니다.

viewer-fonts-installed-turn-off = 설정에서 끄기

viewer-fonts-place-address = { $address }

viewer-fonts-place-github = GitHub의 { $repo } 저장소({ $address })

viewer-fonts-place-repo = GitHub의 { $repo } 저장소

viewer-fonts-place-more = { $more ->
        [0] { $first }
       *[other] { $first } 외 { $more }곳
    }

viewer-fonts-place-unknown = 알 수 없는 곳

viewer-fonts-place-mirror = 미러 { $address }

viewer-fonts-place-page = 이 페이지의 서버({ $address })

viewer-fonts-place-page-bare = 이 페이지의 서버

viewer-fonts-download = 받기

viewer-fonts-later = 나중에

viewer-fonts-cancel = 취소

viewer-fonts-retry = 다시 시도

viewer-fonts-downloading-message = { $name }{ $set ->
    [serif-kr] 를
    [serif-jp] 를
    [serif-sc] 를
    [serif-tc] 를
   *[other] 을
} 받는 중 · { NUMBER($received, minimumFractionDigits: 1, maximumFractionDigits: 1) }/{ NUMBER($total, minimumFractionDigits: 1, maximumFractionDigits: 1) } MB · { $place }에서

viewer-fonts-failed-message = { $place }에서 { $name }({ $size } MB){ $set ->
    [serif-kr] 를
    [serif-jp] 를
    [serif-sc] 를
    [serif-tc] 를
   *[other] 을
} 받지 못했습니다. { $reason }

viewer-fonts-confirm-title = 받지 않은 글꼴이 있습니다

viewer-fonts-confirm-addresses = { $addresses }

viewer-fonts-confirm-start = 그대로 시작

viewer-fonts-confirm-download-start = 받고 시작

viewer-fonts-confirm-export = 그대로 내보내기

viewer-fonts-confirm-download-export = 받고 내보내기

viewer-fonts-column-name = 글꼴

viewer-fonts-column-size = 크기

viewer-fonts-column-state = 상태

viewer-fonts-state-included = 앱에 포함

viewer-fonts-state-downloaded = 받음

viewer-fonts-state-not-downloaded = 받지 않음

viewer-fonts-state-downloading = 받는 중

viewer-fonts-delete = 지우기

viewer-fonts-set-row = { $name }({ $family })

viewer-fonts-set-base = 기본 글꼴(라틴, 아랍어, 히브리어, 데바나가리, 태국어, 수식)

viewer-fonts-set-sans-kr = 한국어 고딕

viewer-fonts-set-sans-jp = 일본어 고딕

viewer-fonts-set-sans-sc = 중국어 간체 고딕

viewer-fonts-set-sans-tc = 중국어 번체 고딕

viewer-fonts-set-serif-kr = 한국어 명조

viewer-fonts-set-serif-jp = 일본어 명조

viewer-fonts-set-serif-sc = 중국어 간체 명조

viewer-fonts-set-serif-tc = 중국어 번체 명조
