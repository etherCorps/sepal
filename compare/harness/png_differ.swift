// png-differ <a.png> <b.png>: {"differ": share of pixels with a channel off by more than 40/255
// (resize_frames.swift's measure), "over": how many, "any": pixels that differ at all, "max":
// the largest difference in a channel, "box": [x, y, w, h] around the pixels that differ,
// "edge": those within 8 px of the picture's sides (any, over), "bands": the rows that differ,
// run by run, as [y0, y1, x0, x1, pixels, max, over] (the first 16)}, or {"error": ...} when
// the sizes differ. For window shots: scenario 16's across the idle release, 18-23's against a
// fresh window.
import CoreGraphics
import Foundation
import ImageIO

func pixels(_ path: String) -> (Int, Int, [UInt8])? {
	guard let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
		let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else { return nil }
	var px = [UInt8](repeating: 0, count: img.width * img.height * 4)
	let ctx = CGContext(data: &px, width: img.width, height: img.height, bitsPerComponent: 8, bytesPerRow: img.width * 4,
		space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
	ctx.draw(img, in: CGRect(x: 0, y: 0, width: img.width, height: img.height))
	return (img.width, img.height, px)
}

let args = CommandLine.arguments
guard args.count == 3, let a = pixels(args[1]), let b = pixels(args[2]) else { print(#"{"error":"cannot read"}"#); exit(1) }
guard a.0 == b.0 && a.1 == b.1 else { print(#"{"error":"sizes differ: \#(a.0)x\#(a.1) against \#(b.0)x\#(b.1)"}"#); exit(0) }
var d = 0, any = 0, most = 0, edge = 0, edge_over = 0
var x0 = a.0, y0 = a.1, x1 = -1, y1 = -1
var bands: [String] = []
var band = (y: -1, x0: 0, x1: 0, n: 0, most: 0, over: 0)
for y in 0...a.1 {
	var row = 0
	if y < a.1 {
		for x in 0..<a.0 {
			let i = (y * a.0 + x) * 4
			let off = (0..<4).map { abs(Int(a.2[i + $0]) - Int(b.2[i + $0])) }.max()!
			if off == 0 { continue }
			if row == 0 && band.y < 0 { band = (y, x, x, 0, 0, 0) }
			row += 1
			any += 1
			most = max(most, off)
			band.n += 1
			band.most = max(band.most, off)
			band.x0 = min(band.x0, x); band.x1 = max(band.x1, x)
			let side = x < 8 || y < 8 || x >= a.0 - 8 || y >= a.1 - 8
			if side { edge += 1 }
			if off > 40 { d += 1; band.over += 1; if side { edge_over += 1 } }
			x0 = min(x0, x); y0 = min(y0, y); x1 = max(x1, x); y1 = max(y1, y)
		}
	}
	if row == 0 && band.y >= 0 {
		if bands.count < 16 { bands.append("[\(band.y),\(y),\(band.x0),\(band.x1 + 1),\(band.n),\(band.most),\(band.over)]") }
		band.y = -1
	}
}
let box = any > 0 ? "[\(x0),\(y0),\(x1 - x0 + 1),\(y1 - y0 + 1)]" : "null"
print(#"{"differ":\#(Double(d) / Double(a.0 * a.1)),"over":\#(d),"any":\#(any),"max":\#(most),"box":\#(box),"edge":{"any":\#(edge),"over":\#(edge_over)},"bands":[\#(bands.joined(separator: ","))],"w":\#(a.0),"h":\#(a.1)}"#)
