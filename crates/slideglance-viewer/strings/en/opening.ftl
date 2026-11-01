# Opening a presentation: the window title, the open dialog, what cannot be opened and the
# recent list's states (viewer.md 「열기」, 「상태의 소유와 한도」).

viewer-window-title-open = { $name } · Read-only
# The title bar's state after the presentation's name, in the secondary colour.
viewer-title-read-only = · Read-only

## The open dialog
viewer-open-dialog-title = Open
viewer-open-dialog-filter = Presentations

## What cannot be opened
viewer-open-not-a-presentation-folder = The folder “{ $name }” is not a SlideGlance presentation and cannot be opened.
viewer-open-pptx = This PPTX file cannot be opened. { $reason }
viewer-open-not-a-presentation = “{ $name }” is neither a presentation folder nor a PPTX file and cannot be opened.
viewer-open-not-found = The presentation “{ $name }” cannot be found.
viewer-open-not-found-listed = The presentation “{ $name }” cannot be found and was removed from the recent list. It may have been moved or deleted.
viewer-open-folder-unreadable = The folder “{ $name }” cannot be read.
viewer-open-other-folder = Open Another Folder…
viewer-open-other-file = Open Another File…

## A PPTX file protected with a password: the 「열기 암호」 dialog, a wrong password and a file
## whose integrity check fails after the right password.
viewer-password-title = Password to Open
viewer-password-prompt = Enter the password to open this presentation.
viewer-password-file-name = File name
viewer-password-field = Password
viewer-password-open = Open
viewer-password-cancel = Cancel
viewer-password-wrong = The password is incorrect, so “{ $name }” cannot be opened.
viewer-password-retry = Enter Password Again…
viewer-unverified-title = File Cannot Be Trusted
viewer-unverified-question = This file may have been changed without permission or damaged, and its content cannot be trusted. Do you want to open it?
viewer-unverified-no = No
viewer-unverified-yes = Yes

## A damaged PPTX file: the question before it is repaired, and what is told once it was.
viewer-repair-title = Repair Presentation
viewer-repair-question = “{ $name }” has a problem with its content, and repair can be tried. If you trust the source of this presentation, press Repair.
viewer-repair-cancel = Cancel
viewer-repair-do = Repair
viewer-repair-done = “{ $name }” was repaired and opened.

## The recent list's file
viewer-recent-unread = The recent list cannot be read, so it is shown empty. Opening a presentation starts a new list.
viewer-recent-newer = The recent list was saved by a newer version of the app and cannot be read. The list is left as it is.
viewer-recent-unsaved = The recent list could not be saved. The presentation just opened will not be listed next time.

# Opening a presentation chosen: the slide area while its files are read (viewer.md 「여는 중」).
viewer-opening-title = Opening the presentation
viewer-opening-file = Reading the file “{ $name }”. Its slides are made and shown together once it is read.
viewer-opening-folder = Reading the folder “{ $name }”. Its slides are made and shown together once it is read.

# Its first build, once read: the slide area by the build step (viewer.md 「빌드하는 중」).
viewer-making-title = Making the presentation
viewer-making-running = Running the source. Its slides are shown together once they are made.
viewer-making-slides = Making slides · { $number }/{ $count }. They are shown together once they are made.
viewer-making-laying-out = Laying out the slides. They are shown together once they are made.
