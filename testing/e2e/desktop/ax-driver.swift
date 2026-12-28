// The desktop scenarios' hands: a process that reads one JSON request per line on stdin and
// answers one JSON line on stdout, acting on one application (by pid) through the macOS
// accessibility API only. Nothing but `scroll` and `pointer` moves the pointer, raises a window or activates an app:
// buttons are pressed with AXPress, text is set with AXValue, focus inside the app is moved with
// AXFocused, the window is sized and placed with AXSize and AXPosition, and keys are posted to
// the app's process (CGEvent.postToPid), never to the session.
//
// A pointer or scroll event goes to the session and reaches the window under the point, whatever
// app owns it: before each one (and before a scroll warps the pointer) `refusal` checks that the
// app under test is frontmost and that the window on top at the point is its own, and the request
// fails, posting nothing more but the release of a button its own press still holds. A window that
// goes by itself, the Dock's over the screen (owner Dock, layer 20) or a notification of macOS
// (Notification Center's), is waited out first: the list is read again every 0.2 s for up to 30 s,
// nothing is posted meanwhile, and each wait is written to standard error with its length
// ("waited ..."). A wait past 10 s also writes, once, every window on screen (owner, layer, bounds)
// and the system's secure input lines ("overlay ...").
// With TYPESLIDES_E2E_DRY set nothing is posted at all: each event that would go out is written to
// standard error as "would post ...".
//
// Requests ({"op": ..., ...}):
//   tree                      the app's windows and menu bar as nested nodes
//   find   match [nth]        the nth node (depth first) the match selects, with its path
//   press  match [nth]        AXPress on it
//   set    match value|number [nth]  AXValue on it (a string, or a number for a slider)
//   focus  match [nth]        AXFocused on it
//   window                    the app's main window: frame, title, whether it is in full screen,
//                             and the app's windows
//   resize w h | move x y     AXSize | AXPosition of the main window
//   raise                     AXRaise on the main window: drawn above the others, not activated
//   key    code [mods] [pid]  a key down and up posted to the app (mods: cmd shift alt ctrl), or
//                             to the process `pid` names: the system's file panel draws in a
//                             process of its own (macOS 26), which the app's keys do not reach
//   hold   code ms [mods]     a key held for `ms`, posted to the session as a keyboard's keys
//                             are: its key down, then the key downs a held key repeats as
//                             (marked as repeats, after the system's repeat delay and at its
//                             repeat interval), then its key up
//   path   points             a left-button drag through the screen points [[x, y], ...]
//   drag   x y x2 y2 [steps] [mods]  a left-button drag from (x, y) to (x2, y2), the modifier keys
//                             `mods` held from the press to the release (cmd shift alt ctrl)
//   scroll x y events [gap]   scroll events at the screen point (x, y) with the pointer there, `gap`
//                             ms apart: each {"unit": "line"|"pixel", "dy", "dx"?, "phase"?,
//                             "momentum"?} with the NSEvent phase and momentum phase numbers
//                             (began 1, changed 2, ended 4; momentum begin 1, continue 2, end 3)
//   pointer x y [click] [secondary] [mods]  the pointer moved to the screen point (x, y) by a
//                             mouse-moved event, or, with `click`, a left press and release where
//                             it stands, unmoved (a right one with `secondary`), with the modifier
//                             keys `mods` held (cmd shift alt ctrl)
//   front                     the frontmost application's pid and name
//   screens                   each display's frame (points) and backing scale
//   onscreen                  every other app's on-screen window: owner, number, bounds
//   activate pid              hands the keyboard back to the app `pid` (the one that held it)
// A match is {"role"?, "name"?, "lead"?, "value"?, "contains"?, "enabled"?, "under"?}: `name`
// is the title or the description, exact; `lead` is the title or the description, or its first
// part before ", " (a slide list row's number before its states); `contains` is a substring of
// title, description or value; `under` is a match an ancestor must meet.
//
//   swiftc -O ax-driver.swift -o ax-driver && ax-driver <pid>

import AppKit
import ApplicationServices
import CoreGraphics
import Foundation

guard CommandLine.arguments.count == 2, let pid = pid_t(CommandLine.arguments[1]) else {
    FileHandle.standardError.write("usage: ax-driver <pid>\n".data(using: .utf8)!)
    exit(2)
}
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, 5)

func attr(_ e: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    guard AXUIElementCopyAttributeValue(e, name as CFString, &value) == .success else { return nil }
    return value
}

func string(_ e: AXUIElement, _ name: String) -> String? {
    guard let v = attr(e, name) else { return nil }
    if let s = v as? String { return s }
    if let n = v as? NSNumber { return n.stringValue }
    return nil
}

func bool(_ e: AXUIElement, _ name: String) -> Bool? {
    (attr(e, name) as? NSNumber)?.boolValue
}

func frame(_ e: AXUIElement) -> [Double]? {
    guard let p = attr(e, kAXPositionAttribute), let s = attr(e, kAXSizeAttribute) else { return nil }
    var point = CGPoint.zero
    var size = CGSize.zero
    // swiftlint:disable:next force_cast
    guard AXValueGetValue(p as! AXValue, .cgPoint, &point),
          AXValueGetValue(s as! AXValue, .cgSize, &size) else { return nil }
    return [point.x, point.y, size.width, size.height].map { Double($0) }
}

func children(_ e: AXUIElement) -> [AXUIElement] {
    (attr(e, kAXChildrenAttribute) as? [AXUIElement]) ?? []
}

func actions(_ e: AXUIElement) -> [String] {
    var names: CFArray?
    guard AXUIElementCopyActionNames(e, &names) == .success else { return [] }
    return (names as? [String]) ?? []
}

