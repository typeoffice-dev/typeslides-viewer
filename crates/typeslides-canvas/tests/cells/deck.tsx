import {
  GraphicFrame, Layout, Master, P, Presentation, Shape, Slide, Table, TableCell, TableColumn, TableRow, Theme,
} from "@typeslides/components";
import { cellsTheme } from "./theme";

// A table of four rows and four columns, 4 cm by 2 cm each: a cell over two columns at its top
// left, one over two rows under it and one of two by two in its middle. A shape drawn after it
// stands over the right edge of its last row.
export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme {...cellsTheme} />
      <Layout id="blank" name="빈 화면" type="blank" />
    </Master>
    <Slide layout="blank" key="cells">
      <GraphicFrame key="table" frame={{ x: "2cm", y: "2cm", width: "16cm", height: "8cm" }}>
        <Table>
          <TableColumn w="4cm" />
          <TableColumn w="4cm" />
          <TableColumn w="4cm" />
          <TableColumn w="4cm" />
          <TableRow h="2cm">
            <TableCell gridSpan={2}><P>Across</P></TableCell>
            <TableCell hMerge><P /></TableCell>
            <TableCell><P>One</P></TableCell>
            <TableCell><P>Two</P></TableCell>
          </TableRow>
          <TableRow h="2cm">
            <TableCell rowSpan={2}><P>Down</P></TableCell>
            <TableCell><P>Three</P></TableCell>
            <TableCell rowSpan={2} gridSpan={2}><P>Both</P></TableCell>
            <TableCell rowSpan={2} hMerge><P /></TableCell>
          </TableRow>
          <TableRow h="2cm">
            <TableCell vMerge><P /></TableCell>
            <TableCell><P>Four</P></TableCell>
            <TableCell gridSpan={2} vMerge><P /></TableCell>
            <TableCell hMerge vMerge><P /></TableCell>
          </TableRow>
          <TableRow h="2cm">
            <TableCell><P>Five</P></TableCell>
            <TableCell><P>Six words here</P></TableCell>
            <TableCell><P>Seven</P></TableCell>
            <TableCell><P>Eight</P></TableCell>
          </TableRow>
        </Table>
      </GraphicFrame>
      <Shape key="cover" geometry="rect" fill="#808080" line="none"
        frame={{ x: "17.5cm", y: "8.25cm", width: "2cm", height: "1.5cm" }} />
    </Slide>
  </Presentation>
);
