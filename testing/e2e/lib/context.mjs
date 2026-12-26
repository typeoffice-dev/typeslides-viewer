// What the lane's scenarios share: the decks, the context object each one is run with and the
// comparison of a capture against a mockup frame. The lane (run.mjs) builds one for the desktop
// scenarios; each worker of the web scenarios (web/worker.mjs) builds its own.

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { EXAMPLE_WORDS, LATER_SECTIONS } from "../desktop/helpers.mjs";
import { compareBlocks } from "./compare.mjs";
import { compareTexts } from "./layout.mjs";
import { Mockup } from "./mockup.mjs";
import { readStrings, text } from "./strings.mjs";
import { metadata } from "./workspace.mjs";

const HERE = dirname(dirname(fileURLToPath(import.meta.url)));
export const ROOT = resolve(HERE, "../..");

/// The mockup frames' example presentation made from a copy of the quarterly deck in `dir`:
/// five slides in one section 「실적」, the fourth hidden, the third (its notes and its comment)
/// the one the frames show (FRAME_SLIDE in desktop/helpers.mjs). Only the copy's deck.tsx and the
/// hidden slide's file are rewritten; the slides themselves are the quarterly deck's.
export function frameDeck(quarterly, dir) {
  cpSync(quarterly, dir, { recursive: true });
  writeFileSync(
    join(dir, "deck.tsx"),
    `import { Presentation, Section } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Cover from "./slides/cover";
import Summary from "./slides/summary";
import Results from "./slides/results";
import Charts from "./slides/charts";
import Plan from "./slides/plan";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Section name="실적">
      <Cover />
      <Summary />
      <Results />
      <Charts />
      <Plan />
    </Section>
  </Presentation>
);
`,
  );
  const charts = join(dir, "slides", "charts.tsx");
  const source = readFileSync(charts, "utf8");
  const hidden = source.replace('<Slide layout="title-content" key="charts">', '<Slide layout="title-content" key="charts" show={false}>');
  if (hidden === source) throw new Error("the quarterly deck's charts slide changed: the frame deck cannot hide it");
  writeFileSync(charts, hidden);
  return dir;
}

/// The checkout of the repository that holds the crate `name` this workspace builds against.
function checkoutOf(name) {
  const crate = metadata(ROOT).packages.find((p) => p.name === name);
  if (!crate) throw new Error(`this workspace builds against no crate ${name}`);
  return resolve(dirname(crate.manifest_path), "../..");
}

/// The decks the scenarios use: the builder's feature deck (folder and PPTX) and the
/// quarterly deck, found through the builder checkout this workspace builds against.
export function builderRoot(named) {
  return named ? resolve(named) : checkoutOf("typeslides-model");
}

/// The builder's CLI the playback scenario renders with: TYPESLIDES_CLI, else a build in the
/// builder checkout's target folder.
export function findCli(builder) {
  const named = process.env.TYPESLIDES_CLI;
  if (named) {
    if (!existsSync(named)) throw new Error(`TYPESLIDES_CLI names ${named}, which does not exist`);
    return resolve(named);
  }
  const target = join(builder, "target");
  const found = ["release", "debug"].map((p) => join(target, p, "typeslides")).find((p) => existsSync(p));
  if (!found) return null;
  // A build older than the checkout's last commit that can change it draws what an earlier
  // builder drew, and its frames are then the wrong reference for the app the lane runs: it is
  // refused. A commit of documents only (docs/, Markdown files, .plans/) changes no build: cargo
  // finds the CLI fresh and leaves it as it was.
  const committed = Number(
    execFileSync("git", ["-C", builder, "log", "-1", "--format=%ct", "--", ".", ":(exclude)docs", ":(exclude)*.md", ":(exclude).plans"], { encoding: "utf8" }).trim(),
  );
  if (statSync(found).mtimeMs / 1000 < committed) {
    throw new Error(`${found} is older than ${builder}'s last commit that changes a build: run \`cargo build --release -p typeslides-cli\` there or set TYPESLIDES_CLI`);
  }
  return found;
}