/// One node as JSON, its children included when `deep`.
func node(_ e: AXUIElement, path: [Int], deep: Bool) -> [String: Any] {
    var out: [String: Any] = ["path": path]
    out["role"] = string(e, kAXRoleAttribute) ?? ""
    if let v = string(e, kAXSubroleAttribute) { out["subrole"] = v }
    if let v = string(e, kAXTitleAttribute), !v.isEmpty { out["title"] = v }
    if let v = string(e, kAXDescriptionAttribute), !v.isEmpty { out["description"] = v }
    if let v = string(e, kAXValueAttribute), !v.isEmpty { out["value"] = v }
    if let v = string(e, kAXHelpAttribute), !v.isEmpty { out["help"] = v }
    if let v = string(e, kAXIdentifierAttribute), !v.isEmpty { out["identifier"] = v }
    if let v = bool(e, kAXEnabledAttribute) { out["enabled"] = v }
    if let v = bool(e, kAXFocusedAttribute), v { out["focused"] = v }
    if let v = bool(e, kAXSelectedAttribute), v { out["selected"] = v }
    if let v = frame(e) { out["frame"] = v }
    // A menu row's shortcut: its key and its modifiers (bit 3 set: no ⌘; 0 shift, 1 option, 2 control).
    if let v = string(e, kAXMenuItemCmdCharAttribute), !v.isEmpty { out["cmdChar"] = v }
    if let v = attr(e, kAXMenuItemCmdVirtualKeyAttribute) as? NSNumber { out["cmdKey"] = v.intValue }
    if let v = attr(e, kAXMenuItemCmdModifiersAttribute) as? NSNumber { out["cmdMods"] = v.intValue }
    if let v = string(e, kAXMenuItemMarkCharAttribute), !v.isEmpty { out["mark"] = v }
    let acts = actions(e)
    if !acts.isEmpty { out["actions"] = acts }
    if deep {
        out["children"] = children(e).enumerated().map { i, c in node(c, path: path + [i], deep: true) }
    }
    return out
}

/// The roots the scenarios read: the app's windows, then its menu bar.
func roots() -> [AXUIElement] {
    var out = (attr(app, kAXWindowsAttribute) as? [AXUIElement]) ?? []
    if let bar = attr(app, kAXMenuBarAttribute) {
        // swiftlint:disable:next force_cast
        out.append(bar as! AXUIElement)
    }
    return out
}

func matches(_ e: AXUIElement, _ m: [String: Any]) -> Bool {
    let title = string(e, kAXTitleAttribute) ?? ""
    let description = string(e, kAXDescriptionAttribute) ?? ""
    let value = string(e, kAXValueAttribute) ?? ""
    if let role = m["role"] as? String, string(e, kAXRoleAttribute) != role { return false }
    if let name = m["name"] as? String, title != name, description != name { return false }
    if let lead = m["lead"] as? String,
       ![title, description].contains(where: { $0 == lead || $0.hasPrefix(lead + ", ") }) { return false }
    if let v = m["value"] as? String, value != v { return false }
    if let c = m["contains"] as? String,
       !title.contains(c), !description.contains(c), !value.contains(c) { return false }
    if let enabled = m["enabled"] as? Bool, (bool(e, kAXEnabledAttribute) ?? true) != enabled { return false }
    return true
}

/// The nodes `m` selects, depth first, with their paths; `under` narrows to the subtrees of
/// the nodes it selects.
func select(_ m: [String: Any]) -> [(AXUIElement, [Int])] {
    var found: [(AXUIElement, [Int])] = []
    func walk(_ e: AXUIElement, _ path: [Int], _ inside: Bool) {
        if inside && matches(e, m) { found.append((e, path)) }
        for (i, c) in children(e).enumerated() { walk(c, path + [i], inside) }
    }
    let starts: [(AXUIElement, [Int])]
    if let under = m["under"] as? [String: Any] {
        starts = select(under)
    } else {
        starts = roots().enumerated().map { ($1, [$0]) }
    }
    for (e, p) in starts {
        if m["under"] != nil {
            for (i, c) in children(e).enumerated() { walk(c, p + [i], true) }
        } else {
            walk(e, p, true)
        }
    }
    return found
}

func target(_ req: [String: Any]) -> (AXUIElement, [Int])? {
    guard let m = req["match"] as? [String: Any] else { return nil }
    let nth = req["nth"] as? Int ?? 0
    let all = select(m)
    return nth < all.count ? all[nth] : nil
}

/// The app's main window and its CoreGraphics window number, which a capture names.
func mainWindow() -> AXUIElement? {
    if let w = attr(app, kAXMainWindowAttribute) {
        // swiftlint:disable:next force_cast
        return (w as! AXUIElement)
    }
    return (attr(app, kAXWindowsAttribute) as? [AXUIElement])?.first
}

/// The app's windows by their CoreGraphics numbers; with `above` its panels that stand over them
/// instead, as the system's print window does.
func windowNumbers(above: Bool = false) -> [[String: Any]] {
    let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
    return list.compactMap { w in
        guard (w[kCGWindowOwnerPID as String] as? Int32) == pid,
              let layer = w[kCGWindowLayer as String] as? Int,
              above ? layer > 0 && layer < CGWindowLevelForKey(.mainMenuWindow) : layer == 0
        else { return nil }
        let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
        return [
            "number": w[kCGWindowNumber as String] as? Int ?? 0,
            "onscreen": (w[kCGWindowIsOnscreen as String] as? Bool) ?? false,
            "bounds": [b["X"], b["Y"], b["Width"], b["Height"]].map { ($0 as? Double) ?? 0 },
            "name": w[kCGWindowName as String] as? String ?? "",
        ]
    }
}

