//! The decks the unit tests build: a master with one blank layout `l` and the slides a test
//! lists, built from TSX as an opened deck is, and the least time a run takes.

use std::sync::Arc;
use std::time::{Duration, Instant};

use typecore_doc::Files;
use typeslides_doc::{DeckModel, ENTRY, build};
use typeslides_model::deck::Deck;

/// A master with a theme and one blank slide layout `l`.
const MASTER: &str = r#"import { Layout, Master, Theme } from "@typeslides/components";

const rgb = (val: string) => ({ srgbClr: { val } });
const phClr = { schemeClr: { val: "phClr" as const } };

export function M() {
  return (
    <Master id="m">
      <Theme
        name="T"
        themeElements={{
          clrScheme: {
            name: "T",
            dk1: rgb("000000"), lt1: rgb("FFFFFF"), dk2: rgb("44546A"), lt2: rgb("E7E6E6"),
            accent1: rgb("4472C4"), accent2: rgb("ED7D31"), accent3: rgb("A5A5A5"),
            accent4: rgb("FFC000"), accent5: rgb("5B9BD5"), accent6: rgb("70AD47"),
            hlink: rgb("0563C1"), folHlink: rgb("954F72"),
          },
          fontScheme: {
            name: "T",
            majorFont: { latin: { typeface: "Calibri Light" }, ea: { typeface: "" }, cs: { typeface: "" } },
            minorFont: { latin: { typeface: "Calibri" }, ea: { typeface: "" }, cs: { typeface: "" } },
          },
          fmtScheme: {
            name: "T",
            fillStyleLst: { solidFill: [phClr, phClr, phClr] },
            lnStyleLst: { ln: [{ w: "0.5pt", solidFill: phClr }, { w: "1pt", solidFill: phClr }, { w: "1.5pt", solidFill: phClr }] },
            effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
            bgFillStyleLst: { solidFill: [phClr, phClr, phClr] },
          },
        }}
      />
      <Layout id="l" name="Blank" type="blank" />
    </Master>
  );
}
"#;

/// The deck the TSX `list` (the children of `Presentation` after its master) builds.
pub(crate) fn deck(list: &str) -> Deck {
    deck_with(list, &[])
}

/// The deck the TSX `list` builds with the files `more` (a narration's sound) beside it.
pub(crate) fn deck_with(list: &str, more: &[(&str, &[u8])]) -> Deck {
    let entry = format!(
        r#"import {{ CustomShow, Narration, Presentation, Section, Slide }} from "@typeslides/components";
import {{ M }} from "./master";

export default (
  <Presentation slideSize={{{{ width: "960pt", height: "540pt" }}}}>
    <M />
{list}
  </Presentation>
);
"#
    );
    let mut files = Files::new();
    files.insert(ENTRY.to_string(), entry.into_bytes());
    files.insert("master.tsx".to_string(), MASTER.as_bytes().to_vec());
    for (path, bytes) in more {
        files.insert((*path).to_string(), bytes.to_vec());
    }
    let built = build(&files, ENTRY, None).expect("the test deck builds");
    let deck = Arc::clone(&DeckModel::of(&built).deck);
    drop(built);
    Arc::unwrap_or_clone(deck)
}

/// The least time of `rounds` runs of `run`.
pub(crate) fn least(rounds: usize, mut run: impl FnMut()) -> Duration {
    (0..rounds)
        .map(|_| {
            let from = Instant::now();
            run();
            from.elapsed()
        })
        .min()
        .unwrap_or_default()
}
