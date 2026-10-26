// The fonts report on the desktop (viewer.md 「상태와 문구」 글꼴 대체): a PPTX file whose embedded
// face cannot be read opens with 「글꼴 대체 n」 in the status bar, and pressing it opens the
// popover that names the face with why it was not read; a second press closes it.

import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { join } from "node:path";
import { DECK_NAME, check, position, settle, start, using } from "./helpers.mjs";

/// The status bar's right group up to the zoom control, which the frame and the capture share. Its left texts name the
/// deck's slide count and its fonts, which differ from the frame's examples, and the popover's
/// rows are the frame's example names: both are checked by what the window publishes.
const STATUS_BAR = [[600, 973, 750, 27]];

const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// The typeface the scenario embeds.
const FACE = "SG Unread Face";

/// Rewrites the PPTX `file` in place so its themes set body text in `face` and its presentation
/// embeds `face` as a part that is an Embedded OpenType container around bytes that are no
/// font, with `embedTrueTypeFonts` on: the face is listed and does not read
/// (`UnreadReason::Malformed`), so the body text is drawn in another face.
function embedUnreadableFace(file, face) {
  const script = `
import struct, sys, zipfile
path, face = sys.argv[1], sys.argv[2]
payload = b"not a font"
eot = struct.pack("<IIII", 36 + len(payload), len(payload), 0x00020002, 0) + bytes(18) + struct.pack("<H", 0x504C) + payload
with zipfile.ZipFile(path) as z:
    parts = [(i, z.read(i.filename)) for i in z.infolist()]
out = []
for info, data in parts:
    name = info.filename
    if name == "[Content_Types].xml":
        text = data.decode("utf-8")
        assert 'Extension="fntdata"' not in text
        text = text.replace("<Default ", '<Default Extension="fntdata" ContentType="application/x-fontdata"/><Default ', 1)
        data = text.encode("utf-8")
    elif name == "ppt/_rels/presentation.xml.rels":
        text = data.decode("utf-8")
        rel = '<Relationship Id="rIdSgUnread" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/font" Target="fonts/font1.fntdata"/>'
        data = text.replace("</Relationships>", rel + "</Relationships>").encode("utf-8")
    elif name.startswith("ppt/theme/theme") and name.endswith(".xml"):
        text = data.decode("utf-8")
        mark = '<a:minorFont><a:latin typeface="'
        start = text.index(mark) + len(mark)
        end = text.index('"', start)
        data = (text[:start] + face + text[end:]).encode("utf-8")
    elif name == "ppt/presentation.xml":
        text = data.decode("utf-8")
        assert "embeddedFontLst" not in text
        text = text.replace("<p:presentation ", '<p:presentation embedTrueTypeFonts="1" ', 1)
        notes = text.index("<p:notesSz ")
        end = text.index("/>", notes) + 2
        lst = '<p:embeddedFontLst><p:embeddedFont><p:font typeface="%s"/><p:regular r:id="rIdSgUnread"/></p:embeddedFont></p:embeddedFontLst>' % face
        data = (text[:end] + lst + text[end:]).encode("utf-8")
    out.append((name, data))
out.append(("ppt/fonts/font1.fntdata", eot))
with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
    for name, data in out:
        z.writestr(name, data)
`;
  execFileSync("python3", ["-I", "-c", script, file, face]);
}

export const fontsScenarios = [
  {
    id: "desktop/fonts-unread",
    async run(ctx) {
      const folder = ctx.folder("fonts-unread");
      const file = join(folder, `${DECK_NAME}.pptx`);
      copyFileSync(ctx.decks.featurePptx, file);
      embedUnreadableFace(file, FACE);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await app.until("the PPTX slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        const prefix = ctx.t("viewer-status-fonts-substituted", { count: 0 }).replace(/\s*0$/, "");
        const indicator = await app.until("「글꼴 대체 n」 in the status bar", () =>
          app.find({ role: "AXButton", contains: prefix }),
        );
        const name = indicator.title || indicator.description;
        ctx.rec.notes.push(`indicator: ${name}`);
        await app.press({ role: "AXButton", name });
        const reason = ctx.t("viewer-fonts-unread-malformed");
        const row = ctx.t("viewer-fonts-unread-row", { name: FACE, reason });
        await app.until(`the popover's row 「${row}」`, async () => (await app.texts()).some((t) => t.text === row));
        const texts = (await app.texts()).map((t) => t.text);
        for (const heading of [ctx.t("viewer-fonts-substituted-title"), ctx.t("viewer-fonts-unread-title")]) {
          check(texts.includes(heading), `the popover has no 「${heading}」`);
        }
        const drawnIn = texts.find((t) => t.startsWith(`${FACE} → `));
        check(drawnIn, `the popover names no face ${FACE} was drawn in`);
        ctx.rec.notes.push(`row: ${drawnIn}`);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-fonts-unread.png"));
        for (const frame of ["뷰어 · 글꼴 대체", "뷰어 · 글꼴 대체 · 읽지 못한 글꼴"]) {
          await ctx.compare(ctx.rec, shot, frame, {
            regions: STATUS_BAR,
          // Measured 7.2%: over this narrow strip each block weighs more, and the frame draws
          // 「노트」 · 「메모」 for a deck with comments where the feature PPTX has none.
          tolerance: 0.09,
            reason: `${TEXT_REASON}; the status bar's right group up to the zoom control, whose percentage follows the window's fit`,
          });
        }
        // A second press closes it.
        await app.press({ role: "AXButton", name });
        await app.until("the popover to close", async () => !(await app.texts()).some((t) => t.text === row));
      });
    },
  },
];
