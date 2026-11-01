// Media in the show on the desktop (viewer.md 「보기」 미디어): on the example presentation's media
// slide, a press on the video plays it over the whole screen in QuickTime Player, which comes to
// the front as the system's player does; every media command (⌥P, ⌥Q, ⌥⇧Page Down, ⌥⇧Page Up,
// ⌥End, ⌥Home, ⌥↑, ⌥↓, ⌥U) acts on it as QuickTime Player reports, and its stop gives the window
// the keyboard back; a press on the sound plays it, leaves the show the keyboard, and its end
// closes its player; ending the show closes every player. What plays is read from QuickTime
// Player's scripting interface: its documents whose files the viewer wrote under its temporary
// folder. The media controls are drawn while the window has the pointer: the kittests and the web
// lane press them.

import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readPng } from "../lib/png.mjs";
import { StepError } from "./app.mjs";
import { DECK_NAME, KEY_CODES, check, chords, label, settle, start, using } from "./helpers.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

/// The media decks (media_decks.py) written from the example presentation exported by the
/// builder's CLI into a folder of the run, once.
export function mediaDecks(ctx) {
  if (ctx.mediaDecks) return ctx.mediaDecks;
  if (!ctx.sg) throw new StepError(ctx.sgMissing);
  const decks = ctx.folder("media-decks");
  const source = ctx.copy(ctx.decks.quarterly, DECK_NAME);
  const pptx = join(decks, "quarterly.pptx");
  // The desktop lane carries the font set in its lane, the web lane in the scenario's context.
  const fonts = ctx.lane?.fonts ?? ctx.fonts;
  execFileSync(ctx.sg, ["export", source, pptx], { env: { ...process.env, SLIDEGLANCE_FONTS: fonts }, stdio: "pipe" });
  execFileSync("python3", ["-I", join(HERE, "media_decks.py"), pptx, decks], { stdio: "pipe" });
  ctx.mediaDecks = decks;
  return decks;
}

/// Starts the show of `deck` from its first slide and goes to slide `n`; the window's frame.
async function showOn(app, n) {
  await settle(1500);
  await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
  const w = await app.until("the show on the whole screen", async () => {
    const now = await app.window();
    return now.ok && now.frame[2] > 1200 ? now : null;
  });
  await settle(1000);
  await app.key(KEY_CODES[`Num${n}`], [], String(n));
  await app.key(KEY_CODES.Enter, [], "Return");
  await app.waitFor({ role: "AXImage", name: `슬라이드 ${n}` }, `slide ${n}`, 15000);
  await settle(800);
  return w;
}

/// The example presentation's media slide, and its video's and sound's frames in cm of the
/// 33.867 by 19.05 cm slide (testing/decks/quarterly/slides/media.tsx of the builder).
const MEDIA_SLIDE = 4;
const CLIP = [9, 10, 8, 4.5];
const TONE = [18, 10, 1.5, 1.5];

/// Asks QuickTime Player about the documents the viewer opened: each one's file, whether it
/// plays, its point, its volume. QuickTime Player answers only while it runs; asking does not
/// start it.
function players() {
  const script = `
if application "QuickTime Player" is not running then return ""
tell application "QuickTime Player"
  set out to ""
  repeat with d in documents
    -- A document without a file (a recording, or a file already removed) has no path.
    try
      set p to POSIX path of (file of d)
      if p contains "slideglance-media" then
        set out to out & p & "|" & (playing of d) & "|" & (current time of d) & "|" & (audio volume of d) & "|" & (presenting of d) & linefeed
      end if
    end try
  end repeat
  return out
end tell`;
  const text = execFileSync("/usr/bin/osascript", ["-e", script]).toString().trim();
  return text
    .split("\n")
    .filter((l) => l.includes("|"))
    .map((l) => {
      const [file, playing, at, volume, presenting] = l.split("|");
      return {
        file,
        playing: playing === "true",
        at: Number(at.replace(",", ".")),
        volume: Number(volume.replace(",", ".")),
        presenting: presenting === "true",
      };
    });
}

/// The screen point of the centre of a frame in cm on the show's slide, the slide fitted to the
/// window's frame.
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

/// Whether the capture shows the click highlight's dashes (magenta and green) on the horizontal
/// edge at screen y `top`, within 60 points of x on either side.
function dashed(png, w, x, top) {
  const seen = new Set();
  for (let dx = -60; dx <= 60; dx += 0.5) {
    for (let dy = -1.5; dy <= 1.5; dy += 0.5) {
      const [r, g, b] = pixel(png, w, x + dx, top + dy);
      if (r > 150 && g < 90 && b > 150) seen.add("magenta");
      if (g > 200 && r < 130 && b < 130) seen.add("green");
    }
  }
  return seen.size === 2;
}

