"""Who spoke in the story until 28 December 2026, and how: for story.py. The voices of today stand in
eleven.json.

Every voice begins with a few sentences in Indonesian, made up by VoxCPM2 from a description. They
are the root. From them the same voice speaks some sentences in English, and takes the accent along:
an accent that is only described hardly comes out. The model reads these sentences in a spelling of
their own, as somebody from Indonesia says them. Everything else is spoken from these samples, in
plain spelling. They are kept in assets/voices/NAME, and a voice that is there is never made up again.
"""

from __future__ import annotations

from dataclasses import dataclass, field


@dataclass
class Sample:
    """A few sentences that a voice is known by in one mood."""

    text: str
    # What the voice is like for the root, and else how it speaks.
    how: str
    # The sample it is spoken from.
    of: str | None = None
    language: str = "en"
    # How closely the model follows what `how` says.
    closely: float = 2.0
    # How many times as high as its calm sample it should be at least and at most.
    height: tuple[float, float] = (0.8, 1.3)
    # The spelling the model reads, where it is another one.
    say: str | None = None


@dataclass
class Voice:
    # Between which pitches it speaks when it is calm, in hertz, how long its throat and mouth are, in
    # centimetres, and how many syllables a second it speaks.
    hertz: tuple[float, float]
    tract: tuple[float, float]
    tempo: tuple[float, float]
    # How rough (low numbers) or clear (high ones) it is, in decibels.
    clear: tuple[float, float]
    samples: dict[str, Sample] = field(default_factory=dict)


ACCENT = "speaking English with an Indonesian accent"

