// resize-frames: what a window showed during a live resize, frame by frame.
//
//   resize-frames <capture> <plan.json> <out-dir>    JSON on stdout, example PNGs in out-dir
//   resize-frames selftest                           the classifier on made-up frames
// RESIZE_WHY=<ms>,<ms>... prints, for the frames at those times, how close each other size comes.
//
// <capture> is `drive frames`' output (<capture>.json, <capture>.raw). The plan (run.mjs,
// `live_resize`) says when the drag was (`live`), when the window was held at each size it
// passed through for a reference frame (`refs`, set by AX after the drag, each left to
// settle), the title bar's height in points, and the key the examples are named by.
//
// Every complete frame of the drag is compared with the settled frame of the same window
// size (ScreenCaptureKit's `screen_rect`, from the same composited frame as the pixels). One
// that matches is good. One that does not is, in this order:
//   wrong_size  another size's frame, unscaled, from the top left of the content
//   stretched   another size's frame scaled to the window's size
//   blank       most of what differs is one colour (the window's background, black, or
//               transparent): nothing drawn there yet
//   other       none of these
// The other sizes are those of the 24 frames either side; one from a later frame is `ahead`
// (the content has a size the window has not yet), from an earlier one `behind`. Frames of a
// size with no reference are `unchecked`. Bad frames whose title bar differs from the
// reference's too are counted by kind (`title_bar_differs`): the title bar is the window
// server's, so those are the whole window scaled, not only the app's content.
//
// Images are compared at the capture's scale (0.5 px a point): a pixel differs when a channel
// is off by more than 40/255, a frame when over 0.5% of its pixels do. ScreenCaptureKit scales
// the window to fill its buffer, so a frame of another size was resampled from another scale:
// those comparisons are at half that size (`halved`), and a match is under 0.6% of the pixels
// and under half of what differs from the frame's own reference.

import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let PIXEL = 40 // a channel off by more than this: the pixel differs
let FRAME = 0.005 // more of the pixels than this differ: the frame differs
let MATCH = 0.006 // at most this many differ, halved: the frame shows that other size
let NEAR = 24 // frames either side another size may come from

struct Image {
	var w: Int, h: Int
	var px: [UInt8] // RGBA

	init(w: Int, h: Int, fill: (UInt8, UInt8, UInt8, UInt8) = (0, 0, 0, 0)) {
		self.w = w
		self.h = h
		px = [UInt8](repeating: 0, count: w * h * 4)
		for i in 0..<(w * h) { px[i * 4] = fill.0; px[i * 4 + 1] = fill.1; px[i * 4 + 2] = fill.2; px[i * 4 + 3] = fill.3 }
	}

	@inline(__always) func at(_ x: Int, _ y: Int) -> Int { (y * w + x) * 4 }

	/// Bilinear, as the compositor scales a layer whose contents are another size.
	func scaled(to nw: Int, _ nh: Int) -> Image {
		var o = Image(w: nw, h: nh)
		if nw == 0 || nh == 0 || w == 0 || h == 0 { return o }
		let sx = Double(w) / Double(nw), sy = Double(h) / Double(nh)
		for y in 0..<nh {
			let fy = max(0, (Double(y) + 0.5) * sy - 0.5)
			let y0 = min(h - 1, Int(fy)), y1 = min(h - 1, y0 + 1), ty = fy - Double(y0)
			for x in 0..<nw {
				let fx = max(0, (Double(x) + 0.5) * sx - 0.5)
				let x0 = min(w - 1, Int(fx)), x1 = min(w - 1, x0 + 1), tx = fx - Double(x0)
				for c in 0..<4 {
					let a = Double(px[at(x0, y0) + c]) * (1 - tx) + Double(px[at(x1, y0) + c]) * tx
					let b = Double(px[at(x0, y1) + c]) * (1 - tx) + Double(px[at(x1, y1) + c]) * tx
					o.px[o.at(x, y) + c] = UInt8((a * (1 - ty) + b * ty).rounded())
				}
			}
		}
		return o
	}

