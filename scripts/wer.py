#!/usr/bin/env python3
"""WER (odsetek błędnych słów) transkrypcji względem tekstu wzorcowego.

Użycie: wer.py <wzorzec.txt> <transkrypcja.(txt|json|srt)> [...]
JSON: format pomocnika Apple ({"segments":[{"text":...}]}); SRT: pomija numery i czasy.
Zapowiedź i zakończenie nagrania (np. LibriVox) spoza wzorca są obcinane:
liczy się fragment od pierwszych do ostatnich 3 słów wzorca.
"""
import json
import re
import sys
import unicodedata

# Pisownia sprzed 1901 r. w tekstach Grimmów -> współczesna (tak piszą oba silniki).
OLD_DE = {
    "thaler": "taler", "sternthaler": "sterntaler", "that": "tat", "thät": "tät",
    "thun": "tun", "thut": "tut", "thür": "tür", "thüre": "türe", "thier": "tier",
    "thiere": "tiere", "rothkäppchen": "rotkäppchen", "roth": "rot", "rothe": "rote",
    "gieng": "ging", "giengen": "gingen", "hieng": "hing", "fieng": "fing",
    "anfieng": "anfing", "theil": "teil", "muth": "mut", "noth": "not", "brod": "brot",
    "daß": "dass", "muß": "muss", "mußte": "musste", "wußte": "wusste", "laß": "lass",
    "riß": "riss", "biß": "biss", "schloß": "schloss", "goß": "goss",
}


def words(text: str, german: bool) -> list[str]:
    text = unicodedata.normalize("NFC", text).lower()
    text = re.sub(r"[^\w\s'-]|_", " ", text).replace("-", " ")
    out = [w.strip("'") for w in text.split()]
    out = [w for w in out if w]
    return [OLD_DE.get(w, w) for w in out] if german else out


def load(path: str) -> str:
    raw = open(path, encoding="utf-8").read()
    if path.endswith(".json"):
        return " ".join(s["text"] for s in json.loads(raw)["segments"])
    if path.endswith(".srt"):
        lines = [l for l in raw.splitlines() if l.strip() and not l.strip().isdigit() and "-->" not in l]
        return " ".join(lines)
    return raw


def find(seq: list[str], pat: list[str], from_end: bool = False) -> int | None:
    rng = range(len(seq) - len(pat), -1, -1) if from_end else range(len(seq) - len(pat) + 1)
    for i in rng:
        if seq[i:i + len(pat)] == pat:
            return i
    return None


def trim(hyp: list[str], ref: list[str]) -> list[str]:
    if len(ref) < 6:
        return hyp
    # Zapowiedź i zakończenie są krótkie: szukaj tylko na brzegach, żeby pomyłka silnika
    # w pierwszych słowach nie przeniosła początku na podobną frazę w środku tekstu.
    edge = 80
    start = find(hyp[:edge], ref[:3])
    tail_from = max(0, len(hyp) - edge)
    end = find(hyp[tail_from:], ref[-3:], from_end=True)
    lo = start if start is not None else 0
    hi = tail_from + end + 3 if end is not None and tail_from + end + 3 > lo else len(hyp)
    return hyp[lo:hi]


def distance(ref: list[str], hyp: list[str]) -> int:
    prev = list(range(len(hyp) + 1))
    for i, r in enumerate(ref, 1):
        cur = [i] + [0] * len(hyp)
        for j, h in enumerate(hyp, 1):
            cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (r != h))
        prev = cur
    return prev[-1]


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    ref_path = sys.argv[1]
    german = "/de" in ref_path or ref_path.startswith("de")
    ref = words(load(ref_path), german)
    for hyp_path in sys.argv[2:]:
        hyp = trim(words(load(hyp_path), german), ref)
        err = distance(ref, hyp)
        print(f"{hyp_path}: WER {100 * err / max(1, len(ref)):.1f}% ({err}/{len(ref)} słów)")


if __name__ == "__main__":
    main()
