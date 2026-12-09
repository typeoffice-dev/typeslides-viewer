import { Layout, Master, P, Presentation, Shape, Slide, Theme } from "@typeslides/components";
import { typingTheme } from "./theme";

// Shapes typed over while selected, filled so a press lands on them: one stating no words, one
// with words, side by side, and below them one whose words are one empty paragraph.
export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme {...typingTheme} />
      <Layout id="blank" name="빈 화면" type="blank" />
    </Master>
    <Slide layout="blank" key="typing">
      <Shape key="bare" geometry="rect" fill={{ scheme: "lt2" }} frame={{ x: "2cm", y: "2cm", width: "10cm", height: "5cm" }} />
      <Shape key="worded" geometry="rect" fill={{ scheme: "lt2" }} frame={{ x: "16cm", y: "2cm", width: "10cm", height: "5cm" }}>
        <P>Hello</P>
      </Shape>
      <Shape key="empty" geometry="rect" fill={{ scheme: "lt2" }} frame={{ x: "2cm", y: "10cm", width: "24cm", height: "5cm" }}>
        <P />
      </Shape>
    </Slide>
  </Presentation>
);
