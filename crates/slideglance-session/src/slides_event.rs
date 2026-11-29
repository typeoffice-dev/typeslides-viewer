//! What a presentation's own jobs report to the window that holds its session
//! ([`SlidesEvent`]), carried by [`Event::Product`].

use std::any::Any;
use std::any::type_name;
use std::collections::BTreeSet;
use std::path::PathBuf;

use slideglance_doc::InkEdit;
use typecore_package::Unlocking;
use typecore_session::SessionError;

use crate::InkSaved;
use typecore_session::Saved;
use typecore_session::{Event, ForeignProduct};

/// What a presentation's own jobs report, carried by [`Event::Product`].
#[derive(Debug)]
pub enum SlidesEvent {
    /// The slides asked to be hidden or shown again (`SessionThread::set_slides_hidden`):
    /// where the change was kept, or why it was refused. A change kept is followed by the
    /// snapshot of its build ([`Event::Built`]).
    Hidden {
        slides: BTreeSet<usize>,
        hidden: bool,
        result: Result<Saved, SessionError>,
    },
    /// The PPTX file viewed changed on disk and fails its integrity check, which the person had
    /// waived for the bytes it had before: it is not imported, and the window asks again. The
    /// unlocking holds the password alone.
    Unverified { file: PathBuf, unlocking: Unlocking },
    /// A slide's ink asked to change (`SessionThread::set_slide_ink`): where the change was
    /// kept and the files it added, or why it was refused. A change kept is followed by the
    /// snapshot of its build ([`Event::Built`]).
    Ink {
        slide: usize,
        edits: Vec<InkEdit>,
        result: Result<InkSaved, SessionError>,
    },
    /// The PPTX file could not take ink edits the thread answered: every edit answered with a
    /// ticket of `from` on ([`InkSaved::ticket`]) is taken back from the deck and the build,
    /// and `reason` is why the file could not be written. Followed by the snapshot of the
    /// build without them ([`Event::Built`]).
    InkUnsaved { from: u64, reason: SessionError },
    /// A write of the PPTX file's ink dropped the digital signature the file carried, as
    /// PowerPoint drops it; the edits answered stand.
    InkSignatureDropped,
}

impl SlidesEvent {
    /// The presentation's report `product` carries; refused when another product made it.
    pub fn of(product: Box<dyn Any + Send>) -> Result<SlidesEvent, ForeignProduct> {
        product
            .downcast::<SlidesEvent>()
            .map(|event| *event)
            .map_err(|_| ForeignProduct {
                expected: type_name::<SlidesEvent>(),
            })
    }
}

impl<P> From<SlidesEvent> for Event<P> {
    fn from(event: SlidesEvent) -> Self {
        Event::Product(Box::new(event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_presentation_report_reads_back_and_another_products_is_refused() {
        let event: Event<()> = SlidesEvent::InkSignatureDropped.into();
        let Event::Product(product) = event else {
            panic!("a presentation's report is a product event");
        };
        assert!(matches!(
            SlidesEvent::of(product),
            Ok(SlidesEvent::InkSignatureDropped)
        ));
        let foreign = SlidesEvent::of(Box::new("a report of another product"));
        assert_eq!(
            foreign.unwrap_err(),
            ForeignProduct {
                expected: type_name::<SlidesEvent>()
            }
        );
    }
}
