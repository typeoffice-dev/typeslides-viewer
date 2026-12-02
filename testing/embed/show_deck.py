"""Writes the deck the show checks play (parity.mjs, show.mjs): the canvas's test deck folder with
five slides of its own, exported to a PPTX by the builder's CLI.

- intro: a fade transition in, two click steps (a text box fades in, a shape flies in), and a
  shape over its lower half linked to the fourth slide;
- two: a push transition in and one click step;
- three: hidden from the show;
- four: plain, with a shape linked to a web address (https://example.com/opened);
- five: a wipe transition in.

Usage: python3 -I show_deck.py <typeslides binary> <out.pptx>
"""

import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CANVAS_DECK = os.path.join(HERE, "..", "..", "crates", "typeslides-canvas", "tests", "deck")

SLIDES = {
    "intro": """import { Animate, Fade, FlyIn, Shape, Slide, TextBox, Title } from "@slideglance/components";
export default function Intro() {
  return (
    <Slide layout="title-content" key="intro" transition={{ fade: true }}>
      <Title key="title">Intro</Title>
      <TextBox key="line" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }}>First line</TextBox>
      <Shape key="box" geometry="rect" fill={{ scheme: "accent2" }} line="none"
             frame={{ x: "18cm", y: "5cm", width: "6cm", height: "3cm" }} />
      <Shape key="jump" geometry="rect" fill={{ scheme: "accent1" }} line="none" hyperlink="slide:four"
             frame={{ x: "2cm", y: "12cm", width: "8cm", height: "4cm" }} />
      <Animate>
        <Fade target="line" />
        <FlyIn target="box" from="left" />
      </Animate>
    </Slide>
  );
}
""",
    "two": """import { Animate, Fade, Shape, Slide, Title } from "@slideglance/components";
export default function Two() {
  return (
    <Slide layout="title-content" key="two" transition={{ push: { dir: "l" } }}>
      <Title key="title">Two</Title>
      <Shape key="box" geometry="ellipse" fill={{ scheme: "accent3" }} line="none"
             frame={{ x: "4cm", y: "6cm", width: "8cm", height: "6cm" }} />
      <Animate>
        <Fade target="box" />
      </Animate>
    </Slide>
  );
}
""",
    "three": """import { Shape, Slide, Title } from "@slideglance/components";
export default function Three() {
  return (
    <Slide layout="title-content" key="three" show={false}>
      <Title key="title">Three</Title>
      <Shape key="box" geometry="rect" fill={{ scheme: "accent4" }} line="none"
             frame={{ x: "4cm", y: "6cm", width: "8cm", height: "6cm" }} />
    </Slide>
  );
}
""",
    "four": """import { Shape, Slide, Title } from "@slideglance/components";
export default function Four() {
  return (
    <Slide layout="title-content" key="four">
      <Title key="title">Four</Title>
      <Shape key="box" geometry="rect" fill={{ scheme: "accent5" }} line="none"
             frame={{ x: "4cm", y: "6cm", width: "8cm", height: "6cm" }} />
      <Shape key="web" geometry="rect" fill={{ scheme: "accent6" }} line="none"
             hyperlink="https://example.com/opened"
             frame={{ x: "16cm", y: "6cm", width: "8cm", height: "6cm" }} />
    </Slide>
  );
}
""",
    "five": """import { Shape, Slide, Title } from "@slideglance/components";
export default function Five() {
  return (
    <Slide layout="title-content" key="five" transition={{ wipe: { dir: "r" } }}>
      <Title key="title">Five</Title>
      <Shape key="box" geometry="ellipse" fill={{ scheme: "accent6" }} line="none"
             frame={{ x: "4cm", y: "6cm", width: "8cm", height: "6cm" }} />
    </Slide>
  );
}
""",
}

DECK = """import { Presentation } from "@slideglance/components";
import { CorporateMaster } from "./masters/corporate";
import Intro from "./slides/intro";
import Two from "./slides/two";
import Three from "./slides/three";
import Four from "./slides/four";
import Five from "./slides/five";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Intro />
    <Two />
    <Three />
    <Four />
    <Five />
  </Presentation>
);
"""


def main():
    sg, out = sys.argv[1], sys.argv[2]
    work = tempfile.mkdtemp(prefix="show-deck-")
    try:
        folder = os.path.join(work, "deck")
        shutil.copytree(CANVAS_DECK, folder)
        shutil.rmtree(os.path.join(folder, "slides"))
        os.mkdir(os.path.join(folder, "slides"))
        for name, source in SLIDES.items():
            with open(os.path.join(folder, "slides", name + ".tsx"), "w", encoding="utf-8") as f:
                f.write(source)
        with open(os.path.join(folder, "deck.tsx"), "w", encoding="utf-8") as f:
            f.write(DECK)
        subprocess.run([sg, "export", folder, out], check=True, env=os.environ)
    finally:
        shutil.rmtree(work, ignore_errors=True)


main()
