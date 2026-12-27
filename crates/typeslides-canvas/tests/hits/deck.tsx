import { Layout, Master, Presentation, Shape, Theme } from "@typeslides/components";
import { hitTheme } from "./theme";
import Overlap from "./slides/overlap";
import Handles from "./slides/handles";
import Locks from "./slides/locks";
import Nested from "./slides/nested";

// Shapes laid out as PowerPoint 16.114 was read clicking among them
// (typeslides-builder testing/powerpoint-probes/screen-readings, readings 4 and 7), on a
// 13.333 by 7.5 in slide, the handles edit mode takes presses on, the locks and table
// cells it answers, and groups inside groups.
export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme {...hitTheme} />
      <Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm" }} />
      {/* The master's own mark, drawn on every slide in the corner no slide's shape takes. */}
      <Shape key="mark" geometry="rect" fill="#808080"
             frame={{ x: "32.5cm", y: "18cm", width: "1cm", height: "0.8cm" }} />
      <Layout id="blank" name="빈 화면" type="blank" />
    </Master>
    <Overlap />
    <Handles />
    <Locks />
    <Nested />
  </Presentation>
);
