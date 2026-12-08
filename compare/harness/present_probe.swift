// present-probe [repetitions]: which frame does the screen show when several are presented in
// quick succession on a CAMetalLayer, on their own or inside Core Animation transactions
// (presentsWithTransaction, as wgpu-hal change 4 presents during a live resize)? Each trial: a
// grey frame, then frames 1..n (red, green, blue, yellow) in one run-loop turn, in turns of
// their own, or the first in a window resize and the second where winit draws one (drawRect,
// its before-waiting observer); 400 ms later a picture of the window says which is up. A small
// window of its own, no input posted. swiftc -O present_probe.swift -o bin/present-probe
import AppKit
import ImageIO
import Metal
import QuartzCore

let device = MTLCreateSystemDefaultDevice()!
let queue = device.makeCommandQueue()!
let colours: [(Double, Double, Double)] = [(1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 0)]

final class View: NSView {
	let metal = CAMetalLayer()
	var onResize: (() -> Void)?
	var onDraw: (() -> Void)?
	override func draw(_ dirty: NSRect) {
		let f = onDraw
		onDraw = nil
		f?()
	}
	func setup() {
		wantsLayer = true
		metal.device = device
		metal.pixelFormat = .bgra8Unorm
		metal.frame = bounds
		metal.autoresizingMask = [.layerWidthSizable, .layerHeightSizable]
		layer!.addSublayer(metal) // a sublayer, as raw-window-metal makes it
		sync()
	}
	func sync() {
		let scale = window?.backingScaleFactor ?? 2
		metal.contentsScale = scale
		metal.drawableSize = CGSize(width: bounds.width * scale, height: bounds.height * scale)
	}
	override func setFrameSize(_ size: NSSize) {
		super.setFrameSize(size)
		sync()
		let f = onResize
		onResize = nil
		f?()
	}
}

struct Trial { let name: String; let transaction: Bool; let frames: Int; let gap: Double; let resize: Bool; let heavy: Int; let drawables: Int; var second = "turn"; var flush = false }

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let window = NSWindow(contentRect: NSRect(x: 40, y: 40, width: 360, height: 240), styleMask: [.titled, .resizable], backing: .buffered, defer: false)
window.title = "present probe"
let view = View(frame: window.contentView!.bounds)
view.autoresizingMask = [.width, .height]
window.contentView!.addSubview(view)
view.setup()
window.orderFrontRegardless()

// GPU work before a frame's pass, to make it finish later: copies between two large textures.
let big: [MTLTexture] = (0..<2).map { _ in
	let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 4096, height: 4096, mipmapped: false)
	d.storageMode = .private
	return device.makeTexture(descriptor: d)!
}

func frame(_ c: (Double, Double, Double), _ t: Trial, heavy: Int = 0) {
	guard let d = view.metal.nextDrawable() else { print("no drawable"); return }
	let cb = queue.makeCommandBuffer()!
	if heavy > 0 {
		let blit = cb.makeBlitCommandEncoder()!
		for i in 0..<heavy { blit.copy(from: big[i % 2], sourceSlice: 0, sourceLevel: 0, sourceOrigin: MTLOrigin(), sourceSize: MTLSize(width: 4096, height: 4096, depth: 1), to: big[(i + 1) % 2], destinationSlice: 0, destinationLevel: 0, destinationOrigin: MTLOrigin()) }
		blit.endEncoding()
	}
	let pass = MTLRenderPassDescriptor()
	pass.colorAttachments[0].texture = d.texture
	pass.colorAttachments[0].loadAction = .clear
	pass.colorAttachments[0].storeAction = .store
	pass.colorAttachments[0].clearColor = MTLClearColor(red: c.0, green: c.1, blue: c.2, alpha: 1)
	cb.makeRenderCommandEncoder(descriptor: pass)!.endEncoding()
	cb.commit()
	// As wgpu-hal presents: a command buffer of its own.
	let present = queue.makeCommandBuffer()!
	if t.transaction {
		present.commit()
		present.waitUntilScheduled()
		d.present()
	} else {
		present.present(d)
		present.commit()
	}
}

func shown() -> Int {
	let file = NSTemporaryDirectory() + "present-probe-\(getpid()).png"
	let p = Process()
	p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
	p.arguments = ["-x", "-o", "-l\(window.windowNumber)", file]
	try? p.run()
	p.waitUntilExit()
	guard let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: file) as CFURL, nil), let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else { return -2 }
	var px = [UInt8](repeating: 0, count: 4)
	let ctx = CGContext(data: &px, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
	// The middle of the content, below the title bar.
	ctx.draw(img, in: CGRect(x: -Double(img.width) / 2, y: -Double(img.height) / 3, width: Double(img.width), height: Double(img.height)))
	let (r, g, b) = (Int(px[0]), Int(px[1]), Int(px[2]))
	if r > 150 && g < 100 && b < 100 { return 1 }
	if g > 150 && r < 100 && b < 100 { return 2 }
	if b > 150 && r < 100 && g < 100 { return 3 }
	if r > 150 && g > 150 && b < 100 { return 4 }
	return abs(r - g) < 30 && abs(g - b) < 30 ? 0 : -1 // grey, or something else
}

