// Opening a PPTX file protected with a password on the desktop, as a person does it: the file
// named on the command line asks for its password in 「열기 암호」, a wrong password is answered
// by its bar whose 「암호 다시 입력…」 asks again, the right one opens the slides, and a file whose
// integrity check fails asks before it opens, and asks again when the file changes after 「예」
// (viewer.md 「열기」).

import { readFileSync, renameSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { BARS, TEXT_REASON } from "./opening.mjs";
import { check, dialogRect, position, settle, start, title, using } from "./helpers.mjs";

/// The file the frames name, and the password the scenario gives it.
const FILE = "2026 사업계획";
const PASSWORD = "tika2026";

/// A copy of the feature deck's PPTX in a new scratch folder, encrypted with `password`; with
/// `unverified`, one character of its keyed hash changed, so its integrity check fails.
function encryptedCopy(ctx, name, password, unverified = false) {
  if (!ctx.encryptPptx) throw new Error("no encrypt_pptx example beside the release binary");
  const folder = ctx.folder(name);
  const file = join(folder, `${FILE}.pptx`);
  execFileSync(ctx.encryptPptx, [ctx.decks.featurePptx, file, password]);
  if (unverified) {
    const bytes = readFileSync(file);
    const attribute = Buffer.from('encryptedHmacValue="');
    const at = bytes.indexOf(attribute);
    check(at >= 0, "the encrypted copy names no keyed hash");
    const i = at + attribute.length;
    bytes[i] = bytes[i] === 0x41 ? 0x42 : 0x41;
    writeFileSync(file, bytes);
  }
  return file;
}

/// The dialog's password field.
function field(ctx) {
  return { role: "AXTextField", name: ctx.t("viewer-password-field") };
}

/// Waits for 「열기 암호」 and checks what it names.
async function asked(ctx, app) {
  await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-password-prompt") }, "「열기 암호」", 60000);
  await app.waitFor({ role: "AXStaticText", value: `${FILE}.pptx` }, "the file's name in the dialog");
  await app.waitFor(field(ctx), "the password field");
}

/// Types `password` into the field, checks that nothing the window publishes holds it, and
/// gives it with 「열기」.
async function give(ctx, app, password) {
  await app.set(field(ctx), password);
  await settle();
  const texts = JSON.stringify(await app.texts());
  check(!texts.includes(password), "the window publishes the password typed");
  // The dialog's 「열기」 is the last one published (the toolbar has one too).
  const open = { role: "AXButton", name: ctx.t("viewer-password-open") };
  await app.press(open, (await app.all(open)).length - 1);
}

export const unlockingScenarios = [
  {
    id: "desktop/open-encrypted",
    async run(ctx) {
      const file = encryptedCopy(ctx, "encrypted", PASSWORD);
      const before = readFileSync(file);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await asked(ctx, app);
        await settle();
        let shot = await app.capture(join(ctx.evidence, "desktop-password.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 열기 암호", {
          regions: [...BARS, await dialogRect(app)],
          reason: `${TEXT_REASON}; the bars and the dialog only (the start page under it is held by desktop/start-page)`,
        });

        // A wrong password: the bar, whose button asks again.
        await give(ctx, app, "wrong");
        const wrong = ctx.t("viewer-password-wrong", { name: `${FILE}.pptx` });
        await app.waitFor({ role: "AXStaticText", value: wrong }, `the bar 「${wrong}」`, 60000);
        await app.waitGone(field(ctx), "the dialog to close");
        check((await title(app)) === ctx.t("viewer-window-title"), `a wrong password left ${await title(app)}`);
        await settle();
        shot = await app.capture(join(ctx.evidence, "desktop-wrong-password.png"));
        // The whole window, as the start page's other bar frames are held (desktop/app-data).
        await ctx.compare(ctx.rec, shot, "뷰어 · 암호가 올바르지 않음", { reason: TEXT_REASON });
        await app.press({ role: "AXButton", name: ctx.t("viewer-password-retry") });
        await asked(ctx, app);

        // Typed: the field holds bullets alone.
        await app.set(field(ctx), PASSWORD);
        await settle();
        const typed = await app.find(field(ctx));
        check(typed.value !== PASSWORD && [...(typed.value ?? "")].every((c) => c === "•"), `the field publishes ${JSON.stringify(typed.value)}`);
        shot = await app.capture(join(ctx.evidence, "desktop-password-typed.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 열기 암호 · 입력함", {
          regions: [...BARS, await dialogRect(app)],
          // The frame's example password is eight characters, as is this one; its bullets are
          // the field's value, which the app publishes as the field's and not as a text.
          ignore: [/^•+$/],
          reason: `${TEXT_REASON}; the bars and the dialog only; the bullets are read from the field's value above`,
        });

        // 「취소」 keeps the start page.
        await app.press({ role: "AXButton", name: ctx.t("viewer-password-cancel") });
        await app.waitGone(field(ctx), "the dialog to close on 「취소」");
        check((await title(app)) === ctx.t("viewer-window-title"), `「취소」 left ${await title(app)}`);
      });

      // The right password opens the slides.
      await using(await start(ctx, { args: [file] }), async (app) => {
        await asked(ctx, app);
        await give(ctx, app, PASSWORD);
        await app.until("the slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        const expected = ctx.t("viewer-window-title-open", { name: FILE });
        check((await title(app)) === expected, `the window title is ${await title(app)}, not ${expected}`);
      });
      check(Buffer.compare(before, readFileSync(file)) === 0, "opening the encrypted file changed it");
    },
  },
  {
    id: "desktop/open-unverified",
    async run(ctx) {
      const file = encryptedCopy(ctx, "unverified", PASSWORD, true);
      await using(await start(ctx, { args: [file] }), async (app) => {
        await asked(ctx, app);
        await give(ctx, app, PASSWORD);
        const question = ctx.t("viewer-unverified-question");
        await app.waitFor({ role: "AXStaticText", value: question }, "the integrity question", 60000);
        await settle();
        const shot = await app.capture(join(ctx.evidence, "desktop-unverified.png"));
        await ctx.compare(ctx.rec, shot, "뷰어 · 신뢰할 수 없는 파일", {
          regions: [...BARS, await dialogRect(app)],
          reason: `${TEXT_REASON}; the bars and the question only (the start page under it is held by desktop/start-page)`,
        });
        // 「아니요」 keeps the start page; asked again, 「예」 opens the slides.
        await app.press({ role: "AXButton", name: ctx.t("viewer-unverified-no") });
        await app.waitGone({ role: "AXStaticText", value: question }, "the question to close on 「아니요」");
        check((await title(app)) === ctx.t("viewer-window-title"), `「아니요」 left ${await title(app)}`);
      });
      await using(await start(ctx, { args: [file] }), async (app) => {
        await asked(ctx, app);
        await give(ctx, app, PASSWORD);
        await app.waitFor({ role: "AXStaticText", value: ctx.t("viewer-unverified-question") }, "the integrity question", 60000);
        await app.press({ role: "AXButton", name: ctx.t("viewer-unverified-yes") });
        await app.until("the slides", async () => (await position(ctx, app))?.[1] > 1, 60000);
        const expected = ctx.t("viewer-window-title-open", { name: FILE });
        check((await title(app)) === expected, `the window title is ${await title(app)}, not ${expected}`);
        // The answer was for the bytes the file had: saved with other bytes that fail the check,
        // the file asks again when 「새로 고침」 imports it, and the slides shown stay shown.
        const bytes = readFileSync(file);
        const attribute = Buffer.from('encryptedHmacValue="');
        const i = bytes.indexOf(attribute) + attribute.length + 1;
        bytes[i] = bytes[i] === 0x41 ? 0x42 : 0x41;
        const saving = `${file}.saving`;
        writeFileSync(saving, bytes);
        renameSync(saving, file);
        const reload = ctx.t("viewer-refresh-reload");
        await app.waitFor({ role: "AXButton", name: reload }, "the bar 「파일이 수정되었습니다.」 · 「새로 고침」", 30000);
        await app.press({ role: "AXButton", name: reload });
        const question = ctx.t("viewer-unverified-question");
        await app.waitFor({ role: "AXStaticText", value: question }, "the integrity question for the changed file", 60000);
        check((await title(app)) === expected, `the changed file replaced the slides shown: ${await title(app)}`);
        await app.press({ role: "AXButton", name: ctx.t("viewer-unverified-no") });
        await app.waitGone({ role: "AXStaticText", value: question }, "the question to close on 「아니요」");
        check((await title(app)) === expected, `「아니요」 closed the slides: ${await title(app)}`);
      });
    },
  },
];
