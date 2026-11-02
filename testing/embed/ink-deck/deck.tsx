import { Presentation } from "@slideglance/components";
import { ExampleMaster } from "./masters/master";
import First from "./slides/first";
import Second from "./slides/second";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <First />
    <Second />
  </Presentation>
);