	/// Half the size, each pixel the mean of four: what is left once resampling is not.
	func halved() -> Image {
		var o = Image(w: w / 2, h: h / 2)
		for y in 0..<o.h {
			for x in 0..<o.w {
				for c in 0..<4 {
					let s = Int(px[at(2 * x, 2 * y) + c]) + Int(px[at(2 * x + 1, 2 * y) + c]) + Int(px[at(2 * x, 2 * y + 1) + c]) + Int(px[at(2 * x + 1, 2 * y + 1) + c])
					o.px[o.at(x, y) + c] = UInt8(s / 4)
				}
			}
		}
		return o
	}

	func crop(_ x0: Int, _ y0: Int, _ cw: Int, _ ch: Int) -> Image {
		var o = Image(w: max(0, cw), h: max(0, ch))
		for y in 0..<o.h {
			for x in 0..<o.w {
				let sx = x0 + x, sy = y0 + y
				guard sx >= 0, sy >= 0, sx < w, sy < h else { continue }
				for c in 0..<4 { o.px[o.at(x, y) + c] = px[at(sx, sy) + c] }
			}
		}
		return o
	}
}

/// The share of pixels of `a` and `b` over [x0, x1) x [y0, y1) that differ.
func differ(_ a: Image, _ b: Image, _ x0: Int, _ y0: Int, _ x1: Int, _ y1: Int, step: Int = 1) -> Double {
	var n = 0, d = 0
	var y = y0
	while y < y1 {
		var x = x0
		while x < x1 {
			let i = a.at(x, y), j = b.at(x, y)
			n += 1
			for c in 0..<4 where abs(Int(a.px[i + c]) - Int(b.px[j + c])) > PIXEL { d += 1; break }
			x += step
		}
		y += step
	}
	return n == 0 ? 1 : Double(d) / Double(n)
}

struct Verdict {
	var kind: String
	var differ: Double // from the reference of its own size
	var match: (Int, Int)? = nil // the other size it shows
	var ahead: Bool? = nil // that size is a later frame's
	var match_differ: Double? = nil
	var colour: String? = nil // blank: the colour; wrong_size: what fills the rest
	var share: Double? = nil // blank: of the window
}

func hex(_ p: [UInt8]) -> String { String(format: "#%02x%02x%02x/%02x", p[0], p[1], p[2], p[3]) }

/// The most common colour of `img` over the pixels where `mask` holds, and its share of them.
func dominant(_ img: Image, _ mask: (Int, Int) -> Bool) -> (String, Double, Int)? {
	var counts: [UInt32: Int] = [:]
	var n = 0
	for y in 0..<img.h {
		for x in 0..<img.w where mask(x, y) {
			let i = img.at(x, y)
			// 16 levels a channel: antialiasing does not split a flat colour.
			let key = (UInt32(img.px[i] >> 4) << 12) | (UInt32(img.px[i + 1] >> 4) << 8) | (UInt32(img.px[i + 2] >> 4) << 4) | UInt32(img.px[i + 3] >> 4)
			counts[key, default: 0] += 1
			n += 1
		}
	}
	guard n > 0, let (key, c) = counts.max(by: { $0.value < $1.value }) else { return nil }
	let p = [UInt8((key >> 12) & 15) * 17, UInt8((key >> 8) & 15) * 17, UInt8((key >> 4) & 15) * 17, UInt8(key & 15) * 17]
	return (hex(p), Double(c) / Double(n), n)
}

/// The reference of a size other than a frame's own, in points, and whether a later frame has it.
struct Other {
	let size: (Int, Int)
	let ahead: Bool
	let img: Image
	let half: Image
}

