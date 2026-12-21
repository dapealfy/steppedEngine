"""The upright banners of the island: 48 promotions, each for a business of its
own and with a look of its own. All of the businesses are made up; the things
on the pictures were photographed by products/render.py, and the landscapes
are the studio's own island."""

import math

from .kit import BLACK, CREAM, WHITE, Ad, lighter, mixed

MADE = []


def poster(draw):
    MADE.append(draw)
    return draw


def sheet(back=WHITE, seed=1):
    return Ad(512, 1024, back, seed)


@poster
def burger():
    ad = sheet((226, 32, 22))
    ad.glow(50, 98, 95, (255, 150, 10), 1.0)
    ad.rays(50, 100, 22, (255, 196, 30), 0.55, fade=125)
    ad.text(50, 12, "BURGER BAGONG", "lucky", WHITE, wide=62, deep=(0.5, 0.9, (120, 10, 8)))
    ad.stack(50, 22, [("DOUBLE", "lucky", (255, 222, 40)), ("SMASH!", "lucky", WHITE)], 88, 2.5, edge=(120, 8, 6), thick=1.3, deep=(1.0, 2.2, (120, 8, 6)))
    ad.product("burger", 50, 112, wide=86, shadow=(0, 5, 4, 0.45))
    ad.price(80, 76, 16.5, "55K", "ONLY!", "Rp", fill=(255, 226, 20), ink=(170, 12, 10), font="lucky", turn=10, edge=WHITE)
    ad.box(0, 156, 100, 183, (28, 14, 12))
    ad.text(50, 163.5, "BUY 1, GET 1 FREE", "anton", (255, 214, 30), wide=84)
    ad.text(50, 176, "EVERY TUESDAY ALL DAY", "heavy", WHITE, wide=68)
    ad.address(183, "100 M  -  NEXT TO THE BANYAN TREE", (255, 206, 20), (28, 14, 12), high=17, text=4.6)
    return ad


@poster
def gelato():
    ad = sheet((255, 206, 216))
    ad.dots((255, 226, 232), 60, 200, 7, 0.55, 0.55)
    ad.drips(22, (92, 45, 32), 7, 22)
    ad.text(50, 13, "Dolce Pantai", "pacifico", (255, 226, 214), wide=66)
    ad.product("gelato", 64, 120, tall=134, turn=-9, shadow=(2, 3, 3, 0.25), ground=False)
    ad.text(28, 66, "36", "shrikhand", (214, 34, 84), high=38, most=50, turn=8, edge=WHITE, thick=1.6, shadow=(1, 2, 2, 0.25))
    ad.text(22, 88, "flavours,", "pacifico", (214, 34, 84), wide=36, turn=8)
    ad.text(22, 101, "zero regrets", "pacifico", (92, 45, 32), wide=37, turn=8)
    ad.price(24, 142, 17, "35K", "2 SCOOPS", fill=(60, 178, 152), ink=WHITE, font="titan", points=24, deep=0.09, turn=8, edge=WHITE)
    ad.address(182, "GELATO MADE HERE SINCE 6 AM", (214, 34, 84), WHITE, high=18, text=5)
    return ad


@poster
def coffee():
    ad = sheet((240, 226, 204))
    ad.box(0, 118, 100, 200, (206, 92, 38))
    ad.stack(50, 10, [("KOPI DULU.", "black", (40, 22, 14)), ("DRAMA", "black", (206, 92, 38)), ("NANTI.", "black", (40, 22, 14))], 88, 2.4)
    ad.product("iced_coffee", 50, 128, tall=102, shadow=(0, 2, 3, 0.25))
    ad.text(19, 108, "es kopi", "hand", (40, 22, 14), high=9, turn=8)
    ad.text(19, 116, "susu aren", "hand", (40, 22, 14), high=9, turn=8)
    ad.burst(80, 110, 15, (40, 22, 14), 28, 0.07, edge=(240, 226, 204))
    ad.text(80, 107.5, "22K", "black", WHITE, high=13, turn=-8)
    ad.text(81.5, 116, "all day", "hand", (255, 190, 120), high=6, turn=-8)
    ad.text(50, 187, "KOPI TITIK", "black", (240, 226, 204), wide=54)
    ad.text(50, 194.5, "roasted on this street  @kopititik", "medium", (240, 226, 204), wide=62)
    return ad


@poster
def bowls():
    ad = sheet((12, 116, 112))
    ad.leaves([(-6, 34, 30), (106, 26, 150), (-6, 178, -35), (106, 170, 205), (50, -8, 90)], (20, 142, 130), 46)
    ad.text(50, 13, "uma bowls", "titan", (255, 222, 90), wide=60)
    ad.stack(50, 24, [("BREAKFAST", "anton", WHITE), ("THIS PRETTY", "anton", WHITE), ("NEEDS NO FILTER", "anton", (255, 146, 120))], 80, 2.6)
    ad.ball(50, 122, 44, (255, 146, 120))
    ad.ball(50, 122, 40, (255, 222, 90))
    ad.product("smoothie", 50, 122, wide=84, shadow=(0, 4, 3, 0.3))
    ad.price(82, 88, 14, "45K", "FROM", fill=WHITE, ink=(200, 40, 70), font="titan", points=20, turn=8)
    ad.pill(50, 176, "OPEN 6.30 - ORDER, SURF, EAT", "heavy", (255, 222, 90), (10, 84, 82), 5, 4)
    ad.text(50, 190, "@umabowls    +  second bowl half price before 8", "medium", WHITE, wide=84)
    return ad


@poster
def sunset_club():
    ad = sheet()
    ad.photo("sunset", bright=1.05, colour=1.3, contrast=1.1)
    ad.shade(60, 0, (50, 10, 70), 0.0, 0.85)
    ad.shade(110, 200, (40, 6, 50), 0.0, 0.9)
    ad.text(50, 12, "TIRTA SENJA", "wide", WHITE, wide=62)
    ad.text(50, 18.5, "beach club", "sacramento", (255, 214, 160), high=10)
    ad.text(50, 44, "Sunset", "shrikhand", (255, 236, 130), wide=88, to=(255, 120, 60), deep=(0.8, 1.6, (90, 12, 60)), turn=5)
    ad.text(51, 68, "Sessions", "shrikhand", (255, 200, 120), wide=90, to=(255, 70, 110), deep=(0.8, 1.6, (90, 12, 60)), turn=5)
    ad.product("cocktails", 50, 122, wide=78, shadow=(0, 3, 4, 0.5))
    ad.pill(50, 164, "FREE ENTRY BEFORE 5 PM", "heavy", (255, 226, 110), (70, 10, 60), 6.2, 5)
    ad.text(50, 177, "DJ GECKO  /  KOMANG B2B SARI  /  FIRE SHOW 7 PM", "heavy", WHITE, wide=86)
    ad.text(50, 187, "FRI  SAT  SUN", "anton", (255, 214, 160), wide=40)
    ad.text(50, 195, "Turn left at the end of this road", "medium", WHITE, wide=58)
    return ad


@poster
def coconut():
    ad = sheet((255, 204, 28))
    ad.rays(50, 122, 18, (255, 226, 90), 0.8)
    ad.text(50, 13, "KELAPA MUDA", "lilita", (20, 104, 52), wide=66)
    ad.stack(50, 22, [("DRINK ME", "marker", (216, 40, 30)), ("I'M COLD", "marker", (20, 104, 52))], 84, 0.5, turn=0)
    ad.leaves([(-4, 178, -60), (104, 178, 240), (-4, 150, -30), (104, 150, 210)], (24, 124, 60), 48)
    ad.product("coconut", 50, 118, wide=78, shadow=(0, 4, 4, 0.3))
    ad.price(20, 80, 15, "15K", fill=(216, 40, 30), ink=WHITE, font="lilita", points=14, turn=10, edge=WHITE)
    ad.box(0, 174, 100, 200, (20, 104, 52))
    ad.text(50, 182, "NO SUGAR. NO STRAW? NO PROBLEM.", "heavy", (255, 224, 90), wide=86)
    ad.text(50, 192, "Es degan - es campur - es jeruk", "hand", WHITE, wide=62)
    return ad


