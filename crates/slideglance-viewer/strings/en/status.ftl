# The status bar's segments: the UI language, named in itself (its native name fills $name),
# and the indicators, shown only while they hold.

viewer-status-language = { $name }

viewer-status-building = Making slides · { $number }/{ $count }
viewer-status-editing = Being edited in { $name }
viewer-status-editor-name = Editor
viewer-status-fonts-missing = Fonts not downloaded { $count }
viewer-status-fonts-downloading = Downloading fonts { $percent }%
viewer-status-fonts-substituted = Substituted fonts { $count }
viewer-status-fonts-installed = Fonts from this computer { $count }
viewer-status-exporting = Exporting to PDF · { $number }/{ $count }
viewer-status-reading = Reading the file · { NUMBER($received, minimumFractionDigits: 1, maximumFractionDigits: 1) }/{ NUMBER($total, minimumFractionDigits: 1, maximumFractionDigits: 1) } MB
viewer-status-importing = Importing the PPTX
viewer-status-running = Reading the presentation
viewer-status-laying-out = Laying out the slides
viewer-status-snapshot = Presentation as opened
viewer-status-errors = Errors { $count }
