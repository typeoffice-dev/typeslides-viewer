import { Presentation } from "@slideglance/components";
import { CorporateMaster } from "./masters/corporate";
import One from "./slides/one";
import Two from "./slides/two";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <One />
    <Two />
  </Presentation>
);
