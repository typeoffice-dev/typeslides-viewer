import { Presentation } from "@slideglance/components";
import { CorporateMaster } from "./masters/corporate";
import Words from "./slides/words";
import Columns from "./slides/columns";
import Aside from "./slides/aside";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Words />
    <Columns />
    <Aside />
  </Presentation>
);
