import { Box, P, Shape, Slide, TextBox } from "@typeslides/components";

// A row whose cards share it, the first with a long word; a row written as a group; and a row that
// runs from its end, which only the source sets.
export default function Sized() {
  return (
    <Slide layout="blank" key="sized">
      <Box key="cards" position="absolute" inset="1cm auto auto 1cm" width="20cm" height="4cm"
           gap="0.5cm" padding="0.25cm">
        <TextBox key="t1" flexGrow={1} flexBasis="0"><P>영업이익률 상승</P></TextBox>
        <TextBox key="t2" flexGrow={1} flexBasis="0"><P>매출</P></TextBox>
        <Shape key="t3" geometry="rect" fill={{ scheme: "accent1" }} flexGrow={1} flexBasis="0" />
      </Box>
      <Box key="group" group position="absolute" inset="7cm auto auto 1cm" width="10cm" height="4cm"
           gap="1cm">
        <Shape key="u1" geometry="rect" fill={{ scheme: "accent2" }} width="4cm" />
        <Shape key="u2" geometry="rect" fill={{ scheme: "accent3" }} width="4cm" />
      </Box>
      <Box key="reversed" position="absolute" inset="13cm auto auto 1cm" width="10cm" height="4cm"
           flexDirection="row-reverse" gap="1cm">
        <Shape key="v1" geometry="rect" fill={{ scheme: "accent4" }} width="4cm" />
        <Shape key="v2" geometry="rect" fill={{ scheme: "accent5" }} width="4cm" />
      </Box>
    </Slide>
  );
}
