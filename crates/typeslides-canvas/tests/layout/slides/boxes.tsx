import { Box, Shape, Slide } from "@slideglance/components";

export default function Boxes() {
  return (
    <Slide layout="blank" key="boxes">
      <Box key="row" position="absolute" inset="1cm auto auto 1cm" width="16cm" height="4cm"
           flexDirection="row" gap="1cm">
        <Shape key="a" geometry="rect" fill={{ scheme: "accent1" }} width="4cm" height="3cm" />
        <Shape key="b" geometry="rect" fill={{ scheme: "accent2" }} width="4cm" height="3cm" />
        <Shape key="c" geometry="rect" fill={{ scheme: "accent3" }} width="4cm" height="3cm" />
      </Box>
      <Box key="grid" position="absolute" inset="7cm auto auto 1cm" display="grid"
           gridTemplateColumns="5cm 5cm 5cm" gridTemplateRows="3cm 3cm">
        <Shape key="g1" geometry="rect" fill={{ scheme: "accent4" }} gridRow="1" gridColumn="1" />
        <Shape key="g2" geometry="rect" fill={{ scheme: "accent5" }} gridRow="2" gridColumn="2" />
      </Box>
      <Box key="column" position="absolute" inset="1cm auto auto 20cm" width="12cm"
           flexDirection="column" gap="0.5cm">
        <Shape key="top" geometry="rect" fill={{ scheme: "accent6" }} height="2cm" />
        <Box key="inner" flexDirection="row" gap="0.5cm" height="3cm">
          <Shape key="left" geometry="rect" fill={{ scheme: "accent1" }} width="5cm" />
          <Shape key="right" geometry="rect" fill={{ scheme: "accent2" }} width="5cm" />
        </Box>
      </Box>
      <Shape key="free" geometry="ellipse" fill={{ scheme: "accent3" }}
             frame={{ x: "20cm", y: "12cm", width: "4cm", height: "3cm" }} />
    </Slide>
  );
}
