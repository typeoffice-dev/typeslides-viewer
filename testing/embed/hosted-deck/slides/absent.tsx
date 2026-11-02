// slideglance: imported
import { Box, Shape, Slide } from "@slideglance/components";

// One line of text in the family "Nonesuch Display", which only a host's font index may carry.
export default function Absent() {
  return (
    <Slide layout="title" key="absent">
      <Box display="flex" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={1}
               txBody={{ bodyPr: { wrap: "square" }, p: [{ r: [{ rPr: { latin: { typeface: "Nonesuch Display" }, sz: 4000 }, t: "Abxyz zyx Abxyz" }] }] }} />
      </Box>
    </Slide>
  );
}
