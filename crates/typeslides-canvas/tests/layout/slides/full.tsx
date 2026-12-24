import { Box, Shape, Slide } from "@typeslides/components";

// Three layouts written with no key: a row with no room for its shapes, one of which keeps its
// width and one of which states no more than it takes; a column with none for its shapes; and a
// row whose shapes share it.
export default function Full() {
  return (
    <Slide layout="blank" key="full">
      <Box position="absolute" inset="1cm auto auto 1cm" width="12cm" gap="1cm">
        <Shape key="r1" geometry="rect" fill={{ scheme: "accent1" }} width="5cm" height="3cm" />
        <Shape key="r2" geometry="rect" fill={{ scheme: "accent2" }} width="5cm" height="3cm" flexShrink={0} />
        <Shape key="r3" geometry="rect" fill={{ scheme: "accent3" }} width="5cm" height="3cm" maxWidth="1cm" />
        <Shape key="r4" geometry="rect" fill={{ scheme: "accent4" }} position="absolute" inset="0 auto auto 0" width="2cm" height="1cm" maxWidth="1cm" />
      </Box>
      <Box position="absolute" inset="1cm auto auto 15cm" flexDirection="column" width="5cm" height="6cm">
        <Shape key="c1" geometry="rect" fill={{ scheme: "accent1" }} width="5cm" height="4cm" />
        <Shape key="c2" geometry="rect" fill={{ scheme: "accent2" }} width="5cm" height="4cm" />
      </Box>
      <Box position="absolute" inset="9cm auto auto 1cm" width="12cm" height="3cm">
        <Shape key="s1" geometry="rect" fill={{ scheme: "accent1" }} flexGrow={1} flexBasis="0" />
        <Shape key="s2" geometry="rect" fill={{ scheme: "accent2" }} flexGrow={1} flexBasis="0" />
      </Box>
    </Slide>
  );
}
