// The apps Launch Services offers for opening a file or folder (the Finder's 「다음으로 열기」
// list): one app path a line.
//
//   handlers <file or folder>
import AppKit

guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write(Data("usage: handlers <file or folder>\n".utf8))
    exit(2)
}
let url = URL(fileURLWithPath: CommandLine.arguments[1])
for app in NSWorkspace.shared.urlsForApplications(toOpen: url) {
    print(app.path)
}
