// Starts an app bundle without activating it (NSWorkspace, `activates = false`), as a new
// instance with the arguments and environment given, and prints its pid. The scenarios launch
// the viewer this way so the person's frontmost app keeps the keyboard.
//
//   launch <bundle> [--env NAME=VALUE]... [-- <argument>...]

import AppKit
import Foundation

var args = Array(CommandLine.arguments.dropFirst())
guard !args.isEmpty else {
    FileHandle.standardError.write("usage: launch <bundle> [--env NAME=VALUE]... [-- <argument>...]\n".data(using: .utf8)!)
    exit(2)
}
let bundle = URL(fileURLWithPath: args.removeFirst())
var environment: [String: String] = [:]
var arguments: [String] = []
while !args.isEmpty {
    let a = args.removeFirst()
    if a == "--env", !args.isEmpty {
        let pair = args.removeFirst()
        if let eq = pair.firstIndex(of: "=") {
            environment[String(pair[..<eq])] = String(pair[pair.index(after: eq)...])
        }
    } else if a == "--" {
        arguments = args
        args = []
    }
}

let configuration = NSWorkspace.OpenConfiguration()
configuration.activates = false
configuration.createsNewApplicationInstance = true
configuration.addsToRecentItems = false
configuration.promptsUserIfNeeded = false
configuration.environment = environment
configuration.arguments = arguments

let done = DispatchSemaphore(value: 0)
var status: Int32 = 1
NSWorkspace.shared.openApplication(at: bundle, configuration: configuration) { app, error in
    if let app = app {
        print(app.processIdentifier)
        status = 0
    } else {
        FileHandle.standardError.write("launch: \(error?.localizedDescription ?? "no app")\n".data(using: .utf8)!)
    }
    done.signal()
}
if done.wait(timeout: .now() + 30) == .timedOut {
    FileHandle.standardError.write("launch: timed out\n".data(using: .utf8)!)
}
exit(status)