/// `live` (a window of its own size) against the reference of that size (`ref`, and `ref_half`
/// halved), and if it differs, against `others`. `bar` is the title bar's height in pixels: the
/// window server draws it at the window's size, the app the content below it.
func classify(_ live: Image, _ ref: Image, _ ref_half: Image, others: [Other], bar: Int) -> Verdict {
	let d0 = differ(live, ref, 0, 0, live.w, live.h)
	if d0 <= FRAME { return Verdict(kind: "good", differ: d0) }
	let lh = live.halved(), hb = bar / 2
	let own = differ(lh, ref_half, 0, hb, lh.w, lh.h)
	var best: (kind: String, other: Other, d: Double)? = nil
	let content_h = live.h - bar
	for o in others where !(o.img.w == live.w && o.img.h == live.h) {
		// Unscaled, from the content's top left.
		let ow = min(o.half.w, lh.w), oh = min(o.half.h, lh.h)
		if oh > hb {
			let d = differ(lh, o.half, 0, hb, ow, oh)
			if best == nil || d < best!.d { best = ("wrong_size", o, d) }
		}
		// Scaled to the window's size.
		if content_h > 0 && o.img.h > bar {
			let content = o.img.crop(0, bar, o.img.w, o.img.h - bar).scaled(to: live.w, content_h)
			var s = live
			for y in 0..<content_h { for x in 0..<live.w { for c in 0..<4 { s.px[s.at(x, y + bar) + c] = content.px[content.at(x, y) + c] } } }
			let d = differ(lh, s.halved(), 0, hb, lh.w, lh.h)
			if best == nil || d < best!.d { best = ("stretched", o, d) }
		}
	}
	if let b = best, b.d <= MATCH, b.d < own / 2 {
		var v = Verdict(kind: b.kind, differ: d0, match: b.other.size, ahead: b.other.ahead, match_differ: b.d)
		let o = b.other.img
		if b.kind == "wrong_size" && (o.w < live.w || o.h < live.h) {
			// What fills the window past the other frame.
			v.colour = dominant(live) { x, y in y >= bar && (x >= o.w || y >= o.h) }?.0
		}
		return v
	}
	// Mostly one colour where it differs: nothing drawn there.
	let mask = { (x: Int, y: Int) -> Bool in
		let i = live.at(x, y)
		for c in 0..<4 where abs(Int(live.px[i + c]) - Int(ref.px[i + c])) > PIXEL { return true }
		return false
	}
	if let (colour, share, n) = dominant(live, mask), share >= 0.7 {
		return Verdict(kind: "blank", differ: d0, colour: colour, share: Double(n) / Double(live.w * live.h))
	}
	return Verdict(kind: "other", differ: d0, match: best?.other.size, ahead: best?.other.ahead, match_differ: best?.d)
}

// ---------------------------------------------------------------- capture

struct Meta {
	var display: UInt64
	var status: String
	var w = 0, h = 0, offset = -1
	var content: CGRect? = nil
	var screen: CGRect? = nil
	var scale_factor = 1.0
}

func rect(_ v: Any?) -> CGRect? {
	guard let d = v as? [String: Double], let x = d["x"], let y = d["y"], let w = d["w"], let h = d["h"] else { return nil }
	return CGRect(x: x, y: y, width: w, height: h)
}

func load_meta(_ path: String) -> [Meta] {
	guard let text = try? String(contentsOfFile: path, encoding: .utf8) else { fatal("cannot read \(path)") }
	return text.split(separator: "\n").compactMap { line in
		guard let j = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else { return nil }
		var m = Meta(display: (j["display_ns"] as? NSNumber)?.uint64Value ?? 0, status: j["status"] as? String ?? "")
		m.w = (j["w"] as? Int) ?? 0
		m.h = (j["h"] as? Int) ?? 0
		m.offset = (j["offset"] as? Int) ?? -1
		m.content = rect(j["content_rect"])
		m.screen = rect(j["screen_rect"])
		m.scale_factor = (j["scale_factor"] as? NSNumber)?.doubleValue ?? 1
		return m
	}
}

func fatal(_ s: String) -> Never {
	FileHandle.standardError.write((s + "\n").data(using: .utf8)!)
	exit(1)
}

/// The buffer as RGBA, from BGRA.
func buffer(_ raw: Data, _ m: Meta) -> Image? {
	guard m.offset >= 0, m.offset + m.w * m.h * 4 <= raw.count else { return nil }
	var img = Image(w: m.w, h: m.h)
	raw.withUnsafeBytes { (src: UnsafeRawBufferPointer) in
		let b = src.baseAddress!.assumingMemoryBound(to: UInt8.self) + m.offset
		for i in 0..<(m.w * m.h) {
			img.px[i * 4] = b[i * 4 + 2]
			img.px[i * 4 + 1] = b[i * 4 + 1]
			img.px[i * 4 + 2] = b[i * 4]
			img.px[i * 4 + 3] = b[i * 4 + 3]
		}
	}
	return img
}

