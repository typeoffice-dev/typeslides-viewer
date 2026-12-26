// 「인쇄」 in the browser (viewer.md 「인쇄」): every choice of the dialog made by the keyboard, and what
// it does read from the pages of the document. The browser is one that shows no PDF inside a page,
// which is given the document as a file (web/print prints it in a frame of the page). The page
// publishes no accessibility tree, so the dialog is walked by Tab, which passes what cannot be used.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { check } from "../desktop/helpers.mjs";
import { isGrey, pdfPages } from "../lib/pdf.mjs";
import { usingPage } from "./page.mjs";
import { changedFrom, chord, digest, opened, primaryButton } from "./scenarios.mjs";

/// The papers of these prints, upright, in whole points.
const A4 = [595, 842];
const A3 = [842, 1191];

/// What the edges a printer leaves blank take of a wide paper's longer side (viewer.md 「인쇄」).
const WIDE_EDGES = 82;

/// The size a slide of the frames' deck has, in points.
const SLIDE = [960, 540];

/// The dialog's lists in their order, and the places of the values picked in them.
const SHAPE = { list: 0, slides: 0, handouts6: 4, notes: 6, outline: 7 };
const SLIDES = { list: 1, all: 0, current: 1, numbers: 2 };
const PAPER = { list: 2, a3: 0 };
const TURN = { list: 3, wide: 1 };
const COLOUR = { list: 4, colour: 0, grey: 1 };

/// Presses `key` `count` times, a frame of the page after each.
async function times(web, key, count) {
  for (let i = 0; i < count; i++) {
    await web.press(key);
    await sleep(60);
  }
}

/// Picks the value at `at` of the dialog's list `list`, the `before` things typed or ticked
/// before it standing over it. A pick leaves nothing focused, so the next Tab starts at the top.
async function pick(web, { list }, at, before = 0) {
  await times(web, "Tab", list + before + 1);
  await times(web, "Space", 1);
  await times(web, "ArrowDown", at + 1);
  await times(web, "Space", 1);
}

/// Opens 「인쇄」, answers it by `choose`, and reads the pages of the document it saves.
async function print(ctx, web, name, choose = async () => {}) {
  const base = await digest(web);
  await web.press(chord(ctx, "print"));
  await changedFrom(web, base, `the print dialog (${name})`);
  await choose();
  await sleep(400);
  const saved = web.page.waitForEvent("download", { timeout: 120000 });
  await web.click(...(await primaryButton(web, join(ctx.evidence, `web-print-${name}.png`))));
  const file = join(ctx.evidence, `web-print-${name}.pdf`);
  await (await saved).saveAs(file);
  const pages = pdfPages(readFileSync(file));
  ctx.rec.notes.push(`${name}: ${pages.length} pages of ${Math.round(pages[0].width)} × ${Math.round(pages[0].height)}`);
  return pages;
}

/// Holds the document to `count` pages of `paper`, lying wide or standing upright.
function holdPaper(pages, name, count, paper, wide) {
  const [w, h] = wide ? [paper[1], paper[0]] : paper;
  check(pages.length === count, `${name}: ${pages.length} pages, not ${count}`);
  for (const page of pages) {
    check(Math.round(page.width) === w && Math.round(page.height) === h, `${name}: a page of ${page.width} × ${page.height}, not ${w} × ${h}`);
  }
}

/// The slide on `page`: the widest box filled in one colour that is not the whole sheet.
function slideOn(page) {
  const boxes = page.paths.filter((p) => p.kind === "fill" && p.width < page.width - 1);
  return boxes.reduce((widest, box) => (box.width > widest.width ? box : widest));
}

/// The lines as large as `box` or a little smaller, all round it: a slide's frame.
function framesOf(page, box) {
  const near = (a, b) => Math.abs(a - b) <= 2.5;
  return page.paths.filter((p) => p !== box && near(p.width, box.width) && near(p.height, box.height) && Math.max(...p.colour) < 0.1);
}

/// How many runs of text on `page` read `words`.
const reads = (page, words) => page.texts.filter((t) => t.trim() === words).length;

const says = (page, words) => page.texts.join("").replace(/\s+/g, "").includes(words.replace(/\s+/g, ""));

