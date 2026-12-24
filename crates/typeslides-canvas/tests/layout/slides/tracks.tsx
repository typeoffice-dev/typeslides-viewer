import { Box, Shape, Slide } from "@typeslides/components";

// A grid whose three columns share its width over rows its items make, and one whose first column
// has bounds of its own, which only the source sets.
export default function Tracks() {
  return (
    <Slide layout="blank" key="tracks">
      <Box key="shares" position="absolute" inset="4cm auto auto 3cm" width="24cm" display="grid"
           gridTemplateColumns="repeat(3, 1fr)" gap="1.5cm">
        <Shape key="p1" geometry="rect" fill={{ scheme: "accent1" }} height="3cm" />
        <Shape key="p2" geometry="rect" fill={{ scheme: "accent2" }} height="3cm" />
        <Shape key="p3" geometry="rect" fill={{ scheme: "accent3" }} height="3cm" />
        <Shape key="p4" geometry="rect" fill={{ scheme: "accent4" }} height="3cm" />
      </Box>
      <Box key="bounded" position="absolute" inset="14cm auto auto 3cm" width="10cm" display="grid"
           gridTemplateColumns="minmax(2cm, 1fr) 1fr">
        <Shape key="q1" geometry="rect" fill={{ scheme: "accent5" }} height="3cm" />
        <Shape key="q2" geometry="rect" fill={{ scheme: "accent6" }} height="3cm" />
      </Box>
    </Slide>
  );
}
