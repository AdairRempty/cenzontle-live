#!/usr/bin/env python3
"""Writes src/pinyin.txt and src/kanji.txt, how Chinese and Japanese characters sound. Only for whoever maintains the app.

  python3 tools/characters.py folder/

The folder has the files of https://www.unicode.org/Public/UCD/latest/ucd/Unihan.zip. Debian and Ubuntu also bring them, in the package unicode-data.

pinyin.txt: a syllable without tones and every common character that sounds like that. kanji.txt: a character of those taught in Japanese schools or allowed in names, how it sounds together with others (in katakana) and how it sounds alone (in hiragana).
"""
import sys, unicodedata
from collections import defaultdict
from pathlib import Path

folder, target = Path(sys.argv[1]), Path(__file__).resolve().parent.parent / "src"
data = defaultdict(dict)
for file in ["Unihan_Readings.txt", "Unihan_DictionaryLikeData.txt", "Unihan_OtherMappings.txt"]:
    for line in (folder / file).read_text(encoding="utf-8").splitlines():
        if line.startswith("U+"):
            code, field, value = line.split("\t")
            data[chr(int(code[2:], 16))][field] = value


def without_tone(syllable):
    plain = unicodedata.normalize("NFD", syllable).replace("u\u0308", "v")
    return "".join(c for c in plain if c.isascii())


by_sound = defaultdict(str)
for c, fields in sorted(data.items()):
    common = fields.keys() & {"kTGH", "kJoyoKanji", "kJinmeiyoKanji"} or fields.get("kBigFive", "FFFF") < "C940"
    if common and "kMandarin" in fields and "\u4e00" <= c <= "\u9fff":
        by_sound[without_tone(fields["kMandarin"].split()[0])] += c
(target / "pinyin.txt").write_text("".join(f"{s} {by_sound[s]}\n" for s in sorted(by_sound)), encoding="utf-8")

lines = []
for c, fields in sorted(data.items()):
    if not fields.keys() & {"kJoyoKanji", "kJinmeiyoKanji"} or not "\u4e00" <= c <= "\u9fff":
        continue
    sounds = fields.get("kJapanese", "").split()
    together = [s for s in sounds if "\u30a1" <= s[0] <= "\u30fa"][:1]
    alone = [s for s in sounds if "\u3041" <= s[0] <= "\u3096"][:4]
    if sounds:
        lines.append(" ".join([c, *together, *alone]) + "\n")
(target / "kanji.txt").write_text("".join(lines), encoding="utf-8")
print(len(by_sound), "syllables,", sum(map(len, by_sound.values())), "characters,", len(lines), "kanji")
