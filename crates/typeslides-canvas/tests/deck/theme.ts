// The deck's theme values: colors, fonts and formats.
import type { OfficeStyleSheetProps } from "@slideglance/components";

const rgb = (val: string) => ({ srgbClr: { val } });
const placeholderColor = { schemeClr: { val: "phClr" as const } };

export const corporateTheme: OfficeStyleSheetProps = {
  name: "Corporate",
  themeElements: {
    clrScheme: {
      name: "Corporate",
      dk1: rgb("1A1A1A"),
      lt1: rgb("FFFFFF"),
      dk2: rgb("1F4E79"),
      lt2: rgb("EDEFF2"),
      accent1: rgb("1F4E79"),
      accent2: rgb("ED7D31"),
      accent3: rgb("A5A5A5"),
      accent4: rgb("FFC000"),
      accent5: rgb("5B9BD5"),
      accent6: rgb("70AD47"),
      hlink: rgb("0563C1"),
      folHlink: rgb("954F72"),
    },
    fontScheme: {
      name: "Corporate",
      majorFont: { latin: { typeface: "Slideglance Test Mtx Sample" }, ea: { typeface: "" }, cs: { typeface: "" } },
      minorFont: { latin: { typeface: "Slideglance Test Mtx Sample" }, ea: { typeface: "" }, cs: { typeface: "" } },
    },
    fmtScheme: {
      name: "Corporate",
      fillStyleLst: { solidFill: [placeholderColor, placeholderColor, placeholderColor] },
      lnStyleLst: {
        ln: [
          { w: "0.5pt", solidFill: placeholderColor },
          { w: "1pt", solidFill: placeholderColor },
          { w: "1.5pt", solidFill: placeholderColor },
        ],
      },
      effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
      bgFillStyleLst: { solidFill: [placeholderColor, placeholderColor, placeholderColor] },
    },
  },
};
