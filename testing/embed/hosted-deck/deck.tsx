import { Presentation } from "@slideglance/components";
import { ExampleMaster } from "./masters/master";
import Known from "./slides/known";
import Absent from "./slides/absent";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Known />
    <Absent />
  </Presentation>
);
