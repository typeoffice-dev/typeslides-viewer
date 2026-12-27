// Korean composition on the web page, in the order Chrome's own input method path delivers it
// (`Input.imeSetComposition` and `Input.insertText` drive Blink's composition: compositionstart,
// compositionupdate, input with isComposing, compositionend). eframe's text agent turns those
// into egui's `Ime` events; the find field, which every web page has, shows what it made of them:
// 「한글」 composed syllable by syllable must leave the same field as 「한글」 inserted at once, and
// neither a doubled nor a dropped last syllable may appear (the field draws its text, so the
// pages' pixels differ when it does).

import { setTimeout as sleep } from "node:timers/promises";
import { changedFrom, chord, digest, opened } from "./scenarios.mjs";
import { usingPage } from "./page.mjs";

/// What a composition's events look like in the page, in order, for the scenario's notes.
const RECORD = () => {
  window.__ime = [];
  for (const type of ["compositionstart", "compositionupdate", "compositionend", "input"]) {
    document.addEventListener(
      type,
      (e) => window.__ime.push(`${type}:${e.data ?? ""}${e.isComposing ? "*" : ""}`),
      true,
    );
  }
};

/// The digests the page shows over `ms`, sorted: the find field's caret blinks, so one picture
/// of a field can hold the caret or not, and a field is told by the pictures of both phases.
async function phases(web, ms = 2500) {
  const seen = new Set();
  const end = Date.now() + ms;
  while (Date.now() < end) {
    seen.add(await digest(web));
    await sleep(100);
  }
  return [...seen].sort().join(" ");
}

/// Tab while a syllable composes, in the order Chrome 151 on macOS 26 fires it with the system's
/// Korean 2-set input method: keydown Tab with key code 229 while composing, compositionend,
/// keyup Tab, keydown Tab with key code 9, keyup Tab. The syllable stays in its field once and
/// the focus goes where a Tab after the same letter inserted whole takes it, forwards and, with
/// Shift, backwards; it stays in the app.
async function tabAfter(ctx, composed, shift) {
  let shown;
  await usingPage(await opened(ctx), async (web) => {
    const page = web.page;
    const cdp = await web.context.newCDPSession(page);
    const tab = (type, code) =>
      cdp.send("Input.dispatchKeyEvent", { type, key: "Tab", code: "Tab", windowsVirtualKeyCode: code, modifiers: shift ? 8 : 0 });
    const focused = () => page.evaluate(() => document.activeElement?.tagName);
    const base = await digest(web);
    await web.press(chord(ctx, "find"));
    await changedFrom(web, base, "opening the find field");
    if (composed) {
      await cdp.send("Input.imeSetComposition", { text: "한", selectionStart: 1, selectionEnd: 1 });
    } else {
      await cdp.send("Input.insertText", { text: "한" });
    }
    await sleep(300);
    if ((await focused()) !== "INPUT") throw new Error("the find field does not have the keyboard");
    const typed = await digest(web);
    if (composed) {
      await tab("rawKeyDown", 229);
      await cdp.send("Input.insertText", { text: "한" });
      await tab("keyUp", 9);
    }
    await tab("rawKeyDown", 9);
    await tab("keyUp", 9);
    shown = await changedFrom(web, typed, "Tab from the find field");
    const now = await focused();
    if (now !== "CANVAS") throw new Error(`after Tab the focus is on ${now}, not in the app`);
  });
  return shown;
}

export const imeHangulScenarios = [
  {
    id: "web/ime-tab",
    async run(ctx) {
      for (const shift of [false, true]) {
        const name = shift ? "Shift+Tab" : "Tab";
        if ((await tabAfter(ctx, true, shift)) !== (await tabAfter(ctx, false, shift))) {
          throw new Error(`${name} during a composition leaves another picture than ${name} after the letter inserted whole`);
        }
      }
    },
  },
  {
    id: "web/ime-hangul",
    async run(ctx) {
      await usingPage(await opened(ctx), async (web) => {
        const page = web.page;
        await page.evaluate(RECORD);
        const cdp = await web.context.newCDPSession(page);
        const compose = async (text) => {
          await cdp.send("Input.imeSetComposition", {
            text,
            selectionStart: text.length,
            selectionEnd: text.length,
          });
          await sleep(120);
        };
        const commit = async (text) => {
          await cdp.send("Input.insertText", { text });
          await sleep(120);
        };
        const base = await digest(web);
        await web.press(chord(ctx, "find"));
        await sleep(300);
        const empty = await changedFrom(web, base, "opening the find field");

        // The two-set sequence: each next consonant commits the syllable before it.
        for (const text of ["ㅎ", "하", "한"]) await compose(text);
        await commit("한");
        for (const text of ["ㄱ", "그", "글"]) await compose(text);
        await commit("글");
        await changedFrom(web, empty, "typing 「한글」 by composition");
        const composed = await phases(web);
        ctx.rec.notes.push(`events: ${(await page.evaluate(() => window.__ime)).join(" ")}`);

        // The same text inserted at once, in a field emptied the way a person empties it.
        await page.keyboard.press("Meta+a");
        await page.keyboard.press("Backspace");
        await sleep(300);
        if (!(await phases(web)).split(" ").includes(empty)) throw new Error("emptying the field leaves it as it opened");
        await page.keyboard.insertText("한글");
        await sleep(300);
        await changedFrom(web, empty, "inserting 「한글」");
        const inserted = await phases(web);
        if (inserted !== composed) throw new Error("「한글」 composed and 「한글」 inserted leave different fields");

        // A last syllable doubled or dropped would draw another text: the control shows the
        // pixels tell 「한글」 from 「한글글」.
        await page.keyboard.insertText("글");
        await sleep(300);
        const doubled = await phases(web);
        if (doubled === composed) throw new Error("the field does not tell a doubled syllable from a single one");
      });
    },
  },
];
