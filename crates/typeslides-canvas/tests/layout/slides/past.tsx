import { Box, Shape, Slide } from "@typeslides/components";

// Two layouts their shapes reach past: a row, along itself, whose last shape is narrower than it
// is written as well, and a column, both ways.
export default function Past() {
  return (
    <Slide layout="blank" key="past">
      <Box key="long" position="absolute" inset="1cm auto auto 1cm" width="12cm" height="3cm" gap="1cm">
        <Shape key="l1" geometry="rect" fill={{ scheme: "accent1" }} width="4cm" height="2cm" flexShrink={0} />
        <Shape key="l2" geometry="rect" fill={{ scheme: "accent2" }} width="6cm" height="2cm" flexShrink={0} />
        <Shape key="l3" geometry="rect" fill={{ scheme: "accent3" }} width="6cm" height="2cm" minWidth="4cm" />
      </Box>
      <Box key="both" position="absolute" inset="8cm auto auto 1cm" flexDirection="column" width="4cm" height="3cm">
        <Shape key="b1" geometry="rect" fill={{ scheme: "accent4" }} width="5cm" height="4cm" flexShrink={0} />
      </Box>
    </Slide>
  );
}