@poster
def nasi():
    ad = sheet((244, 178, 34))
    for row in range(14):
        for column in range(7):
            x, y = column * 16.6 + 8.3 * (row % 2), row * 15.5
            for turn in range(4):
                a = math.pi / 2 * turn + math.pi / 4
                ad.ball(x + 4.3 * math.cos(a), y + 4.3 * math.sin(a), 3.0, None, (232, 158, 20), 0.5)
    ad.box(8, 8, 92, 76, (128, 22, 20), 3)
    ad.box(10, 10, 90, 74, None, 2, (244, 200, 90), 0.5)
    ad.text(50, 20, "WARUNG IBU SARI", "rye", (250, 214, 110), wide=68)
    ad.stack(50, 29, [("RASA", "slab", WHITE), ("RUMAH", "slab", WHITE)], 62, 2.6)
    ad.product("nasi_campur", 50, 114, wide=97, shadow=(0, 4, 4, 0.35))
    ad.price(80, 160, 17, "25K", "KOMPLIT", fill=(128, 22, 20), ink=(255, 230, 140), font="slab", points=22, turn=-8, edge=CREAM)
    ad.text(34, 156, "Nasi Campur", "lobster", (128, 22, 20), wide=54, edge=CREAM, thick=1.0)
    ad.text(33, 167, "Tastes like home.", "medium", (90, 20, 10), wide=46)
    ad.text(33, 173, "Whoever's home it is.", "medium", (90, 20, 10), wide=46)
    ad.address(184, "BUKA 07.00 - 22.00   HALAL / VEGE OK", (128, 22, 20), CREAM, high=16, text=4.8)
    return ad


@poster
def satay():
    ad = sheet((18, 14, 14), 4)
    ad.glow(50, 150, 90, (255, 84, 0), 0.75)
    for _ in range(170):
        x, y = ad.dice.uniform(0, 100), 170 - 150 * ad.dice.random() ** 1.6
        r = ad.dice.uniform(0.15, 0.55)
        ad.ball(x, y, r, ad.dice.choice([(255, 180, 60), (255, 120, 20), (255, 220, 140)]))
    ad.text(50, 12, "SATE PAK DEWA", "stencil", (255, 196, 90), wide=54, space=0.6)
    ad.stack(50, 20, [("SMOKE.", "anton", (255, 226, 120)), ("FIRE.", "anton", (255, 150, 30)), ("SATE.", "anton", (236, 60, 20))], 72, 2.8, to=(236, 70, 10))
    ad.product("satay", 50, 142, wide=108, shadow=(0, 3, 5, 0.7), contrast=1.12)
    ad.price(21, 116, 14, "30K", "10 STICKS", fill=(236, 50, 20), ink=WHITE, points=16, turn=10)
    ad.text(50, 180, "Grilled over coconut shells, in front of you", "medium", (255, 224, 180), wide=78)
    ad.address(186, "FROM 5 PM UNTIL SOLD OUT", (255, 176, 40), (24, 14, 10), "anton", 14, text=6)
    return ad


@poster
def donuts():
    ad = sheet((255, 112, 158))
    for index in range(9):
        ad.wavy(18 + index * 24, 4, 1.5, (255, 142, 180) if index % 2 else (255, 112, 158))
    ad.text(50, 15, "DONAT DRAMA", "bungee", (92, 214, 206), wide=80, deep=(0.7, 1.2, (122, 20, 76)))
    ad.stack(50, 28, [("DON'T PANIC.", "titan", WHITE), ("DONUTS", "titan", (255, 236, 110)), ("INSIDE.", "titan", WHITE)], 86, 2.5, edge=(122, 20, 76), thick=1.0, deep=(0.5, 1.5, (122, 20, 76)))
    ad.product("donuts", 52, 130, wide=94, shadow=(0, 4, 4, 0.35))
    ad.price(20, 168, 15, "6 = 5", "PAY 5", "TAKE 6", fill=(92, 214, 206), ink=(122, 20, 76), font="titan", points=20, turn=8, edge=WHITE)
    ad.text(65, 171, "18K each", "titan", WHITE, wide=48, deep=(0.4, 0.8, (122, 20, 76)))
    ad.text(65, 183, "fried every hour, on the hour", "medium", WHITE, wide=52)
    ad.text(50, 194, "@donatdrama", "heavy", (122, 20, 76), wide=40)
    return ad


@poster
def pizza():
    ad = sheet((250, 238, 212))
    for x0, colour in ((0, (18, 106, 62)), (92, (200, 38, 30))):
        ad.box(x0, 0, x0 + 8, 200, colour)
    ad.text(50, 15, "Pizza Padi", "lobster", (200, 38, 30), wide=62)
    ad.text(50, 24, "WOOD FIRED BETWEEN THE RICE FIELDS", "heavy", (18, 106, 62), wide=70)
    ad.stack(50, 31, [("ALL YOU", "slab", (34, 26, 22)), ("CAN EAT", "slab", (200, 38, 30))], 76, 2.4)
    ad.product("pizza", 50, 116, wide=98, shadow=(0, 4, 4, 0.4))
    ad.ribbon(50, 76, "SUNDAYS", "slab", (18, 106, 62), CREAM, 52, 13)
    ad.price(76, 157, 17, "99K", "PER PERSON", fill=(200, 38, 30), ink=WHITE, font="slab", points=26, deep=0.08, turn=-8, edge=CREAM)
    ad.text(34, 160, "Bring", "italic", (34, 26, 22), wide=26)
    ad.text(34, 172, "stretchy pants.", "italic", (34, 26, 22), wide=44)
    ad.text(50, 190, "12 pizzas  -  2 ovens  -  1 grumpy cat", "medium", (34, 26, 22), wide=72)
    return ad


@poster
def chicken():
    ad = sheet((255, 200, 0))
    ad.dots((255, 122, 0), 0, 200, 5, 0.08, 0.9)
    ad.burst(50, 112, 58, WHITE, 18, 0.32, 0.1, (20, 18, 18), 1.8)
    ad.product("fried_chicken", 50, 118, wide=84, shadow=(0, 4, 3, 0.3))
    ad.text(50, 15, "AYAM GILA", "bangers", (222, 24, 20), wide=74, edge=WHITE, thick=1.3, deep=(0.8, 1.6, (20, 18, 18)))
    ad.text(50, 44, "CRUNCH!", "bangers", (255, 226, 0), wide=96, turn=8, edges=[((20, 18, 18), 1.6), (WHITE, 1.4), ((20, 18, 18), 0.7)], deep=(1.0, 2.0, (20, 18, 18)))
    ad.price(19, 160, 15, "89K", "BUCKET", fill=(222, 24, 20), ink=WHITE, font="bangers", points=14, turn=10, edge=(20, 18, 18), deep=0.2)
    ad.box(36, 156, 96, 172, (20, 18, 18), 2)
    ad.text(66, 161, "HOW HOT? LEVEL 1 - 10", "bangers", (255, 226, 0), wide=52)
    for index in range(10):
        ad.ball(42 + index * 5.3, 167.6, 1.9, mixed((255, 220, 0), (222, 0, 0), index / 9))
    ad.address(184, "LEVEL 10? SIGN HERE FIRST.", (222, 24, 20), WHITE, "bangers", 16, text=8.5)
    return ad


@poster
def bakso():
    ad = sheet((10, 112, 66))
    ad.photo("leaves", 0, 0, 100, 200, tones=((4, 64, 40), (22, 140, 84)))
    ad.box(0, 0, 100, 30, (255, 214, 0))
    ad.text(50, 10.5, "BAKSO MAS JOKO", "archivo", (200, 20, 24), wide=86)
    ad.text(50, 22, "asli Wonogiri - sejak 1998", "medium", (10, 80, 46), wide=60)
    ad.stack(50, 40, [("HUJAN?", "lilita", (150, 214, 240)), ("BAKSO.", "lilita", (255, 222, 40))], 84, 3, deep=(0.8, 1.6, (4, 50, 32)))
    for _ in range(46):
        x, y = ad.dice.uniform(0, 100), ad.dice.uniform(34, 98)
        ad.line([(x, y), (x - 1.0, y + 5)], (170, 220, 236), 0.35)
    ad.product("bakso", 50, 130, wide=92, shadow=(0, 4, 4, 0.4))
    ad.price(80, 164, 14, "15K", "PER BOWL", fill=(200, 20, 24), ink=WHITE, font="lilita", points=20, turn=-8, edge=WHITE)
    ad.text(34, 166, "Sunny?", "lilita", WHITE, wide=34)
    ad.text(35, 176, "Also bakso.", "lilita", (255, 222, 40), wide=48)
    ad.address(187, "PANGKALAN DEPAN BALAI BANJAR", (255, 214, 0), (10, 80, 46), high=13, text=4.7)
    return ad


