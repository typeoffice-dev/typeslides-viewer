# Opening a presentation: the window title, the open dialog, what cannot be opened and the
# recent list's states (viewer.md 「열기」, 「상태의 소유와 한도」).

viewer-window-title-open = { $name } · 읽기 전용
# The title bar's state after the presentation's name, in the secondary colour.
viewer-title-read-only = · 읽기 전용

## The open dialog
viewer-open-dialog-title = 열기
viewer-open-dialog-filter = 프레젠테이션

## What cannot be opened
viewer-open-not-a-presentation-folder = 「{ $name }」 폴더는 SlideGlance 프레젠테이션이 아니어서 열 수 없습니다.
viewer-open-pptx = 이 PPTX 파일을 열 수 없습니다. { $reason }
viewer-open-not-a-presentation = 「{ $name }」 파일은 프레젠테이션 폴더나 PPTX 파일이 아니어서 열 수 없습니다.
viewer-open-not-found = 「{ $name }」 프레젠테이션을 찾을 수 없습니다.
viewer-open-not-found-listed = 「{ $name }」 프레젠테이션을 찾을 수 없어 최근 목록에서 뺐습니다. 옮기거나 삭제했을 수 있습니다.
viewer-open-folder-unreadable = 「{ $name }」 폴더를 읽을 수 없습니다.
viewer-open-other-folder = 다른 폴더 열기…
viewer-open-other-file = 다른 파일 열기…

## A PPTX file protected with a password: the 「열기 암호」 dialog, a wrong password and a file
## whose integrity check fails after the right password.
viewer-password-title = 열기 암호
viewer-password-prompt = 이 프레젠테이션을 열려면 암호를 입력하세요.
viewer-password-file-name = 파일 이름
viewer-password-field = 암호
viewer-password-open = 열기
viewer-password-cancel = 취소
viewer-password-wrong = 암호가 올바르지 않아 「{ $name }」 파일을 열 수 없습니다.
viewer-password-retry = 암호 다시 입력…
viewer-unverified-title = 신뢰할 수 없는 파일
viewer-unverified-question = 이 파일이 무단으로 변경되거나 손상되었을 수 있으며 내용을 신뢰할 수 없습니다. 이 파일을 여시겠습니까?
viewer-unverified-no = 아니요
viewer-unverified-yes = 예

## A damaged PPTX file: the question before it is repaired, and what is told once it was.
viewer-repair-title = 프레젠테이션 복구
viewer-repair-question = 「{ $name }」의 내용에 문제가 있어 복구를 시도할 수 있습니다. 이 프레젠테이션의 출처를 신뢰할 수 있으면 「복구」를 누르세요.
viewer-repair-cancel = 취소
viewer-repair-do = 복구
viewer-repair-done = 「{ $name }」 파일을 복구해 열었습니다.

## The recent list's file
viewer-recent-unread = 최근 목록을 읽을 수 없어 빈 목록으로 표시합니다. 프레젠테이션을 열면 목록을 다시 만듭니다.
viewer-recent-newer = 최근 목록을 새 버전의 앱이 저장해 읽을 수 없습니다. 목록은 그대로 둡니다.
viewer-recent-unsaved = 최근 목록을 저장하지 못했습니다. 방금 연 프레젠테이션은 다음에 시작할 때 목록에 없습니다.

# Opening a presentation chosen: the slide area while its files are read (viewer.md 「여는 중」).
viewer-opening-title = 프레젠테이션을 여는 중입니다
viewer-opening-file = 「{ $name }」 파일을 읽는 중입니다. 다 읽으면 슬라이드를 만들어 한꺼번에 표시합니다.
viewer-opening-folder = 「{ $name }」 폴더를 읽는 중입니다. 다 읽으면 슬라이드를 만들어 한꺼번에 표시합니다.

# Its first build, once read: the slide area by the build step (viewer.md 「빌드하는 중」).
viewer-making-title = 프레젠테이션을 만드는 중입니다
viewer-making-running = 원문을 실행하는 중입니다. 다 만들면 슬라이드를 한꺼번에 표시합니다.
viewer-making-slides = 슬라이드를 만드는 중입니다 · { $number }/{ $count }. 다 만들면 슬라이드를 한꺼번에 표시합니다.
viewer-making-laying-out = 슬라이드를 배치하는 중입니다. 다 만들면 슬라이드를 한꺼번에 표시합니다.
