#!/usr/bin/env python3
"""Generate the launcher icon set using only Python's standard library."""

from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "packaging" / "icons"
BASE = 1024
SCALE = 2
SIZE = BASE * SCALE


def rounded_rect(image: bytearray, bounds: tuple[int, int, int, int], radius: int, color: bytes) -> None:
    left, top, right, bottom = (value * SCALE for value in bounds)
    radius *= SCALE
    center_x = (left + right) / 2
    half_width = (right - left) / 2
    for y in range(top, bottom):
        center_y = y + 0.5
        edge = max(top + radius - center_y, center_y - (bottom - radius), 0.0)
        inset = radius - math.sqrt(max(radius * radius - edge * edge, 0.0))
        start = max(0, math.ceil(left + inset))
        end = min(SIZE, math.ceil(right - inset))
        row = (y * SIZE + start) * 4
        image[row : row + (end - start) * 4] = color * (end - start)


def polygon(image: bytearray, points: tuple[tuple[int, int], ...], color: bytes) -> None:
    vertices = tuple((x * SCALE, y * SCALE) for x, y in points)
    first = max(0, math.floor(min(y for _, y in vertices)))
    last = min(SIZE, math.ceil(max(y for _, y in vertices)))
    for y in range(first, last):
        scan = y + 0.5
        intersections = []
        for i, (x1, y1) in enumerate(vertices):
            x2, y2 = vertices[(i + 1) % len(vertices)]
            if (y1 > scan) != (y2 > scan):
                intersections.append(x1 + (scan - y1) * (x2 - x1) / (y2 - y1))
        intersections.sort()
        for left, right in zip(intersections[::2], intersections[1::2]):
            start = max(0, math.ceil(left - 0.5))
            end = min(SIZE, math.ceil(right - 0.5))
            row = (y * SIZE + start) * 4
            image[row : row + (end - start) * 4] = color * (end - start)


def png(width: int, height: int, pixels: bytes) -> bytes:
    rows = b"".join(
        b"\0" + pixels[y * width * 4 : (y + 1) * width * 4] for y in range(height)
    )

    def chunk(name: bytes, body: bytes) -> bytes:
        return (
            struct.pack(">I", len(body))
            + name
            + body
            + struct.pack(">I", zlib.crc32(name + body) & 0xFFFFFFFF)
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def downsample(source: bytes, source_size: int, size: int) -> bytes:
    scale = source_size // size
    if scale == 1:
        return source
    result = bytearray(size * size * 4)
    samples = scale * scale
    for y in range(size):
        out_row = y * size * 4
        for x in range(size):
            sums = [0, 0, 0, 0]
            for dy in range(scale):
                start = ((y * scale + dy) * source_size + x * scale) * 4
                for dx in range(scale):
                    offset = start + dx * 4
                    for channel in range(4):
                        sums[channel] += source[offset + channel]
            target = out_row + x * 4
            result[target : target + 4] = bytes(
                (value + samples // 2) // samples for value in sums
            )
    return bytes(result)


def artwork() -> bytes:
    image = bytearray(SIZE * SIZE * 4)
    rounded_rect(image, (24, 24, 1000, 1000), 220, bytes((214, 179, 95, 255)))
    rounded_rect(image, (48, 48, 976, 976), 200, bytes((25, 27, 32, 255)))
    gold = bytes((214, 179, 95, 255))
    ivory = bytes((244, 235, 213, 255))
    polygon(
        image,
        ((205, 295), (338, 386), (420, 238), (512, 419), (604, 238),
         (686, 386), (819, 295), (750, 587), (274, 587)),
        gold,
    )
    polygon(image, ((328, 565), (414, 565), (414, 830), (328, 830)), ivory)
    polygon(image, ((624, 565), (716, 565), (446, 699), (354, 699)), ivory)
    polygon(image, ((358, 666), (450, 666), (722, 830), (630, 830)), ivory)
    polygon(image, ((320, 872), (704, 872), (704, 920), (320, 920)), gold)
    return downsample(bytes(image), SIZE, BASE)


def main() -> None:
    master = artwork()
    sizes = (16, 24, 32, 48, 64, 128, 256, 512, 1024)
    rendered = {
        size: png(size, size, downsample(master, BASE, size)) for size in sizes
    }
    for size in sizes[:-1]:
        target = ICONS / "hicolor" / f"{size}x{size}" / "apps" / "horizon.png"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(rendered[size])

    windows_sizes = (16, 24, 32, 48, 64, 128, 256)
    header_size = 6 + 16 * len(windows_sizes)
    offset = header_size
    entries = []
    payload = []
    for size in windows_sizes:
        data = rendered[size]
        entries.append(
            struct.pack(
                "<BBBBHHII",
                0 if size == 256 else size,
                0 if size == 256 else size,
                0,
                0,
                1,
                32,
                len(data),
                offset,
            )
        )
        payload.append(data)
        offset += len(data)
    (ICONS / "horizon.ico").write_bytes(
        struct.pack("<HHH", 0, 1, len(entries)) + b"".join(entries) + b"".join(payload)
    )

    icns_codes = {
        16: b"icp4",
        32: b"icp5",
        64: b"icp6",
        128: b"ic07",
        256: b"ic08",
        512: b"ic09",
        1024: b"ic10",
    }
    chunks = [
        code + struct.pack(">I", len(rendered[size]) + 8) + rendered[size]
        for size, code in icns_codes.items()
    ]
    body = b"".join(chunks)
    (ICONS / "horizon.icns").write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)
    print(f"Wrote branded PNG, ICO and ICNS icons under {ICONS}")


if __name__ == "__main__":
    main()