@poster
def latte():
    ad = sheet((24, 52, 44))
    ad.box(5, 5, 95, 195, None, 0, (206, 176, 124), 0.4)
    ad.text(50, 18, "slow pour", "italic", (244, 232, 208), wide=48)
    ad.line([(38, 27), (62, 27)], (206, 176, 124), 0.4)
    ad.stack(50, 34, [("BUY ONE", "didone", (244, 232, 208)), ("GET ONE", "didone", (232, 178, 96))], 76, 3)
    ad.text(50, 79, "before 9 in the morning", "italic", (244, 232, 208), wide=62)
    ad.product("latte", 50, 122, wide=92, shadow=(0, 4, 4, 0.45))
    ad.text(50, 160, "Early birds get the worm.", "medium", (244, 232, 208), wide=56)
    ad.text(50, 167, "You get two coffees.", "medium", (244, 232, 208), wide=46)
    ad.pill(50, 180, "MON - FRI   6.30 - 9.00", "heavy", (232, 178, 96), (24, 52, 44), 5, 5)
    return ad


@poster
def juices():
    ad = sheet()
    for index, colour in enumerate(((236, 52, 62), (255, 148, 22), (124, 190, 44))):
        ad.shape([(index * 33.4 - 10, 200), (index * 33.4 + 10, 0), (index * 33.4 + 44, 0), (index * 33.4 + 24, 200)], colour)
    ad.shape([(0, 0), (12, 0), (0, 120)], (236, 52, 62))
    ad.shape([(100, 200), (88, 200), (100, 80)], (124, 190, 44))
    ad.text(50, 14, "JUS SEGAR", "lilita", WHITE, wide=60, shadow=(0.4, 0.8, 1, 0.3))
    ad.stack(50, 24, [("VITAMIN", "black", WHITE), ("C ME", "black", (255, 246, 120)), ("NOW", "black", WHITE)], 72, 2.6, shadow=(0.5, 1, 1.4, 0.3))
    ad.product("juices", 50, 134, wide=96, shadow=(0, 4, 4, 0.35))
    ad.price(80, 100, 13.5, "20K", fill=(255, 246, 120), ink=(200, 30, 50), font="lilita", points=16, turn=-10, edge=WHITE)
    ad.pill(50, 174, "PICK 3 FRUITS - WE DO THE REST", "heavy", WHITE, (40, 90, 20), 5, 4)
    ad.text(50, 188, "no sugar  -  no ice cubes the size of Java", "medium", WHITE, wide=78)
    return ad


@poster
def spa():
    ad = sheet((232, 220, 202))
    ad.glow(50, 110, 80, (250, 244, 232), 1.0)
    ad.leaves([(104, -4, 130), (-4, 206, -60)], (176, 184, 150), 52, 0.7)
    ad.text(50, 17, "TIRTA SARI", "didone", (74, 66, 50), wide=54, space=0.8)
    ad.text(50, 25, "SPA & HEALING", "medium", (120, 108, 84), wide=36, space=0.6)
    ad.text(50, 52, "Breathe", "vibes", (74, 66, 50), wide=66)
    ad.text(58, 71, "out.", "vibes", (74, 66, 50), wide=30)
    ad.product("spa", 50, 118, wide=104, shadow=(0, 3, 4, 0.2))
    ad.text(50, 156, "90 MINUTES BALINESE MASSAGE", "medium", (74, 66, 50), wide=68, space=0.2)
    ad.text(50, 169, "250K", "didone", (164, 104, 54), high=15)
    ad.text(50, 180, "flower bath, ginger tea and silence included", "italic", (120, 108, 84), wide=70)
    ad.text(50, 192, "09.00 - 22.00   WALK IN OR WHATSAPP", "medium", (74, 66, 50), wide=62)
    return ad


@poster
def surf():
    ad = sheet()
    ad.photo("shore", bright=1.08, colour=1.25, contrast=1.05)
    ad.shade(90, 0, (0, 70, 110), 0.0, 0.75)
    ad.shade(130, 200, (0, 50, 80), 0.0, 0.85)
    ad.text(50, 12, "OMBAK BARU SURF SCHOOL", "stencil", WHITE, wide=78, space=0.3)
    ad.stack(50, 20, [("STAND UP", "brush", (255, 226, 60)), ("ON DAY ONE", "brush", WHITE)], 88, 2, turn=4, deep=(0.6, 1.2, (0, 50, 84)))
    ad.product("surfboards", 50, 116, tall=94, shadow=(2, 3, 4, 0.4), ground=False)
    ad.box(0, 160, 100, 178, (255, 226, 60))
    ad.text(50, 169, "OR YOUR MONEY BACK", "anton", (0, 60, 96), wide=84)
    ad.text(50, 186, "2 h lesson + board + photos you'll post = 350K", "heavy", WHITE, wide=88)
    ad.text(50, 194, "6 AM / 9 AM / 4 PM   -   ask for Made, he's the tall one", "medium", WHITE, wide=84)
    return ad


@poster
def gym():
    ad = sheet((16, 16, 18))
    for index in range(-4, 14):
        ad.shape([(index * 16, 0), (index * 16 + 5, 0), (index * 16 - 55, 200), (index * 16 - 60, 200)], (24, 24, 27))
    ad.glow(70, 120, 70, (190, 12, 12), 0.8)
    ad.text(50, 12, "BANTENG GYM", "ops", (232, 28, 24), wide=70)
    ad.stack(50, 22, [("SWEAT", "anton", WHITE), ("NOW", "anton", (232, 28, 24)), ("BEACH", "anton", WHITE), ("LATER", "anton", WHITE)], 60, 2.2, slant=0.12)
    ad.product("gym", 52, 142, wide=100, shadow=(0, 4, 5, 0.7), contrast=1.1)
    ad.shape([(0, 168), (100, 160), (100, 182), (0, 190)], (232, 28, 24))
    ad.text(50, 175, "FIRST WEEK FREE", "ops", WHITE, wide=82, turn=4.4)
    ad.text(50, 194, "06.00 - 23.00   AC, NO MIRROR SELFIE TAX", "heavy", (200, 200, 204), wide=74)
    ad.grain(7)
    return ad


@poster
def summer():
    ad = sheet((0, 178, 206))
    ad.wavy(150, 3, 2, (255, 220, 130))
    ad.wavy(146, 3, 2, WHITE, shift=0.2)
    ad.wavy(150, 3, 2, (252, 214, 130), shift=0.25)
    ad.ball(82, 20, 34, (255, 226, 70))
    ad.rays(82, 20, 20, (255, 240, 150), 0.35, fade=110)
    ad.text(32, 14, "KACA SURYA", "righteous", (0, 84, 118), wide=50)
    ad.text(28, 21.5, "sunnies - hats - swim", "medium", (0, 84, 118), wide=42)
    ad.text(50, 46, "SUMMER", "titan", WHITE, wide=88, deep=(0.8, 1.6, (0, 96, 130)))
    ad.product("sale", 50, 76, wide=92, shadow=(1, 3, 3, 0.35), ground=False)
    ad.text(50, 100, "UP TO 70% OFF", "anton", (255, 236, 90), wide=74, deep=(0.5, 1.0, (0, 96, 130)))
    ad.product("summer", 50, 138, wide=98, shadow=(0, 3, 3, 0.25))
    ad.pill(50, 176, "IT'S ALWAYS SUMMER HERE. THE SALE ISN'T.", "heavy", (0, 120, 150), WHITE, 4.4, 3)
    ad.text(50, 190, "ends Sunday - or when the hats are gone", "medium", (120, 80, 20), wide=70)
    return ad


@poster
def sim():
    ad = sheet((70, 20, 160))
    ad.fade((112, 30, 214), (12, 120, 236))
    for r in (70, 56, 42, 28):
        ad.ball(50, 128, r, None, lighter((90, 70, 220), 0.25), 0.7)
    ad.text(50, 12, "nusa sim", "black", WHITE, wide=42)
    ad.stack(50, 24, [("NO SIGNAL?", "black", WHITE), ("NO WAY.", "black", (120, 255, 190))], 86, 3)
    ad.product("phone", 50, 124, tall=86, shadow=(2, 5, 5, 0.45), ground=False)
    ad.price(82, 88, 14, "50 GB", "30 DAYS", fill=(120, 255, 190), ink=(50, 14, 130), font="black", points=30, deep=0.05, turn=-8)
    ad.text(30, 180, "99K", "black", WHITE, wide=42)
    ad.text(73, 176, "tourist eSIM", "heavy", WHITE, wide=38)
    ad.text(73, 183, "ready in 2 minutes", "medium", WHITE, wide=38)
    ad.text(50, 194, "scan me, then scan the beach", "medium", (190, 220, 255), wide=54)
    return ad


