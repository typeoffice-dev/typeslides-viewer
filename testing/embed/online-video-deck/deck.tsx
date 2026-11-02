import { Presentation } from "@slideglance/components";
import { ExampleMaster } from "./masters/master";
import Videos from "./slides/videos";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Videos />
  </Presentation>
);
