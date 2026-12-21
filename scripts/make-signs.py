#!/usr/bin/env python3
"""Draws the signs of shops and the goods on their shelves, as the pictures in
assets/town. The shops are made up. It needs Pillow, and takes the typefaces
that come with egui from cargo's folder. The pictures are kept in the
repository, so it only has to run again to change them."""

import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

import make_posters

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "town"
FONTS = next((Path.home() / ".cargo/registry/src").glob("*/epaint_default_fonts-*/fonts"))
PLAIN, MONO = FONTS / "Ubuntu-Light.ttf", FONTS / "Hack-Regular.ttf"
SIDE = 1024

WIDE = [
    ("WARUNG MAKAN BU MADE", "Nasi Campur - Ayam Betutu", "yellow"),
    ("TOKO SEMBAKO JAYA", "Beras - Gula - Minyak - Telur", "blue"),
    ("APOTEK SEHAT", "Buka 24 Jam", "green"),
    ("LAUNDRY KILOAN", "Cuci - Kering - Setrika", "sky"),
    ("BENGKEL PUTRA", "Ganti Oli - Tambal Ban", "red"),
    ("SALON AYU", "Potong - Creambath - Rias", "pink"),
    ("TOKO BANGUNAN SARI", "Cat - Semen - Pipa - Besi", "orange"),
    ("FOTO COPY & ATK", "Print - Jilid - Laminating", "white"),
    ("PULSA & DATA", "Token Listrik - Top Up", "red"),
    ("NYOMAN HOMESTAY", "Rooms available", "wood"),
    ("BALI SPA & MASSAGE", "Traditional treatment", "olive"),
    ("SURF SCHOOL", "Boards - Lessons - Repair", "sky"),
    ("KOPI KETUT", "Kopi Bali asli", "black"),
    ("WAYAN ART SHOP", "Painting - Wood carving", "wood"),
    ("BIKE RENTAL", "Scooter - Helmet - Raincoat", "yellow"),
    ("MINI MART 24", "Buka 24 jam", "stripes"),
    ("BAKSO PAK DE", "Bakso - Mie Ayam - Es Teh", "red"),
    ("SATE LILIT MEN GEDE", "Sate - Lawar - Sayur Urab", "orange"),
    ("BABI GULING PAN BUDI", "Asli Gianyar", "red"),
    ("TOKO EMAS DEWATA", "Jual - Beli - Tukar Tambah", "gold"),
    ("KLINIK UMUM", "Dokter praktek 24 jam", "white"),
    ("BANK NUSA", "Kantor Cabang Pembantu", "navy"),
    ("TOKO KAIN SARI", "Kebaya - Endek - Songket", "pink"),
    ("SILVER JEWELLERY", "Handmade in Bali", "black"),
    ("TOUR & TRAVEL", "Airport transfer - Boat tickets", "sky"),
    ("MONEY CHANGER", "No commission", "navy"),
    ("ABADI ELEKTRONIK", "TV - Kulkas - Mesin Cuci", "blue"),
    ("MEBEL JATI INDAH", "Kursi - Meja - Lemari", "wood"),
    ("OPTIK TERANG", "Periksa mata gratis", "blue"),
    ("DENTAL CLINIC", "Praktek drg.", "white"),
    ("BARBER SHOP", "Haircut - Shave", "black"),
    ("PENJAHIT KOMANG", "Jas - Kebaya - Seragam", "olive"),
    ("TOKO ROTI MANIS", "Roti - Kue - Jajan Pasar", "yellow"),
    ("ES KELAPA MUDA", "Segar - Dingin - Murah", "green"),
    ("NASI JINGGO", "Buka malam", "orange"),
    ("PET SHOP SATWA", "Makanan hewan - Akuarium", "sky"),
    ("SERVICE KOMPUTER", "Laptop - Printer - HP", "navy"),
    ("BUNGA & CANANG", "Canang sari - Janur", "pink"),
    ("VILLA KAMBOJA", "Private pool villas", "black"),
    ("OMBAK CAFE", "Coffee - Juice - Breakfast", "white"),
    ("YOGA STUDIO", "Classes every day", "olive"),
    ("SAWAH ORGANIC CAFE", "Smoothies - Salads", "green"),
    ("TATTOO STUDIO", "Custom design", "black"),
    ("DIVE CENTER", "Snorkeling - Diving", "blue"),
    ("HOTEL PURI INDAH", "Restaurant - Pool - Spa", "gold"),
    ("PADI RESTAURANT", "Indonesian & Western food", "wood"),
    ("BALE BANJAR TENGAH", "Desa Adat", "gold"),
    ("DIKONTRAKKAN", "Hub. 0812 000 0000", "white"),
]
SQUARE = [
    ("ATM", "navy"), ("P", "blue"), ("OPEN", "red"), ("WiFi", "white"),
    ("KOPI", "wood"), ("SPA", "olive"), ("ES", "sky"), ("BAR", "black"),
    ("24", "stripes"), ("FOTO", "yellow"), ("GAS", "green"), ("AIR", "sky"),
    ("CUCI", "blue"), ("SALE", "red"), ("MENU", "black"), ("RENT", "orange"),
]
# Background, letters, and a colour for what goes with them.
COLOURS = {
    "yellow": ((236, 196, 40), (170, 24, 20), (30, 60, 130)),
    "blue": ((26, 84, 158), (250, 250, 245), (250, 214, 60)),
    "green": ((20, 128, 70), (250, 250, 245), (250, 224, 90)),
    "sky": ((74, 168, 214), (252, 252, 250), (12, 50, 110)),
    "red": ((186, 30, 32), (255, 244, 220), (250, 206, 50)),
    "pink": ((226, 118, 158), (255, 252, 250), (110, 20, 70)),
    "orange": ((232, 118, 30), (255, 250, 240), (70, 20, 10)),
    "white": ((238, 238, 232), (24, 66, 140), (196, 36, 32)),
    "wood": ((94, 60, 36), (240, 222, 184), (216, 170, 100)),
    "olive": ((84, 92, 52), (244, 238, 214), (214, 190, 110)),
    "black": ((28, 28, 30), (238, 232, 218), (208, 160, 70)),
    "stripes": ((240, 240, 238), (198, 28, 36), (22, 78, 160)),
    "gold": ((120, 22, 24), (238, 196, 96), (238, 196, 96)),
    "navy": ((18, 38, 88), (246, 246, 240), (240, 180, 40)),
}