@poster
def plants():
    ad = sheet((236, 240, 222))
    ad.box(0, 0, 100, 84, (30, 84, 54))
    ad.leaves([(-4, 4, 40), (104, 2, 140)], (44, 112, 70), 42)
    ad.text(50, 13, "Kebun Kota", "shrikhand", (244, 214, 110), wide=52)
    ad.stack(50, 23, [("ADOPT", "abril", WHITE), ("A PLANT", "abril", WHITE)], 70, 3)
    ad.product("plants", 50, 118, wide=98, shadow=(0, 3, 3, 0.25))
    ad.text(50, 162, "They don't bark.", "hand", (30, 84, 54), wide=56)
    ad.text(50, 172, "They don't bite. They forgive.", "hand", (30, 84, 54), wide=74)
    ad.pill(50, 185, "FROM 35K, POT INCLUDED", "heavy", (214, 92, 46), WHITE, 5.4, 4)
    return ad


@poster
def villa():
    ad = sheet(WHITE)
    ad.photo("rice", 0, 34, 100, 138, bright=1.05, colour=1.15)
    ad.text(50, 13, "SAWAH ESTATE", "didone", (30, 30, 32), wide=58, space=0.8)
    ad.text(50, 22, "VILLAS WITH A POOL, 900 M FROM THE SEA", "medium", (120, 116, 108), wide=64)
    ad.line([(44, 29), (56, 29)], (190, 150, 86), 0.5)
    ad.text(50, 122, "Wake up here.", "vibes", WHITE, wide=78, shadow=(0.3, 0.8, 2.2, 0.7))
    ad.text(50, 148, "FROM", "medium", (120, 116, 108), high=3.6, space=0.8)
    ad.text(50, 160, "$ 89,000", "didone", (30, 30, 32), wide=62)
    ad.text(50, 172, "12 of 40 left - ready in June", "italic", (170, 126, 60), wide=52)
    ad.box(0, 181, 100, 200, (30, 30, 32))
    ad.code(13, 190.5, 13)
    ad.text(60, 187, "SHOW VILLA OPEN EVERY DAY", "heavy", WHITE, wide=62)
    ad.text(60, 194, "turn right, follow the frangipani", "medium", (210, 190, 150), wide=56)
    return ad


@poster
def fullmoon():
    ad = sheet((14, 6, 34), 6)
    ad.glow(50, 74, 100, (150, 20, 190), 0.8)
    ad.glow(12, 180, 80, (0, 110, 220), 0.7)
    ad.rays(50, 58, 26, (255, 120, 220), 0.24, fade=150)
    for _ in range(120):
        ad.ball(ad.dice.uniform(0, 100), ad.dice.uniform(0, 200), ad.dice.uniform(0.1, 0.4), (255, 220, 255))
    ad.product("disco", 50, 44, wide=72, shadow=(0, 0, 8, 0.0), ground=False, glow=((255, 60, 190), 6), contrast=1.15)
    ad.neon(50, 100, "FULL MOON", "righteous", (255, 40, 170), wide=88, thick=1.1, inside=0.4)
    ad.neon(50, 122, "PARTY", "righteous", (40, 200, 255), wide=66, thick=1.2, inside=0.4)
    ad.text(50, 142, "SAT 18 JAN", "anton", WHITE, wide=60)
    ad.text(50, 156, "KOMODO CLUB  -  3 floors  -  1 moon", "heavy", (255, 190, 240), wide=78)
    ad.pill(50, 170, "FREE BEFORE 10 PM", "heavy", (255, 40, 170), WHITE, 6, 5)
    ad.text(50, 184, "DJ GECKO / SAWAH SOUNDSYSTEM / LADY LOVINA", "heavy", (190, 220, 255), wide=84)
    ad.text(50, 194, "please howl responsibly", "medium", (160, 140, 200), wide=42)
    return ad


@poster
def sushi():
    ad = sheet((250, 248, 242))
    ad.ball(50, 62, 41, (214, 20, 34))
    ad.text(50, 52, "ROLL", "black", WHITE, wide=58)
    ad.text(50, 74, "WITH US", "black", WHITE, wide=58)
    ad.text(50, 12, "SUSHI SUKA", "archivo", (26, 26, 28), wide=44)
    for index, sign in enumerate("ichi ni san".split()):
        ad.text(91, 118 + index * 6, sign, "medium", (170, 164, 156), high=3.4)
    ad.product("sushi", 50, 124, wide=100, shadow=(0, 4, 4, 0.3))
    ad.text(50, 157, "2 FOR 1", "black", (26, 26, 28), wide=72)
    ad.text(50, 172, "all rolls, every Wednesday", "medium", (26, 26, 28), wide=66)
    ad.box(0, 182, 100, 200, (26, 26, 28))
    ad.text(50, 191, "FISH FROM THIS MORNING, 5 AM", "heavy", WHITE, wide=72)
    return ad


@poster
def pancakes():
    ad = sheet((255, 216, 92))
    for row in range(20):
        for column in range(10):
            if (row + column) % 2:
                ad.box(column * 10, 150 + row * 10, column * 10 + 10, 160 + row * 10, (255, 250, 236))
    ad.box(0, 146, 100, 151, (40, 74, 160))
    ad.text(50, 14, "TUMPUK PANCAKES", "righteous", (40, 74, 160), wide=74)
    ad.stack(50, 24, [("BREAKFAST", "lilita", (40, 74, 160)), ("UNTIL 5 PM", "lilita", (222, 56, 40))], 86, 3, edge=WHITE, thick=1.2, deep=(0.5, 1.4, (190, 130, 20)))
    ad.text(50, 72, "We don't judge.", "pacifico", (40, 74, 160), wide=58, turn=4)
    ad.product("pancakes", 50, 120, wide=94, shadow=(0, 4, 4, 0.3))
    ad.price(20, 170, 15, "49K", "6 HIGH", fill=(222, 56, 40), ink=WHITE, font="lilita", points=18, turn=8, edge=WHITE)
    ad.box(37, 160, 97, 182, (40, 74, 160), 2.5)
    ad.text(67, 167.5, "EAT 12, YOUR", "lilita", WHITE, wide=50)
    ad.text(67, 176, "PHOTO'S ON THE WALL", "lilita", (255, 216, 92), wide=50)
    ad.address(188, "UPSTAIRS, ABOVE THE LAUNDRY", (222, 56, 40), WHITE, high=12, text=4.6)
    return ad


@poster
def happy_hour():
    ad = sheet((8, 44, 58))
    ad.photo("street", 0, 0, 100, 200, tones=((4, 22, 34), (16, 90, 110)), blur=0.6)
    ad.glow(50, 50, 90, (0, 120, 140), 0.5)
    ad.neon(50, 24, "HAPPY", "lilita", (255, 170, 30), wide=80, thick=1.3)
    ad.neon(50, 49, "HOUR", "lilita", (255, 170, 30), wide=70, thick=1.3)
    ad.neon(50, 70, "4 - 7 pm", "pacifico", (0, 230, 220), wide=50, thick=0.8, inside=0.6)
    ad.product("beer", 50, 114, wide=80, shadow=(0, 4, 5, 0.6))
    ad.box(6, 146, 94, 181, (6, 26, 36), 2, (255, 170, 30), 0.5)
    for index, (what, price) in enumerate((("COLD BEER", "25K"), ("COCKTAILS", "60K"), ("BUCKET OF FIVE", "99K"))):
        ad.text(11, 153 + index * 10.5, what, "bebas", WHITE, high=8.5, anchor="l")
        ad.text(89, 153 + index * 10.5, price, "bebas", (255, 200, 70), high=8.5, anchor="r")
    ad.text(50, 191, "SUNDAYS IT NEVER ENDS  -  GANG BINTANG 7", "heavy", (0, 230, 220), wide=82)
    return ad


@poster
def matcha():
    ad = sheet((222, 232, 200))
    ad.ball(50, 122, 47, (142, 176, 84))
    ad.text(50, 14, "teduh", "black", (44, 74, 32), wide=38)
    ad.text(50, 23, "matcha bar", "medium", (44, 74, 32), wide=26)
    ad.stack(50, 32, [("Whisked,", "didone", (44, 74, 32)), ("not stirred.", "italic", (44, 74, 32))], 78, 4)
    ad.product("matcha", 50, 122, tall=108, shadow=(0, 3, 4, 0.25))
    ad.text(16, 170, "38K", "black", (44, 74, 32), high=9)
    ad.text(82, 168, "oat milk?", "hand", (44, 74, 32), high=6)
    ad.text(82, 174, "of course", "hand", (44, 74, 32), high=6)
    ad.box(0, 182, 100, 200, (44, 74, 32))
    ad.text(50, 191, "calm, for people with 47 open tabs", "medium", (222, 232, 200), wide=76)
    return ad


