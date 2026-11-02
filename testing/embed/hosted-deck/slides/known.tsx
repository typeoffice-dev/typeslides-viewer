// slideglance: imported
import { Box, Shape, Slide } from "@slideglance/components";

// One line of text in the family "Calibri", which only a host's font index may carry.
export default function Known() {
  return (
    <Slide layout="title" key="known">
      <Box display="flex" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={1}
               txBody={{ bodyPr: { wrap: "square" }, p: [{ r: [{ rPr: { latin: { typeface: "Calibri" }, sz: 4000 }, t: "Abxyz zyx Abxyz" }] }] }} />
      </Box>
    </Slide>
  );
}
