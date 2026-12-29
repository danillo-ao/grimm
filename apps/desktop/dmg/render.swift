// Renders background.html at 1x and 2x into background.tiff (SPEC-0006).
import WebKit

let folder = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent().standardizedFileURL
let desktop = folder.deletingLastPathComponent()
let size = NSSize(width: 660, height: 420)

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("render: \(message)\n".utf8))
    exit(1)
}

final class Renderer: NSObject, WKNavigationDelegate {
    func webView(_ view: WKWebView, didFinish _: WKNavigation!) {
        Task { @MainActor in
            do {
                _ = try await view.callAsyncJavaScript("await document.fonts.ready", contentWorld: .page)
                // PDF, not a snapshot: vectors stay sharp at 2x whatever the current display is.
                let shot = NSImage(data: try await view.pdf())!
                let bitmaps = [1, 2].map { scale -> NSBitmapImageRep in
                    let bitmap = NSBitmapImageRep(
                        bitmapDataPlanes: nil, pixelsWide: Int(size.width) * scale, pixelsHigh: Int(size.height) * scale,
                        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!.retagging(with: .sRGB)!
                    bitmap.size = size
                    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
                    shot.draw(in: NSRect(origin: .zero, size: size))
                    return bitmap
                }
                try NSBitmapImageRep.representationOfImageReps(in: bitmaps, using: .tiff, properties: [.compressionMethod: NSBitmapImageRep.TIFFCompression.lzw.rawValue])!
                    .write(to: folder.appendingPathComponent("background.tiff"))
                exit(0)
            } catch { fail("\(error)") }
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let renderer = Renderer()
let view = WKWebView(frame: NSRect(origin: .zero, size: size))
view.navigationDelegate = renderer
view.loadFileURL(folder.appendingPathComponent("background.html"), allowingReadAccessTo: desktop)
DispatchQueue.main.asyncAfter(deadline: .now() + 30) { fail("tempo esgotado") }
app.run()
