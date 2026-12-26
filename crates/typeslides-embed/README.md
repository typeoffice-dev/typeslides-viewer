# typeslides-embed

The viewer without its frame on a `<canvas>` of another app's web page: only the slide area is drawn,
and every other feature is a call. The contract is `docs/design/embedding.md` in typeslides-builder
(「프레임 없는 뷰어」).

```js
import { load } from "./typeslides.js";                       // testing/embed/typeslides.js
const typeslides = await load({ glue: "./typeslides_embed.js", wasm: "./typeslides_embed_bg.wasm" });
const view = await typeslides.create(canvas, { fontsUrl: "fonts/", language: "en" });
view.onEvent((event) => console.log(event.type, event));       // state, prompt, refused, opened, ...
await view.open(bytes, { name: "deck.pptx" });                  // resolves with { slides }
// await view.open(bytes, { name: "deck.pptx", start: 4 });     // slide 5 first; view.built() when the rest is built
await view.run("next-slide");                                   // a command of the viewer's table
console.log(view.state().slide, await view.commands());
```

- One canvas is one instance of the module, with a deck and a viewer of its own; the page keeps one
  compiled module (`typeslides.js`).
- A command is the identifier of a row of the viewer's command table (`typeslides-viewer`'s
  `commands.rs`); `view.commands()` lists the ones a frameless viewer runs, with the keys they
  have. A question the viewer would ask in a dialog (password, integrity, repair, keep ink,
  fonts) is a `prompt` event, answered with `run("answer-password", { password })` and the like,
  or `run("cancel")`.
- A deck's online videos play only when a person presses them, and only where the host allows them:
  `options.onlineVideo` is `true` (the providers `youtube-nocookie.com` and `player.vimeo.com`) or
  `{ origins: [host, ...] }`; the default is none, and the page's own origin never plays. A press on
  one the host does not allow is a press on a hyperlink with its address (a `link` event).
  `testing/embed/online.mjs` checks it.
- A host that serves the fonts installed on its machine gives `createView` an index of them
  (`options.hosted`, replaced with `view.setHostedFonts(index)`).
- `testing/embed` builds the reference host page (`build.sh`) and checks it in headless Chrome:
  `check.mjs` (the calls), `parity.mjs` (the show against the viewer's own web page) and
  `hosted.mjs` (the hosted faces).
