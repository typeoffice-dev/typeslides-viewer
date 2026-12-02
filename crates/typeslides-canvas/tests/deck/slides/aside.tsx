import { Shape, Slide } from "@slideglance/components";

// Hidden from the show, with one element drawn wholly to the left of the slide.
export default function Aside() {
  return (
    <Slide layout="title-content" key="hidden" show={false}>
      <Shape key="kept" geometry="rect" fill={{ scheme: "accent1" }} line="none"
             frame={{ x: "4cm", y: "4cm", width: "6cm", height: "4cm" }} />
      <Shape key="away" geometry="rect" fill={{ scheme: "accent2" }} line="none"
             frame={{ x: "-8cm", y: "4cm", width: "5cm", height: "3cm" }} />
    </Slide>
  );
}
