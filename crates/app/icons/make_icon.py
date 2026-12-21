#!/usr/bin/env python3
"""Рисует исходную иконку «Верстака» 1024x1024: зелёный коврик с сеткой и полоской скотча.

Без сторонних пакетов. Запуск: python3 make_icon.py [путь.png]; по умолчанию рядом — app-icon.png.
Затем набор иконок: ui/node_modules/.bin/tauri icon crates/app/icons/app-icon.png -o crates/app/icons
"""
import math
import struct
import sys
import zlib
from pathlib import Path

SIZE = 1024


def rounded_rect_sdf(x, y, cx, cy, hx, hy, r):
    qx = abs(x - cx) - (hx - r)
    qy = abs(y - cy) - (hy - r)
    outside = math.hypot(max(qx, 0.0), max(qy, 0.0))
    return outside + min(max(qx, qy), 0.0) - r


def coverage(distance):
    """Доля пикселя внутри фигуры по расстоянию до границы (в пикселях)."""
    return min(1.0, max(0.0, 0.5 - distance))


def blend(base, color, alpha):
    return tuple(b * (1 - alpha) + c * alpha for b, c in zip(base, color))


def render():
    green_top = (74, 168, 108)
    green_bottom = (44, 122, 78)
    grid = (255, 255, 255)
    tape = (247, 198, 62)
    tape_edge = (214, 160, 30)
    angle = math.radians(-7)
    cos_a, sin_a = math.cos(angle), math.sin(angle)

    rows = []
    for py in range(SIZE):
        row = bytearray([0])
        y = py + 0.5
        for px in range(SIZE):
            x = px + 0.5
            mat = coverage(rounded_rect_sdf(x, y, 512, 512, 412, 412, 190))
            if mat <= 0:
                row += b"\x00\x00\x00\x00"
                continue
            t = (y - 100) / 824
            color = tuple(a + (b - a) * t for a, b in zip(green_top, green_bottom))

            # Сетка внутри коврика: линии каждые 100 px, только в квадрате с отступом 64 px от края.
            inner = coverage(rounded_rect_sdf(x, y, 512, 512, 348, 348, 4))
            if inner > 0:
                dx = abs(((x - 512) + 50) % 100 - 50)
                dy = abs(((y - 512) + 50) % 100 - 50)
                line = max(coverage(dx - 2.5), coverage(dy - 2.5))
                color = blend(color, grid, 0.22 * line * inner)

            # Скотч: повёрнутая полоска вверху с тёмной кромкой.
            rx = (x - 512) * cos_a + (y - 250) * sin_a
            ry = -(x - 512) * sin_a + (y - 250) * cos_a
            body = coverage(rounded_rect_sdf(rx, ry, 0, 0, 215, 52, 6))
            if body > 0:
                edge = coverage(abs(ry) - 44)
                tape_color = blend(tape, tape_edge, edge * 0.6)
                color = blend(color, tape_color, 0.94 * body)

            row += bytes([round(color[0]), round(color[1]), round(color[2]), round(mat * 255)])
        rows.append(bytes(row))
    return b"".join(rows)


def png(raw):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


if __name__ == "__main__":
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).with_name("app-icon.png")
    out.write_bytes(png(render()))
    print(out)
