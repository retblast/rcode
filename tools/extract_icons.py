#!/usr/bin/env python3
"""Extract icon assets from the design SVG exports.

The Figma exports draw every icon as stroke paths (1.6px, round caps).
This tool copies them out as standalone SVG files so the app ships the
exact design shapes.

Input:  docs/design/rcodE -- code editor -- menu closed.svg (default)
Output: data/icons/<name>.svg        one normalized icon per file
        data/icons/icons.json        manifest with origin, size, colors

Icons are normalized to a local origin with 1px padding. Stroke
parameters are preserved. Multi-subpath path elements are split so
shapes that share an element (for example the tab dot and its close
cross) are extracted separately. <circle> elements are supported.

Re-run this after a design update. Do not hand-edit data/icons.

Usage:
	python3 tools/extract_icons.py [--design FILE] [--out DIR] [--manifest FILE]
"""

import argparse
import json
import os
import re

DEFAULT_DESIGN = "rcodE — code editor -- menu closed.svg"

NUM = re.compile(r"[-+]?\d*\.?\d+(?:[eE][-+]?\d+)?")
CMD = re.compile(r"[MmLlHhVvCcSsQqTtAaZz]")


def parse_d(d):
	toks = CMD.split(d)
	cmds = CMD.findall(d)
	return [(cmd, [float(x) for x in NUM.findall(toks[idx + 1])]) for idx, cmd in enumerate(cmds)]


def d_points(d):
	"""All absolute coordinate points of a path, honoring relative commands."""
	pts = []
	cx = cy = 0.0
	for cmd, a in parse_d(d):
		c = cmd.upper()
		if c in ("M", "L", "T"):
			for k in range(0, len(a) - 1, 2):
				x, y = (a[k], a[k + 1]) if cmd.isupper() else (cx + a[k], cy + a[k + 1])
				pts.append((x, y))
				cx, cy = x, y
		elif c == "H":
			for v in a:
				x = v if cmd.isupper() else cx + v
				pts.append((x, cy))
				cx = x
		elif c == "V":
			for v in a:
				y = v if cmd.isupper() else cy + v
				pts.append((cx, y))
				cy = y
		elif c in ("C", "S", "Q"):
			for k in range(0, len(a) - 1, 2):
				x, y = (a[k], a[k + 1]) if cmd.isupper() else (cx + a[k], cy + a[k + 1])
				pts.append((x, y))
				if k == len(a) - 2:
					cx, cy = x, y
		elif c == "A" and len(a) >= 7:
			x, y = (a[5], a[6]) if cmd.isupper() else (cx + a[5], cy + a[6])
			pts.append((x, y))
			cx, cy = x, y
	return pts


def d_shift(d, dx, dy):
	"""Shift all absolute coordinates of a path by (dx, dy)."""
	parts = []
	toks = CMD.split(d)
	cmds = CMD.findall(d)
	for idx, cmd in enumerate(cmds):
		nums = NUM.findall(toks[idx + 1])
		c = cmd.upper()
		outs = list(nums)
		if cmd.isupper():
			if c in ("M", "L", "T", "C", "S", "Q"):
				for k in range(0, len(outs) - 1, 2):
					outs[k] = "%g" % (float(outs[k]) + dx)
					outs[k + 1] = "%g" % (float(outs[k + 1]) + dy)
			elif c == "H":
				outs = ["%g" % (float(v) + dx) for v in nums]
			elif c == "V":
				outs = ["%g" % (float(v) + dy) for v in nums]
			elif c == "A" and len(outs) >= 7:
				outs[5] = "%g" % (float(outs[5]) + dx)
				outs[6] = "%g" % (float(outs[6]) + dy)
		parts.append(cmd + " " + " ".join(outs))
	return "".join(parts).replace("  ", " ")


def load_elements(svg_file):
	"""Return (path subpaths, circles), each with its attributes."""
	text = open(svg_file).read()
	subpaths = []
	for m in re.finditer(r"<path\s([^>]*?)/>", text):
		attrs = dict(re.findall(r'([\w-]+)="([^"]*)"', m.group(1)))
		d = attrs.get("d")
		if not d:
			continue
		for sp in re.findall(r"M[^M]*", d):
			subpaths.append((sp, attrs))
	circles = []
	for m in re.finditer(r"<circle\s([^>]*?)/>", text):
		attrs = dict(re.findall(r'([\w-]+)="([^"]*)"', m.group(1)))
		try:
			circles.append({
				"cx": float(attrs["cx"]),
				"cy": float(attrs["cy"]),
				"r": float(attrs["r"]),
				"fill": attrs.get("fill", "none"),
			})
		except KeyError:
			continue
	return subpaths, circles