/// When TYPESLIDES_E2E_EVENTS names a file, every input this driver gives the session (a key it
/// posts, an app it activates) is appended to it as one line: the time in seconds since the
/// epoch, the request, the pid it went to and where the pointer stood. The lane's watcher
/// (watch.sh) reads it to tell the lane's own input from a person's.
let eventLog = ProcessInfo.processInfo.environment["TYPESLIDES_E2E_EVENTS"]

func logEvent(_ what: String, to target: pid_t) {
    guard let path = eventLog, !path.isEmpty else { return }
    let at = CGEvent(source: nil)?.location ?? .zero
    let line = String(
        format: "%.3f %@ pid=%d pointer=%.1f,%.1f\n",
        Date().timeIntervalSince1970, what, target, at.x, at.y)
    guard let data = line.data(using: .utf8) else { return }
    if let handle = FileHandle(forWritingAtPath: path) {
        handle.seekToEndOfFile()
        handle.write(data)
        handle.closeFile()
    } else {
        FileManager.default.createFile(atPath: path, contents: data)
    }
}

/// When TYPESLIDES_E2E_DRY is set, the driver posts nothing and warps nothing: each event it
/// would give is written to standard error as one "would post <what> at <x>,<y>" line.
let dryRun = ProcessInfo.processInfo.environment["TYPESLIDES_E2E_DRY"] != nil

/// The app names the request lets hold the front (a player the show starts for a sound), from
/// its `allow`: the front check only, never the window at the point.
var allowedFronts: [String] = []

/// Why the request stopped without posting, when it did.
var refused: String?

/// In dry mode, TYPESLIDES_E2E_DRY_FRONT=<n> lets the first `n` checks find the app in front
/// with its window under the point and refuses every later one: the app losing the front in the
/// middle of a gesture, as the lane test of the release needs it.
var dryFrontChecks = dryRun ? Int(ProcessInfo.processInfo.environment["TYPESLIDES_E2E_DRY_FRONT"] ?? "") : nil

/// The button a posted press holds down and the point of the last event posted, while it is
/// down: what a refusal in the middle of a gesture lets go of.
var held: (button: CGMouseButton, at: CGPoint)?

func dryLine(_ what: String, at: CGPoint) {
    FileHandle.standardError.write("would post \(what) at \(at.x),\(at.y)\n".data(using: .utf8)!)
}

/// In dry mode, TYPESLIDES_E2E_DRY_OVERLAY=<n> stands a window list in for the system's: the
/// first `n` reads find an overlay over the whole screen, the later ones the app's own window under
/// every point. The overlay is the Dock's (layer 20), the pointer's own picture where
/// TYPESLIDES_E2E_DRY_OVERLAY_OWNER names the Window Server, or on layer 23 the window of the owner
/// it names. The front checks are TYPESLIDES_E2E_DRY_FRONT's.
var dryOverlayReads = dryRun ? Int(ProcessInfo.processInfo.environment["TYPESLIDES_E2E_DRY_OVERLAY"] ?? "") : nil
let dryOverlayOwner = ProcessInfo.processInfo.environment["TYPESLIDES_E2E_DRY_OVERLAY_OWNER"] ?? "Dock"

/// The level of the stand-in's overlay.
var dryOverlayLayer: Int {
    switch dryOverlayOwner {
    case "Dock": return 20
    case "Window Server": return pointerLevel
    default: return 23
    }
}

/// How long an overlay over a point is waited for, how often the window list is read again
/// meanwhile, and how long a wait runs before the screen it waits on is written out.
let overlayLimit: TimeInterval = 30
let overlayPoll: useconds_t = 200_000
let overlayReport: TimeInterval = 10

/// How long the points must stay clear after an overlay went before the event is posted: an
/// overlay that has just left the window list still takes a press posted at once.
let overlaySettle: useconds_t = 400_000

/// The seconds the request waited for overlays, which its answer gives as `waited`.
var overlayWaited: TimeInterval = 0

/// The level of the window that draws the pointer.
let pointerLevel = Int(CGWindowLevelForKey(.cursorWindow))

/// The on-screen windows from the front back that take an event: the pointer's own picture, which
/// the system lists while it draws it as a window, takes none.
func onScreenWindows() -> [[String: Any]] {
    listedWindows().filter { ($0[kCGWindowLayer as String] as? Int) != pointerLevel }
}

/// The on-screen windows from the front back: the system's list, or the dry run's stand-in.
func listedWindows() -> [[String: Any]] {
    if let left = dryOverlayReads {
        dryOverlayReads = left - 1
        let whole: [String: Any] = ["X": -100_000.0, "Y": -100_000.0, "Width": 200_000.0, "Height": 200_000.0]
        let own: [String: Any] = [
            kCGWindowOwnerPID as String: pid, kCGWindowOwnerName as String: "app under test",
            kCGWindowLayer as String: 0, kCGWindowBounds as String: whole,
        ]
        let over: [String: Any] = [
            kCGWindowOwnerPID as String: Int32(0), kCGWindowOwnerName as String: dryOverlayOwner,
            kCGWindowLayer as String: dryOverlayLayer, kCGWindowBounds as String: whole,
        ]
        return left > 0 ? [over, own] : [own]
    }
    return CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
}

/// What the check of the points found: nothing against an event, a reason to refuse it, or an
/// overlay over a point, which goes by itself, with its owner's name.
enum Check {
    case clear
    case refused(String)
    case overlay(owner: String, why: String)
}

