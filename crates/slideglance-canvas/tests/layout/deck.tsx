import { Layout, Master, Presentation, Theme } from "@slideglance/components";
import { hitTheme } from "./theme";
import Boxes from "./slides/boxes";
import Second from "./slides/second";
import Spanning from "./slides/spanning";

// Layout containers edit mode drags among: a row, a grid whose items state their cells, a
// column holding a row, and a shape placed free on the slide; a second slide with a row where
// the first slide's row stands and two free shapes, one locked against rotation; a third slide
// with a row written with no position or size, which the layout spreads over the whole slide.
export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme {...hitTheme} />
      <Layout id="blank" name="빈 화면" type="blank" />
    </Master>
    <Boxes />
    <Second />
    <Spanning />
  </Presentation>
);