var trials: [Trial] = []
let reps = Int(CommandLine.arguments.dropFirst().first ?? "10")!
for _ in 0..<reps {
	for tx in [true, false] {
		let how = tx ? "in transactions" : "on their own"
		for n in [2, 3, 4] { trials.append(Trial(name: "\(how), \(n) frames in one turn", transaction: tx, frames: n, gap: 0, resize: false, heavy: 0, drawables: 3)) }
		trials.append(Trial(name: "\(how), 2 frames in turns 1 ms apart", transaction: tx, frames: 2, gap: 1, resize: false, heavy: 0, drawables: 3))
		trials.append(Trial(name: "\(how), the first in a window resize, the second in drawRect", transaction: tx, frames: 2, gap: 0, resize: true, heavy: 0, drawables: 3, second: "drawRect"))
		trials.append(Trial(name: "\(how), the first in a window resize, the second in a last before-waiting observer", transaction: tx, frames: 2, gap: 0, resize: true, heavy: 0, drawables: 3, second: "observer"))
		trials.append(Trial(name: "\(how), the first in a window resize, the second in the next turn", transaction: tx, frames: 2, gap: 1, resize: true, heavy: 0, drawables: 3))
	}
	// What might keep the second frame: a flush after each present, or waiting for the commit.
	trials.append(Trial(name: "in transactions, 2 frames in one turn, CATransaction.flush() after each", transaction: true, frames: 2, gap: 0, resize: false, heavy: 0, drawables: 3, flush: true))
	trials.append(Trial(name: "in transactions, the first in a window resize then CATransaction.flush(), the second in a last before-waiting observer", transaction: true, frames: 2, gap: 0, resize: true, heavy: 0, drawables: 3, second: "observer", flush: true))
	trials.append(Trial(name: "in transactions, the first in a window resize, the second in drawRect, CATransaction.flush() after each", transaction: true, frames: 2, gap: 0, resize: true, heavy: 0, drawables: 3, second: "drawRect", flush: true))
	trials.append(Trial(name: "in transactions, the first in a window resize, the second a turn after its transaction's completion block", transaction: true, frames: 2, gap: 0, resize: true, heavy: 0, drawables: 3, second: "committed"))
	trials.append(Trial(name: "in transactions, the first in a window resize, the second in its transaction's completion block", transaction: true, frames: 2, gap: 0, resize: true, heavy: 0, drawables: 3, second: "committed-now"))
}
trials.shuffle()
var results: [String: [Int: Int]] = [:]
var expected: [String: Int] = [:]
var grown = false
let main = DispatchQueue.main

func step(_ t: Trial, _ k: Int, _ done: @escaping () -> Void) {
	let finish = { main.asyncAfter(deadline: .now() + 0.4, execute: done) }
	if k == 0 && t.resize {
		grown.toggle()
		view.onResize = {
			frame(colours[0], t, heavy: t.heavy)
			if t.flush { CATransaction.flush() }
			if t.second == "drawRect" {
				// As winit's view: AppKit's display pass draws the second frame.
				view.onDraw = { frame(colours[1], t); if t.flush { CATransaction.flush() }; finish() }
				view.needsDisplay = true
			} else if t.second == "committed" {
				// Once the transaction that holds the first frame has been committed.
				CATransaction.setCompletionBlock { main.async { frame(colours[1], t); finish() } }
			} else if t.second == "committed-now" {
				CATransaction.setCompletionBlock { frame(colours[1], t); finish() }
			} else if t.second == "observer" {
				// As winit's requested redraw: before the loop waits, after everything else.
				let o = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, false, CFIndex.max - 1) { _, _ in frame(colours[1], t); finish() }
				CFRunLoopAddObserver(CFRunLoopGetMain(), o, .commonModes)
			}
		}
		var f = window.frame
		f.size.width += grown ? 8 : -8
		f.size.height += grown ? 6 : -6
		window.setFrame(f, display: false)
		if t.second != "turn" { return }
	} else {
		frame(colours[k], t, heavy: k == 0 ? t.heavy : 0)
		if t.flush { CATransaction.flush() }
	}
	if k + 1 == t.frames { finish(); return }
	if t.gap == 0 { step(t, k + 1, done) } else { main.asyncAfter(deadline: .now() + t.gap / 1000) { step(t, k + 1, done) } }
}

func run(_ i: Int) {
	if i == trials.count {
		for name in results.keys.sorted() {
			let r = results[name]!
			let n = r.values.reduce(0, +)
			let last = expected[name]!
			print("\(name): the last frame on screen \(r[last] ?? 0) of \(n)" + r.filter { $0.key != last }.sorted { $0.key < $1.key }.map { ", frame \($0.key) \($0.value)" }.joined())
		}
		exit(0)
	}
	let t = trials[i]
	view.metal.presentsWithTransaction = t.transaction
	view.metal.maximumDrawableCount = t.drawables
	frame((0.5, 0.5, 0.5), t)
	main.asyncAfter(deadline: .now() + 0.15) {
		step(t, 0) {
			results[t.name, default: [:]][shown(), default: 0] += 1
			expected[t.name] = t.frames
			run(i + 1)
		}
	}
}
main.asyncAfter(deadline: .now() + 0.5) { run(0) }
app.run()
