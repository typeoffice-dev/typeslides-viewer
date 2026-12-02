import {
  GraphicFrame, Group, P, Shape, Slide, Table, TableCell, TableColumn, TableRow,
} from "@slideglance/components";

// Shapes stating locks edit mode keeps: a rounded rectangle that neither turns nor takes its
// adjust handle, one that keeps its proportions, one that does not move, one that cannot be
// selected lying over a free one, a two by two table whose first row is one merged cell, and a
// group locked against selection whose member lies over the free shape.
export default function Locks() {
  return (
    <Slide layout="blank" key="locks">
      <Shape key="fixed" geometry="roundRect" fill={{ scheme: "accent1" }} line="none"
             nvSpPr={{ cNvSpPr: { spLocks: { noRot: true, noAdjustHandles: true } } }}
             frame={{ x: "1in", y: "1in", width: "2in", height: "1in" }} />
      <Shape key="aspect" geometry="rect" fill={{ scheme: "accent2" }} line="none"
             nvSpPr={{ cNvSpPr: { spLocks: { noChangeAspect: true } } }}
             frame={{ x: "4in", y: "1in", width: "2in", height: "1in" }} />
      <Shape key="pinned" geometry="rect" fill={{ scheme: "accent3" }} line="none"
             nvSpPr={{ cNvSpPr: { spLocks: { noMove: true } } }}
             frame={{ x: "7in", y: "1in", width: "2in", height: "1in" }} />
      <Shape key="under" geometry="rect" fill={{ scheme: "accent4" }} line="none"
             frame={{ x: "10in", y: "1in", width: "2in", height: "1in" }} />
      <Shape key="glass" geometry="rect" fill={{ scheme: "accent5" }} line="none"
             nvSpPr={{ cNvSpPr: { spLocks: { noSelect: true } } }}
             frame={{ x: "10.5in", y: "1.25in", width: "1in", height: "0.5in" }} />
      <GraphicFrame key="table" frame={{ x: "1in", y: "3.5in", width: "6in", height: "2in" }}>
        <Table>
          <TableColumn w="3in" />
          <TableColumn w="3in" />
          <TableRow h="1in">
            <TableCell gridSpan={2}><P>Merged</P></TableCell>
            <TableCell hMerge><P></P></TableCell>
          </TableRow>
          <TableRow h="1in">
            <TableCell><P>Left</P></TableCell>
            <TableCell><P>Right</P></TableCell>
          </TableRow>
        </Table>
      </GraphicFrame>
      <Group key="sealed" nvGrpSpPr={{ cNvGrpSpPr: { grpSpLocks: { noSelect: true } } }}
             frame={{ x: "10.1in", y: "1.1in", width: "0.3in", height: "0.8in" }}>
        <Shape key="seal" geometry="rect" fill={{ scheme: "accent6" }} line="none"
               frame={{ x: "10.1in", y: "1.1in", width: "0.3in", height: "0.8in" }} />
      </Group>
    </Slide>
  );
}