CAST = {
    "rafael": Voice(
        (95, 118), (15.6, 17.3), (4.2, 6.6), (5.5, 11.0),
        {
            "calm_id": Sample(
                "Ma, ini Rafa. Aku sudah makan, jangan khawatir. Di sini panas sekali, tapi orangnya baik-baik. "
                "Nanti kalau sudah gajian, aku kirim uang, ya.",
                "A quiet young man, warm low voice with a little rasp, tired and sincere, speaks softly, close to the microphone",
                language="id",
            ),
            "calm": Sample(
                "My name is Rafael. I come from Lombok. I don't talk much, boss, but I work hard, and I am good with numbers. "
                "One chance, ya? That is enough for me.",
                f"{ACCENT}, calm, quiet, natural",
                "calm_id",
                say="My name is Rafael. I come from Lombok. I don tok much, bos, but I work hard, en I em good wit numbers. "
                "One chance, ya? Dat is enough for me.",
            ),
            "upset": Sample(
                "What is this? You laugh at me? You said tomorrow! Every day, tomorrow! Look at me when I talk to you! "
                "I am not stupid! Give it back! Give me my money!",
                "angry, indignant, raising his voice, close to tears",
                "calm", closely=3.0, height=(1.25, 2.0),
            ),
            "shout": Sample(
                "Stop! Get away from her! Now! I said get away! Move! Everybody out! Run!",
                "furious, shouting at the top of his voice",
                "upset", closely=3.0, height=(1.5, 3.0),
            ),
            "hurt": Sample(
                "Ah... my side. It's okay. It's okay. Give me a minute, please. I can stand. I can still walk.",
                "in pain, groaning, short of breath, trembling voice",
                "calm", closely=2.4, height=(0.8, 1.5),
            ),
            "whisper": Sample(
                "Be quiet. Somebody is coming. Stay behind me, and don't look back. When I go, you go. Okay? Now.",
                "whispering, breathy, barely audible, very close to the microphone",
                "calm", closely=2.6, height=(0.6, 1.5),
            ),
            "whisper_id": Sample(
                "Ma, jangan menangis. Rafa baik-baik saja di sini. Cuma capek sedikit. Nanti aku telepon lagi, ya, Ma.",
                "almost whispering, breathy, tender, holding back tears",
                "calm_id", language="id", closely=2.6, height=(0.7, 1.4),
            ),
            "names": Sample(
                "Rafael Pello. Lombok. Nirwana. Canggala. Macanraja. Merak. RydeGo.",
                f"{ACCENT}, plain, clear, slow",
                "calm",
                say="Rafael Pello. Lombok. Nirwana. Changgala. Machan Raja. Merak. Ride Go.",
            ),
        },
    ),
    "bobby": Voice(
        (120, 175), (16.2, 20.5), (4.6, 8.0), (4.0, 14.0),
        {
            "calm_id": Sample(
                "Halo, halo, Bos! Apa kabar? Santai saja, sama saya semua beres. Kerja enak, gaji besar, besok langsung berangkat. "
                "Percaya sama Bobby, ya?",
                "An Indonesian man in his late forties, smooth-talking salesman, loud, jovial, smoky and slightly nasal voice, fast, always smiling",
                language="id",
            ),
            "calm": Sample(
                "Relax, my friend, relax! With me everything is easy. Good job, good money, nice hotel. You just sign here, "
                "and Bobby takes care of the rest. Okay?",
                f"{ACCENT}, a smooth salesman, warm, smiling, persuading, fast",
                "calm_id",
                say="Relax, my fren, relax! Wit me everyting is easy. Good job, good money, nice hotel. You jus sign here, "
                "en Bobby takes care of de rest. Oke?",
            ),
            "upset": Sample(
                "How many times do I have to tell you? I am a busy man! Don't call me, don't come here, don't waste my time! Get out!",
                "annoyed, full of contempt, the smile is gone",
                "calm", closely=2.6, height=(1.05, 1.8),
            ),
        },
    ),
    "operator": Voice(
        (195, 245), (13.8, 15.6), (4.5, 7.0), (9.0, 20.0),
        {
            "calm_id": Sample(
                "Terima kasih telah menghubungi layanan kami. Untuk informasi, tekan satu. Untuk bantuan, tekan dua. Mohon tunggu sebentar.",
                "A woman in her thirties, clear, bright, polite and neutral voice of a recorded telephone announcement, even pace",
                language="id",
            ),
        },
    ),
    "nyoman": Voice(
        (115, 185), (15.4, 17.6), (3.4, 5.6), (1.0, 9.0),
        {
            "calm_id": Sample(
                "Dulu jalan ini cuma jalan sapi. Sekarang motor semua. Saya duduk saja di sini, lihat orang lewat. Lumayan, gratis.",
                "An old Indonesian man, seventy years old, thin, dry, creaky and cracked voice, slow, friendly, with dry humour",
                language="id",
            ),
            "calm": Sample(
                "Forty years I sit at this road. First came the cows, then the tourists. The cows were better drivers. "
                "Sit down, my friend. No hurry.",
                f"{ACCENT}, an old man, dry humour, friendly, slow",
                "calm_id",
                say="Forty years I sit at dis road. First came de cows, den de tourists. De cows were better drivers. "
                "Sit down, my fren. No hurry.",
            ),
        },
    ),
    "udin": Voice(
        (135, 195), (14.8, 16.8), (5.5, 8.5), (5.0, 16.0),
        {
            "calm_id": Sample(
                "Wah, hari ini ramai banget, Mas! Dari pagi belum berhenti. Tapi seru, sih, ketemu orang dari mana-mana. "
                "Pegangan, ya, kita lewat jalan kecil!",
                "A thin young Indonesian man, high, bright, cheerful voice, talks fast and a lot, grinning, lively",
                language="id",
            ),
            "calm": Sample(
                "Today is crazy, brother! Since morning I drive, no stop. But I like it, you know? Every day new people, new stories. "
                "Okay, hold on, I know a small road!",
                f"{ACCENT}, cheerful, chatty, fast, grinning",
                "calm_id",
                say="Today is crazy, brader! Since morning I drive, no stop. But I like it, you know? Every day new people, new stories. "
                "Oke, hold on, I know a small road!",
            ),
        },
    ),
    "tini": Voice(
        (165, 215), (14.0, 16.0), (4.4, 6.8), (6.0, 16.0),
        {
            "calm_id": Sample(
                "Masuk, Nak, masuk. Duduk di depan saja, biar enak ngobrolnya. Sudah makan belum? Di belakang ada pisang, "
                "ambil saja, jangan malu.",
                "A motherly woman in her late fifties, low, round, warm alto voice, relaxed, talks close to you, smiling and kind",
                language="id",
            ),
            "calm": Sample(
                "Sit in front, Nak, it is nicer to talk. Did you eat already? There are bananas in the back. Take one, don't be shy. "
                "You are too thin.",
                f"{ACCENT}, warm, motherly, unhurried",
                "calm_id",
                say="Sit in front, Nak, it is nicer to tok. Did you eat already? Der are bananas in de back. Take one, don be shy. "
                "You are too tin.",
            ),
        },
    ),
    "togar": Voice(
        (65, 92), (16.8, 20.0), (3.2, 5.6), (2.0, 13.0),
        {
            "calm_id": Sample(
                "Tutup. Belum buka. Kalau tidak ada nama di daftar, tidak bisa masuk. Jangan berdiri di situ. Mobil mau lewat.",
                "A huge Indonesian man in his late thirties, extremely deep, heavy, slow bass voice, bored, hardly opens his mouth",
                language="id",
            ),
            "calm": Sample(
                "No name on the list, no entry. I don't make the rules. I only stand here. You want to talk to somebody, talk to the wall. "
                "Move back, please.",
                f"{ACCENT}, a huge doorman, very deep, slow, bored",
                "calm_id",
                say="No name on de list, no entry. I don make de rules. I only stand here. You want to tok to somebody, tok to de wall. "
                "Move back, please.",
            ),
        },
    ),
    "ratna": Voice(
        (135, 178), (14.2, 16.2), (3.4, 5.6), (5.0, 16.0),
        {
            "calm_id": Sample(
                "Saya tidak suka menunggu. Semua orang di kota ini tahu itu. Jadi tolong, jangan bohong. Katakan saja, pelan-pelan, "
                "di mana barang saya.",
                "An Indonesian woman in her forties, low, dark, smooth, breathy voice, slow and very controlled, quietly dangerous",
                language="id",
            ),
            "calm": Sample(
                "I don't raise my voice. I never have to. People in this city know what happens when I wait too long. "
                "So take your time, and then tell me the truth.",
                f"{ACCENT}, low, calm, slow, quietly dangerous",
                "calm_id",
                say="I don raise my voice. I never have to. People in dis city know what happens when I wait too long. "
                "So take your time, en den tell me de truth.",
            ),
        },
    ),
    "mama": Voice(
        (175, 245), (13.6, 15.8), (3.4, 6.0), (2.0, 13.0),
        {
            "calm_id": Sample(
                "Ibu di rumah saja, Nak. Tadi sore hujan, sekarang sudah reda. Ibu masak sayur, masih ada di dapur. "
                "Kapan kamu pulang? Ibu kangen.",
                "An old Indonesian mother, sixty-five years old, thin, soft, slightly shaky and frail voice, gentle, tender, sleepy",
                language="id",
            ),
        },
    ),
    "guard": Voice(
        (105, 160), (15.8, 18.2), (4.4, 7.5), (2.0, 13.0),
        {
            "calm_id": Sample(
                "Hei, jangan parkir di situ! Bos mau lewat sebentar lagi. Pindahkan motornya ke belakang, cepat. Siapa yang jaga pintu?",
                "An Indonesian man in his thirties, rough, hoarse, strong voice, impatient",
                language="id",
            ),
        },
    ),
    # Chapter 1. The ranges are guesses until the first samples are there.
    "gede": Voice(
        (95, 145), (16.0, 18.5), (3.4, 5.8), (2.0, 11.0),
        {
            "calm_id": Sample(
                "Kapal yang pagi sudah penuh, yang siang masih ada. Ombaknya tenang hari ini. Duduk dulu saja, jangan buru-buru. "
                "Laut nggak ke mana-mana.",
                "An Indonesian man in his early sixties, calm, warm, weathered voice of a smoker, slow, kind, with dry humour",
                language="id",
            ),
        },
    ),
    "komang": Voice(
        (160, 215), (14.0, 16.2), (4.6, 7.4), (1.0, 11.0),
        {
            "calm_id": Sample(
                "Piringnya taruh di situ. Kalau mau tambah, ambil sendiri, saya bukan pelayan. Cabainya jangan banyak-banyak, nanti nangis.",
                "An Indonesian woman in her early fifties, dry, slightly hoarse, strong alto voice, strict, short sentences, warm underneath",
                language="id",
            ),
        },
    ),
    "kadek": Voice(
        (115, 165), (15.0, 17.4), (4.6, 7.6), (4.0, 14.0),
        {
            "calm_id": Sample(
                "Santai saja, Bang, macetnya juga nggak ke mana-mana. Saya sudah tiga tahun narik di sini. Yang penting ngopi dulu, baru kerja.",
                "A lazy, cheerful Indonesian man in his twenties, relaxed, drawling voice, chewing gum, smiling",
                language="id",
            ),
        },
    ),
    "rusli": Voice(
        (130, 215), (16.4, 19.0), (3.8, 6.2), (1.0, 9.0),
        {
            "calm_id": Sample(
                "Ayo, ayo, jangan berdiri saja. Kapalnya nggak nunggu! Yang itu taruh di kiri, yang besar di bawah. Hati-hati, itu mahal.",
                "A broad, heavy Indonesian foreman in his mid-forties, big, rough, hoarse chest voice, loud, jovial, good-humoured, grinning",
                language="id",
            ),
            "calm": Sample(
                "Come on, come on, don't just stand there. The boat is not waiting for you! That one goes on the left, the big one at the bottom. "
                "Careful, that is expensive.",
                f"{ACCENT}, a foreman, loud, rough, jovial, grinning",
                "calm_id",
                say="Come on, come on, don jus stand der. De boat is not waiting for you! Dat one goes on de left, de big one at de bottom. "
                "Careful, dat is expensive.",
            ),
        },
    ),
    "darma": Voice(
        (115, 165), (15.4, 17.6), (3.6, 5.8), (4.0, 14.0),
        {
            "calm_id": Sample(
                "Silakan dilihat dulu, tidak usah terburu-buru. Semua barang di sini pernah disayang orang. Saya hanya menjaganya sebentar.",
                "A thin Indonesian man in his late fifties, soft, precise, polite, quiet tenor voice, slow, like a clerk",
                language="id",
            ),
        },
    ),
    "alvaro": Voice(
        (88, 128), (16.0, 19.0), (3.6, 6.2), (1.0, 11.0),
        {
            "calm_id": Sample(
                "Bukan urusan saya kamu pakai untuk apa. Saya cuma jual mangga. Lihat dulu, pilih satu, bayar tunai. Habis itu kita tidak pernah ketemu.",
                "A wiry Indonesian man in his mid-forties, a smuggler, low, dry, raspy smoker's voice, relaxed, sure of himself, half a smile",
                language="id",
            ),
            "calm": Sample(
                "What you do with it is not my business. I only sell mangoes. Have a look, pick one, pay cash. After that we never met. Understood?",
                f"{ACCENT}, a smuggler, low, dry, raspy, relaxed, sure of himself",
                "calm_id",
                say="What you do wit it is not my bisnis. I only sell mangoes. Have a look, pick one, pay cash. After dat we never met. Understood?",
            ),
            "upset": Sample(
                "Hey! Hey! What are you doing? Put that away! Not here, not now! You want everybody to hear us? Go! Go!",
                "alarmed, angry, loud, hurried, raising his voice",
                "calm", closely=2.8, height=(1.1, 2.2),
            ),
        },
    ),
    # Lex is British and Nadia Spanish: their voices begin in English.
    "lex": Voice(
        (88, 130), (16.4, 19.0), (3.6, 6.0), (1.0, 10.0),
        {
            "calm": Sample(
                "I used to have a driver, you know. And a man who carried my records. Lovely fellow. Now I've got a scooter with one brake, "
                "and honestly, I've never felt so alive.",
                "A British man in his late forties, worn-out, low, hoarse, ironic voice, unhurried, dry humour, charming",
            ),
            "upset": Sample(
                "Nobody panic! Nobody move! Where's the light? Who's standing on my cable?",
                "shouting, alarmed, half laughing",
                "calm", closely=2.6, height=(1.1, 2.4),
            ),
        },
    ),
    "nadia": Voice(
        (185, 265), (13.2, 15.4), (5.0, 8.5), (6.0, 18.0),
        {
            "calm": Sample(
                "Okay, so, I have been on this island for two years, and nobody told me about this place! Look at it! "
                "There is a hole in the roof! I love it!",
                "A young woman of twenty-seven, speaking English with a light Spanish accent, quick, bright, amused, lively",
            ),
        },
    ),
    "yosep": Voice(
        (170, 240), (13.8, 16.0), (3.6, 6.2), (2.0, 13.0),
        {
            "calm_id": Sample(
                "Halo? Halo, Nak? Suaranya kecil sekali. Di sini semua baik. Adikmu sudah masuk sekolah. Kami tunggu kabar dari kamu.",
                "An Indonesian mother in her early fifties from a small village, soft, worried, warm voice, a little hoarse",
                language="id",
            ),
        },
    ),
}

