import { Group, Shape, Slide } from "@typeslides/components";

// The order Tab takes: a shape, a group holding a shape, a group of two and another shape, and
// a group of two drawn last.
export default function Nested() {
  return (
    <Slide layout="blank" key="nested">
      <Shape key="alpha" geometry="rect" fill={{ scheme: "accent1" }} line="none"
             frame={{ x: "1in", y: "1in", width: "1in", height: "1in" }} />
      <Group key="outer" frame={{ x: "2.5in", y: "1in", width: "5.5in", height: "1in" }}>
        <Shape key="outer1" geometry="rect" fill={{ scheme: "accent2" }} line="none"
               frame={{ x: "2.5in", y: "1in", width: "1in", height: "1in" }} />
        <Group key="inner" frame={{ x: "4in", y: "1in", width: "2.5in", height: "1in" }}>
          <Shape key="inner1" geometry="rect" fill={{ scheme: "accent3" }} line="none"
                 frame={{ x: "4in", y: "1in", width: "1in", height: "1in" }} />
          <Shape key="inner2" geometry="rect" fill={{ scheme: "accent3" }} line="none"
                 frame={{ x: "5.5in", y: "1in", width: "1in", height: "1in" }} />
        </Group>
        <Shape key="outer2" geometry="rect" fill={{ scheme: "accent2" }} line="none"
               frame={{ x: "7in", y: "1in", width: "1in", height: "1in" }} />
      </Group>
      <Group key="last" frame={{ x: "1in", y: "4in", width: "2.5in", height: "1in" }}>
        <Shape key="last1" geometry="rect" fill={{ scheme: "accent4" }} line="none"
               frame={{ x: "1in", y: "4in", width: "1in", height: "1in" }} />
        <Shape key="last2" geometry="rect" fill={{ scheme: "accent4" }} line="none"
               frame={{ x: "2.5in", y: "4in", width: "1in", height: "1in" }} />
      </Group>
    </Slide>
  );
}
