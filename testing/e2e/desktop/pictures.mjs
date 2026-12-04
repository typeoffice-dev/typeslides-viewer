// Linked pictures on the desktop (builder architecture.md 「링크한 그림」): a picture linking a file
// beside the presentation draws that file, as PowerPoint draws a reachable link without asking; a
// link to a file that is not there draws the frame with the red cross, and so does a link to a share,
// which the viewer never opens. Read from the slide show's whole-screen frame.

import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readPng } from "../lib/png.mjs";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, check, settle, start, using } from "./helpers.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// The point of the window's whole-screen show at the centre of the slide box [x, y, w, h] in cm
/// of the 33.867 by 19.05 cm slide.
function onSlide(frame, [x, y, w, h]) {
  const [fx, fy, fw, fh] = frame;
  const scale = Math.min(fw / 33.867, fh / 19.05);
  const left = fx + (fw - 33.867 * scale) / 2;
  const top = fy + (fh - 19.05 * scale) / 2;
  return [left + (x + w / 2) * scale, top + (y + h / 2) * scale];
}

/// The pixel of a window capture at the screen point (x, y) of the window `w`.
function pixel(png, w, x, y) {
  const scale = png.width / w.frame[2];
  const px = Math.round((x - w.frame[0]) * scale);
  const py = Math.round((y - w.frame[1]) * scale);
  const i = (py * png.width + px) * 4;
  return [png.data[i], png.data[i + 1], png.data[i + 2]];
}

/// Whether the 6 by 6 cm box at (x, 2) cm shows the frame of a link reaching no file: its red
/// cross in the top left, the rest of the box white.
function brokenFrame(png, w, x) {
  let red = 0;
  for (let dx = 0; dx <= 1.2; dx += 0.05) {
    for (let dy = 0; dy <= 1.2; dy += 0.05) {
      const [r, g, b] = pixel(png, w, ...onSlide(w.frame, [x + 0.1 + dx, 2.1 + dy, 0, 0]));
      if (r > 200 && g < 60 && b < 60) red++;
    }
  }
  const [r, g, b] = pixel(png, w, ...onSlide(w.frame, [x + 1, 6, 4, 1]));
  return red > 0 && r > 240 && g > 240 && b > 240;
}

export const pictureScenarios = [
  {
    id: "desktop/linked-pictures",
    async run(ctx) {
      if (!ctx.cli) throw new StepError(ctx.cliMissing);
      const decks = ctx.folder("linked-decks");
      const source = ctx.copy(ctx.decks.quarterly, DECK_NAME);
      const pptx = join(decks, "quarterly.pptx");
      const fonts = ctx.lane?.fonts ?? ctx.fonts;
      execFileSync(ctx.cli, ["export", source, pptx], { env: { ...process.env, TYPECORE_FONTS: fonts }, stdio: "pipe" });
      execFileSync("python3", ["-I", join(HERE, "linked_decks.py"), pptx, decks], { stdio: "pipe" });
      const evidence = join(ctx.evidence, "linked-pictures");
      mkdirSync(evidence, { recursive: true });
      await using(await start(ctx, { args: [join(decks, "linked.pptx")] }), async (app) => {
        await settle(1500);
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        const w = await app.until("the show on the whole screen", async () => {
          const now = await app.window();
          return now.ok && now.frame[2] > 1200 ? now : null;
        });
        await settle(1000);
        await app.key(KEY_CODES.Num1, [], "1");
        await app.key(KEY_CODES.Enter, [], "Return");
        await app.waitFor({ role: "AXImage", name: "슬라이드 1" }, "slide 1", 15000);
        await settle(1000);
        const shot = await app.capture(join(evidence, "slide-1.png"));
        const png = readPng(shot.file);
        const [r, g, b] = pixel(png, w, ...onSlide(w.frame, [2, 2, 6, 6]));
        // The capture is in the display's colours: 1EB43C reads near 56B04E.
        check(g > 150 && g > r + 50 && g > b + 50, `the reachable link drew ${[r, g, b]}, not its green file`);
        check(brokenFrame(png, w, 10), "the missing file did not draw the frame");
        check(brokenFrame(png, w, 18), "the share link did not draw the frame");
        await app.key(KEY_CODES.Escape, [], "Esc");
      });
    },
  },
];
