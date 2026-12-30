from hashlib import sha256
from math import ceil
from pathlib import Path
from shutil import copyfile

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
WIDTH, HEIGHT, CELL = 512, 384, 32
SLOTS = 192
NOMINAL, BASELINE = 23, 22
CHARS = "".join(map(chr, range(32, 127))) + "".join(map(chr, range(1040, 1104))) + "Ёё"
INDEX = {char: index for index, char in enumerate(CHARS)}
FACES = ("PT-Sans-Narrow", "PT-Mono")


def cell_box(index):
    x, y = index % 16 * CELL, index // 16 * CELL
    return x, y, x + CELL, y + CELL


def require(condition, message):
    if not condition:
        raise ValueError(message)


def build_atlas(name):
    source = ROOT / f"{name}-Regular.ttf"
    font = ImageFont.truetype(source, size=NOMINAL, layout_engine=ImageFont.Layout.BASIC)
    missing = bytes(font.getmask("\u0378"))
    atlas = Image.new("L", (WIDTH, HEIGHT))
    advances = bytearray(SLOTS)
    for index, char in enumerate(CHARS):
        require(char == " " or bytes(font.getmask(char)) != missing, f"{name}: no glyph for {char!r}")
        advance = max(4, ceil(font.getlength(char)))
        left, top, right, bottom = font.getbbox(char, anchor="ls")
        x = max(1, 1 - left)
        require(advance < CELL and x + right < CELL, f"{name}: too wide for {char!r}")
        require(0 < BASELINE + top and BASELINE + bottom < CELL, f"{name}: too tall for {char!r}")
        tile = Image.new("L", (CELL, CELL))
        ImageDraw.Draw(tile).text((x, BASELINE), char, font=font, fill=255, anchor="ls")
        atlas.paste(tile, cell_box(index))
        advances[index] = advance
    payload = advances + atlas.tobytes()
    path = ROOT / f"{name}-4.18.bin"
    path.write_bytes(payload)
    return path, source


def validate_atlas(path):
    payload = path.read_bytes()
    require(len(payload) == SLOTS + WIDTH * HEIGHT, f"{path.name}: wrong file size")
    advances, pixels = payload[:SLOTS], payload[SLOTS:]
    atlas = Image.frombytes("L", (WIDTH, HEIGHT), pixels)
    for index in range(SLOTS):
        box = atlas.crop(cell_box(index)).getbbox()
        if index < len(CHARS):
            char = CHARS[index]
            require(4 <= advances[index] < CELL, f"{path.name}: invalid advance for {char!r}")
            require(bool(box) == (char != " "), f"{path.name}: unexpected bitmap for {char!r}")
            if box:
                require(min(box[:2]) > 0 and max(box[2:]) < CELL, f"{path.name}: glyph touches border: {char!r}")
        else:
            require(not advances[index] and not box, f"{path.name}: nonempty reserved slot {index}")
    return advances, atlas


def preview_line(canvas, atlas, advances, value, x, y, size, color, right_aligned):
    glyphs = [INDEX[char] for char in value]
    scale = size / NOMINAL
    span = sum(advances[index] for index in glyphs) * scale
    if right_aligned:
        x -= span
    for index in glyphs:
        if index:
            cell = atlas.crop(cell_box(index))
            side = round(CELL * scale)
            mask = cell.resize((side, side), Image.Resampling.BILINEAR)
            point = (round(x - scale), y)
            canvas.paste("#0a0a0a", (point[0] + 1, point[1] + 1), mask)
            canvas.paste(color, point, mask)
        x += advances[index] * scale
    return span


def main():
    preview = Image.new("RGB", (960, 304), "#1c1817")
    captions = ImageDraw.Draw(preview)
    for row, name in enumerate(FACES):
        path, source = build_atlas(name)
        advances, atlas = validate_atlas(path)
        print(f"{path.name}: {path.stat().st_size} bytes, 160 nonempty glyphs, 1 space, 31 unused slots")
        print(f"  input SHA-256: {sha256(source.read_bytes()).hexdigest()}")
        print(f"  atlas SHA-256: {sha256(path.read_bytes()).hexdigest()}")
        for offset, size in enumerate((19, 16)):
            y = row * 150 + offset * 66 + 8
            captions.text((22, y), f"{name} Regular · {size}px", fill="#b1a7a4")
            for value, x, align_right in (("L / R  Классика", 22, False),
                                          ("POSTAL 2 v5100  /  Vita  /  by pronitar", 938, True)):
                span = preview_line(preview, atlas, advances, value, x, y + 23, size, "#ff4b4b", align_right)
                print(f"  {size}px · {value}: {span:.1f}px wide")
    preview.save(ROOT / "compare-4.18.png")
    copyfile(ROOT / "PT-Sans-Narrow-4.18.bin", ROOT.parent / "font-menu-4.18.bin")
    license_text = (ROOT / "PT-Sans-Narrow-OFL.txt").read_text(encoding="utf-8-sig")
    (ROOT.parent / "license-font-4.18.txt").write_text(
        "font-menu-4.18.bin – bitmap glyph atlas rasterized from PT Sans Narrow Regular.\n"
        "Source: https://github.com/google/fonts/tree/main/ofl/ptsansnarrow\n"
        "The bitmap atlas is distributed under the SIL Open Font License 1.1.\n\n"
        + license_text, encoding="utf-8")


if __name__ == "__main__":
    main()
