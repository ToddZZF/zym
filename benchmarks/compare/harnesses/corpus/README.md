# `simplify_fast_10k` corpus

`simplify_10k.txt` is the shared input corpus for the `simplify_fast_10k`
cross-library case. Every leg must consume this exact file and report the
checksum fixed by the benchmark contract:

```
n=10000;ok=<processed>;corpus=<FNV-1a 64 of every rendered prefix line including its newline, 16 lowercase hex>;nodes=<total output nodes>
```

The canonical JSONL record for every leg uses

```json
{"case":"simplify_fast_10k","params":{"variant":"splitmix64_d6"}}
```

## Generation

`gen_simplify_10k.py` is a faithful port of zym's own SplitMix64 corpus
generator (`benchmarks/p45_simplipy/src/main.rs`) pinned to the contract
parameters:

| parameter | value |
|-----------|-------|
| stream    | single SplitMix64 stream, `Rng(0x5EED5EED \| 1)` exactly as `main.rs` |
| depth     | 6 per expression |
| count     | 10,000 expressions, drawn sequentially |

Reproduce with:

```sh
python3 -I gen_simplify_10k.py simplify_10k.txt
```

The generator prints the expression count, token count, byte count and digest.
The file was additionally verified byte-for-byte against the verbatim Rust
generator extracted from `benchmarks/p45_simplipy/src/main.rs` (depth 6,
seed 0x5EED5EED): identical SHA-256, 238,438 tokens, 714,031 bytes.

## File format

The file is the concatenation of the `render_prefix` token streams of the
10,000 expressions, **one token per line**, in generation order:

```
+
*
1/2
x2
log
...
```

Each token is followed by `\n`, so the raw file bytes *are* the bytes the
contract hashes:

```
corpus = FNV-1a 64 (offset 0xcbf29ce484222325, prime 0x100000001b3)
         over simplify_10k.txt, rendered as 16 lowercase hex digits
```

Current value: `e4bae59bbc36d9c1`.

Expression boundaries are recoverable from the stream alone:

* `+` and `*` are binary (arity 2);
* `pow` is binary: `pow <base> <exponent>` (exponent is an integer leaf);
* `sin cos tan exp log abs sinh cosh tanh asin atan` are unary (arity 1);
* `x0 x1 x2`, decimal integers (`-2`, `-1`, `1`, `2`, `3`) and rationals
  (`1/2`, `2/3`) are leaves (arity 0).

Walk with a single pending-slot counter: start an expression at a token when
the counter is zero, set it to 1, then for each token do `pending -= 1;
pending += arity(token)`; the expression ends when `pending` returns to zero.
