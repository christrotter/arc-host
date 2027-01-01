// Shows the app's page (app/ui/dist) in WebKit, on a service that's running, with no window that anyone sees. It runs a
// script in the page, which can click, type and save pictures. tools/page.sh builds and starts it.
//
//     page SOCKET OUT WIDTHxHEIGHT SCRIPT.js
//
// The script is the body of an async function. It has what's in tools/page.js, such as click(query), and shot(name) for a
// picture. Whatever it returns is printed.

import AppKit
import WebKit

let arguments = CommandLine.arguments
guard arguments.count == 5 else {
    print("usage: page SOCKET OUT WIDTHxHEIGHT SCRIPT.js")
    exit(2)
}
let (socketPath, out) = (arguments[1], URL(fileURLWithPath: arguments[2]))
// beside its data, as the pretend service has it
let logs = URL(fileURLWithPath: socketPath).deletingLastPathComponent().appendingPathComponent("../logs").standardized
let sides = arguments[3].split(separator: "x").compactMap { Double($0) }
let script = try String(contentsOfFile: arguments[4], encoding: .utf8)
let environment = ProcessInfo.processInfo.environment
let dist = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../app/ui/dist").standardized

func json(_ value: Any) -> String {
    String(data: try! JSONSerialization.data(withJSONObject: value, options: .fragmentsAllowed), encoding: .utf8)!
}

struct Failed: Error { let answer: [String: Any] }

/// A connection to the service: a line for each request, and one back.
final class Connection {
    private let file: Int32
    private var rest = Data()

    init() throws {
        file = socket(AF_UNIX, SOCK_STREAM, 0)
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: socketPath.utf8) }
        let size = socklen_t(MemoryLayout<sockaddr_un>.size)
        let isThere = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(file, $0, size) == 0 }
        }
        guard isThere else { throw Failed(answer: ["error": "the service isn't running"]) }
    }

    deinit { close(file) }

    func send(_ request: [String: Any]) {
        let line = Array((json(request.merging(["id": 1]) { old, _ in old }) + "\n").utf8)
        var sent = 0
        while sent < line.count {
            let more = line[sent...].withUnsafeBytes { write(file, $0.baseAddress, $0.count) }
            guard more > 0 else { return }
            sent += more
        }
    }

    func next() -> [String: Any]? {
        var some = [UInt8](repeating: 0, count: 1 << 16)
        while true {
            if let end = rest.firstIndex(of: 10) {
                let line = rest[rest.startIndex..<end]
                rest = Data(rest[(end + 1)...])
                return try? JSONSerialization.jsonObject(with: line) as? [String: Any]
            }
            let count = read(file, &some, some.count)
            guard count > 0 else { return nil }
            rest.append(contentsOf: some[0..<count])
        }
    }

    static func ask(_ request: [String: Any]) throws -> Any {
        let connection = try Connection()
        connection.send(request)
        guard let answer = connection.next() else { throw Failed(answer: ["error": "the service went away"]) }
        guard answer["error"] == nil else { throw Failed(answer: answer) }
        return answer["ok"] ?? NSNull()
    }
}

/// What the page finds in the real app, for as much as it needs.
let standIn = """
window.__answers = {};
const invoke = async (command, more = {}) => {
  if (command in window.__answers) return window.__answers[command];
  const answer = JSON.parse(await webkit.messageHandlers.shell.postMessage(JSON.stringify({ command, more })));
  if ('error' in answer) throw answer.error;
  return answer.ok;
};
window.__heard = [];
window.__TAURI__ = {
  core: { invoke },
  event: { listen: async (_, heard) => window.__heard.push(heard) },
};
for (const level of ['log', 'warn', 'error']) console[level] = (...all) => void invoke('print', { text: all.map(String).join(' ') });
window.addEventListener('error', ({ message }) => console.error('ERROR', message));
"""

let helpers = """
const invoke = window.__TAURI__.core.invoke;
const shot = async (name) => { await wait(60); await invoke('shot', { name }); };

"""
let shared = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("page.js")

final class Page: NSObject, WKURLSchemeHandler, WKScriptMessageHandlerWithReply, WKNavigationDelegate {
    private var view: WKWebView!
    private var window: NSWindow!