export const printWebScenarios = [
  {
    id: "web/print-options",
    async run(ctx) {
      // Five slides, the fourth hidden, the third with a note.
      await usingPage(await opened(ctx, { deck: ctx.decks.frame }), async (web) => {
        await web.page.evaluate(() => Object.defineProperty(Navigator.prototype, "pdfViewerEnabled", { get: () => false }));
        await times(web, "ArrowDown", 2);
        await sleep(500);

        // As the dialog opens: the slides of the show in colour, as large as the paper takes them.
        const plain = await print(ctx, web, "plain");
        holdPaper(plain, "the slides", 4, A4, true);
        check(plain.some((page) => !isGrey(page)), "the slides are printed without their colours");
        check(!plain.some((page) => says(page, "분기별 매출")), "the hidden slide is printed");
        const fitted = slideOn(plain[0]);
        check(Math.abs(fitted.width - (A4[1] - WIDE_EDGES)) < 1.5, `a slide ${fitted.width} wide is not fitted to the paper`);
        check(framesOf(plain[0], fitted).length === 0, "a slide has a frame nobody asked for");

        // The paper, the colour, and three check boxes, all judged on the same pages.
        const chosen = await print(ctx, web, "chosen", async () => {
          await pick(web, PAPER, PAPER.a3);
          await pick(web, COLOUR, COLOUR.grey);
          // 「용지에 맞게 크기 조정」 off, 「슬라이드 테두리」 and 「숨긴 슬라이드 인쇄」 on; the numbers
          // of a handout between them cannot be used.
          await times(web, "Tab", COLOUR.list + 2);
          await times(web, "Space", 1);
          for (let i = 0; i < 2; i++) {
            await times(web, "Tab", 1);
            await times(web, "Space", 1);
          }
        });
        holdPaper(chosen, "the slides chosen", 5, A3, true);
        check(chosen.every(isGrey), "a slide in greys has a colour");
        check(says(chosen[3], "분기별 매출"), "the hidden slide is not the fourth page");
        for (const [at, page] of chosen.entries()) {
          const slide = slideOn(page);
          check(Math.abs(slide.width - SLIDE[0]) < 1 && Math.abs(slide.height - SLIDE[1]) < 1, `slide ${at + 1} is ${slide.width} × ${slide.height}, not its own size`);
          check(framesOf(page, slide).length > 0, `slide ${at + 1} has no frame`);
        }

        // A handout stands upright and numbers its slides; without the numbers each is gone once.
        const numbered = await print(ctx, web, "handout", () => pick(web, SHAPE, SHAPE.handouts6));
        holdPaper(numbered, "the handout", 1, A3, false);
        const bare = await print(ctx, web, "handout-bare", async () => {
          // Past the lists, the size and the frames.
          await times(web, "Tab", COLOUR.list + 4);
          await times(web, "Space", 1);
        });
        holdPaper(bare, "the handout without numbers", 1, A3, false);
        for (let n = 1; n <= 5; n++) {
          const [there, gone] = [reads(numbered[0], `${n}`), reads(bare[0], `${n}`)];
          check(there === gone + 1, `slide ${n} of the handout: its number stands ${there} times with the numbers and ${gone} times without`);
        }

        // The notes page of the slide shown.
        const notes = await print(ctx, web, "notes", async () => {
          await pick(web, SHAPE, SHAPE.notes);
          await pick(web, SLIDES, SLIDES.current);
        });
        holdPaper(notes, "the notes", 1, A3, false);
        check(says(notes[0], "전년 대비 수치를 먼저 말한다."), `the note is not on its page: ${notes[0].texts.join(" ")}`);

        // The outline of the slides named, on a paper turned wide, in the order they are named.
        const outline = await print(ctx, web, "outline", async () => {
          await pick(web, SHAPE, SHAPE.outline);
          await pick(web, SLIDES, SLIDES.numbers);
          await times(web, "Tab", SLIDES.list + 2);
          await web.page.keyboard.type("5, 3");
          // From the field over the paper to the turn.
          await times(web, "Tab", 2);
          await times(web, "Space", 1);
          await times(web, "ArrowDown", TURN.wide + 1);
          await times(web, "Space", 1);
        });
        holdPaper(outline, "the outline", 1, A3, true);
        const read = outline[0].texts.join("").replace(/\s+/g, "");
        const [later, earlier] = [read.indexOf("다음분기계획"), read.indexOf("분기실적")];
        check(later >= 0 && earlier > later, `the outline does not name slide 5 before slide 3: ${read}`);
        check(!read.includes("전년대비수치를"), "the outline has a note on it");
      });
    },
  },
];
