// The composing deck's theme values: colors, fonts and formats, in a face of the app font set.
import type { OfficeStyleSheetProps } from "@slideglance/components";

export const composingTheme: OfficeStyleSheetProps = {
  name: "Corporate",
  themeElements: {
    clrScheme: {
      name: "Corporate",
      dk1: { srgbClr: { val: "1A1A1A" } },
      lt1: { srgbClr: { val: "FFFFFF" } },
      dk2: { srgbClr: { val: "1F4E79" } },
      lt2: { srgbClr: { val: "EDEFF2" } },
      accent1: { srgbClr: { val: "1F4E79" } },
      accent2: { srgbClr: { val: "ED7D31" } },
      accent3: { srgbClr: { val: "A5A5A5" } },
      accent4: { srgbClr: { val: "FFC000" } },
      accent5: { srgbClr: { val: "5B9BD5" } },
      accent6: { srgbClr: { val: "70AD47" } },
      hlink: { srgbClr: { val: "0563C1" } },
      folHlink: { srgbClr: { val: "954F72" } },
    },
    fontScheme: {
      name: "Corporate",
      majorFont: { latin: { typeface: "Liberation Sans" }, ea: { typeface: "" }, cs: { typeface: "" } },
      minorFont: { latin: { typeface: "Liberation Sans" }, ea: { typeface: "" }, cs: { typeface: "" } },
    },
    fmtScheme: {
      name: "Corporate",
      fillStyleLst: { solidFill: [{ schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }] },
      lnStyleLst: {
        ln: [
          { w: "0.5pt", solidFill: { schemeClr: { val: "phClr" } } },
          { w: "1pt", solidFill: { schemeClr: { val: "phClr" } } },
          { w: "1.5pt", solidFill: { schemeClr: { val: "phClr" } } },
        ],
      },
      effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
      bgFillStyleLst: { solidFill: [{ schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }] },
    },
  },
};
