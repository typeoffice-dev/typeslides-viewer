// Reads the text of a PNG with the system's Vision text recogniser (Korean and English), for the
// web page, which publishes no accessibility tree: the lane compiles it once (lib/ocr.mjs).
//
//   ocr <image.png> [scale]   prints the recognised lines, one per line; `scale` enlarges the
//                             image first (small interface text reads best at 3)

import Foundation
import Vision
import AppKit

let args = CommandLine.arguments
guard args.count >= 2, let image = NSImage(contentsOfFile: args[1]),
      var cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    FileHandle.standardError.write("ocr: cannot read the image\n".data(using: .utf8)!)
    exit(2)
}
let scale = args.count >= 3 ? (Double(args[2]) ?? 1) : 1
if scale != 1, let ctx = CGContext(data: nil, width: Int(Double(cg.width) * scale), height: Int(Double(cg.height) * scale),
                                  bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) {
    ctx.interpolationQuality = .high
    ctx.draw(cg, in: CGRect(x: 0, y: 0, width: ctx.width, height: ctx.height))
    if let big = ctx.makeImage() { cg = big }
}
let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.recognitionLanguages = ["ko-KR", "en-US"]
request.usesLanguageCorrection = false
let handler = VNImageRequestHandler(cgImage: cg, options: [:])
do { try handler.perform([request]) } catch {
    FileHandle.standardError.write("ocr: \(error)\n".data(using: .utf8)!)
    exit(1)
}
for o in request.results ?? [] {
    if let c = o.topCandidates(1).first { print(c.string) }
}
