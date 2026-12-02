import { P, R, Shape, Slide, TextBox } from "@slideglance/components";

// Reading 4's deck, bottom to top: a filled shape with a 1 pt line, a shape with no fill and
// a 3 pt line, and a text box with no fill and no line.
export default function Overlap() {
  return (
    <Slide layout="blank" key="overlap">
      <Shape key="filled" geometry="rect" fill={{ scheme: "accent1" }}
             line={{ width: "1pt", color: { scheme: "dk1" } }}
             frame={{ x: "2in", y: "1.5in", width: "4in", height: "3in" }} />
      <Shape key="nofill" geometry="rect" fill="none"
             line={{ width: "3pt", color: { scheme: "accent2" } }}
             frame={{ x: "4in", y: "2.5in", width: "4in", height: "3in" }} />
      <TextBox key="textonly" frame={{ x: "5in", y: "3.5in", width: "5in", height: "2.5in" }}>
        <P><R size="28pt">Text only</R></P>
      </TextBox>
    </Slide>
  );
}
