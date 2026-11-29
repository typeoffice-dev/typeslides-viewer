# Why a page could not be drawn or a document could not be read or built, in the words that
# name no product's documents: a font a page waits for, the source's problems, a package
# protected with a password, a package past the read limits, and anything else.
viewer-reason-slide-waiting = It was not drawn because its font is missing.
viewer-reason-source = { $count ->
        [one] The source has one problem.
       *[other] The source has { $count } problems.
    }
viewer-reason-encrypted = The file is protected with a password.
viewer-reason-wrong-password = The password is incorrect.
viewer-reason-integrity = The file may have been changed without permission or damaged.
viewer-reason-encryption-unsupported = The file is encrypted in a way that is not supported.
viewer-reason-encryption-damaged = The encrypted file is damaged.
viewer-reason-needs-repair = The file needs repair before it can be opened.
viewer-reason-read-failed = The file could not be read.
viewer-reason-too-large = The file is larger than the { $size } MB that can be opened.
viewer-reason-too-much-content = The file holds more content than can be read ({ $size } MB).
viewer-reason-too-many-parts = The file is made of more parts than can be read.
viewer-reason-unknown = An unexpected problem occurred.