GOODS = [
    (176, 42, 38), (206, 150, 44), (44, 92, 60), (38, 72, 126), (222, 214, 196), (150, 90, 50),
    (196, 98, 40), (92, 40, 44), (120, 146, 170), (60, 60, 66), (168, 160, 90), (190, 120, 130),
]


def lettering(text, font, size, weight):
    """Text as a mask of its own size. The typefaces are thin, so they are drawn
    with a thicker pen."""
    face = ImageFont.truetype(str(font), size)
    left, top, right, bottom = face.getbbox(text, stroke_width=weight)
    mask = Image.new("L", (right - left, bottom - top), 0)
    ImageDraw.Draw(mask).text((-left, -top), text, font=face, fill=255, stroke_width=weight)
    return mask


def fitted(mask, width, height):
    """Stretches it into a box, but never out of all proportion."""
    scale = min(width / mask.width, height / mask.height * 1.0)
    wide = min(width, mask.width * height / mask.height)
    if mask.width * height / mask.height > width:
        return mask.resize((int(width), int(max(mask.height * scale, 0.72 * height))), Image.LANCZOS)
    return mask.resize((int(wide), int(height)), Image.LANCZOS)


def sign(size, title, line, name, dice):
    width, height = size
    back, letters, more = COLOURS[name]
    image = Image.new("RGB", size, back)
    draw = ImageDraw.Draw(image)
    if name == "stripes":
        draw.rectangle([0, int(height * 0.80), width, height], fill=more)
        draw.rectangle([0, int(height * 0.70), width, int(height * 0.80)], fill=letters)
    elif dice.random() < 0.5:
        draw.rectangle([0, int(height * 0.74), width, height], fill=more)
    elif dice.random() < 0.5:
        draw.polygon([(0, 0), (height * 0.55, 0), (height * 0.2, height), (0, height)], fill=more)
    if dice.random() < 0.55:
        edge = max(3, height // 28)
        draw.rectangle([edge, edge, width - edge, height - edge], outline=letters, width=edge)
    font = MONO if dice.random() < 0.25 else PLAIN
    mask = fitted(lettering(title, font, 150, dice.choice([7, 9, 11])), width * 0.84, height * (0.46 if line else 0.6))
    at = ((width - mask.width) // 2, int(height * (0.17 if line else 0.5) - (0 if line else mask.height / 2)))
    shadow = tuple(int(c * 0.45) for c in back)
    image.paste(shadow, (at[0] + 3, at[1] + 3), mask)
    image.paste(letters, at, mask)
    if line:
        small = fitted(lettering(line, PLAIN, 90, 3), width * 0.66, height * 0.16)
        spot = ((width - small.width) // 2, int(height * 0.775))
        # The line stands on whatever is behind it.
        under = image.getpixel((spot[0], spot[1] + small.height // 2))
        light = 0.3 * under[0] + 0.6 * under[1] + 0.1 * under[2] > 125
        image.paste((30, 28, 30) if light else (248, 246, 238), spot, small)
    return image


def weathered(image, dice):
    """Sun and rain leave no sign as it was."""
    noise = Image.effect_noise((SIDE // 24, SIDE // 24), 90).resize(image.size, Image.BICUBIC)
    noise = noise.filter(ImageFilter.GaussianBlur(9))
    dark = Image.new("RGB", image.size, (84, 76, 62))
    return Image.composite(image, dark, noise.point(lambda v: min(255, 205 + int(v * 0.32))))


def shelves(dice):
    image = Image.new("RGB", (SIDE, SIDE), (58, 44, 34))
    draw = ImageDraw.Draw(image)
    rows = 8
    tall = SIDE // rows
    for row in range(rows):
        top = row * tall
        x = 4
        while x < SIDE - 8:
            kind = dice.random()
            colour = dice.choice(GOODS)
            label = dice.choice([(236, 230, 214), (226, 206, 120), (60, 56, 52), (200, 70, 50), (70, 110, 150)])
            count = dice.randint(2, 6)
            wide = dice.randint(16, 40) if kind < 0.7 else dice.randint(10, 16)
            high = dice.randint(int(tall * 0.4), int(tall * 0.8))
            for _ in range(count):
                if x + wide > SIDE - 4:
                    break
                foot = top + tall - 12
                if kind < 0.7:
                    draw.rectangle([x, foot - high, x + wide - 2, foot], fill=colour)
                    draw.rectangle([x + 2, foot - int(high * 0.7), x + wide - 4, foot - int(high * 0.35)], fill=label)
                    draw.line([x + wide - 2, foot - high, x + wide - 2, foot], fill=(20, 16, 12))
                else:
                    draw.rounded_rectangle([x, foot - high, x + wide - 2, foot], 4, fill=colour)
                    draw.rectangle([x + wide // 3, foot - high - 8, x + 2 * wide // 3, foot - high], fill=label)
                x += wide
            x += dice.randint(0, 14)
        draw.rectangle([0, top + tall - 12, SIDE, top + tall], fill=(122, 92, 62))
        draw.rectangle([0, top + tall - 2, SIDE, top + tall], fill=(40, 30, 22))
        for step in range(26):
            shade = int(130 * (1 - step / 26))
            strip = image.crop((0, top + step, SIDE, top + step + 1)).point(lambda v, s=shade: max(0, v - s))
            image.paste(strip, (0, top + step))
    return image


def fill(name, cells, size, across, dice):
    """Puts pictures of one size next to each other."""
    sheet = Image.new("RGB", (SIDE, SIDE))
    for index, cell in enumerate(cells):
        sheet.paste(cell, (index % across * size[0], index // across * size[1]))
    weathered(sheet, dice).save(OUT / f"{name}.png", optimize=True)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    dice = random.Random(7)
    for page in range(3):
        sheet = Image.new("RGB", (SIDE, SIDE))
        for index, (title, line, name) in enumerate(WIDE[page * 16 : page * 16 + 16]):
            made = sign((512, 128), title, line, name, dice)
            sheet.paste(made, (index % 2 * 512, index // 2 * 128))
        weathered(sheet, dice).save(OUT / f"signs-{page + 1}.png", optimize=True)
    sheet = Image.new("RGB", (SIDE, SIDE))
    for index, (title, name) in enumerate(SQUARE):
        made = sign((256, 256), title, None, name, dice)
        sheet.paste(made, (index % 4 * 256, index // 4 * 256))
    weathered(sheet, dice).save(OUT / "signs-4.png", optimize=True)
    shelves(dice).save(OUT / "shelves.png", optimize=True)
    dice = random.Random(8)
    posters = make_posters.posters()
    fill("signs-5", posters[:8], (256, 512), 4, dice)
    fill("signs-6", posters[8:], (256, 512), 4, dice)
    fill("signs-7", make_posters.badges(), (256, 256), 4, dice)
    fill("signs-8", make_posters.sponsors(), (512, 256), 2, dice)
    fill("signs-9", make_posters.columns(), (256, 1024), 4, dice)
    posters = make_posters.more_posters()
    fill("signs-10", posters[:8], (256, 512), 4, dice)
    fill("signs-11", posters[8:], (256, 512), 4, dice)
    for name, badges in zip(("signs-12", "signs-13"), make_posters.more_badges()):
        fill(name, badges, (256, 256), 4, dice)
    sponsors = make_posters.more_sponsors()
    fill("signs-14", sponsors[:8], (512, 256), 2, dice)
    fill("signs-15", sponsors[8:], (512, 256), 2, dice)
    columns = make_posters.more_columns()
    fill("signs-16", columns[:4], (256, 1024), 4, dice)
    fill("signs-17", columns[4:], (256, 1024), 4, dice)
    boards = make_posters.boards()
    for number in range(4):
        fill(f"signs-{18 + number}", boards[number * 16 : number * 16 + 16], (512, 128), 2, dice)
    for path in sorted(OUT.glob("*.png")):
        print(f"{path.relative_to(ROOT)}: {path.stat().st_size // 1000} KB")


if __name__ == "__main__":
    main()
