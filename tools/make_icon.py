"""Draws Glass's icon: the sidebar's three-line mark on a dark rounded tile.

    python tools/make_icon.py                          assets/glass.ico (+ glass.png)
    python tools/make_icon.py --store packaging/Assets  the MSIX logos

Pure Python (no image library): each image is rendered with 4x4 supersampling
and encoded as PNG.
"""
import struct
import sys
import zlib
from pathlib import Path

TILE = (14, 26, 46)
EDGE = (120, 150, 190)
MARK = (255, 255, 255)


def coverage(width, height, side, inside):
    """Fraction of each pixel's 4x4 sub-samples for which inside(x, y) holds.

    The tile is a square of `side` pixels centred in the canvas; inside() takes
    0..1 units of the tile, and everything outside the tile is empty.
    """
    ox, oy = (width - side) / 2, (height - side) / 2
    grid = []
    for py in range(height):
        row = []
        for px in range(width):
            if not (ox - 1 <= px <= ox + side and oy - 1 <= py <= oy + side):
                row.append(0.0)
                continue
            hits = sum(
                inside((px + (sx + 0.5) / 4 - ox) / side, (py + (sy + 0.5) / 4 - oy) / side)
                for sy in range(4) for sx in range(4)
            )
            row.append(hits / 16)
        grid.append(row)
    return grid


def rounded_square(inset, radius):
    def inside(x, y):
        lo, hi = inset + radius, 1 - inset - radius
        dx = max(lo - x, 0, x - hi)
        dy = max(lo - y, 0, y - hi)
        return dx * dx + dy * dy <= radius * radius and inset <= x <= 1 - inset and inset <= y <= 1 - inset
    return inside


def three_lines(x, y):
    half = 0.045
    for cy in (0.33, 0.5, 0.67):
        cx = min(max(x, 0.3), 0.7)
        if (x - cx) ** 2 + (y - cy) ** 2 <= half * half:
            return True
    return False


def render(width, height=None, side=None):
    """A width x height PNG with the tile, `side` pixels across, in the middle."""
    height = height or width
    side = side or min(width, height)
    tile = coverage(width, height, side, rounded_square(0.04, 0.22))
    inner = coverage(width, height, side, rounded_square(0.055, 0.205))
    mark = coverage(width, height, side, three_lines)
    pixels = bytearray()
    for y in range(height):
        pixels.append(0)
        for x in range(width):
            edge = max(tile[y][x] - inner[y][x], 0)
            colour = [TILE[i] * (1 - edge) + EDGE[i] * edge for i in range(3)]
            colour = [colour[i] * (1 - mark[y][x]) + MARK[i] * mark[y][x] for i in range(3)]
            pixels.extend(round(c) for c in colour)
            pixels.append(round(255 * tile[y][x]))
    return png(width, height, bytes(pixels))


def png(width, height, raw):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def store_assets(out_dir):
    """The logos an MSIX package names, at 100% and 200% scale. Tiles keep the
    icon at about two thirds of their height, as Windows' own tiles do."""
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    images = {}
    for scale in (100, 200):
        k = scale / 100
        images[f"Square44x44Logo.scale-{scale}.png"] = render(round(44 * k))
        images[f"StoreLogo.scale-{scale}.png"] = render(round(50 * k))
        images[f"Square150x150Logo.scale-{scale}.png"] = render(round(150 * k), side=round(100 * k))
        images[f"Wide310x150Logo.scale-{scale}.png"] = render(round(310 * k), round(150 * k), side=round(100 * k))
    # Taskbar and Start list sizes; "unplated" ones are drawn without a backing plate.
    for size in (16, 24, 32, 48, 256):
        icon = render(size)
        images[f"Square44x44Logo.targetsize-{size}.png"] = icon
        images[f"Square44x44Logo.targetsize-{size}_altform-unplated.png"] = icon
    for name, data in images.items():
        target = (out / name).resolve()
        # Windows' extended-length form, so a deep checkout can't hit the 260-character limit.
        if sys.platform == "win32":
            target = Path("\\\\?\\" + str(target))
        target.write_bytes(data)
    return sorted(images)


def main(out):
    sizes = [16, 24, 32, 48, 64, 256]
    images = [render(s) for s in sizes]
    offset = 6 + 16 * len(sizes)
    entries = b""
    for size, data in zip(sizes, images):
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    Path(out).write_bytes(struct.pack("<HHH", 0, 1, len(sizes)) + entries + b"".join(images))
    Path(out).with_suffix(".png").write_bytes(images[-1])


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "--store":
        for name in store_assets(sys.argv[2]):
            print(name)
    else:
        main(sys.argv[1] if len(sys.argv) > 1 else "assets/glass.ico")
