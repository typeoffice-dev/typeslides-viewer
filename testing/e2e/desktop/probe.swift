// What the lane's watcher (watch.sh) reads each second: where the pointer stands and which app
// is frontmost, as one line "<x> <y> <pid> <executable path>". It reads only; it posts nothing.
import AppKit

let at = CGEvent(source: nil)?.location ?? .zero
let front = NSWorkspace.shared.frontmostApplication
print(String(format: "%.1f %.1f", at.x, at.y), front?.processIdentifier ?? 0, front?.executableURL?.path ?? "")
