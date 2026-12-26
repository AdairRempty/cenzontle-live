#!/usr/bin/env python3
"""Puts the word lists of moderation in order, after changing src/web/languages/word-lists.json by hand.

  pip install wordfreq
  python3 tools/word_lists.py

Write the words as anyone would, in the level they belong to: "light" is hate and threats, "medium" insults and sexual content, and
"strict" swear words. A final * accepts any ending. This leaves them as the app compares them, notes in "common" which ones are
everyday words in another language, and prints what each list would block among the most used words of its own: whatever should not
be blocked goes in "harmless".
"""
import json, os, subprocess, tempfile, unicodedata
from pathlib import Path
from wordfreq import top_n_list

root = Path(__file__).resolve().parent.parent
path = root / "src/web/languages/word-lists.json"
LEVELS = ["light", "medium", "strict"]
plain = lambda w: "".join(c for c in unicodedata.normalize("NFD", w) if not unicodedata.combining(c))
split = lambda text: [w.strip() for w in text.split(",") if w.strip()]

lists = json.loads(path.read_text("utf-8"))
work = {
    "lists": {l: {n: split(v[n]) for n in LEVELS} for l, v in lists.items()},
    "words": {l: top_n_list({"no": "nb"}.get(l, l), 20000) for l in ["en", "es", *lists]},
}
file = Path(tempfile.mkdtemp()) / "work.json"
file.write_text(json.dumps(work), "utf-8")
command = ["cargo", "test", "--locked", "--", "--ignored", "prepare_the_word_lists"]
subprocess.run(command, cwd=root, env=dict(os.environ, WORD_LISTS_WORK=str(file)), check=True, stdout=subprocess.DEVNULL)

ready = {}
for language, done in json.loads(file.read_text("utf-8")).items():
    seen = set()
    levels = {n: [w for w in done["levels"][n] if w.strip("*") and not (w in seen or seen.add(w))] for n in LEVELS}
    common = {l: sorted({e for e, _ in found}) for l, found in done["blocks"].items() if l != language and found}
    harmless = lists[language].get("harmless", "")
    ready[language] = {**{n: ", ".join(w) for n, w in levels.items()}, "harmless": harmless, "common": {l: ", ".join(w) for l, w in common.items()}}
    odd = [f"{w} ({e})" for e, w in done["blocks"][language] if w not in split(harmless) and plain(e.strip("*")).replace(" ", "") not in plain(w)]
    print(f"{language}: {len(seen)} entries. It would also block: {', '.join(odd) or 'nothing'}")
path.write_text(json.dumps(ready, ensure_ascii=False, indent=1) + "\n", "utf-8")
