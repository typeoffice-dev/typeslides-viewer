// The master every example and pattern is built with. Its slide layouts are named after
// their type, so a slide names the kind of layout it needs: title, obj, twoObj, secHead,
// titleOnly, blank, picTx.
import { Layout, Master, Shape, Theme } from "@slideglance/components";
import { exampleTheme } from "./theme";

const title = { x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm" } as const;
const body = { x: "1.27cm", y: "4.45cm", width: "31.33cm", height: "12.6cm" } as const;
const left = { x: "1.27cm", y: "4.45cm", width: "15.4cm", height: "12.6cm" } as const;
const right = { x: "17.2cm", y: "4.45cm", width: "15.4cm", height: "12.6cm" } as const;

export function ExampleMaster() {
  return (
    <Master id="example">
      <Theme {...exampleTheme} />
      <Shape key="title" placeholder={{ type: "title" }} frame={title} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }} frame={body} />
      <Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.27cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }}
             frame={{ x: "11.22cm", y: "17.66cm", width: "11.43cm", height: "1.01cm" }} />
      <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }}
             frame={{ x: "24.98cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Layout id="title" name="Title Slide" type="title">
        <Shape key="title" placeholder={{ type: "ctrTitle" }}
               frame={{ x: "4.23cm", y: "5.9cm", width: "25.4cm", height: "4.06cm" }} />
        <Shape key="subtitle" placeholder={{ type: "subTitle", idx: 1 }}
               frame={{ x: "4.23cm", y: "10.3cm", width: "25.4cm", height: "2.8cm" }} />
      </Layout>
      <Layout id="obj" name="Title and Content" type="obj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }} />
        <Shape key="date" placeholder={{ type: "dt", idx: 10 }} />
        <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} />
      </Layout>
      <Layout id="twoObj" name="Two Content" type="twoObj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="left" placeholder={{ type: "body", idx: 1 }} frame={left} />
        <Shape key="right" placeholder={{ type: "body", idx: 2 }} frame={right} />
      </Layout>
      <Layout id="secHead" name="Section Header" type="secHead">
        <Shape key="title" placeholder={{ type: "title" }}
               frame={{ x: "2.3cm", y: "4.75cm", width: "29.2cm", height: "7.9cm" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }}
               frame={{ x: "2.3cm", y: "12.7cm", width: "29.2cm", height: "4.2cm" }} />
      </Layout>
      <Layout id="titleOnly" name="Title Only" type="titleOnly">
        <Shape key="title" placeholder={{ type: "title" }} />
      </Layout>
      <Layout id="blank" name="Blank" type="blank" />
      <Layout id="picTx" name="Picture with Caption" type="picTx">
        <Shape key="title" placeholder={{ type: "title" }} frame={right} />
        <Shape key="picture" placeholder={{ type: "pic", idx: 1 }} frame={left} />
      </Layout>
    </Master>
  );
}