@poster
def boba():
    ad = sheet((196, 164, 240))
    for _ in range(38):
        ad.ball(ad.dice.uniform(0, 100), ad.dice.uniform(0, 200), ad.dice.uniform(1.5, 5), ad.dice.choice([(210, 184, 248), (182, 146, 232)]))
    ad.text(50, 14, "BOBA BERDUA", "titan", (92, 40, 150), wide=68)
    ad.stack(50, 24, [("SIP SIP", "titan", WHITE), ("HOORAY!", "titan", (255, 232, 90))], 86, 2.6, edge=(92, 40, 150), thick=1.2, deep=(0.6, 1.6, (92, 40, 150)))
    ad.ball(50, 128, 42, (255, 214, 232))
    ad.product("boba", 38, 126, tall=112, turn=7, shadow=(1, 3, 3, 0.3), ground=False)
    ad.product("boba", 68, 134, tall=94, turn=-10, shadow=(1, 3, 3, 0.3), ground=False, colour=1.3)
    ad.price(82, 88, 14, "50%", "2ND CUP", fill=(255, 232, 90), ink=(92, 40, 150), font="titan", points=18, turn=-10, edge=WHITE)
    ad.box(0, 181, 100, 200, (92, 40, 150))
    ad.text(50, 187.5, "BRING A BESTIE. PAY HALF FOR ONE.", "heavy", WHITE, wide=80)
    ad.text(50, 195, "brown sugar / taro / mango / klepon", "medium", (255, 214, 232), wide=66)
    return ad


@poster
def popsicles():
    ad = sheet((255, 92, 88))
    ad.fade((255, 196, 60), (255, 70, 110))
    ad.rays(50, 128, 16, (255, 255, 255), 0.14)
    ad.text(50, 15, "ES LILIN & CO", "lilita", WHITE, wide=56)
    ad.stack(50, 26, [("LICK THE", "shrikhand", WHITE), ("HEAT", "shrikhand", (255, 246, 130))], 82, 3, deep=(0.7, 1.4, (178, 24, 70)), turn=4)
    ad.product("popsicles", 50, 130, wide=92, shadow=(1.5, 4, 4, 0.35), ground=False)
    ad.price(82, 92, 13, "12K", fill=(0, 176, 190), ink=WHITE, font="lilita", points=16, turn=-10, edge=WHITE)
    ad.text(50, 178, "strawberry - mandarin - kiwi", "pacifico", WHITE, wide=72)
    ad.text(50, 191, "34 C TODAY.  -18 C IN HERE.", "heavy", (255, 246, 130), wide=66)
    return ad


@poster
def skincare():
    ad = sheet((250, 214, 192))
    ad.fade((255, 236, 220), (244, 176, 146))
    ad.ball(50, 116, 45, (255, 226, 196))
    ad.text(50, 14, "LULUR LAB", "wide", (108, 46, 32), wide=56)
    ad.text(50, 34, "Glow like", "italic", (108, 46, 32), wide=70)
    ad.text(50, 57, "6 pm.", "didone", (206, 84, 44), wide=60)
    ad.product("skincare", 50, 118, wide=90, shadow=(0, 4, 4, 0.2))
    ad.text(50, 164, "Coconut, turmeric, sea salt.", "medium", (108, 46, 32), wide=62)
    ad.text(50, 171, "Nothing you can't pronounce.", "medium", (108, 46, 32), wide=62)
    ad.pill(50, 185, "FREE TESTER WITH THIS PHOTO", "heavy", (108, 46, 32), (255, 236, 220), 4.8, 4)
    return ad


def seated(ad, x, y, s, fill):
    """Someone who sits with crossed legs and lifted hands, as a shadow."""
    ad.ball(x, y - 0.80 * s, 0.115 * s, fill)
    ad.ball(x, y - 0.95 * s, 0.055 * s, fill)
    ad.shape([(x - 0.045 * s, y - 0.72 * s), (x + 0.045 * s, y - 0.72 * s), (x + 0.20 * s, y - 0.58 * s), (x + 0.12 * s, y - 0.10 * s), (x - 0.12 * s, y - 0.10 * s), (x - 0.20 * s, y - 0.58 * s)], fill)
    for side in (-1, 1):
        ad.line([(x + side * 0.17 * s, y - 0.55 * s), (x + side * 0.33 * s, y - 0.33 * s), (x + side * 0.42 * s, y - 0.10 * s)], fill, 0.075 * s)
        ad.ball(x + side * 0.17 * s, y - 0.55 * s, 0.05 * s, fill)
        ad.ball(x + side * 0.43 * s, y - 0.09 * s, 0.045 * s, fill)
    ad.shape([(x - 0.13 * s, y - 0.16 * s), (x + 0.13 * s, y - 0.16 * s), (x + 0.50 * s, y - 0.06 * s), (x + 0.52 * s, y + 0.02 * s), (x + 0.30 * s, y + 0.06 * s), (x - 0.30 * s, y + 0.06 * s), (x - 0.52 * s, y + 0.02 * s), (x - 0.50 * s, y - 0.06 * s)], fill)


@poster
def yoga():
    ad = sheet()
    ad.fade((250, 176, 140), (255, 226, 176), 0, 130)
    ad.ball(50, 104, 37, (255, 236, 196))
    ad.ball(50, 104, 31, (255, 150, 84))
    for y, high, waves, shift, colour in ((112, 7, 1.3, 0.1, (232, 128, 118)), (122, 5, 1.7, 0.55, (186, 86, 110)), (131, 4, 1.1, 0.3, (118, 50, 96)), (139, 2, 1.6, 0.8, (58, 22, 76))):
        ad.wavy(y, high, waves, colour, shift=shift)
    seated(ad, 50, 134, 56, (58, 22, 76))
    ad.text(50, 14, "SHALA SURYA", "wide", (58, 22, 76), wide=56)
    ad.stack(50, 24, [("SUNRISE", "abril", (58, 22, 76)), ("YOGA", "abril", (58, 22, 76))], 74, 3)
    ad.text(50, 157, "by donation", "vibes", (255, 214, 150), wide=66)
    ad.text(50, 175, "DAILY 6.30 - MATS HERE, SNOOZE AT HOME", "heavy", WHITE, wide=82)
    ad.text(50, 187, "beginners in front, show-offs at the back", "medium", (255, 214, 150), wide=74)
    return ad


@poster
def tattoo():
    ad = sheet((244, 240, 230))
    ink = (22, 20, 22)
    for ring, (r, count, size) in enumerate(((44, 24, 5.0), (35, 18, 5.6), (26, 14, 5.4), (17, 10, 4.6), (9, 8, 3.2))):
        for index in range(count):
            a = math.tau * index / count + ring * 0.13
            x, y = 50 + r * math.cos(a), 104 + r * math.sin(a)
            c, s = math.cos(a), math.sin(a)
            petal = [(x + (u * c - v * s) * size, y + (u * s + v * c) * size) for u, v in ((-1.0, 0), (-0.3, 0.55), (0.35, 0.5), (1.05, 0), (0.35, -0.5), (-0.3, -0.55))]
            ad.shape(petal, ink)
            ad.shape([(px + (x - px) * 0.32, py + (y - py) * 0.32) for px, py in petal], (244, 240, 230))
            ad.ball(x, y, size * 0.17, ink)
        ad.ball(50, 104, r - size * 1.02, None, ink, 0.45)
    ad.ball(50, 104, 5.5, ink)
    ad.star(50, 104, 4.4, (244, 240, 230), 8)
    ad.text(50, 22, "Tinta & Tulang", "rye", ink, wide=84)
    ad.text(50, 36, "TATTOO  -  PIERCING  -  BAD DECISIONS FIXED", "heavy", ink, wide=80)
    ad.box(0, 156, 100, 200, ink)
    ad.text(50, 166, "WALK-INS WELCOME", "rye", (244, 240, 230), wide=80)
    ad.text(50, 178, "FLASH SATURDAY FROM 500K", "heavy", (226, 60, 50), wide=70)
    ad.text(50, 190, "Mum will love it. Eventually.", "medium", (200, 196, 188), wide=56)
    return ad


