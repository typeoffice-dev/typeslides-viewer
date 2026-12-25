// The crates a workspace builds with, as cargo resolves them: its own and those it takes from the
// other repositories, wherever their checkouts are.

import { execFileSync } from "node:child_process";
import { dirname } from "node:path";

const asked = new Map();

/// What cargo says of the workspace at `root`, asked once in a run.
export function metadata(root) {
  let said = asked.get(root);
  if (!said) {
    said = JSON.parse(
      execFileSync(process.env.CARGO ?? "cargo", ["metadata", "--format-version", "1", "--offline"], {
        cwd: root,
        encoding: "utf8",
        maxBuffer: 1 << 28,
      }),
    );
    asked.set(root, said);
  }
  return said;
}

/// The folder of every crate the workspace at `root` builds with, its own crates last.
export function crateFolders(root) {
  const { packages, workspace_members: members } = metadata(root);
  const own = new Set(members);
  const folder = (p) => dirname(p.manifest_path);
  return [...packages.filter((p) => !own.has(p.id)), ...packages.filter((p) => own.has(p.id))].map(folder);
}
