// Links the pointer follows by coming onto them (`a:hlinkHover`, viewer.md 「하이퍼링크와 동작」),
// with the system's own pointer: a move of the show is followed without a press, slides whose
// links lead to each other come to rest under a pointer that stays, and a file and a program
// are asked about after a press alone. The decks are the link decks of links.mjs with the link
// over the right half of a slide (desktop/link_decks.py); the show runs on a display added for
// the scenario.

import { StepError } from "./app.mjs";
import { KEY_CODES, settle } from "./helpers.mjs";
import { answer, onLink, pressUntil, seedSettings, writeDecks } from "./links.mjs";
import { SCREEN } from "./presenter.mjs";

/// How long a slide has to stay for the show to be held at rest under the pointer.
const REST_MS = 3000;

/// The screen point `share` of the window `win` across and half way down.
function across(win, share) {
  const [x, y, w, h] = win.bounds;
  return [x + w * share, y + h / 2];
}

/// The slide `number` as the show publishes it.
function slide(ctx, number) {
  return { role: "AXButton", name: ctx.t("viewer-slides-shown", { number }) };
}

/// Holds that the show stays on the slide `number` for [`REST_MS`].
async function staysOn(ctx, app, number, what) {
  await app.waitFor(slide(ctx, number), what);
  const until = Date.now() + REST_MS;
  while (Date.now() < until) {
    await settle(300);
    if (!(await app.find(slide(ctx, number)))) throw new StepError(`${what}: the show left slide ${number}`);
  }
}

export const hoverLinkScenarios = [
  {
    id: "desktop/hover-links",
    async run(ctx) {
      const display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        const { decks } = writeDecks(ctx, "hover-link-decks");
        const home = ctx.folder("home-hover-links");
        seedSettings(home);

        // The third and the fifth slide lead to each other under the same place.
        await onLink(ctx, home, decks, "hover-jumps", async (app, win) => {
          const off = across(win, 0.25);
          const on = across(win, 0.75);
          await app.pointer(off[0], off[1], false, "the pointer beside the link");
          await staysOn(ctx, app, 3, "the slide that holds the link");
          await app.pointer(on[0], on[1], false, "the pointer onto the link");
          await staysOn(ctx, app, 5, "the slide the link leads to, the pointer at rest on its own link");
          await app.pointer(on[0] + 12, on[1] + 8, false, "the pointer moving inside the link");
          await staysOn(ctx, app, 5, "the same slide while the pointer moves inside its link");
          await app.pointer(off[0], off[1], false, "the pointer off the link");
          await app.pointer(on[0], on[1], false, "the pointer onto the link again");
          await app.waitFor(slide(ctx, 3), "the slide its link leads back to");
          await app.key(KEY_CODES.Escape);
        });

        // A file and a program: nothing by the pointer, the question or the notice by a press.
        for (const [name, title, button] of [
          ["hover-file", "viewer-link-file-title", "viewer-link-cancel"],
          ["hover-program", "viewer-link-program-title", "viewer-link-ok"],
        ]) {
          await onLink(ctx, home, decks, name, async (app, win) => {
            const off = across(win, 0.25);
            const on = across(win, 0.75);
            const asked = { role: "AXStaticText", contains: ctx.t(title) };
            await app.pointer(off[0], off[1], false, "the pointer beside the link");
            await app.pointer(on[0], on[1], false, "the pointer onto the link");
            await staysOn(ctx, app, 3, "the slide that holds the link");
            if (await app.find(asked)) throw new StepError(`「${ctx.t(title)}」 came without a press`);
            await pressUntil(ctx, app, on, asked, `「${ctx.t(title)}」 after the press`);
            await answer(ctx, app, ctx.t(button), ctx.t(title));
            await app.key(KEY_CODES.Escape);
          });
        }
      } finally {
        await display.stop();
      }
    },
  },
];