/// The decks the scenarios read, the frames' example made under `scratch`.
export function scenarioDecks(builder, scratch) {
  const decks = {
    quarterly: join(builder, "testing", "decks", "quarterly"),
    featureFolder: join(builder, "testing", "feature-deck", "deck"),
    featurePptx: join(builder, "testing", "feature-deck", "feature-deck.pptx"),
    // A face TypeCORE's tests use, which a scenario marks as not embeddable.
    restrictedFont: join(checkoutOf("typecore-model"), "testing", "fixtures", "fonts", "DejaVuSans.ttf"),
  };
  for (const [name, path] of Object.entries(decks)) {
    if (!existsSync(path)) throw new Error(`deck ${name} is missing at ${path}`);
  }
  decks.frame = frameDeck(decks.quarterly, join(scratch, "frame-deck"));
  return decks;
}

/// What every scenario is given: the strings, the decks, the command table, scratch folders
/// (named after `prefix()`) and `compare`, which pushes each held frame onto `frames`.
export function sharedContext({ browser, builder, decks, scratch, evidence, frames, mockupFiles, binary, prefix, layout = {} }) {
  const ko = readStrings(ROOT, "ko");
  const en = readStrings(ROOT, "en");
  const mockup = new Mockup(browser, mockupFiles);
  const commands = JSON.parse(readFileSync(join(HERE, "commands.json"), "utf8"));
  const shared = {
    ko,
    en,
    t: (id, args) => text(ko, id, args),
    commands,
    mockup,
    browser,
    decks,
    /// The builder's checkout, whose own test decks some scenarios show.
    builder,
    /// The builder's CLI, or the reason there is none.
    cli: findCli(builder),
    cliMissing: `no build of the builder's CLI: run \`cargo build --release -p typeslides-cli\` in ${builder} or set TYPESLIDES_CLI to a typeslides binary`,
    /// A new empty folder of this lane's scratch.
    folder(name) {
      const dir = join(scratch, `${prefix()}-${name}`);
      mkdirSync(dir, { recursive: true });
      return dir;
    },
    /// A copy of a deck in a new scratch folder, under the name `as`; inside a folder named
    /// `parent` there when one is given (the folder a frame names, as 「문서」).
    copy(source, as, parent) {
      const dir = parent ? join(shared.folder(parent), parent) : shared.folder(as);
      const target = join(dir, as);
      cpSync(source, target, { recursive: true });
      return target;
    },
    evidence,
    /// Where the desktop lane found what the web page draws in the same place (the page has
    /// no tree to find it in).
    layout,
    viewerRoot: ROOT,
    /// The example that writes a copy of a PPTX encrypted with a password
    /// (crates/typeslides-viewer/examples/encrypt_pptx.rs), built beside the release binary.
    encryptPptx: binary ? join(dirname(resolve(binary)), "examples", "encrypt_pptx") : null,
    /// Holds a capture to mockup frame `frame` two ways. The words: every text the frame
    /// draws inside `regions` (less `mask` and `ignore`) is published by the app within 24
    /// points of where the frame puts it (lib/layout.mjs; the web page publishes no texts, so
    /// its captures are held by their pixels alone). The pixels: blocks of 4 points by their
    /// mean colour, the share that differs under `tolerance` (lib/compare.mjs). A whole window
    /// holds 3% (1.7% measured on the start page against its own frame, 4.8% against the
    /// nearest other frame); bars and dialogs alone, denser in text, hold 4% (2.2% measured on
    /// the start page's bars).
    ///
    /// `fit` = [x, y, width] holds a frame drawn on a slide (a show frame, 2560 x 1440 points) to
    /// the slide the capture shows at that place and width, in the capture's points: the frame is
    /// drawn at the capture's scale of it, and `regions`, `mask` and `ignore` rectangles stay in
    /// the frame's own points. `drawnWidth` is the width in CSS pixels the mockup page draws a frame
    /// of `size` at when that is not `size` itself (the show frames: 1600 for 2560).
    async compare(rec, shot, frame, { size = [1600, 1000], mask, regions, shift, tolerance, reason, ignore, part, fit, drawnWidth, cell = 4 }) {
      if (tolerance === undefined) {
        tolerance = regions ? 0.04 : 0.03;
      }
      const slug = frame.replace(/[^\p{L}\p{N}]+/gu, "-");
      // A show frame is a 2560 point screen the mockup page draws 1600 CSS pixels wide
      // (`drawnWidth`); `k` is the capture's points per frame point.
      const drawn = size[0] / (drawnWidth ?? size[0]);
      let k = 1;
      let texts = shot.texts;
      let textsOf = async (name) => (await mockup.texts(name)).map((t) => ({ ...t, rect: t.rect.map((v) => v * drawn) }));
      if (fit) {
        k = fit[2] / size[0];
        const rects = (list) => list?.map(([x, y, w, h]) => [x * k, y * k, w * k, h * k]);
        regions = rects(regions);
        mask = rects(mask);
        shift = [fit[0], fit[1]];
        size = [size[0] * k, size[1] * k];
        texts = shot.texts?.map((t) => ({ ...t, rect: [t.rect[0] - fit[0], t.rect[1] - fit[1], t.rect[2], t.rect[3]] }));
        textsOf = async (name) =>
          (await mockup.texts(name)).map((t) => ({ ...t, rect: t.rect.map((v) => v * k * drawn) }));
      }
      const reference = await mockup.draw(frame, shot.scale * k * drawn, join(shared.evidence, `${slug}.mockup.png`), part);
      const r = compareBlocks(shot.image, shot.scale, reference, shot.scale, {
        size,
        cell,
        channel: 24,
        mask,
        regions,
        shift,
        diff: join(shared.evidence, `${slug}.diff.png`),
      });
      const problems = [];
      if (texts) {
        // Left out of every frame: its example values and the settings sections later tasks
        // add (desktop/helpers.mjs).
        const always = [...EXAMPLE_WORDS, ...LATER_SECTIONS];
        const words = compareTexts(await textsOf(frame), texts, {
          regions,
          mask,
          ignore: [...always, ...(ignore ?? [])],
        });
        rec.notes.push(`「${frame}」 words: ${words.considered - words.missing.length - words.moved.length}/${words.considered} in place`);
        if (words.missing.length) problems.push(`the app does not show ${JSON.stringify(words.missing)}`);
        // What the app published, beside the capture, to read a missing or moved text against.
        if (words.missing.length || words.moved.length) {
          writeFileSync(join(shared.evidence, `${slug}.texts.json`), JSON.stringify(texts, null, 1));
        }
        if (words.moved.length) problems.push(`the app puts elsewhere ${JSON.stringify(words.moved)}`);
        if (words.spacing.length) problems.push(`lines stand apart otherwise ${JSON.stringify(words.spacing)}`);
      }
      rec.notes.push(`「${frame}」 pixels: ${(r.share * 100).toFixed(2)}% of ${r.compared} blocks differ (tolerance ${tolerance * 100}%: ${reason})`);
      if (r.share > tolerance) {
        problems.push(`${(r.share * 100).toFixed(2)}% of its blocks differ, past ${tolerance * 100}%`);
      }
      // A frame held is a result of its own, beside the scenario's steps, so a screen that
      // works but does not draw as its frame is told apart from one that does not work.
      frames.push({
        id: `frame/${frame}`,
        scenario: rec.id,
        result: problems.length ? "fail" : "pass",
        error: problems.length ? `the capture differs from 「${frame}」: ${problems.join("; ")}` : undefined,
        notes: rec.notes.slice(-2),
      });
    },
  };
  return shared;
}

const DEFAULT_CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

/// The headless Chrome the lane drives.
export function launchBrowser(chrome) {
  return chromium.launch({
    executablePath: chrome ?? DEFAULT_CHROME,
    headless: true,
    // A camera that draws a test pattern without asking, for the cameo, and media that plays
    // without a gesture, as the show's own press is.
    args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", "--autoplay-policy=no-user-gesture-required"],
  });
}
