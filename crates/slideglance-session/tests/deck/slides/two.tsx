import { P, Slide, TextBox, Title } from "@slideglance/components";

const items = ["국내", "해외"];

export default function Two() {
  return (
    <Slide layout="title-content" key="two">
      <Title>지역별 현황</Title>
      {/* note */}
      <TextBox key="box" frame={{ x: "3cm", y: "6cm", width: "12cm", height: "6cm" }}>
        {items.map((item) => (
          <P key={item}>{item}</P>
        ))}
      </TextBox>
    </Slide>
  );
}
