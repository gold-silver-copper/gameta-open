#!/usr/bin/env python3
"""scorecard.py BEFORE_DIR AFTER_DIR: what moved between two runs of `layers --notes`.

Reads scorecard.tsv in each folder and prints, for every genre, each column before and after;
a column that moved by more than a tenth of its value before is marked with `*` (so is one
that came or went, and one that left zero). Standard library only.
"""
import csv
import sys
from decimal import Decimal, InvalidOperation
from pathlib import Path

# A column is marked when it moves by more than one in this many of its value: a tenth.
MOVED = 10


def rows(folder):
    """The scorecard of `folder`: its columns in order, and a row a genre by name."""
    with open(Path(folder) / "scorecard.tsv", newline="") as f:
        table = list(csv.reader(f, delimiter="\t"))
    return table[0][1:], {row[0]: dict(zip(table[0][1:], row[1:])) for row in table[1:]}


def moved(before, after):
    """Whether `after` is more than a tenth of `before` away from it, as the decimals written.

    >>> moved("0.300", "0.330"), moved("0.300", "0.331"), moved("0.300", "0.270")
    (False, True, False)
    >>> moved("0.000", "0.001"), moved("-", "-"), moved("-", "0.500")
    (True, False, True)
    """
    if before == after:
        return False
    try:
        a, b = Decimal(before), Decimal(after)
    except InvalidOperation:
        return True
    return MOVED * abs(b - a) > abs(a)


def main(args):
    if len(args) != 2:
        sys.exit(__doc__.strip())
    (columns, before), (after_columns, after) = rows(args[0]), rows(args[1])
    columns += [c for c in after_columns if c not in columns]
    genres = list(before) + [g for g in after if g not in before]
    wide = max(map(len, columns))
    marked = 0
    for genre in genres:
        print(genre)
        for column in columns:
            a = before.get(genre, {}).get(column, "-")
            b = after.get(genre, {}).get(column, "-")
            mark = "*" if moved(a, b) else " "
            marked += mark == "*"
            print(f"  {mark} {column:<{wide}}  {a:>9}  {b:>9}")
    print(f"{marked} moved by more than a tenth (*)")


if __name__ == "__main__":
    main(sys.argv[1:])