/// The owner, process, layer and place of a window of the list, as the driver writes them.
func described(_ w: [String: Any]) -> String {
    let name = w[kCGWindowOwnerName as String] as? String ?? "?"
    let owner = w[kCGWindowOwnerPID as String] as? Int32 ?? -1
    let layer = w[kCGWindowLayer as String] as? Int ?? -1
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let n = { (k: String) in Int((b[k] as? Double ?? 0).rounded()) }
    return "\(name) pid \(owner) layer \(layer) \(n("X")),\(n("Y")) \(n("Width"))x\(n("Height"))"
}

/// Whether the window `w` goes by itself: what the Dock lays over the screen, or a notification.
/// The system names Notification Center in its own language, so the app is known by its bundle.
func goesByItself(_ w: [String: Any]) -> Bool {
    let name = w[kCGWindowOwnerName as String] as? String
    if name == "Dock" { return (w[kCGWindowLayer as String] as? Int) == 20 }
    if name == "Notification Center" { return true }
    guard let owner = w[kCGWindowOwnerPID as String] as? Int32 else { return false }
    return NSRunningApplication(processIdentifier: owner)?.bundleIdentifier == "com.apple.notificationcenterui"
}

/// Why a session event at the points `points` may not be posted now: the app under test is not
/// frontmost (nor a front the request allows), or the window on top at a point is not the app's.
/// An overlay over a point is waited for first (`overlayLimit`), posting nothing; one still
/// there after it is a reason. None when the event may be posted.
func refusal(at points: [CGPoint]) -> String? {
    let started = Date()
    var result: String?
    var waitedFor: String?
    var settled = false
    var reported = false
    while true {
        let found = check(points)
        if case .overlay(let owner, let why) = found {
            let elapsed = Date().timeIntervalSince(started)
            if elapsed >= overlayReport && !reported {
                reported = true
                FileHandle.standardError.write(overlayScreen(after: elapsed).data(using: .utf8)!)
            }
            if elapsed < overlayLimit {
                waitedFor = owner
                usleep(overlayPoll)
                continue
            }
            result = why
        } else if case .refused(let why) = found {
            result = why
        } else if waitedFor != nil && !settled {
            // Clear once after an overlay: read again after the settle before posting.
            settled = true
            usleep(overlaySettle)
            continue
        }
        break
    }
    if let owner = waitedFor {
        let seconds = Date().timeIntervalSince(started)
        overlayWaited += seconds
        let at = points.first ?? .zero
        let line = String(
            format: "waited %.1f s for %@'s window at %.1f,%.1f%@\n",
            seconds, owner, at.x, at.y, result == nil ? "" : ", still there: refused")
        FileHandle.standardError.write(line.data(using: .utf8)!)
        logEvent("waited \(String(format: "%.1f", seconds)) s for \(owner)'s window", to: pid)
    }
    return result
}

/// The screen a long overlay stands on, as one line: every on-screen window from the front
/// back (owner, pid, layer, bounds) and the system's secure input lines (`ioreg -l -w 0`, the
/// lines naming SecureInput: the pid holding secure input, when one does).
func overlayScreen(after seconds: TimeInterval) -> String {
    let windows = onScreenWindows().map(described)
    return String(format: "overlay %.1f s: windows [", seconds) + windows.joined(separator: "; ")
        + "]; secure input: " + secureInput() + "\n"
}

/// The lines of `ioreg -l -w 0` that name SecureInput, joined; "off" when there are none, and
/// what went wrong when ioreg did not run.
func secureInput() -> String {
    let run = Process()
    run.executableURL = URL(fileURLWithPath: "/usr/sbin/ioreg")
    run.arguments = ["-l", "-w", "0"]
    let out = Pipe()
    run.standardOutput = out
    run.standardError = FileHandle.nullDevice
    do {
        try run.run()
    } catch {
        return "ioreg did not run: \(error)"
    }
    let data = out.fileHandleForReading.readDataToEndOfFile()
    run.waitUntilExit()
    let lines = String(decoding: data, as: UTF8.self).split(separator: "\n")
        .filter { $0.range(of: "SecureInput", options: .caseInsensitive) != nil }
        .map { $0.trimmingCharacters(in: .whitespaces) }
    return lines.isEmpty ? "off" : lines.joined(separator: " | ")
}

/// The app in front now. The workspace learns of a change through the run loop, which this program
/// leaves to wait for its next line: without a turn of it the answer stays the first one given.
func frontApp() -> NSRunningApplication? {
    RunLoop.current.run(mode: .default, before: Date())
    return NSWorkspace.shared.frontmostApplication
}

func check(_ points: [CGPoint]) -> Check {
    if let left = dryFrontChecks {
        dryFrontChecks = left - 1
        if left <= 0 { return .refused("the app under test lost the front (dry run, after its checks)") }
        if dryOverlayReads == nil { return .clear }
    } else {
        let front = frontApp()
        let frontName = front?.localizedName ?? "no app"
        if front?.processIdentifier != pid && !allowedFronts.contains(frontName) {
            return .refused("\(frontName) is in front, not the app under test (pid \(pid))")
        }
    }
    let list = onScreenWindows()
    for at in points {
        // The list runs from the front window back: the first that holds the point is the one a
        // pointer event there reaches.
        let top = list.first { w in
            guard (w[kCGWindowAlpha as String] as? Double ?? 1) > 0,
                  let b = w[kCGWindowBounds as String] as? [String: Any] else { return false }
            let rect = CGRect(
                x: b["X"] as? Double ?? 0, y: b["Y"] as? Double ?? 0,
                width: b["Width"] as? Double ?? 0, height: b["Height"] as? Double ?? 0)
            return rect.contains(at)
        }
        let owner = top?[kCGWindowOwnerPID as String] as? Int32
        if owner != pid {
            let name = top?[kCGWindowOwnerName as String] as? String ?? "no window"
            let which = top.map { " [\(described($0))]" } ?? ""
            let why = "the window at \(at.x),\(at.y) is \(name)'s\(which), not the app under test's (pid \(pid))"
            return top.map(goesByItself) == true ? .overlay(owner: name, why: why) : .refused(why)
        }
    }
    return .clear
}

