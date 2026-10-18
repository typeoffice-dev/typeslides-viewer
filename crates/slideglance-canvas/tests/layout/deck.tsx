import { Layout, Master, Presentation, Theme } from "@slideglance/components";
import { hitTheme } from "./theme";
import Boxes from "./slides/boxes";

// Layout containers edit mode drags among: a row, a grid whose items state their cells, a
// column holding a row, and a shape placed free on the slide.
export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme {...hitTheme} />
      <Layout id="blank" name="빈 화면" type="blank" />
    </Master>
    <Boxes />
  </Presentation>
);
