#!/usr/bin/env python3
"""Deterministic 512x512 Retro Nokia Sudoku adaptive launcher icon generator.

Generates:
- assets/icon_bg.png: Retro Nokia LCD deep green gradient & subtle pixel matrix
- assets/icon_fg.png: Transparent-exterior 3x3 Sudoku grid + pixel digits strictly
                      within Android's 66dp/108dp adaptive safe zone
- /tmp/icon_preview.png: Composite circular & rounded-square preview
"""

from pathlib import Path
import struct
import zlib

SIZE = 512

# 5x7 crisp bitmap glyphs matching Retro Nokia / Silkscreen aesthetic
GLYPHS = {
    "1": [
        "00100",
        "01100",
        "00100",
        "00100",
        "00100",
        "00100",
        "01110",
    ],
    "3": [
        "11110",
        "00001",
        "00001",
        "01110",
        "00001",
        "00001",
        "11110",
    ],
    "4": [
        "00010",
        "00110",
        "01010",
        "10010",
        "11111",
        "00010",
        "00010",
    ],
    "5": [
        "11111",
        "10000",
        "10000",
        "11110",
        "00001",
        "00001",
        "11110",
    ],
    "7": [
        "11111",
        "00001",
        "00010",
        "00100",
        "01000",
        "01000",
        "01000",
    ],
    "9": [
        "01110",
        "10001",
        "10001",
        "01111",
        "00001",
        "00001",
        "01110",
    ],
}


def write_png_rgba(path: Path, width: int, height: int, pixels: bytearray) -> None:
    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)  # filter type 0 (None)
        raw.extend(pixels[y * stride : (y + 1) * stride])

    compressed = zlib.compress(bytes(raw), level=9)
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", compressed) + chunk(b"IEND", b"")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png)


def make_canvas(r=0, g=0, b=0, a=0) -> bytearray:
    buf = bytearray(SIZE * SIZE * 4)
    if (r, g, b, a) != (0, 0, 0, 0):
        pixel = bytes((r, g, b, a))
        buf[:] = pixel * (SIZE * SIZE)
    return buf


def blend_px(buf: bytearray, x: int, y: int, rgba: tuple[int, int, int, int]) -> None:
    if not (0 <= x < SIZE and 0 <= y < SIZE):
        return
    sr, sg, sb, sa = rgba
    if sa == 0:
        return
    i = (y * SIZE + x) * 4
    if sa == 255:
        buf[i : i + 4] = bytes((sr, sg, sb, 255))
        return
    da = buf[i + 3]
    if da == 0:
        buf[i : i + 4] = bytes((sr, sg, sb, sa))
        return
    # Standard Porter-Duff over
    fa = sa / 255.0
    ba = da / 255.0
    oa = fa + ba * (1.0 - fa)
    if oa <= 0.0:
        return
    buf[i] = min(255, int((sr * fa + buf[i] * ba * (1.0 - fa)) / oa))
    buf[i + 1] = min(255, int((sg * fa + buf[i + 1] * ba * (1.0 - fa)) / oa))
    buf[i + 2] = min(255, int((sb * fa + buf[i + 2] * ba * (1.0 - fa)) / oa))
    buf[i + 3] = min(255, int(oa * 255.0))


def fill_rect(buf: bytearray, x0: int, y0: int, w: int, h: int, rgba: tuple[int, int, int, int]) -> None:
    for y in range(max(0, y0), min(SIZE, y0 + h)):
        for x in range(max(0, x0), min(SIZE, x0 + w)):
            blend_px(buf, x, y, rgba)


def draw_glyph(buf: bytearray, ch: str, cx: int, cy: int, scale: int, rgba: tuple[int, int, int, int]) -> None:
    rows = GLYPHS[ch]
    gw = 5 * scale
    gh = 7 * scale
    x0 = cx - gw // 2
    y0 = cy - gh // 2
    for ry, row in enumerate(rows):
        for rx, c in enumerate(row):
            if c == "1":
                fill_rect(buf, x0 + rx * scale, y0 + ry * scale, scale, scale, rgba)


def generate_background() -> bytearray:
    buf = make_canvas(0x1B, 0x3B, 0x2B, 255)
    c = SIZE / 2.0
    max_r = SIZE * 0.56
    for y in range(SIZE):
        for x in range(SIZE):
            dx = (x + 0.5) - c
            dy = (y + 0.5) - c
            dist = (dx * dx + dy * dy) ** 0.5
            t = max(0.0, 1.0 - dist / max_r)
            glow = t * t
            # Blend between #173324 (edge) and #2E5A3C (center LCD glow)
            r = 0x17 + (0x33 - 0x17) * glow
            g = 0x33 + (0x66 - 0x33) * glow
            b = 0x24 + (0x44 - 0x24) * glow
            # Subtle 4px Retro Nokia LCD pixel matrix grain
            if (x % 4 == 0) or (y % 4 == 0):
                r *= 0.92
                g *= 0.92
                b *= 0.92
            i = (y * SIZE + x) * 4
            buf[i] = int(r)
            buf[i + 1] = int(g)
            buf[i + 2] = int(b)
            buf[i + 3] = 255
    return buf


