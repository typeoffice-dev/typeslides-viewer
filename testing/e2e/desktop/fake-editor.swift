// A stand-in for the editor app, which is a separate private app: it records each folder the
// system hands it (the way the Finder hands a folder to an app) to the file `$EDITOR_LOG`, one
// path a line, then ends.
import AppKit

final class Delegate: NSObject, NSApplicationDelegate {
    func application(_ application: NSApplication, open urls: [URL]) {
        guard let log = ProcessInfo.processInfo.environment["EDITOR_LOG"] else { exit(2) }
        let lines = urls.map { $0.path + "\n" }.joined()
        if let handle = FileHandle(forWritingAtPath: log) {
            handle.seekToEndOfFile()
            handle.write(Data(lines.utf8))
            handle.closeFile()
        } else {
            FileManager.default.createFile(atPath: log, contents: Data(lines.utf8))
        }
        NSApp.terminate(nil)
    }
}

// A stand-in that is never handed a folder ends by itself.
DispatchQueue.main.asyncAfter(deadline: .now() + 120) { NSApp.terminate(nil) }

let app = NSApplication.shared
let delegate = Delegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