/// The bounding box of pixels that are not transparent.
func opaque_box(_ img: Image) -> CGRect {
	var x0 = img.w, y0 = img.h, x1 = 0, y1 = 0
	for y in 0..<img.h {
		for x in 0..<img.w where img.px[img.at(x, y) + 3] > 0 {
			x0 = min(x0, x); y0 = min(y0, y); x1 = max(x1, x + 1); y1 = max(y1, y + 1)
		}
	}
	return x1 > x0 ? CGRect(x: x0, y: y0, width: x1 - x0, height: y1 - y0) : .zero
}

func write_png(_ img: Image, _ path: String) {
	let data = Data(img.px) as CFData
	guard let provider = CGDataProvider(data: data),
		let cg = CGImage(width: img.w, height: img.h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: img.w * 4,
			space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
			provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent),
		let dest = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, UTType.png.identifier as CFString, 1, nil)
	else { return }
	CGImageDestinationAddImage(dest, cg, nil)
	CGImageDestinationFinalize(dest)
}

/// Side by side, on grey, top-aligned.
func side_by_side(_ images: [Image]) -> Image {
	let gap = 12
	let w = images.reduce(0) { $0 + $1.w } + gap * (images.count + 1)
	let h = (images.map(\.h).max() ?? 0) + gap * 2
	var o = Image(w: w, h: h, fill: (128, 128, 128, 255))
	var x0 = gap
	for img in images {
		for y in 0..<img.h { for x in 0..<img.w { for c in 0..<4 { o.px[o.at(x0 + x, gap + y) + c] = img.px[img.at(x, y) + c] } } }
		x0 += img.w + gap
	}
	return o
}