def generate_foreground() -> bytearray:
    buf = make_canvas(0, 0, 0, 0)

    # Strictly inside the 66dp/108dp adaptive circular safe zone (radius 156 px at 512px):
    # 198x198 + 7px border centered at (256, 256) -> 150..362 -> corner radial dist ~150 px < 156 px.
    grid_x0 = 157
    grid_y0 = 157
    grid_side = 198  # 3 cells * 66 px each
    cell = 66
    border = 7
    divider = 4

    # Soft dark drop-shadow behind outer frame for depth on green LCD
    fill_rect(buf, grid_x0 - border + 4, grid_y0 - border + 5, grid_side + border * 2, grid_side + border * 2, (0x0A, 0x1C, 0x12, 165))

    # Crisp dark-olive LCD board backing inside grid so lines pop cleanly
    fill_rect(buf, grid_x0, grid_y0, grid_side, grid_side, (0x16, 0x34, 0x24, 240))

    # Inverted Nokia-style selected center cell (row=1, col=1)
    sel_x = grid_x0 + cell
    sel_y = grid_y0 + cell
    fill_rect(buf, sel_x, sel_y, cell, cell, (0xE8, 0xFA, 0xE0, 255))

    # Outer border in bright mint-white (#E8FAE0)
    fill_rect(buf, grid_x0 - border, grid_y0 - border, grid_side + border * 2, border, (0xE8, 0xFA, 0xE0, 255))
    fill_rect(buf, grid_x0 - border, grid_y0 + grid_side, grid_side + border * 2, border, (0xE8, 0xFA, 0xE0, 255))
    fill_rect(buf, grid_x0 - border, grid_y0, border, grid_side, (0xE8, 0xFA, 0xE0, 255))
    fill_rect(buf, grid_x0 + grid_side, grid_y0, border, grid_side, (0xE8, 0xFA, 0xE0, 255))

    # Internal 3x3 grid dividers (#BCE4B0)
    div_col = (0xBC, 0xE4, 0xB0, 255)
    for k in (1, 2):
        vx = grid_x0 + k * cell - divider // 2
        hy = grid_y0 + k * cell - divider // 2
        fill_rect(buf, vx, grid_y0, divider, grid_side, div_col)
        fill_rect(buf, grid_x0, hy, grid_side, divider, div_col)

    # Crisp Retro Nokia pixel digits (scale = 6 -> 30x42 px inside 72x72 cells)
    placements = [
        (0, 0, "9", (0xF2, 0xFF, 0xF0, 255)),
        (0, 2, "3", (0xC5, 0xE8, 0xBA, 255)),
        (1, 0, "4", (0xC5, 0xE8, 0xBA, 255)),
        (1, 1, "5", (0x16, 0x34, 0x24, 255)),  # inverted dark digit on mint-white selection
        (2, 1, "7", (0xF2, 0xFF, 0xF0, 255)),
        (2, 2, "1", (0xC5, 0xE8, 0xBA, 255)),
    ]
    for r, c, ch, col in placements:
        cx = grid_x0 + c * cell + cell // 2
        cy = grid_y0 + r * cell + cell // 2
        draw_glyph(buf, ch, cx, cy, 6, col)

    return buf


def make_circle_preview(bg: bytearray, fg: bytearray) -> bytearray:
    out = bytearray(bg)
    c = SIZE / 2.0
    safe_r = SIZE * (66.0 / 108.0) * 0.5  # Android adaptive icon mask diameter is ~72dp/108dp (~66dp guaranteed safe)
    mask_r = SIZE * (72.0 / 108.0) * 0.5
    for y in range(SIZE):
        for x in range(SIZE):
            i = (y * SIZE + x) * 4
            blend_px(out, x, y, (fg[i], fg[i + 1], fg[i + 2], fg[i + 3]))
            dx = (x + 0.5) - c
            dy = (y + 0.5) - c
            d = (dx * dx + dy * dy) ** 0.5
            if d > mask_r:
                out[i : i + 4] = b"\x00\x00\x00\xff"
            elif abs(d - safe_r) < 1.2:
                # Subtle cyan debug guide ring on preview only
                out[i] = 0x40
                out[i + 1] = 0xE0
                out[i + 2] = 0xD0
    return out


def main() -> None:
    root = Path(__file__).resolve().parent.parent
    bg = generate_background()
    fg = generate_foreground()
    write_png_rgba(root / "assets/icon_bg.png", SIZE, SIZE, bg)
    write_png_rgba(root / "assets/icon_fg.png", SIZE, SIZE, fg)
    preview = make_circle_preview(bg, fg)
    write_png_rgba(Path("/tmp/icon_preview.png"), SIZE, SIZE, preview)
    print("generated assets/icon_bg.png, assets/icon_fg.png, and /tmp/icon_preview.png")


if __name__ == "__main__":
    main()
