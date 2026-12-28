// Media in the show on the desktop (viewer.md 「보기」 미디어): on the example presentation's media
// slide, a press on the video plays it over the whole screen in QuickTime Player, which has the
// keyboard then: Esc ends the video and the show has the keyboard back, and the next Esc ends the
// show; a press on the sound plays it, and its end closes its player. Every media command (⌥P, ⌥Q, ⌥⇧Page Down,
// ⌥⇧Page Up, ⌥End, ⌥Home, ⌥↑, ⌥↓, ⌥U) is run with the show on the main display and the presenter
// view on an added one; each acts on the player as QuickTime Player reports, its stop gives the
// window the keyboard back, and ending the show closes every player. What plays is read from
// QuickTime Player's scripting interface: its documents whose files the viewer wrote under its
// temporary folder. The media controls are drawn while the window has the pointer: the kittests
// and the web lane press them.

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readPng } from "../lib/png.mjs";
import { StepError } from "./app.mjs";
import { SCREENCAPTURE } from "./capture.mjs";
import { escapeTo, waitShown } from "./commands.mjs";
import { DECK_NAME, KEY_CODES, check, chords, label, settle, start, using } from "./helpers.mjs";
import { SCREEN, showOnMainDisplay, waitWindows } from "./presenter.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));

const BARS = [
  [0, 0, 1600, 73],
  [0, 973, 1600, 27],
];
const TEXT_REASON =
  "the mockup is HTML in Chrome's text renderer and the app draws Selawik and Noto Sans CJK in egui: glyph shapes and word widths differ";

/// How long a press waits for QuickTime Player: each of its AppleScript commands answers in 0.4 to
/// 4 s and opening a file in 6 to 9 s on this machine (measured by timing the viewer's calls), so a
/// video is playing 9 to 17 s after the press and a sound 4 to 8 s. The wait is three times the
/// longest of these.
const PLAYER_START_MS = 50000;

/// How long the viewer takes to learn the point the player moved to.
const POINT_TAKEN_MS = 5000;

/// Waits for what the player reports after a press (`check`), up to [`PLAYER_START_MS`], and notes
/// how long the player took.
async function waitPlayer(ctx, app, what, check) {
  const t0 = Date.now();
  const r = await app.until(what, check, PLAYER_START_MS);
  ctx.rec.notes.push(`${what}: ${Date.now() - t0} ms after the press`);
  return r;
}

/// Waits up to [`PLAYER_START_MS`] for the sound whose file ends with `name` to play. When it does
/// not, the error names every file the player held meanwhile, so that a sound that never opened is
/// told from one that opened and did not play.
async function waitSound(ctx, app, what, name) {
  const seen = new Set();
  const t0 = Date.now();
  try {
    await app.until(what, async () => {
      const held = players();
      for (const p of held) seen.add(`${p.file} ${p.playing ? "playing" : "still"}`);
      return held.some((p) => p.file.endsWith(name) && p.playing);
    }, PLAYER_START_MS);
  } catch (e) {
    throw new StepError(`${e.message}; the player held ${seen.size ? [...seen].join(", ") : "nothing"}`);
  }
  ctx.rec.notes.push(`${what}: seen after ${Date.now() - t0} ms`);
}

/// Ends the show whose sound plays and waits for the player to close it; when it stays open, the
/// screen is kept as `file` and the error names the app in front.
async function endWithSound(ctx, app, what, file) {
  await escapeTo(ctx, app, "Normal", "the document window after Esc while a sound plays");
  try {
    await app.until(what, async () => players().length === 0, 10000);
  } catch (e) {
    execFileSync(SCREENCAPTURE, ["-x", file]);
    const front = await app.driver.ask({ op: "front" });
    throw new StepError(`${e.message}; ${front.name} is in front, the player holds ${players().map((p) => p.file).join(", ")}`);
  }
}

/// Waits until the player reports the same point of the video twice in a row, 1.2 s apart: the
/// viewer's pause stops the video and then sets its point to the viewer's own, two commands the
/// player answers one after the other, so a point read between them is not the one the video
/// stays at.
async function pointHolds(app, video) {
  let last;
  return app.until("the player's point of the video holding still", async () => {
    const at = video()?.at;
    const holds = at !== undefined && at === last;
    last = at;
    if (holds) return true;
    await settle(1200);
    return false;
  }, PLAYER_START_MS);
}

