import { Notes, P, Slide, TextBox, Title } from "@slideglance/components";

export default function Words() {
  return (
    <Slide layout="title-content" key="words">
      <Title>Quarterly report</Title>
      <TextBox key="note" frame={{ x: "2cm", y: "5cm", width: "9cm", height: "6cm" }}>
        <P>Sales grew in every region this quarter, led by the north.</P>
        <P>Costs held.</P>
      </TextBox>
      <TextBox key="aside" frame={{ x: "14cm", y: "5cm", width: "12cm", height: "2cm" }}>
        <P>One line</P>
      </TextBox>
      <Notes>
        <P>Open with the regions.</P>
      </Notes>
    </Slide>
  );
}