    func start() {
        let configuration = WKWebViewConfiguration()
        configuration.setURLSchemeHandler(self, forURLScheme: "page")
        configuration.websiteDataStore = .nonPersistent()
        let content = configuration.userContentController
        content.addScriptMessageHandler(self, contentWorld: .page, name: "shell")
        content.addUserScript(WKUserScript(source: standIn, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        let frame = NSRect(x: 0, y: 0, width: sides[0], height: sides[1])
        view = WKWebView(frame: frame, configuration: configuration)
        view.navigationDelegate = self
        // it's drawn though no screen shows it
        view.setValue(false, forKey: "windowOcclusionDetectionEnabled")
        view.setValue(Double(environment["ARC_PAGE_SCALE"] ?? "") ?? 2, forKey: "overrideDeviceScaleFactor")
        window = NSWindow(contentRect: frame.offsetBy(dx: -20000, dy: -20000), styleMask: .borderless, backing: .buffered, defer: false)
        window.contentView = view
        window.orderFrontRegardless()
        view.load(URLRequest(url: URL(string: "page://app/index.html")!))
    }

    func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) {
        view.callAsyncJavaScript(try! String(contentsOf: shared, encoding: .utf8) + helpers + script, in: nil, in: .page) { result in
            switch result {
            case .success(let value):
                if !(value is NSNull) { print(value as? String ?? json(value)) }
                exit(0)
            case .failure(let error):
                print("FAILED", (error as NSError).userInfo["WKJavaScriptExceptionMessage"] ?? error)
                exit(1)
            }
        }
    }

    // ---- the page's files

    func webView(_ view: WKWebView, start task: WKURLSchemeTask) {
        let url = task.request.url!
        let kinds = ["html": "text/html", "js": "text/javascript", "css": "text/css", "ttf": "font/ttf", "otf": "font/otf", "woff2": "font/woff2", "svg": "image/svg+xml", "png": "image/png"]
        guard let data = try? Data(contentsOf: dist.appendingPathComponent(url.path)) else {
            print("there's no", url.path)
            return task.didFailWithError(URLError(.fileDoesNotExist))
        }
        let kind = kinds[url.pathExtension] ?? "application/octet-stream"
        task.didReceive(URLResponse(url: url, mimeType: kind, expectedContentLength: data.count, textEncodingName: "utf-8"))
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ view: WKWebView, stop task: WKURLSchemeTask) {}

    // ---- what the app does for the page

    func userContentController(
        _ controller: WKUserContentController, didReceive message: WKScriptMessage,
        replyHandler: @escaping @MainActor @Sendable (Any?, String?) -> Void
    ) {
        let said = try! JSONSerialization.jsonObject(with: Data((message.body as! String).utf8)) as! [String: Any]
        let more = said["more"] as? [String: Any] ?? [:]
        let answer = { (value: Any) in replyHandler(json(["ok": value]), nil) }
        switch said["command"] as! String {
        case "ask":
            let request = more["request"] as! [String: Any]
            DispatchQueue.global().async {
                let reply: [String: Any]
                do {
                    reply = ["ok": try Connection.ask(request)]
                } catch {
                    reply = ["error": (error as! Failed).answer]
                }
                DispatchQueue.main.async { replyHandler(json(reply), nil) }
            }
        case "listen":
            listen()
            answer(NSNull())
        case "apps":
            answer(NSWorkspace.shared.runningApplications.filter { $0.activationPolicy == .regular }.compactMap(app))
        case "installed_apps":
            let folders = ["/Applications", "/System/Applications"].map(URL.init(fileURLWithPath:))
            let files = folders.flatMap { (try? FileManager.default.contentsOfDirectory(at: $0, includingPropertiesForKeys: nil)) ?? [] }
            answer(files.filter { $0.pathExtension == "app" }.compactMap { file -> Any? in
                guard let id = Bundle(url: file)?.bundleIdentifier else { return nil }
                return ["bundleId": id, "name": file.deletingPathExtension().lastPathComponent, "icon": NSNull()]
            })
        case "app":
            let running = NSWorkspace.shared.runningApplications.first {
                $0.bundleIdentifier == more["bundleId"] as? String || $0.localizedName == more["name"] as? String
            }
            if let running { return answer(app(running) ?? NSNull()) }
            let url = (more["bundleId"] as? String).flatMap(NSWorkspace.shared.urlForApplication(withBundleIdentifier:))
            guard let url else { return answer(NSNull()) }
            answer([
                "bundleId": more["bundleId"]!, "name": url.deletingPathExtension().lastPathComponent,
                "icon": picture(NSWorkspace.shared.icon(forFile: url.path)),
            ])
        case "point":
            answer(NSWorkspace.shared.runningApplications.first { $0.bundleIdentifier == "com.apple.finder" }.flatMap(app) ?? NSNull())
        case "shot":
            let name = more["name"] as! String
            let configuration = WKSnapshotConfiguration()
            configuration.afterScreenUpdates = true
            view.takeSnapshot(with: configuration) { image, error in
                guard let image, let bits = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
                    print("no picture:", error ?? "")
                    return answer(NSNull())
                }
                let file = out.appendingPathComponent(name + ".png")
                try? NSBitmapImageRep(cgImage: bits).representation(using: .png, properties: [:])?.write(to: file)
                answer(NSNull())
            }
        case "print":
            print(more["text"] as! String)
            answer(NSNull())
        case "themes":
            answer(more["seen"] as? String == "" ? themes() : NSNull())
        case "save_palette", "delete_palette":
            guard let folder = palettes else { return replyHandler(json(["error": "there's no ARC_HOST_THEMES"]), nil) }
            let file = folder.appendingPathComponent((more["id"] as! String) + ".json")
            if let text = more["text"] as? String {
                try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                try? text.write(to: file, atomically: true, encoding: .utf8)
            } else {
                try? FileManager.default.removeItem(at: file)
            }
            answer(NSNull())
        case "ready", "state":
            answer(NSNull())
        case "build":
            answer("2026-01-02 03:04:05 (abc1234)")
        case "login":
            // "off" is a Mac where the app is new
            answer(environment["ARC_PAGE_LOGIN"] ?? "on")
        case "logs":
            let files = (try? FileManager.default.contentsOfDirectory(at: logs, includingPropertiesForKeys: [.fileSizeKey, .contentModificationDateKey])) ?? []
            answer(files.map { file -> [String: Any] in
                let about = try? file.resourceValues(forKeys: [.fileSizeKey, .contentModificationDateKey])
                let changed = Int(about?.contentModificationDate?.timeIntervalSince1970 ?? 0)
                return ["name": file.lastPathComponent, "size": about?.fileSize ?? 0, "changed": changed]
            })
        case "log":
            let bytes = (try? Data(contentsOf: logs.appendingPathComponent(more["name"] as! String))) ?? Data()
            let from = more["from"] as! Int > bytes.count ? 0 : more["from"] as! Int
            let end = (bytes.lastIndex(of: 10) ?? from - 1) + 1
            let text = String(decoding: bytes[from..<max(from, end)], as: UTF8.self)
            answer(["text": text, "from": from, "to": max(from, end)])
        case let command:
            print("(\(command) \(json(more)))")
            answer(NSNull())
        }
    }