# Icon locator boxes in design window coordinates (1280x848 canvas).
# Entries may carry "file" when the icon lives in a different export.
# Keep in sync with the reconciled design spec.
SPECS = {
	"close-app-x":   {"box": (20, 22, 32, 34)},
	"title-chevron": {"box": (157, 24, 169, 32)},
	"search":        {"box": (239, 19, 257, 37)},
	"file-plus":     {"box": (209, 67, 227, 87)},
	"ellipsis":      {"box": (242, 72, 259, 82)},
	"chevron-right": {"box": (18, 107, 28, 119)},
	"chevron-down":  {"box": (17, 170, 29, 180)},
	"folder":        {"box": (35, 104, 53, 121)},
	"folder-open":   {"box": (36, 166, 53, 184)},
	"file":          {"box": (36, 530, 53, 558)},
	"file-code":     {"box": (63, 445, 80, 470)},
	"sliders":       {"box": (35, 568, 54, 594)},
	"file-text":     {"box": (35, 628, 54, 652)},
	"plugins-dot":   {"box": (19, 753, 27, 761)},
	"tab-icon":      {"box": (294, 18, 313, 38)},
	"tab-icon-blue": {"box": (462, 16, 481, 36)},
	"tab-close-x":   {"box": (421, 21, 434, 35)},
	"dirty-dot":     {"box": (641, 20, 657, 36)},
	"new-tab-plus":  {"box": (915, 18, 936, 40), "file": "rcodE — split off, ordered tabs.svg"},
	"cube":          {"box": (551, 67, 569, 83)},
	"play":          {"box": (1139, 18, 1154, 38)},
	"split":         {"box": (1211, 20, 1229, 36)},
	"hamburger":     {"box": (1248, 22, 1264, 34)},
	"git-branch":    {"box": (293, 819, 309, 837)},
	"error":         {"box": (352, 816, 378, 840)},
	"warning":       {"box": (388, 816, 416, 840)},
	"status-chev":   {"box": (1086, 821, 1101, 837)},
	"chip":          {"box": (1181, 819, 1199, 837)},
	"files-nav":     {"box": (20, 818, 42, 842)},
	"outline-nav":   {"box": (106, 818, 123, 840)},
	"puzzle-nav":    {"box": (194, 818, 212, 840)},
}


def extract(designs_dir, out_dir, manifest_path):
	loaded = {}
	def elements_for(file_name):
		if file_name not in loaded:
			loaded[file_name] = load_elements(os.path.join(designs_dir, file_name))
		return loaded[file_name]

	pad = 1.0
	icons = {}
	missing = []

	for name, spec in SPECS.items():
		file_name = spec.get("file", DEFAULT_DESIGN)
		subpaths, circles = elements_for(file_name)
		x0, y0, x1, y1 = spec["box"]
		found_paths = []
		for sp, attrs in subpaths:
			pts = d_points(sp)
			if not pts:
				continue
			if (min(p[0] for p in pts) >= x0 and max(p[0] for p in pts) <= x1
					and min(p[1] for p in pts) >= y0 and max(p[1] for p in pts) <= y1):
				found_paths.append((sp, attrs))
		found_circles = []
		for c in circles:
			if (c["cx"] - c["r"] >= x0 and c["cx"] + c["r"] <= x1
					and c["cy"] - c["r"] >= y0 and c["cy"] + c["r"] <= y1):
				found_circles.append(c)

		if not found_paths and not found_circles:
			missing.append(name)
			continue

		allpts = []
		for sp, _ in found_paths:
			allpts += d_points(sp)
		for c in found_circles:
			allpts += [(c["cx"] - c["r"], c["cy"] - c["r"]), (c["cx"] + c["r"], c["cy"] + c["r"])]
		ox = min(p[0] for p in allpts)
		oy = min(p[1] for p in allpts)
		mx = max(p[0] for p in allpts)
		my = max(p[1] for p in allpts)

		paths = []
		for sp, attrs in found_paths:
			paths.append({
				"d": d_shift(sp, -(ox - pad), -(oy - pad)),
				"stroke": attrs.get("stroke", "none"),
				"fill": attrs.get("fill", "none"),
				"sw": attrs.get("stroke-width", "1.6"),
				"lc": attrs.get("stroke-linecap", "round"),
				"lj": attrs.get("stroke-linejoin", "round"),
			})
		entry = {"ox": ox, "oy": oy, "w": mx - ox, "h": my - oy, "paths": paths}
		if found_circles:
			c = found_circles[0]
			entry["circle"] = {
				"cx": c["cx"] - ox + pad,
				"cy": c["cy"] - oy + pad,
				"r": c["r"],
				"fill": c["fill"],
			}
		icons[name] = entry

	os.makedirs(out_dir, exist_ok=True)
	for name, ic in icons.items():
		w = ic["w"] + 2 * pad
		h = ic["h"] + 2 * pad
		for suffix, color in [("", None), ("-blue", "#1A5FB4")]:
			body = ""
			for p in ic["paths"]:
				stroke = p["stroke"]
				fill = p["fill"]
				if color and stroke != "none":
					stroke = color
				if color and fill != "none":
					fill = color
				stroke_attr = ' stroke="%s" stroke-width="%s" stroke-linecap="%s" stroke-linejoin="%s"' % (
					stroke, p["sw"], p["lc"], p["lj"]) if stroke != "none" else ""
				body += '<path d="%s" fill="%s"%s/>' % (p["d"], fill, stroke_attr)
			if "circle" in ic:
				c = ic["circle"]
				fill = c["fill"] if not color else (color if c["fill"] != "none" else c["fill"])
				body += '<circle cx="%g" cy="%g" r="%g" fill="%s"/>' % (c["cx"], c["cy"], c["r"], fill)
			svg = ('<svg xmlns="http://www.w3.org/2000/svg" width="%g" height="%g" viewBox="0 0 %g %g">%s</svg>'
				% (w, h, w, h, body))
			open(os.path.join(out_dir, name + suffix + ".svg"), "w").write(svg)

	os.makedirs(os.path.dirname(manifest_path), exist_ok=True)
	json.dump(icons, open(manifest_path, "w"), indent=1, sort_keys=True)

	print("extracted %d/%d icons" % (len(icons), len(SPECS)))
	if missing:
		print("MISSING: %s" % ", ".join(missing))
	return 0 if not missing else 1


def main():
	root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
	designs = os.path.join(root, "docs", "design")
	parser = argparse.ArgumentParser(description=__doc__)
	parser.add_argument("--designs", default=designs)
	parser.add_argument("--out", default=os.path.join(root, "data", "icons"))
	parser.add_argument("--manifest", default=os.path.join(root, "data", "icons", "icons.json"))
	args = parser.parse_args()
	raise SystemExit(extract(args.designs, args.out, args.manifest))


if __name__ == "__main__":
	main()