func analyse(_ capture: String, _ plan_path: String, _ out: String) {
	guard let pd = FileManager.default.contents(atPath: plan_path),
		let plan = try? JSONSerialization.jsonObject(with: pd) as? [String: Any],
		let live = plan["live"] as? [String: NSNumber],
		let refs_plan = plan["refs"] as? [[String: NSNumber]]
	else { fatal("cannot read the plan \(plan_path)") }
	let key = plan["key"] as? String ?? "resize"
	let bar_pt = (plan["titlebar_pt"] as? NSNumber)?.doubleValue ?? 28
	let examples_per_kind = (plan["examples"] as? NSNumber)?.intValue ?? 3
	let metas = load_meta(capture + ".json")
	guard let raw = try? Data(contentsOf: URL(fileURLWithPath: capture + ".raw"), options: .alwaysMapped) else { fatal("cannot read \(capture).raw") }
	try? FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)

	// Pixels a point: from the first complete frame, the window whole and still.
	guard let first = metas.first(where: { $0.status == "complete" && $0.screen != nil }), let first_img = buffer(raw, first) else { fatal("no complete frame") }
	let box = opaque_box(first_img)
	let scale = Double(box.width) / Double(first.screen!.width)
	// Where the window is in the buffer: ScreenCaptureKit's content rectangle is in the output's
	// points (its pixels over `scale_factor`; measured 3 Dec 2026). The window is scaled to fill
	// the buffer, so it is resampled to `scale` pixels a point.
	var disagree = 0
	func window(_ m: Meta) -> (Image, (Int, Int))? {
		guard let s = m.screen, let img = buffer(raw, m) else { return nil }
		let size = (Int(s.width.rounded()), Int(s.height.rounded()))
		var area = opaque_box(img)
		if let c = m.content {
			let k = m.scale_factor
			let r = CGRect(x: c.minX * k, y: c.minY * k, width: c.width * k, height: c.height * k)
			if abs(r.width - area.width) > 2 || abs(r.height - area.height) > 2 { disagree += 1 }
			area = r
		}
		let cw = Int((Double(size.0) * scale).rounded()), ch = Int((Double(size.1) * scale).rounded())
		var win = img.crop(Int(area.minX.rounded()), Int(area.minY.rounded()), Int(area.width.rounded()), Int(area.height.rounded()))
		if win.w != cw || win.h != ch { win = win.scaled(to: cw, ch) }
		return (win, size)
	}

	// References: the last complete frame of each settled size.
	var refs: [String: Image] = [:]
	for r in refs_plan {
		let from = r["from_ns"]!.uint64Value, to = r["to_ns"]!.uint64Value
		guard let m = metas.last(where: { $0.status == "complete" && $0.display >= from && $0.display < to }), let (img, size) = window(m) else { continue }
		refs["\(size.0)x\(size.1)"] = img
	}
	// And the window before the drag.
	let from = live["from_ns"]!.uint64Value, to = live["to_ns"]!.uint64Value
	if let m = metas.last(where: { $0.status == "complete" && $0.display < from }), let (img, size) = window(m) {
		refs["\(size.0)x\(size.1)"] = img
	}

	let bar = Int((bar_pt * scale).rounded())
	var halves: [String: Image] = [:]
	for (k, v) in refs { halves[k] = v.halved() }
	var frames: [[String: Any]] = []
	var counts: [String: Int] = [:]
	var direction: [String: [String: Int]] = [:]
	var on_screen_ms: [String: Double] = [:]
	var examples: [String] = []
	var saved: [String: Int] = [:]
	var title_bar: [String: Int] = [:] // bad frames whose title bar differs too, by kind
	let live_metas = metas.filter { $0.display >= from && $0.display <= to }
	let completes = live_metas.filter { $0.status == "complete" && $0.screen != nil }
	let sizes = completes.map { (Int($0.screen!.width.rounded()), Int($0.screen!.height.rounded())) }
	for (n, m) in completes.enumerated() {
		guard let (img, size) = window(m) else { continue }
		// The sizes around it, each from its nearest frame: later is ahead.
		var nearest: [String: (Int, Bool)] = [:]
		for i in max(0, n - NEAR)...min(sizes.count - 1, n + NEAR) where i != n {
			let k = "\(sizes[i].0)x\(sizes[i].1)"
			let d = abs(i - n)
			if nearest[k] == nil || d < nearest[k]!.0 { nearest[k] = (d, i > n) }
		}
		let others: [Other] = nearest.compactMap { k, v in
			guard let r = refs[k], let h = halves[k] else { return nil }
			let p = k.split(separator: "x").compactMap { Int($0) }
			return Other(size: (p[0], p[1]), ahead: v.1, img: r, half: h)
		}
		let v: Verdict
		if let ref = refs["\(size.0)x\(size.1)"] {
			v = classify(img, ref, halves["\(size.0)x\(size.1)"]!, others: others, bar: bar)
		} else {
			v = Verdict(kind: "unchecked", differ: -1)
		}
		if let why = ProcessInfo.processInfo.environment["RESIZE_WHY"], let ref = refs["\(size.0)x\(size.1)"],
			why.split(separator: ",").contains(where: { abs((Double($0) ?? -1e9) - Double(m.display - from) / 1e6) < 7 }) {
			// RESIZE_WHY=<ms>,...: for frames at those times, how close each other size comes.
			let lh = img.halved()
			print(String(format: "t %.0f ms, %dx%d: %@, differs %.4f, halved %.4f", Double(m.display - from) / 1e6, size.0, size.1, v.kind, v.differ, differ(lh, halves["\(size.0)x\(size.1)"]!, 0, bar / 2, lh.w, lh.h)))
			var rows: [(String, Double)] = []
			for o in others {
				let ow = min(o.half.w, lh.w), oh = min(o.half.h, lh.h)
				rows.append(("\(o.size.0)x\(o.size.1) \(o.ahead ? "ahead" : "behind") unscaled", differ(lh, o.half, 0, bar / 2, ow, oh)))
				let content = o.img.crop(0, bar, o.img.w, o.img.h - bar).scaled(to: img.w, img.h - bar)
				var st = img
				for y in 0..<(img.h - bar) { for x in 0..<img.w { for c in 0..<4 { st.px[st.at(x, y + bar) + c] = content.px[content.at(x, y) + c] } } }
				rows.append(("\(o.size.0)x\(o.size.1) \(o.ahead ? "ahead" : "behind") scaled", differ(lh, st.halved(), 0, bar / 2, lh.w, lh.h)))
			}
			for r in rows.sorted(by: { $0.1 < $1.1 }).prefix(5) { print(String(format: "   %@ %.4f", r.0, r.1)) }
			// Where it differs from its own size's frame, in points.
			var x0 = img.w, y0 = img.h, x1 = 0, y1 = 0
			for y in 0..<img.h {
				for x in 0..<img.w {
					let i = img.at(x, y)
					for c in 0..<4 where abs(Int(img.px[i + c]) - Int(ref.px[i + c])) > PIXEL { x0 = min(x0, x); y0 = min(y0, y); x1 = max(x1, x + 1); y1 = max(y1, y + 1); break }
				}
			}
			print(String(format: "   differs within x %.0f-%.0f, y %.0f-%.0f pt", Double(x0) / scale, Double(x1) / scale, Double(y0) / scale, Double(y1) / scale))
		}
		counts[v.kind, default: 0] += 1
		if let a = v.ahead, ["wrong_size", "stretched"].contains(v.kind) { direction[v.kind, default: [:]][a ? "ahead" : "behind", default: 0] += 1 }
		// Until the next complete frame, this is what the window shows.
		let next = n + 1 < completes.count ? completes[n + 1].display : to
		on_screen_ms[v.kind, default: 0] += Double(next - m.display) / 1e6
		var f: [String: Any] = ["t_ms": Double(m.display - from) / 1e6, "size": [size.0, size.1], "kind": v.kind, "differ": v.differ]
		if let s = v.match { f["shows_size"] = [s.0, s.1]; f["match_differ"] = v.match_differ!; f["ahead"] = v.ahead! }
		if let c = v.colour { f["colour"] = c }
		if let s = v.share { f["share"] = s }
		// The title bar is the window server's: when it differs too, the whole window was
		// scaled, not just what the app drew.
		if !["good", "unchecked"].contains(v.kind), let ref = refs["\(size.0)x\(size.1)"] {
			let d = differ(img, ref, 0, 0, img.w, bar)
			f["title_bar_differ"] = d
			if d > FRAME { title_bar[v.kind, default: 0] += 1 }
		}
		frames.append(f)
		if !["good", "unchecked"].contains(v.kind) && saved[v.kind, default: 0] < examples_per_kind {
			saved[v.kind, default: 0] += 1
			var parts = [img, refs["\(size.0)x\(size.1)"]!]
			if let s = v.match, let r = refs["\(s.0)x\(s.1)"] { parts.append(r) }
			let file = "\(key)-\(v.kind)-\(saved[v.kind]!)-t\(Int(Double(m.display - from) / 1e6))ms.png"
			write_png(side_by_side(parts), out + "/" + file)
			examples.append(file)
		}
	}
	let result: [String: Any] = [
		"scale": scale,
		"content_rect_vs_opaque_disagree": disagree,
		"refs": refs.count,
		"refs_planned": refs_plan.count,
		"live_frames": live_metas.count,
		"complete": completes.count,
		"counts": counts,
		"title_bar_differs": title_bar,
		"direction": direction,
		"on_screen_ms": on_screen_ms,
		"bad": completes.count - (counts["good"] ?? 0) - (counts["unchecked"] ?? 0),
		"examples": examples,
		"frames": frames,
	]
	let data = try! JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
	FileHandle.standardOutput.write(data)
	FileHandle.standardOutput.write("\n".data(using: .utf8)!)
}