/// Posts the session event `e` at `at` when `refusal` finds nothing against it; otherwise keeps
/// the reason in `refused` and answers false, and posts nothing but the release of a button a
/// press of this driver still holds, at the last point posted: a button left down in the system
/// does more harm than one release reaching another window.
func postSession(_ e: CGEvent, at: CGPoint, what: String) -> Bool {
    if let why = refusal(at: [at]) {
        refused = why
        release()
        return false
    }
    send(e, at: at, what: what)
    switch e.type {
    case .leftMouseDown: held = (.left, at)
    case .rightMouseDown: held = (.right, at)
    case .leftMouseUp, .rightMouseUp: held = nil
    default: if held != nil { held?.at = at }
    }
    return true
}

/// The name of a pointer event's type, as the dry lines write it.
func kind(_ type: CGEventType) -> String {
    switch type {
    case .mouseMoved: return "move"
    case .leftMouseDown, .rightMouseDown: return "down"
    case .leftMouseUp, .rightMouseUp: return "up"
    case .leftMouseDragged: return "dragged"
    default: return "event \(type.rawValue)"
    }
}

func send(_ e: CGEvent, at: CGPoint, what: String) {
    if dryRun {
        dryLine(what, at: at)
        return
    }
    e.post(tap: .cghidEventTap)
}

/// The matching release of the button `held` names, at its last point, unchecked.
func release() {
    guard let (button, at) = held else { return }
    held = nil
    let type: CGEventType = button == .right ? .rightMouseUp : .leftMouseUp
    guard let source = CGEventSource(stateID: .hidSystemState),
          let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: button)
    else { return }
    e.setIntegerValueField(.mouseEventClickState, value: 1)
    send(e, at: at, what: "release after a refusal")
    logEvent("release after a refusal at \(at.x),\(at.y)", to: pid)
}

/// Checks the points of a gesture before its first event: one that cannot be posted at its end
/// is not begun.
func gestureRefused(_ points: [CGPoint]) -> Bool {
    if let why = refusal(at: points) {
        refused = why
        return true
    }
    return false
}

let keyMods: [String: CGEventFlags] = [
    "cmd": .maskCommand, "shift": .maskShift, "alt": .maskAlternate, "ctrl": .maskControl,
]

func post(code: Int, mods: [String], to target: pid_t) -> Bool {
    guard let source = CGEventSource(stateID: .privateState),
          let down = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(code), keyDown: true),
          let up = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(code), keyDown: false)
    else { return false }
    let flags = mods.reduce(CGEventFlags()) { $0.union(keyMods[$1] ?? []) }
    down.flags = flags
    up.flags = flags
    if dryRun {
        dryLine("key \(code) to pid \(target)", at: .zero)
        return true
    }
    down.postToPid(target)
    up.postToPid(target)
    logEvent("key \(code) \(mods.joined(separator: "+"))", to: target)
    return true
}

/// A key held for `ms`: the key down, the repeats a held key sends (each marked as a repeat,
/// the first after the system's repeat delay, the rest at its repeat interval), then the key up.
/// The events are posted to the session, as a keyboard's are: the system offers the accents of
/// a held letter only for a key it saw held itself, and drops the repeats of one posted to a
/// process (measured on macOS 26). The app under test is checked to be in front before every
/// event; once it is not, nothing more is posted but the key's release.
func hold(code: Int, ms: Int, mods: [String]) -> Bool {
    guard let source = CGEventSource(stateID: .hidSystemState) else { return false }
    let flags = mods.reduce(CGEventFlags()) { $0.union(keyMods[$1] ?? []) }
    func event(down: Bool, repeated: Bool) -> CGEvent? {
        guard let e = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(code), keyDown: down) else { return nil }
        e.flags = flags
        if repeated { e.setIntegerValueField(.keyboardEventAutorepeat, value: 1) }
        return e
    }
    if dryRun {
        dryLine("key \(code) held \(ms) ms", at: .zero)
        return true
    }
    guard let down = event(down: true, repeated: false), let up = event(down: false, repeated: false) else { return false }
    if let why = refusal(at: []) {
        refused = why
        return false
    }
    down.post(tap: .cghidEventTap)
    let end = Date().addingTimeInterval(Double(ms) / 1000)
    var next = Date().addingTimeInterval(NSEvent.keyRepeatDelay)
    var repeats = 0
    var lost: String?
    while next < end {
        Thread.sleep(until: next)
        lost = refusal(at: [])
        guard lost == nil, let again = event(down: true, repeated: true) else { break }
        again.post(tap: .cghidEventTap)
        repeats += 1
        next = next.addingTimeInterval(NSEvent.keyRepeatInterval)
    }
    if lost == nil { Thread.sleep(until: end) }
    up.post(tap: .cghidEventTap)
    logEvent("key \(code) \(mods.joined(separator: "+")) held \(ms) ms, \(repeats) repeats", to: pid)
    if let why = lost {
        refused = why
        return false
    }
    return true
}

