import { Box, Shape, Slide } from "@typeslides/components";

// A row that begins and ends with a shape of its own, the three items of a list between them.
export default function Listed() {
  return (
    <Slide layout="blank" key="listed">
      <Box key="mixed" position="absolute" inset="1cm auto auto 1cm" width="29cm" height="4cm" gap="1cm">
        <Shape key="first" geometry="rect" fill={{ scheme: "accent1" }} width="4cm" height="3cm" />
        {["i1", "i2", "i3"].map((item) => (
          <Shape key={item} geometry="rect" fill={{ scheme: "accent2" }} width="4cm" height="3cm" />
        ))}
        <Shape key="last" geometry="rect" fill={{ scheme: "accent3" }} width="4cm" height="3cm" />
      </Box>
    </Slide>
  );
}