@poster
def market():
    ad = sheet((250, 240, 214))
    ad.photo("leaves", 0, 128, 100, 200, tones=((14, 80, 60), (50, 150, 100)))
    for y, sag in ((8, 9), (22, 8)):
        ad.bunting(y, sag, [(226, 56, 48), (250, 184, 30), (24, 140, 150), (240, 120, 150)], 9, 10)
    ad.stack(50, 44, [("PASAR", "bungee", (24, 120, 130)), ("MINGGU", "bungee", (226, 56, 48))], 82, 3, deep=(0.6, 1.4, (120, 60, 30)))
    ad.text(50, 93, "the Sunday market", "pacifico", (60, 44, 34), wide=66)
    ad.product("fruit", 50, 126, wide=104, shadow=(0, 3, 4, 0.35))
    ad.text(50, 157, "8 AM - 2 PM", "bungee", (255, 214, 70), wide=66, deep=(0.4, 0.9, (8, 50, 40)))
    ad.text(50, 170, "80 STALLS - LIVE MUSIC - KIDS' CORNER", "heavy", WHITE, wide=82)
    ad.text(50, 178, "vintage, vinyl, veggies, very good vibes", "medium", WHITE, wide=74)
    ad.address(187, "FREE ENTRY", (250, 184, 30), (60, 34, 20), "bungee", 13, 1, 7)
    return ad


@poster
def office():
    ad = sheet((246, 246, 248))
    for x in range(0, 101, 10):
        ad.line([(x, 0), (x, 200)], (226, 228, 234), 0.18)
    for y in range(0, 201, 10):
        ad.line([(0, y), (100, y)], (226, 228, 234), 0.18)
    blue = (28, 58, 244)
    ad.text(8, 14, "lembur", "black", blue, high=13, anchor="l")
    ad.text(8, 24, "coworking & coffee", "medium", BLACK, high=5, anchor="l")
    ad.text(50, 60, "1 GBPS.", "black", blue, wide=86)
    ad.text(50, 82, "0 EXCUSES.", "black", BLACK, wide=86)
    ad.box(8, 98, 92, 146, blue, 3)
    for index in range(4):
        ad.pen().arc(ad.px(50 - 8 - 8 * index, 134 - 8 - 8 * index, 50 + 8 + 8 * index, 134 + 8 + 8 * index), 225, 315, fill=WHITE, width=int(3.2 * ad.unit))
    ad.ball(50, 134, 3.2, WHITE)
    ad.text(8, 160, "Day pass 120K", "heavy", BLACK, high=9, anchor="l")
    ad.text(8, 171, "Free coffee. Cold AC. A pool to", "medium", BLACK, high=4.6, anchor="l")
    ad.text(8, 178, "stare at while your build runs.", "medium", BLACK, high=4.6, anchor="l")
    ad.pill(28, 191, "OPEN 24 H", "heavy", BLACK, WHITE, 4.6, 4)
    ad.arrow(80, 191, 20, blue, 2.6)
    return ad


def smooth(points, steps=10):
    """A closed curve through all the points."""
    curve, count = [], len(points)
    for index in range(count):
        p0, p1, p2, p3 = (points[(index + it) % count] for it in (-1, 0, 1, 2))
        for step in range(steps):
            t = step / steps
            curve.append(tuple(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3) for a, b, c, d in zip(p0, p1, p2, p3)))
    return curve


def manta(ad, x, y, s, turn, fill, belly=None):
    a = math.radians(turn)

    def at(u, v):
        return x + s * (u * math.cos(a) - v * math.sin(a)), y + s * (u * math.sin(a) + v * math.cos(a))

    half = [(0.05, -0.30), (0.10, -0.42), (0.13, -0.50), (0.17, -0.44), (0.17, -0.30), (0.38, -0.24), (0.66, -0.13), (0.88, 0.04), (1.02, 0.26), (0.80, 0.14), (0.52, 0.10), (0.30, 0.18), (0.14, 0.32), (0.03, 0.40)]
    ad.shape([at(*it) for it in smooth(half + [(-u, v) for u, v in reversed(half)])], fill)
    ad.line([at(0, 0.36), at(0.02, 0.75), at(0.05, 1.15)], fill, 0.022 * s)
    if belly:
        for side in (-1, 1):
            ad.shape([at(side * u, v) for u, v in smooth([(0.16, -0.22), (0.42, -0.17), (0.72, -0.04), (0.44, -0.06), (0.20, -0.08)])], belly)
            for row in range(4):
                ad.line([at(side * 0.05, -0.12 + 0.05 * row), at(side * 0.13, -0.10 + 0.05 * row)], belly, 0.012 * s)


@poster
def snorkel():
    ad = sheet((0, 120, 180), 5)
    ad.fade((60, 214, 226), (2, 34, 88))
    ad.rays(66, -30, 26, (255, 255, 255), 0.22, fade=190)
    for _ in range(60):
        x, y, r = ad.dice.uniform(0, 100), ad.dice.uniform(20, 170), ad.dice.uniform(0.3, 1.7)
        ad.ball(x, y, r, None, (170, 236, 246), 0.25)
    manta(ad, 53, 118, 46, 20, (2, 58, 108))
    manta(ad, 50, 113, 46, 20, (12, 34, 62), (126, 186, 206))
    manta(ad, 22, 150, 13, -25, (8, 62, 110))
    manta(ad, 84, 154, 9, 30, (8, 72, 122))
    ad.text(50, 13, "NUSA KARANG BOAT TRIPS", "stencil", (2, 44, 96), wide=74, space=0.2)
    ad.stack(50, 21, [("SWIM WITH", "brush", WHITE), ("GIANTS", "brush", (255, 232, 80))], 86, 2, deep=(0.6, 1.2, (2, 60, 120)))
    ad.price(82, 82, 13, "350K", "LUNCH INCL.", fill=(255, 110, 70), ink=WHITE, points=22, turn=-8)
    ad.text(50, 172, "3 REEFS - 6 PEOPLE MAX - ALL GEAR", "heavy", WHITE, wide=80)
    ad.text(50, 181, "Mantas: free. Sea legs: sold separately.", "medium", (180, 232, 246), wide=76)
    ad.address(188, "BOATS LEAVE 08.00 AND 12.00", (255, 232, 80), (2, 34, 88), "anton", 12, text=6)
    return ad


@poster
def volcano():
    ad = sheet()
    ad.photo("volcano", bright=1.02, tones=((24, 14, 40), (255, 226, 180), (222, 96, 70)))
    ad.shade(110, 0, (24, 14, 40), 0.0, 0.75)
    ad.shade(120, 200, (24, 14, 40), 0.0, 0.95)
    ad.text(50, 13, "JEJAK TREKKING", "stencil", (255, 214, 130), wide=54, space=0.6)
    ad.stack(50, 24, [("WAKE UP", "bebas", WHITE), ("ABOVE", "bebas", WHITE), ("THE CLOUDS", "bebas", (255, 190, 90))], 82, 3)
    ad.box(8, 146, 92, 147, (255, 214, 130))
    for x, big, small in ((22, "02.00", "pick-up"), (50, "05.58", "sunrise"), (78, "10.00", "pancakes")):
        ad.text(x, 157, big, "bebas", WHITE, high=12)
        ad.text(x, 166, small, "medium", (255, 214, 130), high=4)
    ad.pill(50, 180, "450K - GUIDE, TORCH, BREAKFAST", "heavy", (255, 190, 90), (40, 16, 40), 5, 4)
    ad.text(50, 192, "You can sleep in some other lifetime.", "italic", WHITE, wide=66)
    return ad


@poster
def cakes():
    ad = sheet((112, 14, 46))
    for index in range(11):
        ad.box(index * 10, 0, index * 10 + 5, 200, (124, 22, 56))
    ad.ball(50, 116, 47, (250, 204, 210))
    ad.text(50, 14, "Kue Tante Linda", "lobster", (250, 204, 210), wide=70)
    ad.stack(50, 25, [("CAKE FIRST", "abril", WHITE), ("LIFE LATER", "abril", (255, 176, 186))], 84, 3.4)
    ad.product("cake", 50, 118, wide=96, shadow=(0, 4, 4, 0.35))
    ad.ribbon(50, 154, "ORDER TODAY, EAT TOMORROW", "heavy", (250, 204, 210), (112, 14, 46), 80, 11, 0, 7)
    ad.text(50, 171, "birthday - wedding - Tuesday", "italic", WHITE, wide=66)
    ad.pill(50, 187, "FROM 180K   WA 08-KUE-LINDA", "heavy", WHITE, (112, 14, 46), 4.6, 4)
    return ad