    /// Next to the themes, as the app has them.
    private var palettes: URL? {
        environment["ARC_HOST_THEMES"].map { URL(fileURLWithPath: $0).deletingLastPathComponent().appendingPathComponent("palettes") }
    }

    /// The user's own, as `app/src/themes.rs` has them, but only once and only from `ARC_HOST_THEMES`: a look can't depend on
    /// what's on this computer.
    private func themes() -> Any {
        guard let folder = environment["ARC_HOST_THEMES"].map(URL.init(fileURLWithPath:)) else { return NSNull() }
        let within = { (folder: URL) in
            (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)) ?? []
        }
        let kinds = [
            "ttf": "font/ttf", "otf": "font/otf", "woff2": "font/woff2", "png": "image/png", "jpg": "image/jpeg", "gif": "image/gif",
            "webp": "image/webp", "svg": "image/svg+xml",
        ]
        let all = within(folder).filter(\.hasDirectoryPath).map { theme -> [String: Any] in
            var files: [String: String] = [:]
            for file in within(theme) {
                guard let data = try? Data(contentsOf: file) else { continue }
                if ["theme.json", "theme.css"].contains(file.lastPathComponent) {
                    files[file.lastPathComponent] = String(decoding: data, as: UTF8.self)
                } else if let kind = kinds[file.pathExtension.lowercased()] {
                    files[file.lastPathComponent] = "data:\(kind);base64,\(data.base64EncodedString())"
                }
            }
            return ["id": theme.lastPathComponent, "isOwn": true, "files": files]
        }
        let files = within(palettes!).filter { $0.pathExtension == "json" }.map { file in
            (file.deletingPathExtension().lastPathComponent, (try? String(contentsOf: file, encoding: .utf8)) ?? "")
        }
        return ["stamp": "once", "themes": all, "palettes": Dictionary(files) { one, _ in one }] as [String: Any]
    }

    private func app(_ app: NSRunningApplication) -> [String: Any]? {
        guard let id = app.bundleIdentifier, let name = app.localizedName else { return nil }
        return ["bundleId": id, "name": name, "icon": app.icon.map(picture) ?? NSNull()]
    }

    private func picture(_ image: NSImage) -> String {
        let small = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: 64, pixelsHigh: 64, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: small)
        image.draw(in: NSRect(x: 0, y: 0, width: 64, height: 64))
        return "data:image/png;base64," + small.representation(using: .png, properties: [:])!.base64EncodedString()
    }

    private func listen() {
        Thread.detachNewThread { [weak self] in
            var isFirst = true
            while true {
                if let connection = try? Connection() {
                    connection.send(["do": "watch"])
                    while let heard = connection.next() {
                        let event = heard["ok"].map { ["event": "here", "status": $0] } ?? heard
                        self?.tell(event)
                    }
                    self?.tell(["event": "gone"])
                } else if isFirst {
                    self?.tell(["event": "gone"])
                }
                isFirst = false
                Thread.sleep(forTimeInterval: 0.3)
            }
        }
    }

    private func tell(_ heard: [String: Any]) {
        let text = json(heard)
        DispatchQueue.main.async {
            self.view.evaluateJavaScript("for (const heard of window.__heard) heard({ payload: \(text) }); null")
        }
    }
}

setbuf(stdout, nil)
let page = Page()
NSApplication.shared.setActivationPolicy(.accessory)
page.start()
DispatchQueue.main.asyncAfter(deadline: .now() + 90) {
    print("FAILED: it took too long")
    exit(1)
}
NSApplication.shared.run()
