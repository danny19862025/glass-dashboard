"""Draws assets/glass.ico: the sidebar's three-line mark on a dark rounded tile.

Pure Python (no image library): each size is rendered with 4x4 supersampling,
encoded as PNG, and packed into one .ico.
"""
import struct
import sys
import zlib
from pathlib import Path

TILE = (14, 26, 46)
EDGE = (120, 150, 190)
MARK = (255, 255, 255)


def coverage(size, inside):
    """Fraction of each pixel's 4x4 sub-samples for which inside(x, y) holds, in 0..1 units of the tile."""
    grid = []
    for py in range(size):
        row = []
        for px in range(size):
            hits = sum(inside((px + (sx + 0.5) / 4) / size, (py + (sy + 0.5) / 4) / size) for sy in range(4) for sx in range(4))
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


def render(size):
    tile = coverage(size, rounded_square(0.04, 0.22))
    inner = coverage(size, rounded_square(0.055, 0.205))
    mark = coverage(size, three_lines)
    pixels = bytearray()
    for y in range(size):
        pixels.append(0)
        for x in range(size):
            edge = max(tile[y][x] - inner[y][x], 0)
            colour = [TILE[i] * (1 - edge) + EDGE[i] * edge for i in range(3)]
            colour = [colour[i] * (1 - mark[y][x]) + MARK[i] * mark[y][x] for i in range(3)]
            pixels.extend(round(c) for c in colour)
            pixels.append(round(255 * tile[y][x]))
    return png(size, bytes(pixels))


def png(size, raw):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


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
    main(sys.argv[1] if len(sys.argv) > 1 else "assets/glass.ico")
