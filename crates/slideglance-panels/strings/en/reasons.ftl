# Why a slide could not be drawn (the reason both apps give for a canvas error) or a
# presentation could not be read or built (both apps' reason for a document error).
viewer-reason-slide = The picture of this slide cannot be read. Fixing the picture draws it again.
viewer-reason-slide-waiting = It was not drawn because its font is missing.
viewer-reason-slide-unsupported = This slide holds something that cannot be drawn yet.

## The presentation's source
viewer-reason-source = { $count ->
        [one] The source has one problem.
       *[other] The source has { $count } problems.
    }
viewer-reason-script = The script of the presentation did not run.
viewer-reason-structure = The slides, slide layouts and masters of the presentation do not fit together.
viewer-reason-layout = The slides could not be laid out.

## A PPTX file
viewer-reason-encrypted = The file is protected with a password.
viewer-reason-wrong-password = The password is incorrect.
viewer-reason-integrity = The file may have been changed without permission or damaged.
viewer-reason-encryption-unsupported = The file is encrypted in a way the viewer does not support.
viewer-reason-encryption-damaged = The encrypted file is damaged.
viewer-reason-old-format = The file is in a presentation format too old for the viewer to open. Open it in a current presentation app and save it in a newer format.
viewer-reason-needs-repair = The file needs repair before it can be opened.
viewer-reason-not-package = The file is not a PPTX file or it is damaged.
viewer-reason-read-failed = The file could not be read.
viewer-reason-no-presentation = The file holds no presentation.
viewer-reason-too-large = The file is larger than the { $size } MB the viewer opens.
viewer-reason-too-much-content = The file holds more content than the viewer reads ({ $size } MB).
viewer-reason-too-much-structure = The slide data of the file is larger than the viewer reads ({ $size } MB).
viewer-reason-part-too-large = A picture or other file of the presentation is larger than the viewer loads at once ({ $size } MB).
viewer-reason-too-many-parts = The file is made of more parts than the viewer reads.

## Anything else
viewer-reason-unknown = An unexpected problem occurred.
viewer-reason-merge-parts = The edit could not be written into the presentation's file: its parts or relationships do not fit the change.
viewer-reason-merge-strict = The file is saved as Strict Open XML, into which an edit cannot be written in place. Save it in the usual presentation format and open that.
