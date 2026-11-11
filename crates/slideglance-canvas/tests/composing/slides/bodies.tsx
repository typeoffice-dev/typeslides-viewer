import {
  Box, GraphicFrame, P, Slide, Table, TableCell, TableColumn, TableRow, TextBox,
} from "@slideglance/components";

// One body of each kind edit mode composes into, each holding paragraphs written as one
// literal so a commit is one patch of it.
export default function Bodies() {
  return (
    <Slide layout="blank" key="bodies">
      <TextBox key="free" fill={{ scheme: "lt2" }}
               frame={{ x: "1cm", y: "1cm", width: "9cm", height: "3cm" }}>
        <P>Plain words here.</P>
        <P>한글 문단입니다.</P>
      </TextBox>
      <TextBox key="shrink" fill={{ scheme: "lt2" }}
               shape={{ txBody: { bodyPr: { normAutofit: true } } }}
               frame={{ x: "11cm", y: "1cm", width: "6cm", height: "2.2cm" }}>
        <P>Two lines fill this box to the brim.</P>
      </TextBox>
      <TextBox key="grow" fill={{ scheme: "accent4" }}
               shape={{ txBody: { bodyPr: { spAutoFit: true } } }}
               frame={{ x: "18cm", y: "1cm", width: "6cm", height: "1cm" }}>
        <P>One line grows</P>
      </TextBox>
      <TextBox key="eavert" fill={{ scheme: "lt2" }}
               shape={{ txBody: { bodyPr: { vert: "eaVert" } } }}
               frame={{ x: "25cm", y: "1cm", width: "2cm", height: "8cm" }}>
        <P>縦書きの文</P>
      </TextBox>
      <TextBox key="vert" fill={{ scheme: "lt2" }}
               shape={{ txBody: { bodyPr: { vert: "vert" } } }}
               frame={{ x: "28cm", y: "1cm", width: "2cm", height: "8cm" }}>
        <P>세로 글자</P>
      </TextBox>
      <TextBox key="vert270" fill={{ scheme: "lt2" }}
               shape={{ txBody: { bodyPr: { vert: "vert270" } } }}
               frame={{ x: "31cm", y: "1cm", width: "2cm", height: "8cm" }}>
        <P>竖排文字</P>
      </TextBox>
      <TextBox key="turned" fill={{ scheme: "lt2" }}
               shape={{ spPr: { xfrm: { rot: "30deg" } } }}
               frame={{ x: "2cm", y: "6cm", width: "8cm", height: "2.5cm" }}>
        <P>Turned words</P>
      </TextBox>
      <GraphicFrame key="table" frame={{ x: "12cm", y: "6cm", width: "10cm", height: "2cm" }}>
        <Table>
          <TableColumn w="5cm" />
          <TableColumn w="5cm" />
          <TableRow h="1cm">
            <TableCell><P>Cell</P></TableCell>
            <TableCell><P>表格</P></TableCell>
          </TableRow>
          <TableRow h="1cm">
            <TableCell><P>Row</P></TableCell>
            <TableCell><P>表格文字</P></TableCell>
          </TableRow>
        </Table>
      </GraphicFrame>
      <Box key="row" position="absolute" inset="12cm auto auto 1cm" width="20cm" height="3cm"
           flexDirection="row" gap="1cm">
        <TextBox key="first" fill={{ scheme: "lt2" }} width="8cm" height="3cm">
          <P>Item words</P>
        </TextBox>
        <TextBox key="second" fill={{ scheme: "accent5" }} width="8cm" height="3cm">
          <P>Beside it</P>
        </TextBox>
      </Box>
      <TextBox key="scripts" fill={{ scheme: "lt2" }}
               frame={{ x: "23cm", y: "11cm", width: "10cm", height: "7cm" }}>
        <P>한국어 문장</P>
        <P>简体中文句子</P>
        <P>繁體中文句子</P>
        <P>日本語の文章</P>
      </TextBox>
      <Box key="fits" position="absolute" inset="16cm auto auto 1cm" width="20cm" height="2.5cm"
           flexDirection="row" gap="1cm">
        <TextBox key="itemshrink" fill={{ scheme: "lt2" }} width="6cm" height="1.5cm"
                 shape={{ txBody: { bodyPr: { normAutofit: true } } }}>
          <P>Shrinking item</P>
        </TextBox>
        <TextBox key="itemgrow" fill={{ scheme: "accent4" }} width="6cm"
                 shape={{ txBody: { bodyPr: { spAutoFit: true } } }}>
          <P>Growing item</P>
        </TextBox>
        <TextBox key="itemafter" fill={{ scheme: "accent5" }} width="4cm" height="1cm">
          <P>After</P>
        </TextBox>
      </Box>
      <TextBox key="paragraphs" fill={{ scheme: "lt2" }}
               frame={{ x: "23cm", y: "17.6cm", width: "10cm", height: "1.4cm" }}>
        <P>First words</P>
        <P align="r" lineSpacing="150%">Second words</P>
      </TextBox>
    </Slide>
  );
}