@poster
def laundry():
    ad = sheet((0, 174, 226), 8)
    ad.fade((60, 208, 246), (0, 116, 204))
    for _ in range(70):
        x, y, r = ad.dice.uniform(-4, 104), ad.dice.uniform(76, 176), ad.dice.uniform(2.0, 9)
        ad.ball(x, y, r, None, (214, 246, 255), 0.35)
        ad.ball(x - r * 0.38, y - r * 0.38, r * 0.16, WHITE)
    ad.text(50, 14, "BERSIH BANGET", "lilita", WHITE, wide=62)
    ad.stack(50, 25, [("WE WASH.", "black", WHITE), ("YOU SURF.", "black", (255, 240, 60))], 88, 3, deep=(0.6, 1.2, (0, 70, 140)))
    ad.ball(50, 118, 36, WHITE)
    ad.ball(50, 118, 33, (210, 214, 222))
    ad.ball(50, 118, 28, (14, 60, 110))
    ad.ball(50, 118, 26.5, (24, 110, 176))
    for index, colour in enumerate(((240, 90, 90), (255, 214, 60), WHITE, (90, 200, 160), (250, 150, 60), (180, 120, 220))):
        a = index * 1.05
        ad.ball(50 + 12 * math.cos(a), 120 + 12 * math.sin(a), 10.5, colour)
    ad.pen().pieslice(ad.px(50 - 26.5, 118 - 26.5, 50 + 26.5, 118 + 26.5), 20, 160, fill=(120, 206, 240))
    ad.pen().arc(ad.px(50 - 22, 118 - 22, 50 + 22, 118 + 22), 195, 250, fill=WHITE, width=int(2 * ad.unit))
    ad.price(80, 162, 15, "8K", "PER KILO", fill=(255, 240, 60), ink=(0, 90, 170), font="black", points=22, turn=-8, edge=WHITE)
    ad.text(34, 164, "In by 9, back by 5.", "heavy", WHITE, wide=54)
    ad.text(34, 172, "Folded better than Mum's.", "medium", WHITE, wide=54)
    ad.address(185, "FREE PICK-UP IN THIS STREET", (0, 70, 140), WHITE, high=15, text=5)
    return ad


@poster
def barber():
    ad = sheet((242, 228, 200))
    navy, red = (22, 38, 78), (190, 34, 36)
    ad.box(4, 4, 96, 196, None, 3, navy, 1.0)
    ad.box(6.4, 6.4, 93.6, 193.6, None, 2, red, 0.4)
    ad.text(50, 24, "POTONG & PINT", "rye", navy, wide=78, )
    ad.text(50, 36, "GENTLEMEN'S BARBER, EST. LAST YEAR", "heavy", red, wide=70)
    ad.product("barber", 27, 104, tall=112, shadow=(1, 2, 3, 0.35), ground=False)
    ad.stack(66, 52, [("FRESH", "slab", navy), ("CUT", "slab", red), ("COLD", "slab", navy), ("BEER", "slab", red)], 44, 3.4)
    ad.box(12, 164, 88, 183, navy, 1.5)
    ad.text(50, 173.5, "BOTH FOR 90K", "slab", (250, 214, 120), wide=68)
    ad.text(50, 189, "No appointment. No small talk (on request).", "medium", navy, wide=74)
    return ad


@poster
def live():
    ad = sheet((250, 90, 40), 3)
    ad.fade((255, 176, 40), (214, 24, 80))
    ad.photo("street", 0, 0, 100, 200, tones=((120, 10, 60), (255, 150, 50)), contrast=1.4)
    ad.dots((90, 4, 60), 120, 200, 4.5, 0.1, 0.95)
    ad.text(50, 14, "RUMAH MUSIK", "bungee", (255, 236, 170), wide=70)
    ad.product("microphone", 58, 118, tall=76, shadow=(2, 3, 3, 0.45), ground=False)
    ad.stack(50, 23, [("LIVE", "anton", WHITE, {"wide": 72}), ("TONIGHT", "anton", (255, 236, 90))], 86, 3, slant=0.1, deep=(0.8, 1.4, (90, 4, 60)))
    for y, words, most in ((160, "THE PADDY FIELDS", 88), (171, "SUNSET CABLES", 74), (180, "NYOMAN & THE GECKOS", 74)):
        ad.text(50, y, words, "anton", WHITE, wide=most * 0.88, shadow=(0.4, 0.8, 1, 0.5))
    ad.text(50, 192, "DOORS 8 PM - FIRST SONG 9 PM - LAST SONG WHEN PAK RT CALLS", "heavy", (255, 236, 90), wide=90)
    ad.grain(8)
    return ad


@poster
def wine():
    ad = sheet((66, 8, 26))
    ad.glow(50, 110, 80, (150, 24, 50), 0.9)
    ad.box(6, 6, 94, 194, None, 0, (214, 170, 100), 0.4)
    ad.text(50, 20, "GUDANG ANGGUR", "didone", (236, 204, 150), wide=60, space=0.5)
    ad.text(50, 44, "It's wine", "vibes", CREAM, wide=70)
    ad.text(52, 64, "o'clock somewhere", "vibes", CREAM, wide=78)
    ad.product("wine", 50, 118, tall=84, shadow=(0, 3, 5, 0.6))
    ad.text(50, 172, "SOMEWHERE = HERE", "didone", (236, 204, 150), wide=64)
    ad.text(50, 184, "Cheese board + 2 glasses 149K", "medium", CREAM, wide=62)
    return ad


@poster
def noodles():
    ad = sheet((232, 28, 34))
    ad.rays(50, 118, 30, (246, 60, 50), 0.9)
    ad.text(50, 14, "MIE MERDEKA", "archivo", (255, 214, 40), wide=62)
    ad.ball(50, 128, 44, (255, 214, 40))
    ad.stack(50, 23, [("SLURP", "bangers", WHITE), ("LOUDLY.", "bangers", WHITE)], 78, 3, deep=(0.8, 1.6, (120, 4, 14)), slant=0.05)
    ad.product("noodles", 50, 129, wide=88, shadow=(0, 4, 4, 0.35))
    ad.price(84, 98, 13.5, "18K", "+EGG 4K", fill=WHITE, ink=(232, 28, 34), font="bangers", points=16, turn=-10)
    ad.text(50, 177, "Spicy. Fast. Open until 3 AM.", "heavy", WHITE, wide=74)
    ad.address(185, "BEHIND THE PETROL STATION", (255, 214, 40), (140, 6, 16), "archivo", 15, text=5)
    return ad


@poster
def brunch():
    ad = sheet((214, 230, 120))
    ad.wavy(118, 5, 1, (54, 96, 40))
    ad.text(50, 13, "Roti Hijau", "shrikhand", (54, 96, 40), wide=58)
    ad.stack(50, 24, [("TOAST", "black", (54, 96, 40)), ("OF THE", "black", (240, 110, 70), {"wide": 40}), ("TOWN", "black", (54, 96, 40))], 80, 2.6)
    ad.product("toast", 50, 122, wide=102, shadow=(0, 4, 4, 0.35))
    ad.text(50, 160, "two eggs - sourdough - real avocado prices", "medium", WHITE, wide=78)
    ad.text(50, 175, "55K", "black", (255, 232, 110), high=18)
    ad.text(50, 191, "BRUNCH ALL DAY, EVERY DAY, NO RUSH", "heavy", WHITE, wide=74)
    return ad


@poster
def bakery():
    ad = sheet((246, 236, 218))
    ad.box(0, 0, 100, 8, (156, 80, 34))
    for index in range(10):
        ad.pen().pieslice(ad.px(index * 10, 3, index * 10 + 10, 13), 0, 180, fill=(156, 80, 34) if index % 2 else WHITE)
        ad.box(index * 10, 0, index * 10 + 10, 8, (156, 80, 34) if index % 2 else WHITE)
    ad.text(50, 27, "Roti Pagi", "kaushan", (120, 58, 24), wide=62)
    ad.stack(50, 44, [("STILL", "abril", (56, 30, 16)), ("WARM.", "abril", (56, 30, 16))], 78, 3.4)
    ad.product("croissants", 50, 124, wide=96, shadow=(0, 4, 4, 0.3))
    ad.text(50, 163, "Croissants at 7.", "italic", (56, 30, 16), wide=52)
    ad.text(50, 174, "Gone by 10.", "italic", (190, 84, 30), wide=40)
    ad.text(50, 190, "18K   FRENCH BUTTER, BALINESE GRANDMA", "heavy", (120, 58, 24), wide=80)
    return ad


