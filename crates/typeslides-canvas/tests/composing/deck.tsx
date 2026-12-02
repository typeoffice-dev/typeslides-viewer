import { Layout, Master, Presentation, Shape, Theme } from "@slideglance/components";
import { composingTheme } from "./theme";
import Bodies from "./slides/bodies";
import Long from "./slides/long";

// Words an input method composes into, drawn before the commit is built: text boxes free on
// the slide (plain, shrinking to fit, growing to their text, vertical three ways, turned), a
// table cell, items of a layout box, the four CJK scripts, and a long paragraph.
export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme {...composingTheme} />
      <Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm" }} />
      <Layout id="blank" name="빈 화면" type="blank" />
    </Master>
    <Bodies />
    <Long />
  </Presentation>
);
