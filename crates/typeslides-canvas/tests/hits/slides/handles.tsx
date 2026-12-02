import { Connector, Group, Shape, Slide } from "@slideglance/components";

// Reading 7's group of two members; a rounded rectangle turned 30 degrees, whose adjust
// handle and rotation handle edit mode drags; and a connector beside a shape whose connection
// sites its end attaches to.
export default function Handles() {
  return (
    <Slide layout="blank" key="handles">
      <Group key="pair" frame={{ x: "1in", y: "1in", width: "4in", height: "2in" }}>
        <Shape key="member1" geometry="rect" fill={{ scheme: "accent1" }} line="none"
               frame={{ x: "1in", y: "1in", width: "1.5in", height: "2in" }} />
        <Shape key="member2" geometry="rect" fill={{ scheme: "accent2" }} line="none"
               frame={{ x: "3.5in", y: "1in", width: "1.5in", height: "2in" }} />
      </Group>
      <Shape key="round" geometry="roundRect" fill={{ scheme: "accent3" }} line="none"
             frame={{ x: "6in", y: "1in", width: "3in", height: "2in", rotation: "30deg" }} />
      <Connector key="link" geometry="straightConnector1"
                 line={{ width: "1pt", color: "#7F7F7F" }}
                 frame={{ x: "1in", y: "5in", width: "3in", height: "0in" }} />
      <Shape key="dock" geometry="rect" fill={{ scheme: "accent4" }} line="none"
             frame={{ x: "5in", y: "4.5in", width: "2in", height: "1in" }} />
    </Slide>
  );
}