/// Posts the first chord of command `id`.
async function chord(ctx, app, id) {
  const [c] = chords(ctx, id);
  await app.key(c.code, c.mods, `${label(ctx, id)} (${c.mods.join("+")}+${c.key})`);
}

export const mediaScenarios = [
  {
    // The other media features, one deck each (media_decks.py): a transition's repeating
    // sound, a highlighted button's click and its sound, a video's captions drawn by the show,
    // linked media that is not there, the bookmark commands on a video with bookmarks, and an
    // animated GIF.
    id: "desktop/show-media-features",
    async run(ctx) {
      const decks = mediaDecks(ctx);
      const evidence = join(ctx.evidence, "show-media-features");
      mkdirSync(evidence, { recursive: true });
      // The transition into slide 5 plays its sound, which repeats until the next sound event.
      await using(await start(ctx, { args: [join(decks, "transition.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        await showOn(app, 5);
        await app.until("the transition's sound playing", async () => players().some((p) => p.file.endsWith(".wav") && p.playing));
        await app.key(KEY_CODES.Escape, [], "Esc");
        await app.until("the end of the show closed the sound", async () => players().length === 0, 10000);
      });
      // The highlighted button: outlined in magenta and green dashes while held, its sound on
      // the click.
      await using(await start(ctx, { args: [join(decks, "highlight.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, 4);
        const [x, y] = onSlide(w.frame, [25, 14, 6, 2]);
        const before = await app.capture(join(evidence, "highlight-before.png"));
        await app.driver.ask({ op: "button", x, y, down: true });
        await settle(400);
        const held = await app.capture(join(evidence, "highlight-held.png"));
        await app.driver.ask({ op: "button", x, y, down: false });
        const top = onSlide(w.frame, [25, 14, 6, 0])[1];
        check(!dashed(readPng(before.file), w, x, top), "the button at rest is outlined");
        check(dashed(readPng(held.file), w, x, top), "the button held is not outlined");
        await app.until("the click's sound playing", async () => players().some((p) => p.file.endsWith(".wav")));
      });
      // The captions of the video, drawn by the show at its lower edge while it plays.
      await using(await start(ctx, { args: [join(decks, "captions.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, 4);
        const clip = onSlide(w.frame, CLIP);
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        await app.waitFor({ role: "AXStaticText", value: "Quarterly results in one minute" }, "the caption", 10000);
        await chord(ctx, app, "media-stop");
      });
      // Linked media that is not there: nothing plays and the status line says so after the show.
      await using(await start(ctx, { args: [join(decks, "linked.pptx")] }), async (app) => {
        const w = await showOn(app, 4);
        const clip = onSlide(w.frame, CLIP);
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        await settle(1000);
        check(players().length === 0, "linked media that is not there played");
        await app.key(KEY_CODES.Escape, [], "Esc");
        await app.waitFor({ role: "AXStaticText", contains: "intro.mov" }, "the status line naming the linked media", 10000);
      });
      // The bookmark commands move the paused video to its bookmarks at 0.25 s and 0.75 s.
      await using(await start(ctx, { args: [join(decks, "bookmarks.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, 4);
        const clip = onSlide(w.frame, CLIP);
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        await app.until("the video open in QuickTime Player", async () => players().some((p) => p.file.endsWith(".mp4")));
        await chord(ctx, app, "media-play-pause");
        await app.until("⌥P paused the video", async () => players().some((p) => p.file.endsWith(".mp4") && !p.playing));
        const at = () => players().find((p) => p.file.endsWith(".mp4"))?.at ?? -1;
        // From wherever it paused, at most two presses reach the later bookmark.
        for (let i = 0; i < 2 && Math.abs(at() - 0.75) > 0.05; i++) {
          await chord(ctx, app, "media-next-bookmark");
          await settle(400);
        }
        check(Math.abs(at() - 0.75) < 0.05, `⌥End left the video at ${at()}, not at 0.75`);
        await chord(ctx, app, "media-previous-bookmark");
        await app.until("⌥Home moved it to 0.25", async () => Math.abs(at() - 0.25) < 0.05);
        await chord(ctx, app, "media-next-bookmark");
        await app.until("⌥End moved it to 0.75", async () => Math.abs(at() - 0.75) < 0.05);
        await chord(ctx, app, "media-stop");
        await app.until("⌥Q closed the video's player", async () => !players().some((p) => p.file.endsWith(".mp4")));
      });
      // The animated GIF changes from red to green.
      await using(await start(ctx, { args: [join(decks, "gif.pptx")] }), async (app) => {
        const w = await showOn(app, 4);
        const [x, y] = onSlide(w.frame, [25, 10, 4, 4]);
        const seen = new Set();
        const end = Date.now() + 4000;
        while (Date.now() < end && seen.size < 2) {
          const shot = await app.capture(join(evidence, `gif-${seen.size}.png`));
          const [r, g] = pixel(readPng(shot.file), w, x, y);
          if (r > 200 && g < 60) seen.add("red");
          if (g > 200 && r < 60) seen.add("green");
          await settle(200);
        }
        check(seen.size === 2, `the GIF showed ${[...seen]}`);
      });
    },
  },
  {
    id: "desktop/show-media",
    async run(ctx) {
      const deck = join(mediaDecks(ctx), "plain.pptx");
      const evidence = join(ctx.evidence, "show-media");
      mkdirSync(evidence, { recursive: true });
      await using(await start(ctx, { args: [deck] }), async (app) => {
        // QuickTime Player comes to the front for a video, as the system's player does.
        app.allowFront("QuickTime Player");
        await settle(1500);
        await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
        const w = await app.until("the show on the whole screen", async () => {
          const now = await app.window();
          return now.ok && now.frame[2] > 1200 ? now : null;
        });
        await settle(1500);
        await app.key(KEY_CODES.Num4, [], "4");
        await app.key(KEY_CODES.Enter, [], "Return");
        await app.waitFor({ role: "AXImage", name: `슬라이드 ${MEDIA_SLIDE}` }, "the media slide", 15000);
        await settle(1000);
        check(players().length === 0, "a player was open before the press");

        // A press on the video plays it; the media controls name 「일시 중지」.
        const clip = onSlide(w.frame, CLIP);
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        const playing = await app.until("the video playing in QuickTime Player", async () => {
          const now = players().find((p) => p.file.endsWith(".mp4"));
          return now && now.playing ? now : null;
        });
        check(playing.volume > 0.79 && playing.volume < 0.81, `the video plays at ${playing.volume}, not the node's 80%`);
        check(players().find((p) => p.file.endsWith(".mp4")).presenting, "the video does not play over the whole screen");
        await app.capture(join(evidence, "playing.png"));

        // The commands: mute, volume, seeking, bookmarks, play and pause, stop.
        await chord(ctx, app, "media-mute");
        await app.until("⌥U muted the video", async () => players().some((p) => p.file.endsWith(".mp4") && p.volume === 0));
        await chord(ctx, app, "media-mute");
        await app.until("⌥U sounded it again", async () => players().some((p) => p.file.endsWith(".mp4") && p.volume > 0.79));
        await chord(ctx, app, "media-volume-down");
        await app.until("the volume down by a tenth", async () => players().some((p) => p.file.endsWith(".mp4") && Math.abs(p.volume - 0.7) < 0.011));
        await chord(ctx, app, "media-volume-up");
        await app.until("the volume back up", async () => players().some((p) => p.file.endsWith(".mp4") && Math.abs(p.volume - 0.8) < 0.011));
        await chord(ctx, app, "media-play-pause");
        await app.until("⌥P paused the video", async () => players().some((p) => p.file.endsWith(".mp4") && !p.playing));
        const before = players().find((p) => p.file.endsWith(".mp4")).at;
        await chord(ctx, app, "media-seek-forward");
        await app.until("⌥⇧Page Down moved it forward", async () => players().some((p) => p.file.endsWith(".mp4") && p.at > before + 0.2));
        await chord(ctx, app, "media-seek-back");
        await app.until("⌥⇧Page Up moved it back", async () => players().some((p) => p.file.endsWith(".mp4") && Math.abs(p.at - before) < 0.05));
        // The clip has no bookmarks: the bookmark commands leave the point where it is.
        await chord(ctx, app, "media-next-bookmark");
        await chord(ctx, app, "media-previous-bookmark");
        await settle(500);
        check(players().some((p) => p.file.endsWith(".mp4") && Math.abs(p.at - before) < 0.05), "a bookmark command moved a clip without bookmarks");
        await chord(ctx, app, "media-play-pause");
        await app.until("⌥P played the video again", async () => players().some((p) => p.file.endsWith(".mp4") && p.playing));
        await chord(ctx, app, "media-stop");
        await app.until("⌥Q closed the video's player", async () => !players().some((p) => p.file.endsWith(".mp4")));
        await app.until("the window took the keyboard back", async () => (await app.driver.ask({ op: "front" })).pid === app.pid, 10000);

        // A press on the sound plays it; its end closes its player.
        const tone = onSlide(w.frame, TONE);
        await app.pointer(tone[0], tone[1], true, "a press on the sound");
        await app.until("the sound playing", async () => players().some((p) => p.file.endsWith(".mp3")));
        await app.until("the show kept the keyboard for a sound", async () => (await app.driver.ask({ op: "front" })).pid === app.pid, 10000);
        await app.until("the sound's player closed at its end", async () => !players().some((p) => p.file.endsWith(".mp3")), 15000);

        // The video again, then the end of the show closes it.
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        await app.until("the video playing", async () => players().some((p) => p.file.endsWith(".mp4") && p.playing));
        await app.key(KEY_CODES.Escape, [], "Esc");
        await app.until("the end of the show closed every player", async () => players().length === 0, 10000);
      });
    },
  },
];