// ---------------------------------------------------------------- selftest

/// A made-up app at a window size: a title bar, a sidebar, rows anchored to the top, and a
/// strip anchored to the right edge, like the Tracker.
func app(_ w: Int, _ h: Int, bar: Int) -> Image {
	var o = Image(w: w, h: h, fill: (255, 255, 255, 255))
	for y in 0..<h {
		for x in 0..<w {
			let i = o.at(x, y)
			if y < bar { o.px[i] = 230; o.px[i + 1] = 230; o.px[i + 2] = 230; continue }
			if x < 60 { o.px[i] = 240; o.px[i + 1] = 240; o.px[i + 2] = 245; if (y - bar) % 12 < 2 && x > 8 && x < 50 { o.px[i] = 40; o.px[i + 1] = 40; o.px[i + 2] = 40 } ; continue }
			if (y - bar) % 18 == 0 { o.px[i] = 200; o.px[i + 1] = 200; o.px[i + 2] = 200 }
			if (y - bar) % 18 > 5 && (y - bar) % 18 < 10 && x > 70 && x < 70 + (w - 140) * ((y / 18) % 3 + 1) / 3 { o.px[i] = 30; o.px[i + 1] = 30; o.px[i + 2] = 30 }
			if x >= w - 30 && x < w - 8 && (y - bar) % 18 > 4 && (y - bar) % 18 < 12 { o.px[i] = 20; o.px[i + 1] = 120; o.px[i + 2] = 220 }
		}
	}
	return o
}