@poster
def pool():
    ad = sheet((20, 190, 220), 9)
    for _ in range(170):
        x, y, s = ad.dice.uniform(-5, 105), ad.dice.uniform(0, 200), ad.dice.uniform(4, 11)
        ad.pen().arc(ad.px(x - s, y - s * 0.5, x + s, y + s * 0.5), ad.dice.uniform(0, 360), ad.dice.uniform(360, 620), fill=(120, 232, 244), width=int(0.5 * ad.unit))
    ad.text(50, 14, "MALU-MALU POOL CLUB", "righteous", WHITE, wide=78)
    ad.stack(50, 23, [("JUMP", "titan", WHITE), ("IN!", "titan", (255, 236, 60), {"wide": 52})], 84, 2, deep=(0.8, 1.8, (230, 50, 80)))
    ad.product("pool", 50, 126, wide=92, shadow=(0, 4, 4, 0.3))
    ad.ribbon(50, 164, "POOL PARTY SATURDAY", "lilita", (230, 50, 80), WHITE, 76, 14, 3)
    ad.text(50, 180, "Free floaty with every bucket", "heavy", (0, 70, 110), wide=68)
    ad.text(50, 190, "100K entry = 100K drinks   -   11 AM till late", "medium", (0, 70, 110), wide=78)
    return ad


@poster
def studio():
    ad = sheet((222, 220, 216))
    ad.box(0, 0, 100, 100, (240, 74, 40))
    ad.text(50, 14, "STUDIO SILAU", "archivo", WHITE, wide=60)
    ad.text(50, 40, "Say", "italic", WHITE, wide=44)
    ad.text(50, 65, "sambal!", "italic", WHITE, wide=84)
    ad.product("camera", 50, 116, wide=94, shadow=(0, 4, 4, 0.35))
    ad.text(50, 160, "COUPLES - SURFERS - GRANDPARENTS - DOGS", "heavy", (30, 28, 28), wide=82)
    ad.text(50, 172, "2 HOURS, 40 PHOTOS, 750K", "archivo", (240, 74, 40), wide=80)
    ad.text(50, 188, "film developed here, same day", "medium", (30, 28, 28), wide=56)
    return ad


@poster
def opening():
    ad = sheet((14, 14, 16), 7)
    ad.glow(50, 70, 90, (120, 84, 20), 0.6)
    ad.confetti(170, [(255, 206, 90), (255, 240, 200), (214, 150, 40), (236, 60, 90)])
    ad.text(50, 16, "TOKO TERANG BULAN", "archivo", WHITE, wide=62)
    ad.text(50, 37, "Grand", "shrikhand", (255, 214, 110), wide=60)
    ad.text(50, 57, "Opening", "shrikhand", (255, 214, 110), wide=80)
    ad.product("fifty", 50, 98, wide=94, shadow=(1, 4, 5, 0.7), ground=False)
    ad.text(50, 126, "OFF EVERYTHING", "anton", WHITE, wide=78)
    ad.box(10, 140, 90, 162, (236, 60, 90), 2)
    ad.text(50, 147, "THIS SATURDAY, 10 AM", "heavy", WHITE, wide=62)
    ad.text(50, 155.5, "first 100 people get a free hat", "medium", WHITE, wide=62)
    ad.text(50, 176, "homeware, beachware, whatever-ware", "medium", (220, 214, 200), wide=70)
    ad.address(185, "RIGHT HERE. LITERALLY.", (255, 206, 90), (20, 16, 10), "archivo", 15, -1, 5.4)
    return ad


@poster
def kecak():
    ad = sheet((24, 10, 12), 5)
    ad.photo("sunset", 0, 0, 100, 130, tones=((60, 6, 10), (255, 190, 60), (226, 70, 20)), contrast=1.2)
    ad.shade(60, 130, (24, 8, 8), 0.0, 1.0)
    ad.glow(50, 122, 52, (255, 120, 10), 0.95)
    # A split gate, a fire, and the men around it.
    night = (24, 8, 8)
    for side in (-1, 1):
        places, y = [(0, 124), (0, 58), (2, 54), (3, 60)], 60
        for tier in range(7):
            wide, deep = 4.0 + tier * 3.1, 5.0 + tier * 1.1
            places += [(wide, y + 1.0), (wide + 2.6, y - 1.8), (wide + 1.6, y + 2.6), (wide - 0.6, y + 2.8), (wide - 0.6, y + deep + 1)]
            y += deep
        places += [(27, 124)]
        ad.shape([(50 + side * (u + 6), v) for u, v in places], night)
    for x, floors in ((9, 6), (91, 6)):
        for floor in range(floors):
            wide, y = 3.2 + 1.35 * floor, 76 + 6.4 * floor
            ad.shape([(x, y - 3.4), (x + wide, y + 2.0), (x + wide * 0.86, y + 2.9), (x - wide * 0.86, y + 2.9), (x - wide, y + 2.0)], night)
            ad.box(x - 1.3 - 0.35 * floor, y + 2, x + 1.3 + 0.35 * floor, y + 5, night)
    ad.shape([(0, 118), (100, 118), (100, 132), (0, 132)], night)
    ad.glow(50, 122, 40, (255, 120, 10), 0.95)
    for s, colour in ((1.0, (255, 90, 10)), (0.7, (255, 170, 30)), (0.4, (255, 240, 170))):
        ad.shape(smooth([(50 + s * u, 136 + s * v) for u, v in ((-8, 0), (-9, -9), (-5, -13), (-3, -24), (0, -16), (3, -31), (6, -15), (9, -12), (8, 0))]), colour)
    for count, y, r in ((9, 146, 4.4), (8, 155, 5.4)):
        for index in range(count):
            x = 100 * (index + 0.5) / count
            sway = 0.5 * math.sin(index * 2.1 + y)
            for side in (-1, 1):
                ad.line([(x + side * r * 0.62, y - r * 0.3), (x + side * r * 0.98 + sway, y - r * 1.3), (x + side * r * 0.74 + sway, y - r * 2.5)], night, 0.34 * r)
                for finger in range(4):
                    ad.line([(x + side * r * 0.74 + sway, y - r * 2.4), (x + side * r * (0.50 + 0.16 * finger) + sway, y - r * 3.05)], night, 0.10 * r)
            ad.ball(x, y - r * 1.22, r * 0.50, night)
            ad.shape(smooth([(x - r * 0.30, y - r * 0.8), (x + r * 0.30, y - r * 0.8), (x + r * 0.82, y - r * 0.3), (x + r * 0.70, y + r * 1.8), (x - r * 0.70, y + r * 1.8), (x - r * 0.82, y - r * 0.3)]), night)
    ad.box(0, 156, 100, 200, (24, 8, 8))
    ad.text(50, 17, "KECAK", "abril", (255, 232, 170), wide=84)
    ad.text(50, 42, "& FIRE DANCE", "abril", (255, 232, 170), wide=72)
    ad.text(50, 165, "80 VOICES. NO INSTRUMENTS.", "heavy", (255, 200, 110), wide=76)
    ad.text(50, 178, "EVERY SUNSET, 18.00", "abril", WHITE, wide=78)
    ad.text(50, 191, "150K at the temple gate  -  sit in the front if you dare", "medium", (230, 190, 160), wide=84)
    return ad


@poster
def cooking():
    ad = sheet((255, 246, 226))
    ad.box(0, 0, 100, 92, (196, 60, 34))
    for index in range(26):
        ad.ball(index * 4, 92, 2.6, (196, 60, 34))
    ad.text(50, 13, "DAPUR NENEK", "slab", (255, 214, 120), wide=62)
    ad.stack(50, 24, [("COOK LIKE", "slab", WHITE), ("A BALINESE", "slab", WHITE), ("GRANDMA", "slab", (255, 214, 120))], 80, 3)
    ad.photo("paddy", 12, 100, 88, 150, frame=(WHITE, 2.4, 9), turn=-3, bright=1.05, colour=1.15)
    ad.text(50, 150.5, "our garden. your lunch.", "hand", (60, 34, 24), wide=52, turn=-3)
    ad.product("nasi_campur", 74, 118, wide=54, shadow=(1, 3, 3, 0.45))
    ad.text(50, 170, "9 dishes, 4 hours, 1 very honest teacher", "medium", (60, 34, 24), wide=80)
    ad.pill(50, 183, "400K WITH MARKET TOUR", "slab", (196, 60, 34), WHITE, 5.4, 4)
    ad.text(50, 194.5, "daily 08.00 - bring an empty stomach", "medium", (60, 34, 24), wide=58)
    return ad


def finished():
    return [draw().done() for draw in MADE]


def one(index):
    return MADE[index]().done()
