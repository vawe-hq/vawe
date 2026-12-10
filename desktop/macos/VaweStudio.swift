import Cocoa
import Darwin
import WebKit

final class OutputBuffer: @unchecked Sendable {
    private let lock = NSLock()
    private var chunks: String = ""
    private let maxLength = 16_384

    func append(_ text: String) {
        guard !text.isEmpty else { return }
        lock.lock()
        chunks.append(text)
        if chunks.count > maxLength {
            chunks = String(chunks.suffix(maxLength))
        }
        lock.unlock()
    }

    func reset() {
        lock.lock()
        chunks = ""
        lock.unlock()
    }

    func snapshot() -> String {
        lock.lock()
        defer { lock.unlock() }
        return chunks
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKDownloadDelegate, WKScriptMessageHandler {
    private var window: NSWindow!
    private var webView: WKWebView!

    private var serverProcess: Process?
    private var stderrPipe: Pipe?
    private var stdoutPipe: Pipe?
    private let stderrBuffer = OutputBuffer()

    private var repoRoot: String = ""
    private var nodePath: String?
    private var enginePath: String?
    private var activePort: UInt16 = 8799

    private var healthTimer: Timer?
    private var healthDeadline: Date = .distantPast
    private var isShuttingDown = false
    private var isRestarting = false
    private var hasLoadedStudio = false

    private var downloadDestinations: [ObjectIdentifier: URL] = [:]

    private let healthSession: URLSession = {
        let cfg = URLSessionConfiguration.ephemeral
        cfg.timeoutIntervalForRequest = 0.5
        cfg.timeoutIntervalForResource = 0.5
        cfg.requestCachePolicy = .reloadIgnoringLocalAndRemoteCacheData
        return URLSession(configuration: cfg)
    }()

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.appearance = NSAppearance(named: .darkAqua)

        setupMenuBar()
        setupWindowAndWebView()
        startStudioSequence()

        NSApp.activate(ignoringOtherApps: true)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return true
    }

    func applicationWillTerminate(_ notification: Notification) {
        isShuttingDown = true
        stopHealthPolling()
        terminateServerProcess()
    }

    // MARK: - Menu Bar

    private func setupMenuBar() {
        let mainMenu = NSMenu()

        // App menu
        let appMenuItem = NSMenuItem()
        let appMenu = NSMenu(title: "Vawe Studio")
        appMenu.addItem(withTitle: "About Vawe Studio", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        appMenu.addItem(NSMenuItem.separator())
        appMenu.addItem(withTitle: "Quit Vawe Studio", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appMenuItem.submenu = appMenu
        mainMenu.addItem(appMenuItem)

        // File menu
        let fileMenuItem = NSMenuItem()
        let fileMenu = NSMenu(title: "File")

        let focusDirectorItem = NSMenuItem(title: "Focus AI Director", action: #selector(focusAIDirector(_:)), keyEquivalent: "k")
        focusDirectorItem.target = self
        fileMenu.addItem(focusDirectorItem)

        let exportFilmItem = NSMenuItem(title: "Export Film", action: #selector(exportFilm(_:)), keyEquivalent: "e")
        exportFilmItem.target = self
        fileMenu.addItem(exportFilmItem)

        fileMenu.addItem(NSMenuItem.separator())

        let reloadItem = NSMenuItem(title: "Reload", action: #selector(reloadStudio(_:)), keyEquivalent: "r")
        reloadItem.target = self
        fileMenu.addItem(reloadItem)

        let openBrowserItem = NSMenuItem(title: "Open in Default Browser", action: #selector(openInDefaultBrowser(_:)), keyEquivalent: "B")
        openBrowserItem.keyEquivalentModifierMask = [.command, .shift]
        openBrowserItem.target = self
        fileMenu.addItem(openBrowserItem)

        let openFilmsItem = NSMenuItem(title: "Open Films Folder", action: #selector(openFilmsFolder(_:)), keyEquivalent: "o")
        openFilmsItem.target = self
        fileMenu.addItem(openFilmsItem)

        fileMenuItem.submenu = fileMenu
        mainMenu.addItem(fileMenuItem)

        // Edit menu (enables native Cmd+C / Cmd+V / Cmd+X / Cmd+A in inputs and chat)
        let editMenuItem = NSMenuItem()
        let editMenu = NSMenu(title: "Edit")
        editMenu.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
        let redoItem = NSMenuItem(title: "Redo", action: Selector(("redo:")), keyEquivalent: "Z")
        redoItem.keyEquivalentModifierMask = [.command, .shift]
        editMenu.addItem(redoItem)
        editMenu.addItem(NSMenuItem.separator())
        editMenu.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        editMenu.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        editMenu.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        editMenu.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        editMenuItem.submenu = editMenu
        mainMenu.addItem(editMenuItem)

        // Window menu
        let windowMenuItem = NSMenuItem()
        let windowMenu = NSMenu(title: "Window")
        windowMenu.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        windowMenu.addItem(withTitle: "Zoom", action: #selector(NSWindow.performZoom(_:)), keyEquivalent: "")
        windowMenuItem.submenu = windowMenu
        mainMenu.addItem(windowMenuItem)

        NSApp.mainMenu = mainMenu
        NSApp.windowsMenu = windowMenu
    }

    // MARK: - Window & WebView

    private func setupWindowAndWebView() {
        let frame = NSRect(x: 0, y: 0, width: 1440, height: 900)
        let style: NSWindow.StyleMask = [.titled, .closable, .miniaturizable, .resizable]
        let win = NSWindow(contentRect: frame, styleMask: style, backing: .buffered, defer: false)
        win.title = "Vawe Studio"
        win.minSize = NSSize(width: 1024, height: 680)
        win.appearance = NSAppearance(named: .darkAqua)
        win.titlebarAppearsTransparent = true
        win.backgroundColor = NSColor(srgbRed: 0.02, green: 0.02, blue: 0.024, alpha: 1.0)
        win.center()
        win.delegate = self

        let contentController = WKUserContentController()
        contentController.add(self, name: "vaweApp")

        let config = WKWebViewConfiguration()
        config.userContentController = contentController
        config.preferences.setValue(true, forKey: "developerExtrasEnabled")

        let wv = WKWebView(frame: win.contentView?.bounds ?? frame, configuration: config)
        wv.autoresizingMask = [.width, .height]
        wv.navigationDelegate = self
        wv.setValue(false, forKey: "drawsBackground")

        win.contentView?.addSubview(wv)
        win.makeKeyAndOrderFront(nil)

        self.window = win
        self.webView = wv
    }

    // MARK: - Menu Actions

    @objc private func focusAIDirector(_ sender: Any?) {
        webView?.evaluateJavaScript("window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', metaKey: true }))", completionHandler: nil)
    }

    @objc private func exportFilm(_ sender: Any?) {
        webView?.evaluateJavaScript("window.dispatchEvent(new KeyboardEvent('keydown', { key: 'e', metaKey: true }))", completionHandler: nil)
    }

    @objc private func reloadStudio(_ sender: Any?) {
        if hasLoadedStudio {
            webView.reload()
        } else {
            startStudioSequence()
        }
    }

    @objc private func openInDefaultBrowser(_ sender: Any?) {
        guard let url = URL(string: "http://127.0.0.1:\(activePort)/studio") else { return }
        NSWorkspace.shared.open(url)
    }

    @objc private func openFilmsFolder(_ sender: Any?) {
        let root = repoRoot.isEmpty ? discoverRepoRoot() : repoRoot
        let filmsURL = URL(fileURLWithPath: root).appendingPathComponent("films", isDirectory: true)
        if FileManager.default.fileExists(atPath: filmsURL.path) {
            NSWorkspace.shared.open(filmsURL)
        } else {
            NSWorkspace.shared.open(URL(fileURLWithPath: root, isDirectory: true))
        }
    }

    // MARK: - Discovery

    private func discoverRepoRoot() -> String {
        let fm = FileManager.default
        let env = ProcessInfo.processInfo.environment

        if let envRoot = env["VAWE_APP_ROOT"], !envRoot.isEmpty {
            let candidate = (envRoot as NSString).expandingTildeInPath
            if fm.fileExists(atPath: (candidate as NSString).appendingPathComponent("studio/page-server.mjs")) {
                return candidate
            }
        }

        let startURLs: [URL] = [
            Bundle.main.bundleURL.standardizedFileURL,
            URL(fileURLWithPath: CommandLine.arguments[0]).standardizedFileURL.deletingLastPathComponent(),
            URL(fileURLWithPath: fm.currentDirectoryPath).standardizedFileURL
        ]

        for start in startURLs {
            var current = start
            for _ in 0..<12 {
                let serverFile = current.appendingPathComponent("studio/page-server.mjs").path
                if fm.fileExists(atPath: serverFile) {
                    return current.path
                }
                let parent = current.deletingLastPathComponent()
                if parent.path == current.path { break }
                current = parent
            }
        }

        return "/Users/vandit/Developer/code/vawe"
    }

    private func discoverNodeBinary() -> String? {
        let fm = FileManager.default
        let known = [
            "/opt/homebrew/bin/node",
            "/usr/local/bin/node"
        ]
        for path in known {
            if fm.isExecutableFile(atPath: path) {
                return path
            }
        }

        if let pathEnv = ProcessInfo.processInfo.environment["PATH"] {
            for dir in pathEnv.split(separator: ":") {
                let candidate = String(dir) + "/node"
                if fm.isExecutableFile(atPath: candidate) {
                    return candidate
                }
            }
        }

        // Last attempt: ask /usr/bin/env via login-style PATH lookup
        let probe = Process()
        probe.executableURL = URL(fileURLWithPath: "/usr/bin/env")
        probe.arguments = ["which", "node"]
        let out = Pipe()
        probe.standardOutput = out
        probe.standardError = Pipe()
        var env = ProcessInfo.processInfo.environment
        let basePath = env["PATH"] ?? "/usr/bin:/bin:/usr/sbin:/sbin"
        env["PATH"] = "/opt/homebrew/bin:/usr/local/bin:\(basePath)"
        probe.environment = env

        do {
            try probe.run()
            probe.waitUntilExit()
            if probe.terminationStatus == 0 {
                let data = out.fileHandleForReading.readDataToEndOfFile()
                let resolved = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                if !resolved.isEmpty && fm.isExecutableFile(atPath: resolved) {
                    return resolved
                }
            }
        } catch {
            // Fall through to nil
        }

        return nil
    }

    private func discoverEngineBinary(repoRoot: String) -> String? {
        let fm = FileManager.default
        let env = ProcessInfo.processInfo.environment

        if let envBin = env["VAWE_ENGINE_BIN"], !envBin.isEmpty {
            let expanded = (envBin as NSString).expandingTildeInPath
            if fm.isExecutableFile(atPath: expanded) {
                return expanded
            }
        }

        var cursor = URL(fileURLWithPath: repoRoot).standardizedFileURL
        for _ in 0..<8 {
            let parent = cursor.deletingLastPathComponent()
            if parent.path == cursor.path { break }
            let siblingURL = parent
                .appendingPathComponent("vawe-engine/target/release/vawe-engine")
                .standardizedFileURL
            if fm.isExecutableFile(atPath: siblingURL.path) {
                return siblingURL.path
            }
            cursor = parent
        }

        let localBin = (NSHomeDirectory() as NSString).appendingPathComponent(".local/bin/vawe-engine")
        if fm.isExecutableFile(atPath: localBin) {
            return localBin
        }

        return nil
    }

    private func isPortFree(_ port: UInt16) -> Bool {
        let fd = Darwin.socket(AF_INET, SOCK_STREAM, 0)
        guard fd >= 0 else { return false }
        defer { Darwin.close(fd) }

        var yes: Int32 = 1
        _ = setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, socklen_t(MemoryLayout<Int32>.size))

        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = port.bigEndian
        addr.sin_addr = in_addr(s_addr: inet_addr("127.0.0.1"))

        let result = withUnsafePointer(to: &addr) { ptr in
            ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sockPtr in
                Darwin.bind(fd, sockPtr, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        return result == 0
    }

    private func pickFreePort() -> UInt16 {
        for port in UInt16(8799)...UInt16(8840) {
            if isPortFree(port) {
                return port
            }
        }
        return 8799
    }

    // MARK: - Studio Lifecycle

    private func startStudioSequence() {
        isRestarting = true
        stopHealthPolling()
        terminateServerProcess()
        stderrBuffer.reset()
        hasLoadedStudio = false
        isRestarting = false

        let root = discoverRepoRoot()
        self.repoRoot = root
        let serverScript = (root as NSString).appendingPathComponent("studio/page-server.mjs")
        if !FileManager.default.fileExists(atPath: serverScript) {
            showErrorPage(
                title: "Vawe repository not found",
                summary: "Could not locate studio/page-server.mjs.",
                details: "Checked repo root: \(root)\nSet VAWE_APP_ROOT to your vawe checkout and click Retry."
            )
            return
        }

        guard let node = discoverNodeBinary() else {
            showErrorPage(
                title: "Node.js not found",
                summary: "Vawe Studio requires Node.js 22 or newer.",
                details: "Checked:\n  /opt/homebrew/bin/node\n  /usr/local/bin/node\n  PATH\n\nInstall Node.js (for example: brew install node) and click Retry."
            )
            return
        }

        self.nodePath = node
        self.enginePath = discoverEngineBinary(repoRoot: root)
        self.activePort = pickFreePort()

        showSplashPage(port: activePort, repoRoot: root, enginePath: enginePath)
        launchServerProcess(nodePath: node, repoRoot: root, port: activePort, enginePath: enginePath)
        startHealthPolling()
    }

    private func launchServerProcess(nodePath: String, repoRoot: String, port: UInt16, enginePath: String?) {
        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: nodePath)
        proc.arguments = ["studio/page-server.mjs", "--watch"]
        proc.currentDirectoryURL = URL(fileURLWithPath: repoRoot, isDirectory: true)

        var env = ProcessInfo.processInfo.environment
        let existingPath = env["PATH"] ?? "/usr/bin:/bin:/usr/sbin:/sbin"
        let nodeDir = (nodePath as NSString).deletingLastPathComponent
        let homeLocalBin = (NSHomeDirectory() as NSString).appendingPathComponent(".local/bin")
        let pathParts = [nodeDir, "/opt/homebrew/bin", "/usr/local/bin", homeLocalBin, existingPath]
        env["PATH"] = pathParts.filter { !$0.isEmpty }.joined(separator: ":")
        env["NOOPEN"] = "1"
        env["PORT"] = "\(port)"
        if let enginePath = enginePath {
            env["VAWE_ENGINE_BIN"] = enginePath
        }
        proc.environment = env

        let outPipe = Pipe()
        let errPipe = Pipe()
        proc.standardOutput = outPipe
        proc.standardError = errPipe

        let buffer = self.stderrBuffer
        errPipe.fileHandleForReading.readabilityHandler = { handle in
            let data = handle.availableData
            guard !data.isEmpty else { return }
            if let text = String(data: data, encoding: .utf8) {
                buffer.append(text)
            }
        }

        outPipe.fileHandleForReading.readabilityHandler = { handle in
            _ = handle.availableData
        }

        proc.terminationHandler = { [weak self] finished in
            let status = finished.terminationStatus
            let reason = finished.terminationReason
            Task { @MainActor in
                guard let self = self else { return }
                guard self.serverProcess === finished else { return }
                if self.isShuttingDown || self.isRestarting { return }
                self.stopHealthPolling()
                let logs = self.stderrBuffer.snapshot().trimmingCharacters(in: .whitespacesAndNewlines)
                let reasonText = reason == .uncaughtSignal ? "terminated by signal \(status)" : "exited with code \(status)"
                self.showErrorPage(
                    title: "Vawe Studio server stopped",
                    summary: "The Studio server \(reasonText).",
                    details: logs.isEmpty ? "No stderr output was captured." : logs
                )
            }
        }

        do {
            try proc.run()
            self.serverProcess = proc
            self.stdoutPipe = outPipe
            self.stderrPipe = errPipe
        } catch {
            showErrorPage(
                title: "Failed to start Vawe Studio",
                summary: "Could not spawn the Node.js server process.",
                details: error.localizedDescription
            )
        }
    }

    private func terminateServerProcess() {
        stderrPipe?.fileHandleForReading.readabilityHandler = nil
        stdoutPipe?.fileHandleForReading.readabilityHandler = nil
        stderrPipe = nil
        stdoutPipe = nil

        guard let proc = serverProcess else { return }
        serverProcess = nil

        if proc.isRunning {
            let pid = proc.processIdentifier
            proc.terminate()

            let deadline = Date().addingTimeInterval(0.6)
            while proc.isRunning && Date() < deadline {
                usleep(20_000)
            }
            if proc.isRunning {
                kill(pid, SIGKILL)
            }
        }
    }

    // MARK: - Health Polling

    private func startHealthPolling() {
        stopHealthPolling()
        healthDeadline = Date().addingTimeInterval(10.0)
        pollHealthOnce()
        healthTimer = Timer.scheduledTimer(withTimeInterval: 0.15, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.pollHealthOnce()
            }
        }
    }

    private func stopHealthPolling() {
        healthTimer?.invalidate()
        healthTimer = nil
    }

    private func pollHealthOnce() {
        guard !hasLoadedStudio else {
            stopHealthPolling()
            return
        }

        if Date() > healthDeadline {
            stopHealthPolling()
            let logs = stderrBuffer.snapshot().trimmingCharacters(in: .whitespacesAndNewlines)
            showErrorPage(
                title: "Vawe Studio timed out",
                summary: "http://127.0.0.1:\(activePort)/api/health did not respond within 10 seconds.",
                details: logs.isEmpty ? "No stderr output was captured." : logs
            )
            return
        }

        guard let url = URL(string: "http://127.0.0.1:\(activePort)/api/health") else { return }
        let portForCheck = activePort

        healthSession.dataTask(with: url) { [weak self] _, response, error in
            guard error == nil,
                  let http = response as? HTTPURLResponse,
                  http.statusCode == 200 else {
                return
            }
            Task { @MainActor in
                guard let self = self,
                      !self.hasLoadedStudio,
                      self.activePort == portForCheck else { return }
                self.hasLoadedStudio = true
                self.stopHealthPolling()
                if let studioURL = URL(string: "http://127.0.0.1:\(self.activePort)/studio") {
                    self.webView.load(URLRequest(url: studioURL))
                }
            }
        }.resume()
    }

    // MARK: - Splash & Error HTML

    private func escapeHTML(_ raw: String) -> String {
        raw
            .replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
            .replacingOccurrences(of: "\"", with: "&quot;")
    }

    private func showSplashPage(port: UInt16, repoRoot: String, enginePath: String?) {
        let engineBadge: String
        let badgeClass: String
        if let path = enginePath {
            engineBadge = "vawe-engine detected: \(escapeHTML(path))"
            badgeClass = "badge ok"
        } else {
            engineBadge = "vawe-engine not found (using default renderer)"
            badgeClass = "badge muted"
        }

        let html = """
        <!doctype html>
        <html>
        <head>
        <meta charset="utf-8">
        <style>
          :root { color-scheme: dark; }
          * { box-sizing: border-box; }
          body {
            margin: 0;
            height: 100vh;
            display: flex;
            align-items: center;
            justify-content: center;
            background: #050506;
            color: #f4f4f5;
            font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
            -webkit-font-smoothing: antialiased;
          }
          .card {
            width: 520px;
            max-width: 90vw;
            padding: 36px 32px;
            border-radius: 16px;
            background: #101013;
            border: 1px solid rgba(255,255,255,0.07);
            box-shadow: 0 24px 64px rgba(0,0,0,0.6);
            text-align: center;
          }
          .spinner {
            width: 32px;
            height: 32px;
            margin: 0 auto 20px;
            border-radius: 50%;
            border: 2px solid rgba(255,255,255,0.12);
            border-top-color: #ffffff;
            animation: spin 0.8s linear infinite;
          }
          @keyframes spin { to { transform: rotate(360deg); } }
          h1 {
            margin: 0 0 8px;
            font-size: 20px;
            font-weight: 600;
            letter-spacing: -0.01em;
            color: #ffffff;
          }
          p {
            margin: 0 0 20px;
            font-size: 13px;
            color: #a1a1aa;
          }
          .badge {
            display: inline-block;
            max-width: 100%;
            padding: 8px 12px;
            border-radius: 8px;
            font-size: 12px;
            font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
            word-break: break-all;
          }
          .badge.ok {
            background: rgba(52, 211, 153, 0.10);
            color: #6ee7b7;
          }
          .badge.muted {
            background: rgba(255, 255, 255, 0.05);
            color: #a1a1aa;
          }
          .meta {
            margin-top: 16px;
            font-size: 11px;
            color: #71717a;
            font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
            word-break: break-all;
          }
        </style>
        </head>
        <body>
          <div class="card">
            <div class="spinner"></div>
            <h1>Starting Vawe Studio...</h1>
            <p>Connecting to local Studio server on 127.0.0.1:\(port)</p>
            <div class="\(badgeClass)">\(engineBadge)</div>
            <div class="meta">\(escapeHTML(repoRoot))</div>
          </div>
        </body>
        </html>
        """
        webView.loadHTMLString(html, baseURL: nil)
    }

    private func showErrorPage(title: String, summary: String, details: String) {
        let html = """
        <!doctype html>
        <html>
        <head>
        <meta charset="utf-8">
        <style>
          :root { color-scheme: dark; }
          * { box-sizing: border-box; }
          body {
            margin: 0;
            min-height: 100vh;
            display: flex;
            align-items: center;
            justify-content: center;
            background: #050506;
            color: #f4f4f5;
            font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
            -webkit-font-smoothing: antialiased;
            padding: 32px;
          }
          .card {
            width: 680px;
            max-width: 94vw;
            padding: 32px;
            border-radius: 16px;
            background: #101013;
            border: 1px solid rgba(255,255,255,0.07);
            box-shadow: 0 24px 64px rgba(0,0,0,0.6);
          }
          .tag {
            display: inline-block;
            padding: 4px 10px;
            border-radius: 999px;
            background: rgba(248, 113, 113, 0.12);
            color: #fca5a5;
            font-size: 11px;
            font-weight: 600;
            text-transform: uppercase;
            letter-spacing: 0.06em;
            margin-bottom: 12px;
          }
          h1 {
            margin: 0 0 8px;
            font-size: 22px;
            font-weight: 600;
            color: #ffffff;
          }
          p {
            margin: 0 0 18px;
            font-size: 14px;
            color: #a1a1aa;
            line-height: 1.5;
          }
          pre {
            margin: 0 0 22px;
            padding: 14px 16px;
            border-radius: 10px;
            background: #050506;
            color: #fca5a5;
            font-size: 12px;
            line-height: 1.5;
            font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
            max-height: 280px;
            overflow: auto;
            white-space: pre-wrap;
            word-break: break-word;
          }
          button {
            appearance: none;
            border: none;
            border-radius: 9px;
            padding: 10px 20px;
            font-size: 14px;
            font-weight: 600;
            background: #ffffff;
            color: #050506;
            cursor: pointer;
          }
          button:hover { background: #e4e4e7; }
          button:active { background: #d4d4d8; }
        </style>
        </head>
        <body>
          <div class="card">
            <div class="tag">Startup Error</div>
            <h1>\(escapeHTML(title))</h1>
            <p>\(escapeHTML(summary))</p>
            <pre>\(escapeHTML(details))</pre>
            <button id="retry" type="button">Retry</button>
          </div>
          <script>
            document.getElementById('retry').addEventListener('click', function () {
              if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.vaweApp) {
                window.webkit.messageHandlers.vaweApp.postMessage({ action: 'retry' });
              }
            });
          </script>
        </body>
        </html>
        """
        webView.loadHTMLString(html, baseURL: nil)
    }

    // MARK: - WKScriptMessageHandler

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.name == "vaweApp",
              let body = message.body as? [String: Any],
              let action = body["action"] as? String else {
            return
        }
        if action == "retry" {
            startStudioSequence()
        }
    }

    // MARK: - WKNavigationDelegate

    private func isDownloadURL(_ url: URL) -> Bool {
        if url.path == "/api/download" { return true }
        let ext = url.pathExtension.lowercased()
        return ext == "mp4" || ext == "mov" || ext == "zip"
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void
    ) {
        if navigationAction.shouldPerformDownload {
            decisionHandler(.download)
            return
        }

        if let url = navigationAction.request.url {
            if isDownloadURL(url) {
                decisionHandler(.download)
                return
            }

            if navigationAction.navigationType == .linkActivated,
               let scheme = url.scheme?.lowercased(),
               (scheme == "http" || scheme == "https"),
               url.host != "127.0.0.1",
               url.host != "localhost" {
                NSWorkspace.shared.open(url)
                decisionHandler(.cancel)
                return
            }
        }

        decisionHandler(.allow)
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationResponse: WKNavigationResponse,
        decisionHandler: @escaping @MainActor @Sendable (WKNavigationResponsePolicy) -> Void
    ) {
        if let http = navigationResponse.response as? HTTPURLResponse {
            if let disposition = http.value(forHTTPHeaderField: "Content-Disposition"),
               disposition.lowercased().contains("attachment") {
                decisionHandler(.download)
                return
            }
        }
        if let url = navigationResponse.response.url, isDownloadURL(url) {
            decisionHandler(.download)
            return
        }
        if !navigationResponse.canShowMIMEType {
            decisionHandler(.download)
            return
        }
        decisionHandler(.allow)
    }

    func webView(_ webView: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) {
        download.delegate = self
    }

    func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) {
        download.delegate = self
    }

    // MARK: - WKDownloadDelegate

    private func uniqueDownloadsURL(for suggestedFilename: String) -> URL {
        let fm = FileManager.default
        let downloadsDir = fm.urls(for: .downloadsDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: (NSHomeDirectory() as NSString).appendingPathComponent("Downloads"), isDirectory: true)

        let cleanName = suggestedFilename.isEmpty ? "vawe-export" : (suggestedFilename as NSString).lastPathComponent
        var candidate = downloadsDir.appendingPathComponent(cleanName)
        if !fm.fileExists(atPath: candidate.path) {
            return candidate
        }

        let ext = candidate.pathExtension
        let stem = candidate.deletingPathExtension().lastPathComponent
        var index = 2
        while fm.fileExists(atPath: candidate.path) {
            let numbered = ext.isEmpty ? "\(stem)-\(index)" : "\(stem)-\(index).\(ext)"
            candidate = downloadsDir.appendingPathComponent(numbered)
            index += 1
        }
        return candidate
    }

    func download(
        _ download: WKDownload,
        decideDestinationUsing response: URLResponse,
        suggestedFilename: String,
        completionHandler: @escaping @MainActor @Sendable (URL?) -> Void
    ) {
        let dest = uniqueDownloadsURL(for: suggestedFilename)
        downloadDestinations[ObjectIdentifier(download)] = dest
        completionHandler(dest)
    }

    func downloadDidFinish(_ download: WKDownload) {
        let key = ObjectIdentifier(download)
        if let dest = downloadDestinations.removeValue(forKey: key) {
            NSWorkspace.shared.activateFileViewerSelecting([dest])
        }
    }

    func download(_ download: WKDownload, didFailWithError error: Error, resumeData: Data?) {
        downloadDestinations.removeValue(forKey: ObjectIdentifier(download))
    }
}

MainActor.assumeIsolated {
    let app = NSApplication.shared
    let delegate = AppDelegate()
    app.delegate = delegate
    app.run()
}
