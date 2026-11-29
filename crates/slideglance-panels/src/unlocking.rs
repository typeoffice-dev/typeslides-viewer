//! The words of the questions an open asks before a PPTX package it cannot read as it is that
//! name the presentation (viewer.md 「열기」 암호로 보호된 PPTX, 복구): the 「열기 암호」 dialog's
//! sentence and the 「프레젠테이션 복구」 question. The questions themselves are
//! [`typecore_panels::unlocking`].

use typecore_panels::unlocking::UnlockingTexts;

use crate::keys::{VIEWER_PASSWORD_PROMPT, VIEWER_REPAIR_QUESTION, VIEWER_REPAIR_TITLE};

/// The presentation's words in the password and repair questions.
pub const UNLOCKING_TEXTS: UnlockingTexts = UnlockingTexts {
    password_prompt: VIEWER_PASSWORD_PROMPT,
    repair_title: VIEWER_REPAIR_TITLE,
    repair_question: VIEWER_REPAIR_QUESTION,
};
