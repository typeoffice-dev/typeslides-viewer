import { P, Picture, Slide, TextBox, Title } from "@slideglance/components";

export default function One() {
  return (
    <Slide layout="title-content" key="one">
      <Title>분기 보고</Title>
      <TextBox key="note" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "4cm" }}>
        <P>매출 증가</P>
      </TextBox>
      <Picture key="logo" src="img/a.png" geometry="rect"
               frame={{ x: "24cm", y: "5cm", width: "5cm", height: "5cm" }} />
    </Slide>
  );
}