/// A press on the show at the screen point `at`: the pointer comes over it and rests a moment
/// before the button goes down, as a person's does. The show takes the element under the pointer
/// from the move, which reaches it as its own event; a move and a press that reach the window in
/// one frame (a frame takes up to 650 ms while the show's display is drawn) press where the
/// pointer was before.
async function pressOn(app, at, step) {
  await app.pointer(at[0], at[1], false, `${step}: the pointer over it`);
  await settle(700);
  await app.pointer(at[0], at[1], true, step);
}

/// The point the player reports for the video of the media decks, or -1 when it reports none.
function videoPoint() {
  return players().find((p) => p.file.endsWith(".mp4"))?.at ?? -1;
}

/// Gives the bookmark command `id` and waits for the point the player reports to change, up to
/// 3 s; answers the point read then. The viewer's move reaches the reported point after the viewer
/// has asked the player for its point (every half second) and the player has taken the new one,
/// which took 0.5 to 1.9 s when measured, so a decision taken a few tenths of a second after the
/// key reads the point from before the move.
async function moveByBookmark(ctx, app, id) {
  const before = videoPoint();
  await chord(ctx, app, id);
  const end = Date.now() + 3000;
  while (Date.now() < end) {
    await settle(100);
    if (videoPoint() !== before) break;
  }
  return videoPoint();
}

/// Moves the paused video of the bookmarks deck to its later bookmark at 0.75 s and answers the
/// point reached. The bookmark commands act on the viewer's own point of the clip, which the
/// player's reported point does not always agree with (a clip paused at its end reports 1 whether
/// the viewer's point is at the end or at the start of the next round), so a key that moves
/// nothing is followed by the other one: ⌥End from before the later bookmark goes to it or to the
/// bookmark before it, and ⌥Home from after it goes back to it.
export async function walkToLaterBookmark(ctx, app) {
  await app.until("the player reporting the video's point", async () => videoPoint() >= 0, 10000);
  const reached = (at) => Math.abs(at - 0.75) < 0.05;
  let at = videoPoint();
  let next = at < 0.7;
  for (let i = 0; i < 6 && !reached(at); i++) {
    const moved = await moveByBookmark(ctx, app, next ? "media-next-bookmark" : "media-previous-bookmark");
    next = moved === at ? !next : moved < 0.7;
    at = moved;
  }
  return at;
}

/// The media decks (media_decks.py) written from the example presentation exported by the
/// builder's CLI into a folder of the run, once.
export function mediaDecks(ctx) {
  if (ctx.mediaDecks) return ctx.mediaDecks;
  if (!ctx.cli) throw new StepError(ctx.cliMissing);
  const decks = ctx.folder("media-decks");
  const source = ctx.copy(ctx.decks.quarterly, DECK_NAME);
  const pptx = join(decks, "quarterly.pptx");
  // The desktop lane carries the font set in its lane, the web lane in the scenario's context.
  const fonts = ctx.lane?.fonts ?? ctx.fonts;
  execFileSync(ctx.cli, ["export", source, pptx], { env: { ...process.env, TYPECORE_FONTS: fonts }, stdio: "pipe" });
  execFileSync("python3", ["-I", join(HERE, "media_decks.py"), pptx, decks], { stdio: "pipe" });
  ctx.mediaDecks = decks;
  return decks;
}

/// Types the number `n` and Return in the show until slide `n` is shown. The system takes a
/// moment to move the window into its full-screen space and drops the keys posted meanwhile, so
/// the digits are typed again when the slide does not come.
async function goToSlide(app, n, what) {
  for (let tries = 1; ; tries++) {
    await app.key(KEY_CODES[`Num${n}`], [], String(n));
    // A person's Return comes a moment after the digit, in a frame of its own.
    await settle(300);
    await app.key(KEY_CODES.Enter, [], "Return");
    try {
      return await app.waitFor({ role: "AXImage", name: `슬라이드 ${n}` }, what, 5000);
    } catch (e) {
      if (tries >= 4) throw e;
      await settle(1500);
    }
  }
}

