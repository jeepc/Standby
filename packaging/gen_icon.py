#!/usr/bin/env python3
"""生成极简暗色圆环应用图标（支持直接输出 PNG、Windows ICO 或 macOS 标准 ICNS），零第三方依赖。"""
import math
import struct
import sys
import zlib


def encode_png(width: int, height: int, rgba: bytearray) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(rgba[y * stride : (y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = bytearray(b"\x89PNG\r\n\x1a\n")
    png.extend(chunk(b"IHDR", ihdr))
    png.extend(chunk(b"IDAT", zlib.compress(bytes(raw), level=6)))
    png.extend(chunk(b"IEND", b""))
    return bytes(png)


def render_icon(size: int) -> bytearray:
    buf = bytearray(size * size * 4)
    half = (size - 1) / 2.0
    pad = size * 0.08
    radius = size * 0.22
    box_half = half - pad

    ring_inner = size * 0.22
    ring_outer = size * 0.285
    dot_r = size * 0.082

    for y in range(size):
        dy = y - half
        ady = abs(dy)
        row_offset = y * size * 4
        t = y / max(1, size - 1)
        br = 26 - 10 * t
        bg = 30 - 11 * t
        bb = 38 - 13 * t

        for x in range(size):
            dx = x - half
            adx = abs(dx)

            qx = max(adx - (box_half - radius), 0.0)
            qy = max(ady - (box_half - radius), 0.0)
            sdf = math.hypot(qx, qy) - radius
            bg_alpha = max(0.0, min(1.0, 0.5 - sdf))
            if bg_alpha <= 0.0:
                continue

            dist = math.hypot(dx, dy)
            ring_a = max(
                0.0,
                min(
                    min((dist - ring_inner + 1.0) * 0.5, (ring_outer - dist + 1.0) * 0.5),
                    1.0,
                ),
            )
            dot_a = max(0.0, min((dot_r - dist + 1.0) * 0.5, 1.0))
            fg_a = max(ring_a, dot_a)

            idx = row_offset + x * 4
            buf[idx] = int(br * (1.0 - fg_a) + 244 * fg_a)
            buf[idx + 1] = int(bg * (1.0 - fg_a) + 246 * fg_a)
            buf[idx + 2] = int(bb * (1.0 - fg_a) + 250 * fg_a)
            buf[idx + 3] = int(bg_alpha * 255)

    return buf


def write_icns(path: str) -> None:
    sizes = [32, 64, 128, 256, 512]
    rendered = {s: encode_png(s, s, render_icon(s)) for s in sizes}
    entries = [
        (b"ic11", rendered[32]),
        (b"ic12", rendered[64]),
        (b"ic07", rendered[128]),
        (b"ic13", rendered[256]),
        (b"ic08", rendered[256]),
        (b"ic14", rendered[512]),
        (b"ic09", rendered[512]),
    ]
    body = bytearray()
    for tag, png_bytes in entries:
        body.extend(tag)
        body.extend(struct.pack(">I", len(png_bytes) + 8))
        body.extend(png_bytes)

    with open(path, "wb") as f:
        f.write(b"icns")
        f.write(struct.pack(">I", len(body) + 8))
        f.write(body)


def write_ico(path: str) -> None:
    sizes = [16, 24, 32, 48, 64, 128, 256]
    images = [(s, encode_png(s, s, render_icon(s))) for s in sizes]

    header = struct.pack("<HHH", 0, 1, len(images))
    dir_entries = bytearray()
    payload = bytearray()
    offset = 6 + 16 * len(images)

    for s, png_bytes in images:
        dim = 0 if s >= 256 else s
        dir_entries.extend(
            struct.pack(
                "<BBBBHHII",
                dim,
                dim,
                0,
                0,
                1,
                32,
                len(png_bytes),
                offset,
            )
        )
        payload.extend(png_bytes)
        offset += len(png_bytes)

    with open(path, "wb") as f:
        f.write(header)
        f.write(dir_entries)
        f.write(payload)


if __name__ == "__main__":
    out_path = sys.argv[1] if len(sys.argv) > 1 else "AppIcon.icns"
    if out_path.endswith(".icns"):
        write_icns(out_path)
    elif out_path.endswith(".ico"):
        write_ico(out_path)
    else:
        size = int(sys.argv[2]) if len(sys.argv) > 2 else 512
        with open(out_path, "wb") as f:
            f.write(encode_png(size, size, render_icon(size)))
