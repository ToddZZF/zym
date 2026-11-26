#!/usr/bin/env python3
"""Generate the `simplify_fast_10k` corpus.

Faithful port of the SplitMix64 corpus generator in
`benchmarks/p45_simplipy/src/main.rs` (zym's own harness), pinned to the
parameters fixed by the benchmark contract:

    seed  = 0x5EED5EED   (fed as `Rng(seed | 1)`, exactly as main.rs does)
    depth = 6            (main.rs defaults to 4; the contract fixes 6)
    n     = 10_000 expressions drawn sequentially from one stream

Output: `simplify_10k.txt`.  The file holds the *rendered prefix token
stream* of all 10,000 expressions, one token per line, in generation order:

    + x0 1/2 * pow x1 -1 ...

Each token is followed by '\\n', so the file bytes are exactly the bytes the
contract hashes:

    corpus = FNV-1a 64 over every rendered prefix line including its newline

Expression boundaries are recoverable from the stream alone: '+' and '*' are
binary (arity 2), 'pow' and every function token are unary (arity 1), and
variables / integers / rationals are leaves (arity 0).

The script prints the SHA-free facts needed to check the fixture: expression
count, token count, byte count and the FNV-1a 64 digest.
"""

import sys

FNV_OFFSET = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3
MASK64 = (1 << 64) - 1

FUNS = [
    "sin", "cos", "tan", "exp", "log", "abs",
    "sinh", "cosh", "tanh", "asin", "atan",
]


class Rng:
    """SplitMix64, bit-for-bit as `struct Rng` in main.rs."""

    def __init__(self, seed):
        self.state = seed & MASK64

    def next(self):
        self.state = (self.state + 0x9E3779B97F4A7C15) & MASK64
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK64
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK64
        return z ^ (z >> 31)

    def pick(self, n):
        return self.next() % n


def gen(rng, depth):
    """Returns the prefix rendering of one expression, as a token list."""
    if depth == 0 or rng.pick(100) < 16:
        kind = rng.pick(4)
        if kind == 0:
            return ["x%d" % rng.pick(3)]
        if kind == 1:
            return [str([-2, -1, 1, 2, 3][rng.pick(5)])]
        if kind == 2:
            return ["1/2"]
        return ["2/3"]
    choice = rng.pick(100)
    if choice <= 31:
        return ["+"] + gen(rng, depth - 1) + gen(rng, depth - 1)
    if choice <= 63:
        return ["*"] + gen(rng, depth - 1) + gen(rng, depth - 1)
    if choice <= 78:
        base = gen(rng, depth - 1)
        exp = str([-2, -1, 2, 3][rng.pick(4)])
        # main.rs guards the undefined 0^negative node; a leaf Int is never 0
        # there, so the guard is reproduced verbatim and never fires.
        if base == ["0"] and exp.startswith("-"):
            return ["pow"] + base + ["2"]
        return ["pow"] + base + [exp]
    return [FUNS[rng.pick(len(FUNS))]] + gen(rng, depth - 1)


ARITY = {"+": 2, "*": 2, "pow": 2}
for _f in FUNS:
    ARITY[_f] = 1


def split_expressions(tokens):
    """Splits a flat prefix stream into per-expression slices via arity."""
    out = []
    need = 0
    start = 0
    for i, tok in enumerate(tokens):
        if need == 0:
            start = i
            need = 1
        need -= 1
        need += ARITY.get(tok, 0)
        if need == 0:
            out.append(tokens[start:i + 1])
    if need != 0:
        raise SystemExit("truncated prefix stream")
    return out


def fnv1a64(data):
    h = FNV_OFFSET
    for b in data:
        h ^= b
        h = (h * FNV_PRIME) & MASK64
    return h


def main():
    n = 10_000
    depth = 6
    rng = Rng(0x5EED5EED | 1)
    tokens = []
    for _ in range(n):
        tokens.extend(gen(rng, depth))
    exprs = split_expressions(tokens)
    if len(exprs) != n:
        raise SystemExit("expected %d expressions, recovered %d" % (n, len(exprs)))

    payload = "".join(tok + "\n" for tok in tokens).encode()
    out_path = sys.argv[1] if len(sys.argv) > 1 else "simplify_10k.txt"
    with open(out_path, "wb") as fh:
        fh.write(payload)

    print("expressions=%d tokens=%d bytes=%d digest=%016x"
          % (len(exprs), len(tokens), len(payload), fnv1a64(payload)))


if __name__ == "__main__":
    main()
