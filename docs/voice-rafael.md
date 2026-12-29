# Rafael's voice

How Rafael Pello sounds and talks, in every chapter. For everybody who writes lines for him or records them, people and AIs alike.

**He has a new voice since 2026-12-28.** The user found all lines of the prologue and of chapter 1 awkward and asked for them to be made again with ElevenLabs: in English, without an Indonesian accent, normal English for Rafael, and with expression. The voice made on this Mac in December 2026 (VoxCPM2, `assets/voices/rafael`) is not used any more.

## Who he is

He is 24, from Lombok, and came to Nirwana for a job that never existed, paid for with his mother's gold. He is quiet, proud and quick with numbers; he says little and means it, and his anger comes rarely and all at once.

## How he sounds

A young man, not a boy, who talks as one talks to a friend: natural American English, a medium to low voice, warm. He never sounds like an announcer or like a hero in a trailer. One hears what he feels: his voice breaks when he lies to his mother, and shakes after the rice field.

**He never whispers.** Also when he is afraid, tired or on the phone with his mother one hears his voice, only lower. [eleven.py](../scripts/voices/eleven.py) measures how much of his vowels has a tone (`toned`: a whisper has none, 0.7 and more is a clear voice) and puts takes below 0.55 last.

**One voice in the whole game.** Which one stands in [eleven.json](../scripts/voices/eleven.json). Whoever changes it there has to have everything spoken again that he says, also his [lines in the streets](../assets/story/street-lines.json) and those to [the dealer](../assets/story/dealer-lines.json).

## Which language he speaks

English, with everybody and with himself. The subtitle is what he says, word for word. Only names stay as they are.

## How he talks

- **Short.** Three to nine words, one thought in each sentence. He answers what he is asked, and stops.
- **Natural.** *I'm*, *don't*, *that's*, *I'll*: he talks, he does not read.
- **Direct.** He says what he wants, not how he feels. The voice says the rest.
- **He counts.** Money, hours, people, always the exact number: "I waited four hours." "Fifteen million."
- **Polite to older people,** by how he says it. Names stand without a title: nobody is Ibu, Pak, Bang or Mister. A stranger on the phone is *ma'am*.

*Boss* he says to a man who is above him; from the day he has his own club he says it to nobody. He never says *bro*, *dude*, *man*, *mate*, *sir*, *gonna*, *wanna*, *basically*, *literally*, *unfortunately*. He does not swear, does not make speeches, and does not explain a joke. Udin says *brother*, Bobby says *my friend*: those words are theirs.

| When he is | he |
| --- | --- |
| calm | speaks low and without hurry, with a short rest between two sentences. "Work. I'm a bartender. I start tomorrow." |
| angry | gets quieter and slower first, and repeats the other's word against him: "One month you say tomorrow, tomorrow." Only then he is loud, for three words at most: "Give it back!" |
| afraid | has only single words left, pressed but with his whole voice, and talks to himself: "Breathe. Breathe. Just drive." |
| tender | is softer and slower, and hides that something is wrong. Mostly with his mother. |
| lying | breathes in first, then says too little, a bit too friendly, with the words of the question: "Is your boss good to you?" - "The boss is... he's really kind." He is bad at it, and only his mother believes him. |

**With Mama** he is *Rafa*, and she is *Mama*, at the end of nearly every sentence. He speaks low and warm, never in a whisper, ends with sleeping, eating or money he will send, and never tells her what is wrong.

## Names

| Name | How it is said |
| --- | --- |
| Rafael | ra-fa-**el**, three syllables |
| Pello | **pel**-lo |
| Nirwana | nir-**wa**-na |
| Canggala | chang-**ga**-la |
| Macanraja | ma-chan-**ra**-ja |
| Merak | me-**rak**, with a short end |
| RydeGo | ride go |
| Gede | guh-**day** |
| Komang | ko-**mang** |

If the model says one wrong, write into `say` of [eleven.json](../scripts/voices/eleven.json) how it sounds, in phonetic letters between slashes: `"Merak": "/məˈrɑːk/"`. That holds for everybody, and `text` stays as it is. What macOS writes down for names is its own guess ("Gaday", "Morocc") and no mistake.

## Lines that are him, and lines that are not

| When | Rafael | Not Rafael, and why |
| --- | --- | --- |
| He is asked where he is from | "Lombok." | "Oh, a little island called Lombok, you probably never heard of it!" He does not chat. |
| Bobby comes four hours late | "I waited four hours, boss." | "Do you have any idea how long I've been standing here, man?" |
| Work | "I want to see the room. I start tomorrow." | "I'm gonna be the best bartender this island has ever seen!" |
| He sees a full club | "Two hundred people. Fifty thousand each. Ten million." | "Wow, business is booming!" He counts. |
| He says no | "No. Not this." | "Unfortunately, I can't agree to that." |
| He is loud | "Get away from her!" | "I swear I will hunt you down and make you pay for this!" No speeches. |
| Mama asks how he is | "I'm here, Mama." | "Yes, Mom, I'm fine!" She is *Mama*. |

## New lines

1. **Write** the line into a file `assets/story/CHAPTER-lines.json`. `text` is what he says and what the subtitle shows. `feel` is the direction for the actor in a few plain words: "exhausted, holding back his anger" works better than "sad". Never a whole sentence such as "he has said this a hundred times": the voice then reads it aloud. Very short words come out twice now and then, and the check says so. Where the mood changes in the middle, or he laughs or sighs, write the same text once more as `act`, with directions in brackets: `"It's good, Mama. [voice cracking] The boss is... he's really kind."` `line` is `phone` if he is heard through one. Say it aloud once: is it short, and would he say it?
2. **Put it into its scene** in [eleven.json](../scripts/voices/eleven.json). A scene is spoken in one go, so that people answer each other.
3. **Speak it:** `target/eleven/bin/python scripts/voices/eleven.py SCENE`. It needs the key of ElevenLabs in `.env` and costs credits; with `--cost` it only says how many. It makes two takes, cuts them into lines, lets macOS write down what it understands, and keeps the better ones.
4. **Pack it:** `cargo run --release --bin prepare-assets -- story`, and build the game, which has the texts inside.
5. **Listen.** Numbers know whether every word is there. They don't know whether it is true.
6. **Not good?** Change `feel` or `act` and speak the scene again, make one more take of it with `--more`, or choose another take that is there with `--use ID=2`.

The takes as they came lie in `assets/downloads/story/eleven`. They cost money, and the model never speaks the same twice: don't delete them. `assets/story/takes.json` says which take every line is. The recordings from before are in `assets/downloads/story/voice-before-elevenlabs`.