/// Scroll events at a screen point. AppKit delivers a scroll only to the window under the
/// session's pointer and drops one posted to the process, so this is the one request that moves
/// the pointer: it warps it to the point, posts the events to the session and warps it back to
/// where it stood (the event log records both places).
func scroll(at: CGPoint, events: [[String: Any]], gap: Int) -> Bool {
    guard let source = CGEventSource(stateID: .hidSystemState), !gestureRefused([at]) else { return false }
    let back = CGEvent(source: nil)?.location ?? at
    if !dryRun {
        CGWarpMouseCursorPosition(at)
    }
    defer {
        if !dryRun {
            CGWarpMouseCursorPosition(back)
        }
    }
    usleep(100_000)
    for spec in events {
        // A pause lets the window draw the frames of what was posted before the next event comes:
        // a gesture's end that lands in the frame of its last moves discards them.
        if let pause = spec["pause"] as? Int {
            usleep(useconds_t(pause * 1000))
            continue
        }
        let pixel = spec["unit"] as? String == "pixel"
        let dy = Int32(spec["dy"] as? Int ?? 0)
        let dx = Int32(spec["dx"] as? Int ?? 0)
        guard let e = CGEvent(
            scrollWheelEvent2Source: source, units: pixel ? .pixel : .line, wheelCount: 2,
            wheel1: dy, wheel2: dx, wheel3: 0)
        else { return false }
        if pixel {
            e.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
            e.setIntegerValueField(.scrollWheelEventScrollPhase, value: Int64(spec["phase"] as? Int ?? 0))
            e.setIntegerValueField(.scrollWheelEventMomentumPhase, value: Int64(spec["momentum"] as? Int ?? 0))
        }
        e.location = at
        guard postSession(e, at: at, what: "scroll") else { return false }
        usleep(useconds_t(gap * 1000))
    }
    usleep(100_000)
    logEvent("scroll \(events.count) at \(at.x),\(at.y) back to \(back.x),\(back.y)", to: pid)
    return true
}

/// The time the window is given to draw a frame after a pointer move, in microseconds.
let POINTER_FRAME_PAUSE: useconds_t = 600_000

/// Whether the events were posted, and the time between the press and the release among them.
struct Posted {
    var ok: Bool
    var pressMs: Double? = nil
}

/// The pointer as a person moves it: a mouse-moved event to the session at a screen point, which
/// moves the pointer there and reaches the window under it, or a left press and release at the
/// point where the pointer already stands (AppKit gives a mouse event only to the window under
/// the session's pointer). Unlike `scroll` it leaves the pointer where it put it: its place is
/// what the scenario tests.
func pointer(at: CGPoint, click: Bool, secondary: Bool = false, mods: [String] = []) -> Posted {
    let flags = mods.reduce(CGEventFlags()) { $0.union(keyMods[$1] ?? []) }
    guard let source = CGEventSource(stateID: .hidSystemState), !gestureRefused([at]) else { return Posted(ok: false) }
    let here = CGEvent(source: nil)?.location ?? at
    let press: [CGEventType] = secondary ? [.rightMouseDown, .rightMouseUp] : [.leftMouseDown, .leftMouseUp]
    // A press is preceded by a move to its point, as a person's pointer arrives before the
    // button goes down: the window reads the pointer over its controls from the move, and a
    // pointer parked there before (a capture of the window or the screen can leave the window
    // without a position for it) would otherwise press with no hover to find a link under it.
    let types: [CGEventType] = click ? [.mouseMoved] + press : [.mouseMoved]
    // When the press and the release were posted: a loaded machine stretches the pause between
    // them, and a press held past the app's click time is no click.
    var posted: [Date] = []
    for type in types {
        let button: CGMouseButton = secondary ? .right : .left
        guard let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: button)
        else { return Posted(ok: false) }
        if type == .mouseMoved {
            e.setIntegerValueField(.mouseEventDeltaX, value: Int64(at.x - here.x))
            e.setIntegerValueField(.mouseEventDeltaY, value: Int64(at.y - here.y))
        } else {
            // A single press: an event left without its click count carries the one the
            // source last posted (a double click's 2), which the app reads as AppKit's count.
            e.setIntegerValueField(.mouseEventClickState, value: 1)
            e.flags = flags
        }
        guard postSession(e, at: at, what: kind(type)) else { return Posted(ok: false) }
        if type != .mouseMoved { posted.append(Date()) }
        // The window draws a frame with the pointer over the point before the button goes down,
        // and another between the press and the release: a press that reaches the frame of the
        // move finds no control under the pointer, and a release in the frame of its press is
        // read as no press.
        usleep(type == .mouseMoved ? POINTER_FRAME_PAUSE : 100_000)
    }
    // What the press changed (a selection, a menu) is drawn before the next request reaches the window.
    if click { usleep(150_000) }
    logEvent("pointer \(click ? "click" : "move") at \(at.x),\(at.y) from \(here.x),\(here.y)", to: pid)
    return Posted(ok: true, pressMs: posted.count == 2 ? posted[1].timeIntervalSince(posted[0]) * 1000 : nil)
}

/// The left button pressed or released at `at`, alone: a press held between the two.
func button(at: CGPoint, down: Bool) -> Bool {
    guard let source = CGEventSource(stateID: .hidSystemState),
          let e = CGEvent(mouseEventSource: source, mouseType: down ? .leftMouseDown : .leftMouseUp,
                          mouseCursorPosition: at, mouseButton: .left)
    else { return false }
    e.setIntegerValueField(.mouseEventClickState, value: 1)
    guard postSession(e, at: at, what: down ? "button down" : "button up") else { return false }
    logEvent("pointer \(down ? "down" : "up") at \(at.x),\(at.y)", to: pid)
    return true
}

/// A left press at `count` times in a row at the point the pointer stands on (a double click
/// when 2), each press carrying its click count as AppKit counts them.
func clicks(at: CGPoint, count: Int) -> Bool {
    guard let source = CGEventSource(stateID: .hidSystemState), !gestureRefused([at]) else { return false }
    for n in 1...max(count, 1) {
        for type in [CGEventType.leftMouseDown, .leftMouseUp] {
            guard let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)
            else { return false }
            e.setIntegerValueField(.mouseEventClickState, value: Int64(n))
            guard postSession(e, at: at, what: "click \(n)") else { return false }
            // Each press and release has a frame of its own (a double click's interval is
            // still far under the system's).
            usleep(40_000)
        }
    }
    logEvent("pointer \(count) clicks at \(at.x),\(at.y)", to: pid)
    return true
}

