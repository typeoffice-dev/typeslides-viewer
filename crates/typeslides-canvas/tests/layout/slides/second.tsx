import { Box, Shape, Slide } from "@slideglance/components";

// A row where the first slide's row stands, so a drag over it read with the first slide's
// layout would land in a container; and two free shapes: one locked against rotation (and so
// against flipping, PowerPoint 16.114) and one plain.
export default function Second() {
  return (
    <Slide layout="blank" key="second">
      <Box key="row2" position="absolute" inset="1cm auto auto 1cm" width="16cm" height="4cm"
           flexDirection="row" gap="1cm">
        <Shape key="p" geometry="rect" fill={{ scheme: "accent1" }} width="4cm" height="3cm" />
        <Shape key="q" geometry="rect" fill={{ scheme: "accent2" }} width="4cm" height="3cm" />
      </Box>
      <Shape key="turnless" geometry="rtTriangle" fill={{ scheme: "accent4" }}
             nvSpPr={{ cNvSpPr: { spLocks: { noRot: true } } }}
             frame={{ x: "20cm", y: "8cm", width: "4cm", height: "3cm" }} />
      <Shape key="plain" geometry="rtTriangle" fill={{ scheme: "accent5" }}
             frame={{ x: "26cm", y: "8cm", width: "4cm", height: "3cm" }} />
    </Slide>
  );
}