func selftest() {
	let bar = 14
	var refs: [String: Image] = [:]
	for k in 0...10 { let (w, h) = (300 - 4 * k, 200 - 3 * k); refs["\(w)x\(h)"] = app(w, h, bar: bar) }
	let (w, h) = (280, 185) // k = 5
	let other = { (k: Int) -> Other in let s = (300 - 4 * k, 200 - 3 * k); let r = refs["\(s.0)x\(s.1)"]!; return Other(size: s, ahead: false, img: r, half: r.halved()) }
	let earlier = (2...4).map(other)
	let ref = refs["\(w)x\(h)"]!
	func check(_ name: String, _ img: Image, _ want: String) {
		let v = classify(img, ref, ref.halved(), others: earlier, bar: bar)
		print("\(name): \(v.kind) (differs \(String(format: "%.3f", v.differ)), shows \(v.match.map { "\($0.0)x\($0.1)" } ?? "-"), colour \(v.colour ?? "-"))")
		guard v.kind == want else { fatal("selftest: \(name) is \(v.kind), want \(want)") }
	}
	check("the frame of its size", ref, "good")
	// The frame two sizes before, unscaled, past it the window's grey.
	let old = refs["\(300 - 4 * 4)x\(200 - 3 * 4)"]!
	var shown = Image(w: w, h: h, fill: (236, 236, 236, 255))
	for y in 0..<h { for x in 0..<w where x < old.w && y < old.h { for c in 0..<4 { shown.px[shown.at(x, y) + c] = old.px[old.at(x, y) + c] } } }
	for y in 0..<bar { for x in 0..<w { for c in 0..<4 { shown.px[shown.at(x, y) + c] = ref.px[ref.at(x, y) + c] } } }
	check("an older, larger frame unscaled", shown, "wrong_size")
	// The same frame, scaled to the new size.
	var stretched = ref
	let content = old.crop(0, bar, old.w, old.h - bar).scaled(to: w, h - bar)
	for y in 0..<(h - bar) { for x in 0..<w { for c in 0..<4 { stretched.px[stretched.at(x, y + bar) + c] = content.px[content.at(x, y) + c] } } }
	check("an older frame stretched", stretched, "stretched")
	// The bottom third not drawn: black.
	var blank = ref
	for y in (h * 2 / 3)..<h { for x in 0..<w { let i = blank.at(x, y); blank.px[i] = 0; blank.px[i + 1] = 0; blank.px[i + 2] = 0 } }
	check("a black band", blank, "blank")
	// Growing: a smaller, older frame at the top left, the window's grey past it.
	let (gw, gh) = (292, 194) // k = 2
	let small = refs["\(300 - 4 * 4)x\(200 - 3 * 4)"]!
	var grown = Image(w: gw, h: gh, fill: (236, 236, 236, 255))
	for y in 0..<small.h { for x in 0..<small.w { for c in 0..<4 { grown.px[grown.at(x, y) + c] = small.px[small.at(x, y) + c] } } }
	let gref = refs["\(gw)x\(gh)"]!
	for y in 0..<bar { for x in 0..<gw { for c in 0..<4 { grown.px[grown.at(x, y) + c] = gref.px[gref.at(x, y) + c] } } }
	let v = classify(grown, gref, gref.halved(), others: [other(4)], bar: bar)
	print("an older, smaller frame unscaled: \(v.kind) (shows \(v.match.map { "\($0.0)x\($0.1)" } ?? "-"), past it \(v.colour ?? "-"))")
	guard v.kind == "wrong_size", v.colour == "#eeeeee/ff" else { fatal("selftest: a smaller older frame is \(v.kind) \(v.colour ?? "-")") }
	print("selftest: ok")
}

let argv = CommandLine.arguments
if argv.count >= 2 && argv[1] == "selftest" {
	selftest()
} else if argv.count == 4 {
	analyse(argv[1], argv[2], argv[3])
} else {
	fatal("usage: resize-frames <capture> <plan.json> <out-dir> | resize-frames selftest")
}
