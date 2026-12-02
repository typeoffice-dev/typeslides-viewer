import { Layout, Master, Shape, Theme } from "@slideglance/components";
import { corporateTheme } from "../theme";

export function CorporateMaster() {
  return (
    <Master id="corporate" textStyles={{ title: { levels: [{ size: "40pt", latin: "+mj-lt" }] } }}>
      <Theme {...corporateTheme} />
      <Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm" }} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }}
             frame={{ x: "1.27cm", y: "4.45cm", width: "31.33cm", height: "12.6cm" }} />
      <Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.27cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }}
             frame={{ x: "11.22cm", y: "17.66cm", width: "11.43cm", height: "1.01cm" }} />
      <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }}
             frame={{ x: "24.98cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Layout id="title-content" name="제목 및 내용" type="obj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }} />
        <Shape key="date" placeholder={{ type: "dt", idx: 10 }} />
        <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} />
      </Layout>
    </Master>
  );
}