/// A left drag from `from` to `to` in `steps` moves, as a person selects text: a press at
/// `from`, dragged events along the line, a release at `to`. The pointer stays at `to`.
/// A drag with the left button through `points`: a press at the first, moves through the rest,
/// a release at the last, each step 30 ms apart.
func path(_ points: [CGPoint], release: Bool = true, gap: UInt32 = 30_000) -> Bool {
    guard let source = CGEventSource(stateID: .hidSystemState), let first = points.first,
          let last = points.last, !gestureRefused(points) else { return false }
    func send(_ type: CGEventType, _ at: CGPoint) -> Bool {
        guard let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)
        else { return false }
        if type != .mouseMoved {
            e.setIntegerValueField(.mouseEventClickState, value: 1)
        }
        guard postSession(e, at: at, what: "path \(kind(type))") else { return false }
        usleep(gap)
        return true
    }
    guard send(.mouseMoved, first), send(.leftMouseDown, first) else { return false }
    for at in points.dropFirst() {
        guard send(.leftMouseDragged, at) else { return false }
    }
    if release {
        guard send(.leftMouseUp, last) else { return false }
    }
    logEvent("path of \(points.count) points", to: pid)
    return true
}

/// The time between the phases of `drag`, in microseconds.
let DRAG_PHASE_PAUSE: useconds_t = 400_000

/// `mods` are held from the press to the release (⌥ copies, ⌘ takes an item out of its layout).
func drag(from: CGPoint, to: CGPoint, steps: Int, mods: [String] = []) -> Bool {
    let n = max(steps, 1)
    let line = (0...n).map { i -> CGPoint in
        let t = CGFloat(i) / CGFloat(n)
        return CGPoint(x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t)
    }
    guard let source = CGEventSource(stateID: .hidSystemState), !gestureRefused(line) else { return false }
    let flags = mods.reduce(CGEventFlags()) { $0.union(keyMods[$1] ?? []) }
    func send(_ type: CGEventType, _ at: CGPoint) -> Bool {
        guard let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)
        else { return false }
        // A drag starts with a single press (see `pointer`).
        if type != .mouseMoved {
            e.setIntegerValueField(.mouseEventClickState, value: 1)
            e.flags = flags
        }
        guard postSession(e, at: at, what: "drag \(kind(type))") else { return false }
        usleep(30_000)
        return true
    }
    // The phases of a drag are far enough apart for the window to draw a frame between them: a
    // press, its drags and its release that land in one frame are read as no drag at all.
    guard send(.mouseMoved, from) else { return false }
    usleep(DRAG_PHASE_PAUSE)
    guard send(.leftMouseDown, from) else { return false }
    usleep(DRAG_PHASE_PAUSE)
    for at in line.dropFirst() {
        guard send(.leftMouseDragged, at) else { return false }
    }
    usleep(DRAG_PHASE_PAUSE)
    guard send(.leftMouseUp, to) else { return false }
    logEvent("drag from \(from.x),\(from.y) to \(to.x),\(to.y) \(mods.joined(separator: "+"))", to: pid)
    return true
}

func answer(_ req: [String: Any]) -> [String: Any] {
    allowedFronts = req["allow"] as? [String] ?? []
    refused = nil
    overlayWaited = 0
    var reply = act(req)
    if overlayWaited > 0 {
        reply["waited"] = (overlayWaited * 10).rounded() / 10
    }
    // A request that stopped before posting says why.
    if let why = refused {
        reply["ok"] = false
        reply["error"] = why
    }
    return reply
}

