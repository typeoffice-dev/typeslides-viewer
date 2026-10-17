import { Shape, Slide } from "@slideglance/components";

export default function Columns() {
  return (
    <Slide layout="title-content" key="columns">
      <Shape key="down" geometry="rect" frame={{ x: "3cm", y: "3cm", width: "3cm", height: "12cm" }}
             txBody={{ bodyPr: { vert: "vert", wrap: "square" }, p: [{ r: [{ rPr: { sz: "20pt" }, t: "Down the column" }] }] }} />
      <Shape key="up" geometry="rect" frame={{ x: "9cm", y: "3cm", width: "3cm", height: "12cm" }}
             txBody={{ bodyPr: { vert: "vert270", wrap: "square" }, p: [{ r: [{ rPr: { sz: "20pt" }, t: "Up the column" }] }] }} />
    </Slide>
  );
}