# How a line is played, where `feel` in the file of lines says more than a voice can know, or too little.
ACTED = {
    "gold_1": "a smooth salesman, warm, low, charming, slow, chuckling",
    "gold_2": "careful, worried",
    "gold_3": "persuading, amused, as if he told a secret",
    "gold_4": "ashamed, slow",
    "gold_5": "warm, sure of himself, sealing a deal",
    "wait_2": "to himself, impatient, tired",
    "wait_3": "reading a word slowly, then making up his mind",
    "rent_7": "kind, worried, slow, a warning",
    "bike_1": "cheerful, loud, excited, grinning",
    "bike_2": "chatty, curious",
    "bike_3": "loud, with an embarrassed smile",
    "bike_4": "amused, smiling, relaxed, low",
    "bike_8": "impressed, then low and serious, a warning",
    "bike_10": "serious, low, quiet",
    "bike_11": "cheerful, laughing, loud",
    "bike_12": "chatty, remembering, amused",
    "bike_13": "curious, loud",
    "bike_14": "suddenly serious, low, slow",
    "car_1": "warm, motherly, welcoming",
    "car_5": "evasive, hesitating",
    "car_7": "friendly, a careful question",
    "car_9": "suddenly careful, slow, worried",
    "door_1": "bored, deep, slow",
    "door_5": "a short dry laugh",
    "door_6": "puzzled, a little worried",
    "door_7": "low, slow, evasive, almost sorry",
    "yard_1": "low, nervous, hurried, then smooth",
    "yard_2": "impatient, low, cold, sure of himself",
    "field_2": "a broad false smile, warm, low, slow, drawing out the words",
    "field_4": "careless, amused, relaxed, smiling, waving it away",
    "yard_3": "casual, smiling, then a careful, curious question",
    "yard_4": "friendly, honest, with a small smile",
    "yard_5": "pleased, warm, friendly",
    "boot_1": "puzzled, slow, careful",
    "boot_2": "flat, bored, cold",
    "boot_3": "shocked, slow",
    "boot_4": "flat, plain, matter of fact, in a full, clear voice",
    "boot_5": "tense, demanding, afraid",
    "boot_6": "cold, slow, almost friendly, final",
    "grave_1": "polite, warm, friendly, smooth",
    "grave_2": "warm, reassuring, smooth",
    "field_13": "very calm, slow, cold",
    "field_14": "annoyed, impatient, loud",
    "field_15": "final, slow, cold",
    "after_1": "out of breath, afraid, trembling",
    "after_2": "horrified, voice shaking, close to panic",
    "after_3": "calm, low, slow, dangerous",
    "after_4": "very low, slow, close to the microphone, cold, no smile, suspicious",
    "after_5": "shouting across a yard, impatient",
    "after_6": "shouting across a yard, alarmed",
    "north_1": "out of breath, calming himself down",
    "north_2": "very low, slow, close to the microphone, cold, no smile, a quiet threat",
    "mama_2": "warm, tired, pulling himself together",
    "mama_3": "slow, sleepy, warm, curious, tender",
    "mama_4": "voice trembling, holding back tears, pretending to be happy",
    "mama_6": "voice breaking, about to cry",
    "mama_8": "swallowing his tears, warm",
    "harbour_1": "reading aloud, tired, slow",
    "harbour_2": "tired, slow, tender",
    "sink_1": "desperate, raising his voice, close to tears, voice breaking",
    "sink_2": "reading aloud, slow, flat",
    "sink_4": "to himself, firm, made up his mind",
    "shelf_1": "counting aloud to himself, even, tired, low",
    "shelf_2": "very quiet but full, heavy, to himself",
    "pier_1": "loud, rough, jovial",
    "pier_4": "loud, teasing, grinning",
    "lex_2": "plain, dry, a little out of breath",
    "lex_4": "curious, quiet",
    "lex_10": "curious, amused, low, dry",
    "utara_1": "pleased, proud, low, hoarse, unhurried",
    "utara_7": "impressed, low, dry",
    "utara_13": "amused, surprised, low, dry",
    "utara_15": "amused, warm, low, hoarse, with a laugh in his voice",
    "utara_16": "proud, firm, plain",
}
# What is heard before the first word.
BEFORE = {"door_5": "[laughing]", "mama_4": "[sigh]"}