/// Starts the show of `deck` from its first slide and goes to slide `n`; the window's frame.
async function showOn(app, n) {
  await settle(1500);
  await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
  await app.until("the show on the whole screen", async () => {
    const now = await app.window();
    return now.ok && now.frame[2] > 1200 ? now : null;
  });
  await settle(1000);
  await goToSlide(app, n, `slide ${n}`);
  await settle(800);
  // The window's frame is read once it stands still: while the system moves it into its
  // full-screen space the frame is not where it ends.
  return app.window();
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
    -- The viewer names each file after its private folder, so the name says whose it is.
    try
      set p to name of d
      if p contains "typeslides-media" then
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

/// Waits until the player's window fills `frame`, the show's whole screen, and has stood there for
/// two seconds. A document closed while its window is still on its way to the full screen can end
/// QuickTime Player itself, and the system's alert about it then stands over everything after it.
async function playerFills(ctx, app, frame) {
  const fills = async () => {
    const { windows } = await app.driver.ask({ op: "onscreen" });
    return windows.some((w) => w.owner === "QuickTime Player" && w.bounds.every((v, i) => Math.abs(v - frame[i]) < 1));
  };
  let since = null;
  await waitPlayer(ctx, app, "the video standing over the whole screen", async () => {
    if (!(await fills()) || !players().some((p) => p.presenting)) since = null;
    else since ??= Date.now();
    return since !== null && Date.now() - since >= 2000;
  });
}

/// Closes the documents the viewer opened in QuickTime Player, as the person closing the player's
/// windows does; QuickTime Player keeps running.
function closePlayers() {
  const script = `
if application "QuickTime Player" is not running then return
tell application "QuickTime Player"
  try
    close (every document whose name contains "typeslides-media") saving no
  end try
end tell`;
  execFileSync("/usr/bin/osascript", ["-e", script]);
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

/// Starts the show of the deck `app` opened on the main display, the presenter view on the added
/// `display`, and goes to slide `n`; the show's window.
async function showOnTwoDisplays(ctx, app, display, n) {
  await settle(1500);
  const main = await showOnMainDisplay(ctx, app);
  ctx.rec.notes.push(`the slide show goes on 「${main}」, the presenter view on the added display (${display.id})`);
  await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
  await waitWindows(app, 2, SCREEN, "the presenter view on the added display and the slide show on the main one");
  await settle(1500);
  await goToSlide(app, n, `slide ${n}`);
  await settle(1000);
  const show = (await app.windows()).find((x) => x.bounds[0] === 0 && x.bounds[1] === 0 && x.bounds[2] > SCREEN[0]);
  if (!show) throw new StepError("the slide show's window is not on the main display");
  return show;
}

export const mediaScenarios = [
  {
    // The other media features, one deck each (media_decks.py): a transition's repeating
    // sound, an effect's sound, a highlighted button's click and its sound, a video's captions
    // drawn by the show, linked media that is not there and an animated GIF.
    id: "desktop/show-media-features",
    // Whatever the scenario ended with, the player's documents the viewer opened are closed.
    cleanup: closePlayers,
    async run(ctx) {
      const decks = mediaDecks(ctx);
      const evidence = join(ctx.evidence, "show-media-features");
      mkdirSync(evidence, { recursive: true });
      // The transition into slide 5 plays its sound, which repeats until the next sound event.
      await using(await start(ctx, { args: [join(decks, "transition.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        await showOn(app, 5);
        await waitSound(ctx, app, "the transition's sound playing", ".wav");
        await endWithSound(ctx, app, "the end of the show closed the sound", join(evidence, "transition-end.png"));
      });
      // The box on slide 5 appears with the slide and plays its effect's sound as it does; the
      // end of the show closes it.
      await using(await start(ctx, { args: [join(decks, "effect-sound.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        await showOn(app, 5);
        await waitSound(ctx, app, "the effect's sound playing", ".wav");
        await endWithSound(ctx, app, "the end of the show closed the effect's sound", join(evidence, "effect-end.png"));
      });
      // The highlighted button: outlined in magenta and green dashes while held, its sound on
      // the click.
      await using(await start(ctx, { args: [join(decks, "highlight.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, 4);
        const [x, y] = onSlide(w.frame, [25, 14, 6, 2]);
        // The pointer stands on the button before it is pressed, as a person's does.
        await app.pointer(x, y, false, "the pointer on the button");
        await settle(400);
        const before = await app.capture(join(evidence, "highlight-before.png"));
        await app.driver.ask({ op: "button", x, y, down: true });
        await settle(400);
        const held = await app.capture(join(evidence, "highlight-held.png"));
        await app.driver.ask({ op: "button", x, y, down: false });
        const top = onSlide(w.frame, [25, 14, 6, 0])[1];
        check(!dashed(readPng(before.file), w, x, top), "the button at rest is outlined");
        check(dashed(readPng(held.file), w, x, top), "the button held is not outlined");
        // A press held for the capture is no click (a click is a press and release within 0.8 s);
        // a quick press on the button plays its sound.
        check(players().length === 0, "a press held for the capture played the click's sound");
        const pressed = await app.pointer(x, y, true, "a click on the button");
        ctx.rec.notes.push(`the click's press lasted ${Math.round(pressed)} ms`);
        try {
          await waitSound(ctx, app, "the click's sound playing", ".wav");
        } catch (e) {
          await app.capture(join(evidence, "highlight-no-sound.png"));
          throw e;
        }
        closePlayers();
      });
      // The captions of the video, drawn by the show at its lower edge while it plays.
      await using(await start(ctx, { args: [join(decks, "captions.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, 4);
        const clip = onSlide(w.frame, CLIP);
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        await app.waitFor({ role: "AXStaticText", value: "Quarterly results in one minute" }, "the caption", 10000);
        await playerFills(ctx, app, w.frame);
        closePlayers();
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
      // The animated GIF changes from red to green.
      await using(await start(ctx, { args: [join(decks, "gif.pptx")] }), async (app) => {
        const w = await showOn(app, 4);
        const [x, y] = onSlide(w.frame, [25, 10, 4, 4]);
        // Captures are counted, not seconds: one of the whole screen takes from half a second to
        // ten seconds as the machine is loaded. The rest between two grows, so that they do not
        // fall on the same frame of the GIF (half a second each) every time.
        const seen = new Set();
        const judged = [];
        const began = Date.now();
        while (judged.length < 20 && seen.size < 2) {
          const shot = await app.capture(join(evidence, `gif-${judged.length}.png`));
          const [r, g, b] = pixel(shot.image, w, x, y);
          judged.push(`${r},${g},${b} at ${Date.now() - began} ms`);
          // The capture is in the display's colour space: pure green reads as (120, 255, 80).
          if (r > 200 && g < 110 && b < 110) seen.add("red");
          if (g > 200 && g - r > 80 && b < 130) seen.add("green");
          await settle(100 + 70 * judged.length);
        }
        ctx.rec.notes.push(`the GIF in ${judged.length} captures: ${judged.join("; ")}`);
        check(seen.size === 2, `the GIF showed ${[...seen]} in ${judged.length} captures: ${judged.join("; ")}`);
      });
    },
  },
  {
    // A press on the video plays it over the whole screen in QuickTime Player; a press on the sound
    // plays it, for which the show keeps the keyboard.
    id: "desktop/show-media",
    // Whatever the scenario ended with, the player's documents the viewer opened are closed.
    cleanup: closePlayers,
    async run(ctx) {
      const deck = join(mediaDecks(ctx), "plain.pptx");
      const evidence = join(ctx.evidence, "show-media");
      mkdirSync(evidence, { recursive: true });
      await using(await start(ctx, { args: [deck] }), async (app) => {
        // The player has the keyboard while its video fills the show's own display.
        app.allowFront("QuickTime Player");
        const w = await showOn(app, MEDIA_SLIDE);
        check(players().length === 0, "a player was open before the press");

        // A press on the video plays it at the node's volume over the whole screen.
        const clip = onSlide(w.frame, CLIP);
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        const playing = await app.until("the video playing in QuickTime Player", async () => {
          const now = players().find((p) => p.file.endsWith(".mp4"));
          return now && now.playing ? now : null;
        });
        check(playing.volume > 0.79 && playing.volume < 0.81, `the video plays at ${playing.volume}, not the node's 80%`);
        check(players().find((p) => p.file.endsWith(".mp4")).presenting, "the video does not play over the whole screen");
        // The video plays over the whole screen, where the viewer's window has no image of its own:
        // the screen is what the audience sees.
        execFileSync(SCREENCAPTURE, ["-x", join(evidence, "playing.png")]);
        // On the show's own display the player that fills it has the keyboard. Esc ends its full screen:
        // the video stops, the slide is back and the next Esc is the show's, which ends it.
        const front = () => app.driver.ask({ op: "front" });
        await app.until("the player to have the keyboard", async () => (await front()).name === "QuickTime Player");
        await app.personKey(KEY_CODES.Escape, [], "Esc with the player in front");
        await app.until("the video closed after Esc in the player", async () => players().length === 0, 10000);
        await app.until("the show to have the keyboard again", async () => (await front()).pid === app.pid, 10000);
        await app.until("the show's window drawn again", async () => (await app.find({ role: "AXImage", name: `슬라이드 ${MEDIA_SLIDE}` })) !== null);
        await app.personKey(KEY_CODES.Escape, [], "Esc in the show after its video");
        await waitShown(ctx, app, "Normal", "the document window after Esc");

        await showOn(app, MEDIA_SLIDE);
        await app.pointer(clip[0], clip[1], true, "a press on the video once more");
        await app.until("the video playing once more", async () => players().some((p) => p.file.endsWith(".mp4") && p.playing && p.presenting));

        // The person closes the player: the show notices that the video ended, so a press plays
        // it again (a show that took it for playing would pause it).
        await playerFills(ctx, app, w.frame);
        closePlayers();
        await app.until("the video closed by the person", async () => players().length === 0, 10000);
        await app.until("the show to have the keyboard after its player was closed", async () => (await front()).pid === app.pid, 10000);
        await app.until("the show's window drawn after its player was closed", async () => (await app.find({ role: "AXImage", name: `슬라이드 ${MEDIA_SLIDE}` })) !== null);
        await settle(1500);
        await app.pointer(clip[0], clip[1], true, "a press on the video after its player was closed");
        await app.until("the video playing again", async () => players().some((p) => p.file.endsWith(".mp4") && p.playing));
        await playerFills(ctx, app, w.frame);
        closePlayers();
        await app.until("the show's window drawn again after the second video", async () => (await app.find({ role: "AXImage", name: `슬라이드 ${MEDIA_SLIDE}` })) !== null);
        await settle(1500);

        // A press on the sound plays it; its end closes its player.
        const tone = onSlide(w.frame, TONE);
        await app.pointer(tone[0], tone[1], true, "a press on the sound");
        await app.until("the sound playing", async () => players().some((p) => p.file.endsWith(".mp3")));
        await app.until("the show kept the keyboard for a sound", async () => (await app.driver.ask({ op: "front" })).pid === app.pid, 10000);
        await app.until("the sound's player closed at its end", async () => !players().some((p) => p.file.endsWith(".mp3")), 15000);
      });
      // A video left alone plays to its end, and the show is back with nobody's help.
      await using(await start(ctx, { args: [join(mediaDecks(ctx), "once.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, MEDIA_SLIDE);
        const clip = onSlide(w.frame, CLIP);
        await app.pointer(clip[0], clip[1], true, "a press on the video played once");
        await app.until("the video open in QuickTime Player", async () => players().some((p) => p.file.endsWith(".mp4")), 15000);
        await app.until("the video closed at its end", async () => players().length === 0, 15000);
        await app.until("the show to have the keyboard after the video", async () => (await app.driver.ask({ op: "front" })).pid === app.pid, 10000);
        await app.until("the show's window drawn after the video", async () => (await app.find({ role: "AXImage", name: `슬라이드 ${MEDIA_SLIDE}` })) !== null);
      });
    },
  },
  {
    // The keyboard commands on a playing video (viewer.md 「보기」 미디어): the video plays over
    // the whole of the display the show stands on, so the show stands on the main display with the
    // presenter view on an added one, where the keys reach the window. Every command acts on
    // QuickTime Player as it reports; ⌥Q gives the window the keyboard back and Esc ends the show,
    // which closes every player.
    id: "desktop/show-media-commands",
    // Whatever the scenario ended with, the player's documents the viewer opened are closed.
    cleanup: closePlayers,
    async run(ctx) {
      const display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        await using(await start(ctx, { args: [join(mediaDecks(ctx), "plain.pptx")] }), async (app) => {
          app.allowFront("QuickTime Player");
          const show = await showOnTwoDisplays(ctx, app, display, MEDIA_SLIDE);
          check(players().length === 0, "a player was open before the press");
          const clip = onSlide(show.bounds, CLIP);
          await pressOn(app, clip, "a press on the video");
          await waitPlayer(ctx, app, "the video playing in QuickTime Player", async () => players().some((p) => p.file.endsWith(".mp4") && p.playing));
          const video = () => players().find((p) => p.file.endsWith(".mp4"));
          // The player comes to the front for its full screen, and the presenter view takes the
          // keyboard back: a person's keys go on being the show's.
          await app.until("the keyboard with the show beside the video", async () => (await app.driver.ask({ op: "front" })).pid === app.pid, 10000);
          check(video()?.presenting, "the video left the whole screen when the show took the keyboard");

          // The commands: mute, volume, seeking, bookmarks, play and pause, stop.
          await chord(ctx, app, "media-mute");
          await app.until("⌥U muted the video", async () => video()?.volume === 0);
          await chord(ctx, app, "media-mute");
          await app.until("⌥U sounded it again", async () => video()?.volume > 0.79);
          await chord(ctx, app, "media-volume-down");
          await app.until("the volume down by a tenth", async () => Math.abs((video()?.volume ?? 0) - 0.7) < 0.011);
          await chord(ctx, app, "media-volume-up");
          await app.until("the volume back up", async () => Math.abs((video()?.volume ?? 0) - 0.8) < 0.011);
          await chord(ctx, app, "media-play-pause");
          await app.until("⌥P paused the video", async () => video() && !video().playing);
          await pointHolds(app, video);
          // The clip is a second long: from a point in its second half the first move is back.
          const before = video().at;
          const first = before < 0.5 ? "media-seek-forward" : "media-seek-back";
          const second = before < 0.5 ? "media-seek-back" : "media-seek-forward";
          const moved = (at) => (before < 0.5 ? at > before + 0.2 : at < before - 0.2);
          await chord(ctx, app, first);
          await app.until(`${first} moved it`, async () => moved(video()?.at ?? before));
          // The second move starts from the point the viewer last took from the player, which it
          // asks every half second and the player answers in up to 4 s.
          await pointHolds(app, video);
          await settle(POINT_TAKEN_MS);
          await chord(ctx, app, second);
          await app.until(`${second} moved it back to where it was`, async () => Math.abs((video()?.at ?? -1) - before) < 0.05);
          // The clip has no bookmarks: the bookmark commands leave the point where it is.
          await chord(ctx, app, "media-next-bookmark");
          await chord(ctx, app, "media-previous-bookmark");
          await settle(500);
          check(Math.abs((video()?.at ?? -1) - before) < 0.05, "a bookmark command moved a clip without bookmarks");
          await chord(ctx, app, "media-play-pause");
          await app.until("⌥P played the video again", async () => video()?.playing === true);
          await chord(ctx, app, "media-stop");
          await app.until("⌥Q closed the video's player", async () => video() === undefined);
          await app.until("the window took the keyboard back", async () => (await app.driver.ask({ op: "front" })).pid === app.pid, 10000);

          // A press on the sound, then the video again; the end of the show closes it. The system
          // takes a moment to leave the player's full-screen space.
          await settle(2000);
          const tone = onSlide(show.bounds, TONE);
          await pressOn(app, tone, "a press on the sound");
          await waitPlayer(ctx, app, "the sound playing", async () => players().some((p) => p.file.endsWith(".mp3")));
          await pressOn(app, clip, "a press on the video");
          await waitPlayer(ctx, app, "the video playing", async () => video()?.playing === true && video().presenting);
          await app.until("the keyboard with the show beside the second video", async () => (await app.driver.ask({ op: "front" })).pid === app.pid, 10000);
          await app.personKey(KEY_CODES.Escape, [], "Esc");
          await app.until("the end of the show closed every player", async () => players().length === 0, 10000);
        });
        // The bookmark commands move the paused video to its bookmarks at 0.25 s and 0.75 s.
        await using(await start(ctx, { args: [join(mediaDecks(ctx), "bookmarks.pptx")] }), async (app) => {
          app.allowFront("QuickTime Player");
          const show = await showOnTwoDisplays(ctx, app, display, MEDIA_SLIDE);
          const clip = onSlide(show.bounds, CLIP);
          await pressOn(app, clip, "a press on the video");
          await waitPlayer(ctx, app, "the video open in QuickTime Player", async () => players().some((p) => p.file.endsWith(".mp4")));
          await chord(ctx, app, "media-play-pause");
          await app.until("⌥P paused the video", async () => players().some((p) => p.file.endsWith(".mp4") && !p.playing));
          const at = videoPoint;
          // The clip is a second long and loops, so it paused anywhere in it: ⌥Home goes back to
          // the earlier bookmark and before it (a bookmark within a tenth of a second of the point
          // is the one standing there), then ⌥End goes on to the later bookmark.
          await walkToLaterBookmark(ctx, app);
          check(Math.abs(at() - 0.75) < 0.05, `⌥End left the video at ${at()}, not at 0.75`);
          await chord(ctx, app, "media-previous-bookmark");
          await app.until("⌥Home moved it to 0.25", async () => Math.abs(at() - 0.25) < 0.05);
          await chord(ctx, app, "media-next-bookmark");
          await app.until("⌥End moved it to 0.75", async () => Math.abs(at() - 0.75) < 0.05);
          await chord(ctx, app, "media-stop");
          await app.until("⌥Q closed the video's player", async () => !players().some((p) => p.file.endsWith(".mp4")));
        });
      } finally {
        await display.stop();
      }
    },
  },
  {
    // The show on an added display with the presenter view on the main one: a press on the video in
    // the slide show plays it over the whole of the added display, where the audience sees it, and
    // the presenter view stays on the main one.
    id: "desktop/two-displays-video",
    // Whatever the scenario ended with, the player's documents the viewer opened are closed.
    cleanup: closePlayers,
    async run(ctx) {
      const display = await ctx.lane.addDisplay(SCREEN[0], SCREEN[1]);
      try {
        const play = async (app) => {
          app.allowFront("QuickTime Player");
          await settle(1500);
          await app.key(KEY_CODES.Enter, ["cmd", "shift"], "「처음부터」");
          await waitWindows(app, 2, SCREEN, "the presenter view on the main display and the slide show on the added one");
          await settle(1500);
          await goToSlide(app, MEDIA_SLIDE, `slide ${MEDIA_SLIDE}`);
          await settle(1000);
          const show = (await app.windows()).find((x) => x.bounds[2] === SCREEN[0] && x.bounds[3] === SCREEN[1]);
          check(show !== undefined, "the slide show's window is not on the added display");
          await pressOn(app, onSlide(show.bounds, CLIP), "a press on the video");
          await waitPlayer(ctx, app, "the video playing in QuickTime Player", async () => players().some((p) => p.file.endsWith(".mp4") && p.playing && p.presenting));
          await over(app, show.bounds, "the video over the whole of the added display");
          check((await app.windows()).some((w) => w.bounds[0] === 0 && w.bounds[1] === 0), "the presenter view left the main display");
          // The player's full screen has a space of its own, so the show's window behind it is not
          // listed among those on the screen: the display is told by where the show stood.
          return show.bounds;
        };
        const over = async (app, bounds, step) => {
          const fills = (w) => w.owner === "QuickTime Player" && w.bounds.every((v, i) => v === bounds[i]);
          await app.until(step, async () => (await app.driver.ask({ op: "onscreen" })).windows.some(fills), 10000);
        };
        const front = async (app) => app.driver.ask({ op: "front" });
        await using(await start(ctx, { args: [join(mediaDecks(ctx), "plain.pptx")] }), async (app) => {
          const added = await play(app);
          // The person works in the presenter view, which has the keyboard while the audience
          // sees the video: their Esc ends the show, and the video with it.
          await app.until("the presenter view to have the keyboard", async () => (await front(app)).pid === app.pid, 10000);
          await settle(2000);
          await over(app, added, "the video still over the added display");
          await app.key(KEY_CODES.Escape, [], "Esc");
          await waitShown(ctx, app, "Normal", "the document window after the show");
          await app.until("the video closed with the show", async () => players().length === 0, 10000);
        });
        // The player is another app: what the show opened in it goes with the viewer.
        await using(await start(ctx, { args: [join(mediaDecks(ctx), "plain.pptx")] }), async (app) => {
          await play(app);
          // The audience sees the video on, on the display 「화면 전환」 gives it.
          const presenter = (await app.windows()).find((w) => w.bounds[0] === 0 && w.bounds[1] === 0);
          await app.press({ role: "AXButton", name: label(ctx, "swap-displays") });
          await waitPlayer(ctx, app, "the video playing on after the swap", async () => players().some((p) => p.playing && p.presenting));
          await over(app, presenter.bounds, "the video over the whole of the main display");
          check(players().length === 1, "the video is open twice after the swap");
          await app.until("the presenter view to have the keyboard", async () => (await front(app)).pid === app.pid, 10000);
          await app.key(KEY_CODES.Q, ["cmd"], "⌘Q while the video plays");
          await app.until("the video closed with the viewer", async () => players().length === 0, 15000);
        });
      } finally {
        await display.stop();
      }
    },
  },
  {
    // The media frames of the show held to the app's capture (testing/frames/exceptions.json): the
    // slide is the frame's (media_decks.py, frame-*), so its title, video, cameo and button stand
    // where the frame puts them once the show's slide is fitted to the frame's 2560 points.
    // The captions are drawn by the show at the lower edge of the playing video; the highlighted
    // button is held down for the capture; linked media that is not there leaves its notice in
    // the status bar after the show.
    id: "desktop/show-media-frames",
    cleanup: closePlayers,
    async run(ctx) {
      const decks = mediaDecks(ctx);
      const evidence = join(ctx.evidence, "show-media-frames");
      mkdirSync(evidence, { recursive: true });
      const fit = (w) => {
        const side = Math.min(w.frame[2], (w.frame[3] * 16) / 9);
        return [(w.frame[2] - side) / 2, (w.frame[3] - (side * 9) / 16) / 2, side];
      };
      // The frame's video, 1280 by 720 points from (640, 360) of the 2560 by 1440 slide, in cm.
      const CAPTION_VIDEO = [8.467, 4.763, 16.933, 9.525];
      await using(await start(ctx, { args: [join(decks, "frame-captions.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, MEDIA_SLIDE);
        const clip = onSlide(w.frame, CAPTION_VIDEO);
        const before = await app.texts();
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        const caption = await app.waitFor({ role: "AXStaticText", value: "올해 분기 매출은 전년보다 18% 늘었습니다." }, "the caption", 10000);
        // The player takes the whole screen a moment after the caption shows and the show's window
        // is then in another space, which cannot be captured and publishes no text: the capture is
        // taken at once, and the words are the slide's from before the press and the caption just
        // found. A caption is published in the frame that draws it, so a few frames are enough for it
        // to be on the screen. The media controls under the video are outside the regions compared.
        await settle(50);
        const [x, y, width, height] = caption.frame;
        const texts = [...before, { text: caption.value, rect: [x - w.frame[0], y - w.frame[1], width, height] }];
        const shot = { ...(await app.capture(join(evidence, "captions.png"))), texts };
        await ctx.compare(ctx.rec, shot, "뷰어 · 슬라이드 쇼 · 자막", {
          size: [2560, 1440],
          drawnWidth: 1600,
          fit: fit(w),
          regions: [[160, 100, 440, 130], [640, 360, 1280, 720]],
          mask: [[1160, 690, 240, 60]],
          cell: 8,
          reason: `${TEXT_REASON}; the video's poster is the frame's gradient, its label (masked) being the frame's own and the controls under the video outside the compared region`,
        });
        await playerFills(ctx, app, w.frame);
        closePlayers();
      });
      await using(await start(ctx, { args: [join(decks, "frame-highlight.pptx")] }), async (app) => {
        app.allowFront("QuickTime Player");
        const w = await showOn(app, MEDIA_SLIDE);
        // The button, 520 by 140 points from (1840, 1100) of the frame's slide, in cm.
        const [x, y] = onSlide(w.frame, [24.3, 14.55, 6.9, 1.85]);
        const top = onSlide(w.frame, [24.3, 14.55, 6.9, 0])[1];
        await app.pointer(x, y, false, "the pointer on the button");
        await settle(400);
        check(!dashed(readPng((await app.capture(join(evidence, "highlight-before.png"))).file), w, x, top), "the button at rest is outlined");
        await app.driver.ask({ op: "button", x, y, down: true });
        await settle(400);
        const shot = await app.capture(join(evidence, "highlight-held.png"));
        await app.driver.ask({ op: "button", x, y, down: false });
        check(dashed(readPng(shot.file), w, x, top), "the button held is not outlined");
        await ctx.compare(ctx.rec, shot, "뷰어 · 슬라이드 쇼 · 클릭 강조", {
          size: [2560, 1440],
          drawnWidth: 1600,
          fit: fit(w),
          regions: [[160, 100, 440, 130], [1800, 1060, 600, 220]],
          mask: [[2260, 1160, 60, 80]],
          cell: 16,
          reason: `${TEXT_REASON}; the frame's pointer is masked, a capture drawing none; the outline's dashes are held by the check of their colours above`,
        });
      });
      // The window's title is the file's name: the frame's 「분기 보고」.
      const linked = join(ctx.folder("linked-media"), `${DECK_NAME}.pptx`);
      copyFileSync(join(decks, "frame-linked.pptx"), linked);
      await using(await start(ctx, { args: [linked] }), async (app) => {
        const w = await showOn(app, MEDIA_SLIDE);
        const clip = onSlide(w.frame, CAPTION_VIDEO);
        await app.pointer(clip[0], clip[1], true, "a press on the video");
        await settle(1000);
        await app.key(KEY_CODES.Escape, [], "Esc");
        await app.waitFor({ role: "AXStaticText", contains: "intro.mov" }, "the status line naming the linked media", 10000);
        await settle(600);
        const shot = await app.capture(join(evidence, "linked.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 재생하지 못한 미디어", {
          regions: BARS,
          cell: 8,
          reason: `${TEXT_REASON}; the title bar, the toolbar and the status bar only, in blocks of 8 points: the status line is a sentence of this frame's own (the body is V10's)`,
        });
      });
    },
  },
];
