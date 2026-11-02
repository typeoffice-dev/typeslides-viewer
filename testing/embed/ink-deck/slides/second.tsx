// slideglance: imported
import { Box, Shape, Slide } from "@slideglance/components";

// A line of text at the top, so a stroke drawn in the middle of the slide crosses empty ground.
export default function Second() {
  return (
    <Slide layout="title" key="second">
      <Box display="flex" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={1}
               txBody={{ bodyPr: { wrap: "square" }, p: [{ r: [{ rPr: { sz: 4000 }, t: "Ink check two" }] }] }} />
      </Box>
    </Slide>
  );
}
