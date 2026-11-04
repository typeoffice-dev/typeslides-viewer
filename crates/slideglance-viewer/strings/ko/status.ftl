# The status bar's segments: the UI language, named in itself (its native name fills $name),
# and the indicators, shown only while they hold.

viewer-status-language = { $name }

viewer-status-building = 슬라이드를 만드는 중 · { $number }/{ $count }
viewer-status-editing = { $name }에서 고치는 중
viewer-status-editor-name = 편집기
viewer-status-fonts-missing = 받지 않은 글꼴 { $count }
viewer-status-fonts-downloading = 글꼴 받는 중 { $percent }%
viewer-status-fonts-substituted = 글꼴 대체 { $count }
viewer-status-fonts-installed = 이 컴퓨터의 글꼴 { $count }
viewer-status-exporting = PDF로 내보내는 중 · { $number }/{ $count }
viewer-status-reading = 파일을 읽는 중 · { NUMBER($received, minimumFractionDigits: 1, maximumFractionDigits: 1) }/{ NUMBER($total, minimumFractionDigits: 1, maximumFractionDigits: 1) } MB
viewer-status-importing = PPTX를 가져오는 중
viewer-status-running = 프레젠테이션을 읽는 중
viewer-status-laying-out = 슬라이드를 배치하는 중
viewer-status-snapshot = 열 때의 프레젠테이션
viewer-status-errors = 오류 { $count }