func act(_ req: [String: Any]) -> [String: Any] {
    let op = req["op"] as? String ?? ""
    switch op {
    case "tree":
        return ["ok": true, "roots": roots().enumerated().map { node($1, path: [$0], deep: true) }]
    case "find":
        guard let (e, p) = target(req) else { return ["ok": false, "error": "no match"] }
        return ["ok": true, "node": node(e, path: p, deep: req["deep"] as? Bool ?? false)]
    case "press":
        guard let (e, p) = target(req) else { return ["ok": false, "error": "no match"] }
        let r = AXUIElementPerformAction(e, kAXPressAction as CFString)
        return ["ok": r == .success, "path": p, "code": r.rawValue]
    case "set":
        guard let (e, p) = target(req) else { return ["ok": false, "error": "no match"] }
        // A slider takes a number, a text field a string.
        let value: CFTypeRef
        if let number = req["number"] as? Double {
            value = NSNumber(value: number)
        } else {
            value = (req["value"] as? String ?? "") as CFString
        }
        let r = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, value)
        return ["ok": r == .success, "path": p, "code": r.rawValue]
    case "focus":
        guard let (e, p) = target(req) else { return ["ok": false, "error": "no match"] }
        let r = AXUIElementSetAttributeValue(e, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        return ["ok": r == .success, "path": p, "code": r.rawValue]
    case "window":
        guard let w = mainWindow() else { return ["ok": false, "error": "no window"] }
        return [
            "ok": true, "frame": frame(w) ?? [], "title": string(w, kAXTitleAttribute) ?? "",
            // In a full-screen space of its own, which the green button and the menu give it.
            "full": bool(w, "AXFullScreen") ?? false,
            "windows": windowNumbers(),
            "panels": windowNumbers(above: true),
        ]
    case "resize", "move":
        guard let w = mainWindow() else { return ["ok": false, "error": "no window"] }
        let a = (req["x"] as? Double ?? req["w"] as? Double) ?? 0
        let b = (req["y"] as? Double ?? req["h"] as? Double) ?? 0
        let r: AXError
        if op == "resize" {
            var size = CGSize(width: a, height: b)
            // swiftlint:disable:next force_unwrapping
            r = AXUIElementSetAttributeValue(w, kAXSizeAttribute as CFString, AXValueCreate(.cgSize, &size)!)
        } else {
            var point = CGPoint(x: a, y: b)
            // swiftlint:disable:next force_unwrapping
            r = AXUIElementSetAttributeValue(w, kAXPositionAttribute as CFString, AXValueCreate(.cgPoint, &point)!)
        }
        return ["ok": r == .success, "code": r.rawValue, "frame": frame(w) ?? []]
    case "raise":
        guard let w = mainWindow() else { return ["ok": false, "error": "no window"] }
        let r = AXUIElementPerformAction(w, kAXRaiseAction as CFString)
        return ["ok": r == .success, "code": r.rawValue]
    case "key":
        let target = (req["pid"] as? Int).map { pid_t($0) } ?? pid
        let ok = post(code: req["code"] as? Int ?? -1, mods: req["mods"] as? [String] ?? [], to: target)
        return ["ok": ok]
    case "hold":
        let ok = hold(code: req["code"] as? Int ?? -1, ms: req["ms"] as? Int ?? 0, mods: req["mods"] as? [String] ?? [])
        return ["ok": ok]
    case "scroll":
        let at = CGPoint(x: req["x"] as? Double ?? 0, y: req["y"] as? Double ?? 0)
        let events = req["events"] as? [[String: Any]] ?? []
        return ["ok": scroll(at: at, events: events, gap: req["gap"] as? Int ?? 16)]
    case "pointer":
        let at = CGPoint(x: req["x"] as? Double ?? 0, y: req["y"] as? Double ?? 0)
        let mods = req["mods"] as? [String] ?? []
        let sent = pointer(at: at, click: req["click"] as? Bool ?? false, secondary: req["secondary"] as? Bool ?? false, mods: mods)
        return ["ok": sent.ok, "pressMs": sent.pressMs ?? NSNull()]
    case "clicks":
        let at = CGPoint(x: req["x"] as? Double ?? 0, y: req["y"] as? Double ?? 0)
        return ["ok": clicks(at: at, count: req["count"] as? Int ?? 1)]
    case "button":
        // The left button pressed (`down`) or released at a point, apart: a press held.
        let at = CGPoint(x: req["x"] as? Double ?? 0, y: req["y"] as? Double ?? 0)
        return ["ok": button(at: at, down: req["down"] as? Bool ?? false)]
    case "drag":
        let from = CGPoint(x: req["x"] as? Double ?? 0, y: req["y"] as? Double ?? 0)
        let to = CGPoint(x: req["x2"] as? Double ?? 0, y: req["y2"] as? Double ?? 0)
        return ["ok": drag(from: from, to: to, steps: req["steps"] as? Int ?? 8, mods: req["mods"] as? [String] ?? [])]
    case "path":
        let raw = req["points"] as? [[Double]] ?? []
        return ["ok": path(raw.filter { $0.count == 2 }.map { CGPoint(x: $0[0], y: $0[1]) }, release: req["release"] as? Bool ?? true, gap: UInt32((req["gapMs"] as? Int ?? 30) * 1000))]
    case "front":
        let front = frontApp()
        // `options` are the presentation options in force: which of the menu bar and the Dock are hidden.
        return [
            "ok": true, "pid": front?.processIdentifier ?? 0, "name": front?.localizedName ?? "",
            "options": Int(NSApplication.shared.currentSystemPresentationOptions.rawValue),
        ]
    case "activate":
        // Gives the keyboard back to the app that held it before the viewer took it.
        let target = pid_t(req["pid"] as? Int ?? 0)
        let other = NSRunningApplication(processIdentifier: target)
        if dryRun {
            dryLine("activate pid \(target)", at: .zero)
            return ["ok": true]
        }
        let ok = other?.activate(options: []) ?? false
        logEvent("activate", to: target)
        return ["ok": ok]
    case "onscreen":
        // Every other app's window on the screen: who owns it, its number and its bounds.
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
        let windows = list.compactMap { w -> [String: Any]? in
            guard (w[kCGWindowLayer as String] as? Int) == 0,
                  (w[kCGWindowOwnerPID as String] as? Int32) != pid else { return nil }
            let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
            return [
                "owner": w[kCGWindowOwnerName as String] as? String ?? "",
                "number": w[kCGWindowNumber as String] as? Int ?? 0,
                "bounds": [b["X"], b["Y"], b["Width"], b["Height"]].map { ($0 as? Double) ?? 0 },
            ]
        }
        return ["ok": true, "windows": windows]
    case "screens":
        let screens = NSScreen.screens.map { s -> [String: Any] in
            let f = s.frame
            return ["frame": [f.origin.x, f.origin.y, f.width, f.height].map { Double($0) },
                    "scale": Double(s.backingScaleFactor)]
        }
        return ["ok": true, "screens": screens]
    default:
        return ["ok": false, "error": "unknown op \(op)"]
    }
}

while let line = readLine(strippingNewline: true) {
    let reply: [String: Any]
    if let data = line.data(using: .utf8),
       let req = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] {
        reply = answer(req)
    } else {
        reply = ["ok": false, "error": "not JSON"]
    }
    let data = (try? JSONSerialization.data(withJSONObject: reply)) ?? Data("{\"ok\":false}".utf8)
    FileHandle.standardOutput.write(data)
    FileHandle.standardOutput.write("\n".data(using: .utf8)!)
}
