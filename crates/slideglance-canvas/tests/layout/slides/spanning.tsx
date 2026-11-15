import { Box, Shape, Slide } from "@slideglance/components";

// A row written with no position and no size: the layout stretches it over the slide's height, and
// a person sees it only as its two items at the slide's top left.
export default function Spanning() {
  return (
    <Slide layout="blank" key="spanning">
      <Box key="wide" flexDirection="row" gap="1cm">
        <Shape key="s1" geometry="rect" fill={{ scheme: "accent1" }} width="4cm" height="3cm" />
        <Shape key="s2" geometry="rect" fill={{ scheme: "accent2" }} width="4cm" height="3cm" />
      </Box>
    </Slide>
  );
}
