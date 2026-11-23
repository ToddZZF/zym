# zym 性能差距分析：与 FLINT / Symbolica / SymEngine / GMP 的实测对比与改进路线

> **日期**：2026-11-21
> **范围**：只做分析，不改代码。结论基于 `docs/compare/` 下已有基准报告，以及 2026-11-21 在同一主机上对当前工作区的定点复核。
> **对照库**：FLINT（python-flint 0.9.0，FLINT 3.x）、Symbolica 3.0.2、SymEngine 0.15.0、SymPy 1.14.0、gmpy2 2.3.2（GMP）；规则/JIT 部分另对照 SimpliPy/Numpy。
> **主要数据来源**：
> - [`benchmark-2026-11-20-r6.md`](benchmark-2026-11-20-r6.md) —— 核心算术、精确线代、多项式、GCD 的最新对照（r6）。
> - [`benchmark-2026-11-20-p4.md`](benchmark-2026-11-20-p4.md) 与 [`benchmark-2026-11-20-p41.md`](benchmark-2026-11-20-p41.md) —— 规则、expand/cancel、diff、JIT 的跨库对照与 P4.1 修复。
> - [`benchmark-2026-11-20-p45-simplipy.md`](benchmark-2026-11-20-p45-simplipy.md) —— `simplify_fast` 对 SimpliPy 的对照（zym 领先，不在差距清单中）。
> - [`benchmark-2026-11-19.md`](benchmark-2026-11-19.md) —— 早期跨库基线与计时口径说明。
>
> **一句话结论**：zym 的“慢点”不是全局性的，而是高度集中在 **精确小规模算术**（小矩阵、精确多项式、大整数）和 **两条规则/JIT 热路径**（expand/diff、单线程批量求值）。在模 p 多项式、稀疏乘法、GCD 多数场景、线代的较大规模、以及 trig/AC 规则上，zym 已经领先或持平；真正的差距是“精确路径的常数因子”和“若干内核还没换成与被调算法匹配的实现”。

---

## 0. 摘要（TL;DR）

按“同操作、同 fixture、有真实参考实现、且 zym 明显更慢（≥1.5×）”筛选，最值得处理的是下面这些。**“倍数”统一是 `zym_min_ms / 最佳参考_min_ms`，越大越差。**

| 排名 | 场景 | zym | 最佳参考 | 倍数 | 数据 |
|---:|---|---:|---:|---:|---|
| 1 | `det_z` n=16（精确整数行列式） | 0.314 ms | FLINT 0.0244 ms | **12.8×** | r6；11-21 复核 **25.6×** |
| 2 | `det_z` n=8 | 0.0173 ms | FLINT 0.0015 ms | **11.6×** | r6；11-21 复核 **22.4×** |
| 3 | `fateman_z` d=8（精确多元乘法） | 0.651 ms | FLINT 0.128 ms | **5.1×** | r6；11-21 复核 **5.6×** |
| 4 | `solve_q` n=8（精确有理线性 solve） | 0.0244 ms | FLINT 0.0048 ms | **5.1×** | r6；11-21 复核 **3.5×** |
| 5 | `det_z` n=32 | 0.566 ms | FLINT 0.122 ms | **4.6×** | r6；11-21 复核 **5.6×** |
| 6 | `det_z` n=48 | 1.465 ms | FLINT 0.454 ms | **3.2×** | r6；11-21 复核 **3.3×** |
| 7 | `diff_nested` 二阶 | 0.0388 ms | Symbolica 0.0128 ms | **3.0×** | p4 |
| 8 | `fateman_z` d=10 | 1.263 ms | FLINT 0.4275 ms | **3.0×** | r6；11-21 复核 **2.3×** |
| 9 | `det_z` n=64 | 2.527 ms | FLINT 0.896 ms | **2.8×** | r6；11-21 复核 **3.6×** |
| 10 | `rules_expand` d=8 | 0.227 ms | SymEngine 0.092 ms | **2.5×** | p41（d=12 2.2×） |
| 11 | `bigint_mul` 131072 bits | 0.456 ms | FLINT 0.187 / GMP 0.190 ms | **2.4×** | r6；11-21 复核 **2.4×** |
| 12 | `squarefree_z` | 0.0175 ms | FLINT 0.0073 ms | **2.4×** | r6 |
| 13 | `det_z` n=96 | 5.98 ms | FLINT 2.54 ms | **2.35×** | r6 |
| 14 | `solve_q` n=32 | 0.376 ms | FLINT 0.204 ms | **1.85×** | r6；11-21 复核 **1.6×** |
| 15 | `bigint_mul` 16384 bits | 0.0205 ms | SymEngine 0.0111 / FLINT 0.0128 ms | **1.8×** | r6；11-21 复核 **2.9×** |
| 16 | `univar_mul_z` len=500 | 0.0260 ms | FLINT 0.0148 ms | **1.8×** | r6；11-21 复核 **1.8×** |
| 17 | `gcd_zp` medium | 0.0544 ms | Symbolica 0.0311 ms | **1.75×** | r6；FLINT 持平 |
| 18 | `diff_nested` 一阶 | 0.00567 ms | Symbolica 0.00337 ms | **1.68×** | p4 |
| 19 | `nullspace_z` 32×64 | 2.425 ms | FLINT 1.725 ms | **1.41×** | r6 |
| 20 | `solve_q` n=64 | 1.438 ms | FLINT 1.045 ms | **1.38×** | r6 |

**归成五类**：

1. **小规模精确线代**（det n=8–48、solve n=8）：差距最大，根因是 128-bit 快路径被先验界拒绝 + `Coeff8` 大数临时值太重。
2. **精确多项式乘法**（fateman_z d=8–12、univar_mul_z）：i128/`checked_add`/无分块的 array 内核，以及 KS 打包 + malachite。
3. **大整数**（bigint_mul/gcd）：纯 Rust malachite vs GMP/fft_small 的常数因子。
4. **规则热路径**（expand、二阶 diff）：`pow_poly` 反复 Johnson + diff 无 scratch 的表达式重建。
5. **算法组合/JIT**（gcd_zp medium、squarefree_z、JIT 单线程）：GCD 组合缺失、小输入固定开销、JIT 批量内核回归。

**不是差距、甚至是优势的部分**（避免误读）：

- 模 p 多项式乘法与稀疏乘法：`fateman_zp` d=20、`sparse_mul_zp`、`univar_mul_zp` 均领先 FLINT。
- 较大规模模 p 行列式：`det_zp` n=64…1024 全面领先 FLINT。
- 多右端线性求解：`solve_q_multi` 全面领先 FLINT。
- GCD 的整数路径：`gcd_z` medium 比 FLINT 快 3.7×；模路径与 FLINT 持平。
- 规则：trig/Fu、AC 匹配、`cancel`（纯 cancel 对 SymPy）大幅领先。
- 表达式构造：`expr_build_sum` 领先 SymEngine。
- 编译：JIT `Compile` 领先 Symbolica/SymPy/NumPy；多线程 JIT 求值领先所有参考。

> **为什么 det 的两个数字差这么多**：r6 是 2026-11-20 的受控 A/B；11-21 复核用的是当前工作区在 r6 之后又改过 `arena.rs`/`mpoly.rs` 的二进制，绝对时间不可跨行直接比较（zym 与 FLINT 都受主机状态影响），但**同会话比值**反而更大。两者都指向同一结论：小 n 精确行列式是最大的单点差距。正文会给出同会话复核表。

---

## 1. 口径与方法

### 1.1 什么是“明显更差”

本文采用四个门槛，避免把噪声或不可比场景算进差距：

1. **同操作**：参考库实现了同一个数学操作，而不是“库里没有、用别的路径凑出来”的结果。
2. **同 fixture**：参数、系数分布、矩阵结构、项数一致；校验和一致。
3. **同机同会话优先**：跨天的绝对毫秒数会漂移，因此优先使用同一份 JSONL / 同一轮采集，或本文 2026-11-21 的同会话复核。
4. **≥1.5×** 才算“明显更差”；1.0–1.5× 视为“接近”，<1.0× 视为 zym 领先。

### 1.2 计时与线程

- `min_ms`（最小耗时）为主，`median_ms` 为辅；基准各 case 有 warm-up。
- r6 同时给 16 线程（`zym`）与 1 线程（`zym-1t`）；参考库 Python 调用单线程，Symbolica 单线程许可。因此“16t 对单线程参考”会高估 zym 的优势；本文在精确路径差距上优先看 **1t 对单线程参考**，多线程收益单独标注。
- GPU 不在“与其他库对比”的主表里：7 个参考库没有 WGSL/WebGPU NTT/稀疏乘，GPU 的 NTT/稀疏乘慢于 CPU 是内部工程问题，不是跨库差距。

### 1.3 已知不可比点

| 场景 | 问题 | 处理 |
|---|---|---|
| Symbolica `rules_cancel` | 它的 parser 在计时前会做 `parse + normalize + cancel`，且会提前约掉公共因子；不是纯 `cancel()` | 不列为“纯 cancel 差距”；只作为端到端参考 |
| SymEngine 部分规则/JIT | wheel 没有 `fu`/`trigsimp`/`simplify`/`cancel`/`Lambdify`/LLVM | 明确跳过，不参与排名 |
| SymPy `bigint_gcd` | 走 CPython C 层 `math.gcd`/Lehmer，不是符号引擎算法 | 作为“对手的天花板”参考，不与 FLINT/GMP 混为一谈 |
| 小 case 的 Python 包装 | FLINT/GinacSym 在 <0.1 ms 的 case 上可能有几十 µs 包装开销（r5 已量化） | 小 n det/solve 仍看 FLINT 的 C 内核量级；det n=8 的 20× 远大于包装噪声 |
| `fateman_z` d=14 | 本次复核中 FLINT 变慢，zym 反而更快 | 只把 d=8/10/12 的差距作为稳定结论，d=14 标注“接近/互有胜负” |

### 1.4 证据等级

- **[实测]**：来自 `docs/compare/` 的 JSONL 或本文 2026-11-21 的同会话运行。
- **[源码]**：直接来自 `path:line` 的函数体、阈值、数据结构。
- **[推断]**：由数据结构/调用路径静态推断，未逐条 profile；文中会显式标注。

---

## 2. 差距总榜（分层）

### 2.1 A 级：≥3×，需要优先修

| 场景 | zym 16t | zym 1t | 最佳参考 | 倍数（16t） | 根因归类 |
|---|---:|---:|---|---:|---|
| `det_z` n=8 | 0.0173 | 0.0169 | FLINT 0.0015 | 11.6× | 小矩阵 Bareiss 快路径被保守界拒绝 + `Coeff8` 大数临时值 |
| `det_z` n=16 | 0.314 | 0.305 | FLINT 0.0244 | 12.8× | 同上；n=16 完全走通用 `Coeff8` Bareiss |
| `det_z` n=32 | 0.566 | 0.602 | FLINT 0.122 | 4.6× | 30-bit 素数批次未并行 + 每素数 LU 常数因子 |
| `det_z` n=48 | 1.465 | 1.484 | FLINT 0.454 | 3.2× | 同上 |
| `fateman_z` d=8 | 0.651 | 0.650 | FLINT 0.128 | 5.1× | 精确 array 内核：i128 单元 + `checked_add` + 无 128×128 分块 + 单 chunk |
| `solve_q` n=8 | 0.0244 | 0.0245 | FLINT 0.0048 | 5.1× | 同小矩阵问题；`FFLU_MAX=4` 把 n=8 推给 multi-mod |
| `diff_nested` 二阶 | 0.0388 | 0.0406 | Symbolica 0.0128 | 3.0× | 表达式级重建 + 无 scratch；且相对上一版 zym 自身回归 3× |

> 11-21 同会话复核（同一 `cross_bench` 二进制 + 同轮 `run_python.py --lib flint`）：
> `det_z` n=8 **22.4×**、n=16 **25.6×**、n=32 **5.6×**、n=48 **3.3×**、n=64 **3.6×**。
> 结论不是“跨天比出来的”：同会话下小行列式差距更大。

### 2.2 B 级：1.5–3×，值得排期

| 场景 | zym | 最佳参考 | 倍数 | 根因归类 |
|---|---:|---|---:|---|
| `fateman_z` d=10 | 1.263 | FLINT 0.428 | 3.0× | 精确 array 内核 |
| `det_z` n=64 | 2.527 | FLINT 0.896 | 2.8× | 59-bit divisor 路径中的 LU 常数因子 |
| `rules_cancel`（带注释） | 0.105 | Symbolica 0.0388† | 2.70×† | † Symbolica 是 parse+normalize+cancel，不是纯 cancel |
| `rules_expand` d=8/12 | 0.227 / 0.723 | SymEngine 0.092 / 0.330 | 2.5× / 2.2× | `pow_poly` 反复 Johnson；未走 array 路由器 |
| `bigint_mul` 131072 | 0.456 | FLINT 0.187 | 2.4× | malachite vs GMP/fft_small |
| `squarefree_z` | 0.0175 | FLINT 0.0073 | 2.4× | 小双变量多次通用 GCD 派发 |
| `det_z` n=96 | 5.98 | FLINT 2.54 | 2.35× | 30-bit SIMD 素数批次并行度/每素数内核 |
| `solve_q` n=32 | 0.376 | FLINT 0.204 | 1.85× | Dixon 的 Lu59 `%` + Fermat 逆 |
| `bigint_mul` 16384 | 0.0205 | SymEngine 0.0111 | 1.8× | 同上 |
| `univar_mul_z` len=100/500/2000 | 0.0039 / 0.0260 / 0.142 | FLINT 0.0025 / 0.0148 / 0.0846 | 1.55× / 1.76× / 1.68× | KS 打包 + malachite 乘法；sd_ntt 内核 |
| `gcd_zp` medium | 0.0544 | Symbolica 0.0311 | 1.75× | GCD 算法组合缺失（BMA/Hensel/启发式） |
| `diff_nested` 一阶 | 0.00567 | Symbolica 0.00337 | 1.68× | 表达式级重建 |

### 2.3 C 级：1.0–1.5×，接近但不是零

`det_z` n=128 1.49×、`solve_q` n=64 1.38×、`rref_z` 32×32 1.10×、`rank_z` 32×48 1.08×、`gcd_z` medium 1.11×、`jacobian_5var` 1.43×、`bigint_gcd` 65536 1.3–1.4×、`nullspace_z` 32×64 1.41×。

### 2.4 不是差距：zym 已经领先或持平的场景

| 场景 | zym | 最佳参考 | 结论 |
|---|---:|---|---|
| `fateman_zp` d=20 | 26.2 ms | FLINT 108.4 ms | zym 快 4.1× |
| `sparse_mul_zp` 4000 | 233.5 ms | FLINT 1070 ms | zym 快 4.6× |
| `univar_mul_zp` 65536 | 4.23 ms | FLINT 11.79 ms | zym 快 2.8× |
| `det_zp` n=256/512/1024 | 2.04 / 13.7 / 95.9 ms | FLINT 2.41 / 19.1 / 133 ms | zym 快 1.2–1.4× |
| `solve_q_multi` n=64 | 6.40 ms（16t） | FLINT 38.0 ms | zym 快 5.9× |
| `gcd_z` medium | 0.0496 ms | FLINT 0.183 ms | zym 快 3.7× |
| `trig_morrie` fu | 0.234 ms | SymPy 72.4 ms | zym 快 310× |
| `rules_cancel` vs SymPy | 0.105 ms | SymPy 4.75 ms | zym 快 45×（纯 cancel） |
| `expr_build_sum` 8192 | 0.89 ms | SymEngine 1.73 ms | zym 快 1.9× |
| JIT compile（large DAG） | 0.234 ms | Symbolica 3.90 ms | zym 快 16.6× |
| JIT eval 多线程（1M） | 15.4 ms | NumPy 89.4 ms | zym 快 5.8× |

> 这页的作用是防止“zym 全面落后”的误判。下面只讨论上表 A/B 级中的真实差距。

---

## 3. 差距一：小规模精确稠密线代

### 3.1 实测

r6（2026-11-20，受控 A/B，毫秒）：

| `det_z` | zym 16t | zym 1t | FLINT | 倍数 |
|---|---:|---:|---:|---:|
| n=8 | 0.0173 | 0.0169 | 0.0015 | 11.6× |
| n=16 | 0.314 | 0.305 | 0.0244 | 12.8× |
| n=32 | 0.566 | 0.602 | 0.122 | 4.6× |
| n=48 | 1.465 | 1.484 | 0.454 | 3.2× |
| n=64 | 2.527 | 2.544 | 0.896 | 2.8× |
| n=96 | 5.98 | 14.10 | 2.54 | 2.35× |
| n=128 | 8.06 | 35.28 | 5.42 | 1.49× |

| `solve_q` n / rhs=1 | zym 16t | zym 1t | FLINT | 倍数 |
|---|---:|---:|---:|---:|
| n=8 | 0.0244 | 0.0245 | 0.0048 | 5.1× |
| n=16 | 0.0524 | 0.0551 | 0.0534 | 0.98×（持平） |
| n=32 | 0.376 | 0.381 | 0.204 | 1.85× |
| n=64 | 1.438 | 1.462 | 1.045 | 1.38× |

2026-11-21 同会话复核（当前工作区 `cross_bench` 与 `run_python.py --lib flint`，毫秒）：

| n | zym det | FLINT det | 倍数 | zym solve | FLINT solve | 倍数 |
|---:|---:|---:|---:|---:|---:|---:|
| 8 | 0.0468 | 0.00209 | **22.4×** | 0.0339 | 0.00970 | **3.5×** |
| 16 | 0.886 | 0.0347 | **25.6×** | 0.0745 | 0.1018 | 0.73× |
| 32 | 0.999 | 0.1778 | 5.6× | 0.558 | 0.350 | 1.59× |
| 48 | 2.149 | 0.6506 | 3.3× | — | — | — |
| 64 | 4.813 | 1.328 | 3.6× | 2.177 | 1.481 | 1.47× |
| 96 | 9.063 | 4.551 | 2.0× | — | — | — |
| 128 | 13.26 | 8.406 | 1.58× | — | — | — |

结论：小 n（8/16）的差距最大，随 n 增大收敛；n=128 已接近 1.5×。这不是“参考库包装快”能解释的——n=16 的 0.886 ms 对 0.0347 ms 是 25 倍，包装开销只有几十 µs 量级。

### 3.2 zym 的实现

**行列式阶梯**（`crates/zym-linalg/src/dense/det.rs`）：

```rust
// det.rs:23-33
if n < COFACTOR_MAX (5)       { det_cofactor }
else if n < BAREISS_MAX (25)  { det_bareiss }
else                          { det_modular }
```

**n=8/16 走 `det_bareiss`**，其中有一个 i128 快路径 `det_bareiss_i128`（`det.rs:115-162`），但它先用一个**先验上界**决定是否可用：

```rust
// det.rs:129-135
let bound_bits = n*max_bits + sum(log2(k)) + 2;
if bound_bits > 120 { return None; }
```

benchmark 的矩阵是 `-50..50` 非对角 + `10000+i` 对角（`examples/cross_bench.rs:365-385`）。n=8 时 `max_bits=14`，`bound_bits ≈ 8×14 + Σ floor(log2 k) + 2 = 127 > 120`，于是 **n=8 明明最终行列式/商只有约 110 bit（i128 范围内），整条 i128 路径却被先验界拒绝**，回退到通用 `Coeff8` Bareiss（`det.rs:82-113`）。n=16 的界约为 263，也走通用路径；而 FLINT 的小路径只在**实际 128-bit 乘积溢出**时才切到 fmpz（`fflu.c:73-105`）。

通用路径每个元素做 `Coeff8::mul/sub/div`。这些操作在大数上非常重：

1. `Coeff8::to_bigval` 对 `BigArena` 里的值做 **深拷贝**（`crates/zym-core/src/coeff/mod.rs:258-271`：`big.get(...).as_ref().clone()`）。
2. `BigVal::add/mul/div` 每次都新建多个 `Integer`，并且 `from_parts` 无条件做一次 gcd 归一化（`crates/zym-core/src/coeff/bigint.rs:71-103,141-184`）。Bareiss 的除法是**精确整除**，但这里走的是“有理数除法 + gcd”。
3. 结果再 `big.push` 进 append-only arena：每次一个 `RwLock` 写锁 + `Arc` + 追加（`bigint.rs:280-289`），临时值永不回收。
4. `BigVal::add` 即使两个数都是整数（`den=1`），也会先做 `num1*1 + num2*1` 的通用有理数加法再 gcd；`mul` 也会先算 `den=1*1`。这些“乘 1”即使有快路径，也要构造新的 `Integer`，不是 FLINT 的 in-place `fmpz_add/mul`。

**n=32+ 走 `det_modular`**（`det.rs:212-225`）：`n >= SIMD_LU_MIN_DIM(32)` 且不在 `[60,72)` 窗口时走 `det_modular_30`。它的首批是 6 个 30-bit NTT 素数（`NTT_PRIMES_30`，`det.rs:384-425`；代码注释里的 “eight” 是滞后的），之后按批补齐（n<96 每批 8 个；n≥96 每批 2×线程数），由 `zym_gpu::simd_lu::det_mod_batch_simd` 做批量 Montgomery LU。问题在：

- `PARALLEL_LU_MIN_DIM = 64`（`crates/zym-gpu/src/simd_lu.rs:396`），所以 **n=32/48 的 6 个首批素数（以及后续每批 8 个 extra）是一个一个串行跑的**（`simd_lu.rs:460-478`）。r6 里 n=32/48 的 16t 与 1t 几乎一样（0.566 vs 0.602；1.465 vs 1.484）就是证据。
- 每个素数 `det_one_prime` → `eliminate_unblocked`：每列求逆 `mf.inv(piv)` 用 **Fermat 幂**（`MontFp::inv` 内部 `pow(a, p-2)`，`simd_lu.rs:96-100`），每列还分配一个 `pivot_vals: Vec<u32>`（`simd_lu.rs:557`），行更新虽然 AVX2，但函数调用/短行开销大。
- n=32 的行列式约 429 bit（校验和 129 位十进制），用 30-bit 素数需要约 15–18 个（首批 6 + 多批 extra）；FLINT 用 59-bit 素数（`flint/src/nmod_mat.h:431` `NMOD_MAT_OPTIMAL_MODULUS_BITS = FLINT_BITS-5`），约 8–10 个。**素数数量本身就是约 2×**，且 zym 的 extra 批在 n<64 时还是串行。

**n=64 的 divisor 路径**（`det.rs:204,227-308`）用 `solve_dixon` 求一个 ±1 右端的公共分母，再用 59-bit 素数 CRT 商。这里用的是 `det_mod_prime_u64`，n<192 走 **unblocked**（`det.rs:573-579,581-582`），而 unblocked 的每个主元求逆是 `m.pow(pivot, p-2)`（`det.rs:716`）——59-bit 指数约 90 次模乘；blocked 版本（用 `m.inv` + 延迟归约）只在 n≥192 才启用。

**solve 的派发**（`crates/zym-linalg/src/dense/solve.rs`）：

```rust
// solve.rs:16-23
CRAMER_MAX = 3;
FFLU_MAX = 4;
MULTI_MOD_ALWAYS_MAX = 20;
```

`n=8` 因此走 `solve_multi_mod`。r6 的 A/B 里 zym 自己的 fflu 在 n=8 是 0.0741 ms，而 FLINT 的 fflu 约 0.005–0.009 ms；`FFLU_MAX=4` 是“因为自家 fflu 慢”而做的局部最优选择，不是 FLINT 的算法拐点。n=32/64 走 Dixon；`Lu59::factor` 用 `pow_mod_u64(diag, p-2)` 求逆（`solve.rs:655-657`），内部 `mul_mod_59` 是 128-bit `%`（`solve.rs:730-733`），每元素一次硬件除法。

### 3.3 FLINT 的实现

**FLINT 的 Bareiss 就是 fflu**，且有一个真正的 128-bit 快路径（`flint/src/fmpz_mat/fflu.c:21-180`）：

```c
/* fflu.c:28 */
int small = FLINT_ABS(mbits) <= SMALL_FMPZ_BITCOUNT_MAX;   /* 62 bits */

/* fflu.c:73-105：小路径 */
smul_ppmm(p1h, p1l, *E(j,k), *E(pivot_row,pivot_col));
smul_ppmm(p2h, p2l, *E(j,pivot_col), *E(pivot_row,k));
sub_ddmmss(p1h, p1l, p1h, p1l, p2h, p2l);
...
udiv_qrnnd_preinv(quo, rem, ..., uden << norm, dinv);      /* 预逆除法 */
...
/* 只有 p1h >= uden 或 p1l > COEFF_MAX 时才切到 fmpz */
```

也就是说，FLINT 不在入口用“最终行列式上界”拒绝快路径，而是**逐步用实际的 128-bit 中间值判断**；只要当前这一步没溢出，就继续在寄存器/内联 fmpz 里做。大路径才用 `fmpz_divexact`（`fflu.c:136-140`），它是**精确除法**，不做 gcd。

**FLINT 的模 LU**：`nmod_mat_lu` 按模数位数选 `nmod_mat_lu_classical` / `classical_delayed` / `recursive`（`flint/src/nmod_mat/lu.c:28-56`）。`classical_delayed` 用 Lemire/Barrett 延迟归约，主元逆用 `nmod_inv`（扩展 gcd），行更新每元素只做一次乘+一次条件减（`lu_classical_delayed.c:18-130`）。FLINT 的 modular det 用 59-bit 素数（`det_modular_given_divisor.c:72`）。

### 3.4 根因排序

| # | 根因 | 影响 | 证据 |
|---:|---|---|---|
| 1 | `det_bareiss_i128` 的 **先验 120-bit 界**把 n=8/16 拒绝掉 | det n=8/16 直接掉进最慢路径 | `det.rs:129-135`；n=8 界 129>120 |
| 2 | 通用 `Coeff8` 大数路径：深拷贝 + 有理 gcd + append-only arena | 每个中间值 2–4 次分配；FLINT 是 in-place `fmpz` | `coeff/mod.rs:258-271`、`bigint.rs:71-103,141-184,280-289` |
| 3 | `n>=32` 的 6/8-prime 批在 n<64 时串行 | n=32/48 没有 16 线程收益 | `simd_lu.rs:396,460-478` |
| 4 | 59-bit LU 在 n<192 用 Fermat 求逆 + 逐元素 `%` | n=64/96/128 的 59-bit 分支常数因子大 | `det.rs:573-582,700-735`；`solve.rs:655-657,730-733` |
| 5 | `FFLU_MAX=4` 把 n=8 推给 multi-mod | solve n=8 比 FLINT 的 fflu 慢 | `solve.rs:16-23` |

### 3.5 改进方案

**P0-1：把 Bareiss/FFLU 的 128-bit 快路径改成“动态溢出”而非“先验界”**

- 位置：`det_bareiss_i128`（`det.rs:115-162`）、`solve_fflu`（`solve.rs:75-140`）。
- 做法：去掉 `bound_bits > 120` 的入口拒绝；在每一行/每个元素用 `checked_mul/checked_sub/checked_div`，`None` 时才把该子矩阵升级到通用路径（或部分升级：只把溢出的行放到大数缓冲）。FLINT 的 `small` 标志是同一思想：一旦实际超出 128-bit 才切走（`fflu.c:73-105`）。
- 注意：Bareiss 的 `prev` 除法是精确的；升级后要提供 `div_exact`，而不是有理除法。
- 预期：n=8/16 det 从 12–25× 降到约 1–2×；n=8 solve 从 3.5–5× 降到约 1×。
- 验证：在 `det.rs` 现有 `blocked_59bit_matches_scalar` 之外，增加“i128 路径 vs 通用路径”的随机差分测试（覆盖会触发中途溢出的矩阵）。

**P0-2：给 `Coeff8`/`BigVal` 增加精确整数快路径与就地运算**

- 位置：`Coeff8::add/mul/div`（`coeff/mod.rs:373-445`）、`BigVal`（`bigint.rs:57-228`）、`BigArena`（`bigint.rs:240-315`）。
- 做法：
  1. `den == 1` 时直接做 `Integer` 的 `add/sub/mul`，跳过 `from_parts` 的 gcd；`div` 用 `Integer::div_exact`（或 malachite 的 `DivExact`）。
  2. 提供 `BigVal::add_ref(&self, &Self)` / `mul_ref`，避免 `to_bigval` 的 `.clone()`；`Coeff8` 的大数分支用 `big.with(...)` 借用，不要先克隆。
  3. 对 Bareiss/FFLU 这类“批量整数中间值”场景，使用 **局部 `Vec<Integer>` / `Vec<BigVal>` 工作区**，每步原地更新，结束时只把最终结果 `demote`/`push` 一次；不要让每个临时值都进全局 `BigArena`。
  4. 如果短期不改内核签名，至少把 `to_bigval` 的深拷贝改成 `Arc<BigVal>` + 借用，减少一次大数复制。
- 预期：大数系数 det/expand/MNA 的常数因子 2–5×；与 P0-1 叠加后小矩阵可接近 FLINT。
- 风险：`Coeff8` 的规范表示（小整数/小有理/大数）必须保持唯一；需要差分测试与 `content_eq/hash_content` 测试。

**P0-3：n=24–64 的素数批次并行**

- 位置：`zym-gpu/src/simd_lu.rs:396` 的 `PARALLEL_LU_MIN_DIM = 64`。
- 做法：把阈值降到约 24（或按 `np * n^3` 的工作量判断）；`det_mod_batch_simd` 已经用 `par_iter().map_init` 按素数并行（`simd_lu.rs:460-468`），只需让 n=32/48 进入该分支。
- 额外：`eliminate_unblocked` 每列分配 `pivot_vals` 的问题改成复用缓冲；`MontFp::inv` 对 30-bit 素数可预计算/用扩展 gcd 替代 Fermat 幂。
- 预期：n=32/48 的 16t det 从 0.566/1.465 降到约 0.15–0.4 ms（接近 FLINT 0.122/0.454）；1t 不受影响。
- 风险：Rayon 在 8 个任务、每任务约 10–40 µs 时调度开销可能吃掉部分收益；需要在 n=24/32/48 上做 A/B。

**P1-1：59-bit LU 重用 blocked 内核**

- 位置：`det_mod_prime_u64`（`det.rs:573-579`）、`det_mod_prime_u64_blocked`（`det.rs:591-697`）、`Lu59`（`solve.rs:635-728`）。
- 做法：把 `BLOCKED_U64_MIN_DIM` 从 192 降到约 24–32；用 `Nmod::inv`（扩展 gcd）替代 `m.pow(pivot,p-2)`；`Lu59` 的 `mul_mod_59` 改成 Montgomery/Barrett 预逆 + 延迟归约，或直接复用 blocked 的行更新。
- 预期：n=64/96/128 的 det 与 n=32/64 的 solve 1.3–2×。
- 验证：现有 `blocked_59bit_matches_scalar` 已覆盖 n=2/17/64/192/200，可以扩展 n=24…160。

**P1-2：恢复 FLINT 的 solve 阶梯**

- 位置：`FFLU_MAX` / `MULTI_MOD_ALWAYS_MAX`（`solve.rs:16-23`）。
- 做法：在 P0-1 修好 fflu 后重新测 crossover；目标是 n≤15 走 fflu（FLINT 的阈值），n>15 再按 `2*cols >= n` 选 multi-mod/Dixon。
- 预期：solve n=8 与 FLINT 持平；n=16 不再依赖 multi-mod。
- 风险：当前 r6 的 crossover 表是“zym 的 fflu 慢”测出来的，不能直接沿用；必须重测。

---

## 4. 差距二：精确多项式乘法

### 4.1 实测

| 场景 | zym 16t | zym 1t | 最佳参考 | 倍数 | 备注 |
|---|---:|---:|---|---:|---|
| `fateman_z` d=8 | 0.651 | 0.650 | FLINT 0.128 | 5.1× | 495×495 对，4845 输出项 |
| `fateman_z` d=10 | 1.263 | 2.134 | FLINT 0.428 | 3.0× | 1001² 对 |
| `fateman_z` d=12 | 2.181 | 6.315 | FLINT 1.451 | 1.50× | 1820² 对 |
| `fateman_z` d=14 | 4.436 | 17.06 | FLINT 3.868 | 1.15× | 3060² 对 |
| `univar_mul_z` 100 | 0.0039 | 0.0040 | FLINT 0.0025 | 1.55× | KS |
| `univar_mul_z` 500 | 0.0260 | 0.0259 | FLINT 0.0148 | 1.76× | KS |
| `univar_mul_z` 2000 | 0.142 | 0.128 | FLINT 0.0846 | 1.68× | sd_ntt（≥1400） |

11-21 同会话复核（zym vs FLINT）：

| 场景 | zym | FLINT | 倍数 |
|---|---:|---:|---:|
| `fateman_z` d=8 | 0.904 | 0.161 | **5.6×** |
| `fateman_z` d=10 | 1.364 | 0.588 | 2.3× |
| `fateman_z` d=12 | 3.024 | 1.871 | 1.62× |
| `fateman_z` d=14 | 5.691 | 7.265 | 0.78×（zym 更快） |
| `univar_mul_z` 100 | 0.0090 | 0.00344 | **2.6×** |
| `univar_mul_z` 500 | 0.0363 | 0.0203 | 1.79× |
| `univar_mul_z` 2000 | 0.206 | 0.117 | 1.76× |

结论：**精确 array 内核在小/中规模稳定落后 1.6–5.6×；到 d=14 已经接近或反超**。这说明差距主要是常数因子/固定开销，而不是算法复杂度。

### 4.2 zym 的精确 array 实现

`mul()` 的精确路由（`crates/zym-poly/src/mul/mod.rs:75-102`）：

```text
nvars==1 且 min>=1400 → sd_ntt
nvars==1 且 min>=32   → KS（univar_ks）
min<20 || max<50      → 单线程 Johnson
array_eligible        → mul_array
min>=512              → 4t 线程 Johnson
否则                  → Johnson
```

`fateman_z` 是 4 变量 DegRevLex，`min=495/496`，`array_eligible` 为真，走 `mul_array` → `mul_array_degree_sliced` → `degree_sliced_i128`（`crates/zym-poly/src/mul/array.rs:948-965,862-946`）。

关键实现：

```rust
// array.rs:901-911（内层循环）
for &ai in ag {
    let ca = a_small[ai as usize];                 // i128
    let abase = plan.a_inner[ai as usize] as usize; // u32 -> usize
    for &bj in bg {
        let idx = abase + plan.b_inner[bj as usize] as usize;
        match dense[idx].checked_add(ca * b_small[bj as usize]) {
            Some(v) => dense[idx] = v,
            None => return None,
        }
    }
}
```

问题：

1. **i128 累加器**：每个稠密单元 16 B；FLINT 的小系数 array 用 `slong`（8 B）或 2/3 字。Fateman d=8 的系数最大只有 C(8,4)² 量级，完全不需要 i128。
2. **每对 `checked_add`**：内层循环带一个分支；FLINT 的 `_fmpz_mpoly_addmul_array1_slong1` 是裸 `+=`（`flint/src/fmpz_mpoly/mul_array.c:43-79`）。
3. **无 128×128 分块**：FLINT 用 `BLOCK=128` 把输入项分块，提高 cache 局部性（`mul_array.c:26,43-79`），并带 `PUSH_OPTIONS / OPTIMIZE_UNROLL_LOOPS`（`:18-19`）。zym 是整块 scatter。
4. **`SLICE_PAIRS_PER_CHUNK = 200_000`**（`array.rs:428`）：d=8 只有 245k 对，`chunk_count` 算出 1 个 chunk（`array.rs:688-698`），**完全单线程**；d=10 才 5 个 chunk。这会放大固定开销。
5. **输出扫描**：`emit_degree_slice` 对每个输出 degree 扫描整个 `inner_volume`（`array.rs:704-714`）；精确路径没有 nmod 路径的 touched-bitmap 自适应发射。对 d=8 这可能不是主因，但随 degree 数增长会线性放大。
6. **索引换算**：`a_inner`/`b_inner` 是 u32，内层每次 `as usize`；`emit` 里对每个非零格做 `idx / strides[t] % bounds[t]`（`array.rs:920-925`），有除法。

### 4.3 FLINT 的精确 array 实现

- 路由：`fmpz_mpoly_mul` 先算 `max_fields`，`min_length<20 || max_length<50` 走 Johnson，否则 `_try_array_DEG`/`_try_array_LEX`（`flint/src/fmpz_mpoly/mul.c:230-340`）。
- 内核：`_fmpz_mpoly_addmul_array1_slong1` 处理“系数和单字指数”的情况，`slong` 累加，128×128 分块，裸 `+=`（`flint/src/fmpz_mpoly/mul_array.c:18-79`）；还有 `slong2`/`slong`/`ulong` 等按系数位宽选择的内核。
- 系数：`fmpz` 62-bit 内联；只有超出 62-bit 才走 mpz。

### 4.4 一元 KS / sd_ntt

`univar_mul_ks`（`crates/zym-poly/src/mul/univar_ks.rs:192-262`）：

1. `densify` 把系数读成 `Vec<i64>`；
2. 计算位宽 `width_bits = bits_a + bits_b + log2(min_len) + 2`，再按 8 位对齐；
3. `pack_signed` 用 `Vec<i128>` 逐位写 `Vec<u64>` limbs，再 `Natural::from_owned_limbs_asc`（`:93-134`）；
4. `pa * pb` 走 malachite `Integer`；
5. `take_digit` 逐个抽基 `2^width` 数字（`:146-186`），每次有跨 limb 的读/清位和进位。

FLINT 的 `fmpz_poly_mul` 用 `fmpz_poly_mul_KS` + GMP `mpn_mul`；大尺寸时 `flint_mpn_mul` 会切到 `fft_small`（`flint/src/mpn_extras/mul.c:45-105`）。zym 的 50-bit FMA `sd_ntt` 已经比早期快很多（r6：131072-bit transform 0.579–0.605 ms vs malachite 0.437–0.473 ms），但仍比 malachite 慢，所以 bigint 钩子被回退；`UNIVAR_SD_NTT_MIN_LEN=1400`（`mul/mod.rs:82`）是在当前内核下测出的局部最优。

### 4.5 根因

| # | 根因 | 影响 |
|---:|---|---|
| 1 | 精确 array 用 i128 单元 + `checked_add` + 无分块 | 每对 2–3× 慢于 FLINT 的 slong 裸加 |
| 2 | d=8 只切 1 个 chunk | 小规模没有并行，固定开销全暴露 |
| 3 | degree-sliced 精确路径按 degree 扫全 inner volume | 稀疏输出多扫很多空单元 |
| 4 | KS 打包/解包有 i128 中间数组和逐位操作 | len=100–500 的固定开销 |
| 5 | malachite 大数乘法慢于 GMP/fft_small | len≥1400 的 sd_ntt/KS 都受限 |
| 6 | `pow_poly` 反复乘稀疏基（见 §7） | `rules_expand` 不走 array |

### 4.6 改进方案

**P0-4：精确 array 内核改成 i64 累加 + 分块 + 无分支**

- 位置：`degree_sliced_i128`（`array.rs:862-946`）、`lex_sliced_i128`（`array.rs:268-342`）、`mul_array` 的 `small_inputs` 分支（`array.rs:1116-1207`）。
- 做法：
  1. 先估计 `max|a| * max|b| * min_len`；若 `< 2^63-1`，用 `Vec<i64>` 累加器，内层直接 `dense[idx] += ca * cb`。溢出风险用一次预算判断，不要在每对检查。
  2. 如果预算超 i64，再用 i128；如果超 i128，才走 `Coeff8` 通用路径。
  3. 仿 FLINT 的 `BLOCK=128`，对 `a` 与 `b` 的项做双层分块，提升 L1/L2 命中。
  4. 把 `a_inner/b_inner` 预展开为 `usize`（或一次 `u32` 加法后直接索引），去掉内层 `as usize`。
  5. 精确路径也加 touched bitmap（nmod 路径已有，`array.rs:739-744,817-836`），只在稀疏 slice 上发射非零格。
- 预期：d=8–12 的 fateman_z 2–4×；d=8 从 5.6× 降到约 1.5×。
- 风险：i64 预算必须保守；需要在接近 `2^63` 的随机 fixture 上验证溢出回退。

**P0-5：小规模 chunk 粒度**

- 位置：`SLICE_PAIRS_PER_CHUNK`（`array.rs:428`）、`DegreeSlicePlan::chunk_count`（`:688-698`）。
- 做法：按“每线程至少 32k–64k 对”切，而不是固定 200k；同时保留一个单线程阈值，避免 d=8 的 Rayon 开销大于收益。d=8 的 245k 对在 16 线程下每线程只有 15k 对，可能不划算；真正的收益应来自 P0-4 的单线程内核。
- 预期：d=10–12 的 16t 再多 1.2–1.5×；d=8 不强求并行。

**P1-3：KS 打包优化 + sd_ntt 内核**

- 位置：`pack_signed`/`take_digit`（`univar_ks.rs:93-186`）、`UNIVAR_SD_NTT_MIN_LEN`（`mul/mod.rs:82`）、`crates/zym-poly/src/fft/sd_ntt.rs`。
- 做法：
  1. `width <= 64` 时直接用 `u64` limb 写入，不要 `Vec<i128>` 数字数组；宽度按 32/64 对齐，减少跨 limb 分支。
  2. `take_digit` 对 `width` 是 8/16/32/64 的常见情况做专用路径。
  3. sd_ntt 继续走 r6 的方向：radix-4 融合、FMA 双精度 Barrett、减少每次归约的修正；r6 记录 transform 已到 FLINT 的约 2.5×，目标是先把 crossover 从 1400 降到约 500–800。
  4. 如果纯 Rust 长期无法追上 GMP，KS 路径可考虑可选 GMP 后端（见 §5）。
- 预期：len=100/500 的 univar 1.3–1.8×；len=2000 随 sd_ntt 1.2–1.5×。

---

## 5. 差距三：大整数乘法与 GCD

### 5.1 实测

| 场景 | zym | FLINT | GMP | 倍数（vs 最佳） | 数据 |
|---|---:|---:|---:|---:|---|
| `bigint_mul` 1024 | 0.00031 | 0.00020 | 0.00018 | 1.73× | r6 |
| `bigint_mul` 16384 | 0.0205 | 0.0128 | 0.0118 | 1.85× | r6 |
| `bigint_mul` 131072 | 0.456 | 0.187 | 0.190 | 2.44× | r6 |
| `bigint_gcd` 1024 | 0.00058 | 0.00062 | 0.00056 | ~1.0×（zym 略快/持平） | r6 |
| `bigint_gcd` 16384 | 0.00353 | 0.00296 | 0.00295 | 1.19× | r6 |
| `bigint_gcd` 65536 | 0.0148 | 0.0106 | 0.0106 | 1.40× | r6 |

11-21 同会话复核：`bigint_mul` 16384/131072 分别约 2.9×/2.4×；`bigint_gcd` 65536 约 1.39×，16384 当前反而 zym 更快。方向一致，但绝对比值受主机频率影响。

### 5.2 实现差异

- zym：`BigVal` 用 `malachite-nz` 的 `Integer`（`bigint.rs:1-10,57-228`）。malachite 0.4 里有 port 自 GMP 的 FFT/Toom 代码，但常数因子和阈值不如系统 GMP/FLINT 的手调汇编。
- FLINT：`fmpz_mul` 先用自家 basecase/Toom22，再 `flint_mpn_mul` → GMP `mpn_mul` 或 `fft_small`（`flint/src/fmpz/mul.c:20-140`、`flint/src/mpn_extras/mul.c:45-105`）。`fft_small` 是 50-bit FMA 浮点 NTT，专为 10^3–10^5 limb 优化。
- GMP：系统级手写汇编 + FFT，131072-bit 约 0.19 ms。
- zym 的 `sd_ntt` 已经是同类 50-bit FMA NTT，但 r6 记录 131072-bit 仍需 0.579–0.605 ms（优化后），比 malachite 的 0.437–0.473 ms 慢，所以 `BigVal::mul` 仍走 malachite（`bigint.rs:160-164` 注释）。

### 5.3 改进方案

**P1-4：50-bit FMA NTT 继续压到可接入 bigint**

- 目标：131072-bit 乘法 < 0.40 ms（至少先赢 malachite），最终 <0.25 ms 才谈得上接近 FLINT/GMP。
- 手段：radix-4 融合（r6 已做）、减少每蝶形归约次数、twiddle 复用、避免 `Vec` 临时；FFT 的 16-bit 单素数分块与进位传播是主要常数项（见 r6 Exp 5）。
- 风险：r6 已记录 AVX-512 在 Zen 4 上因 double-pump 反而慢；不要重复这条路线。

**P2-1：可选 `gmp-accel` 后端（设计已预留）**

- `docs/design.md` 第 575 行附近已经写明：默认 malachite 保证 wasm，`#[cfg(feature = "gmp-accel")]` 可选 `rug`/GMP。
- 做法：在 `BigVal` 的 `add/mul/div/gcd` 与 `BigArena` 的 push/get 上做后端 trait；native + 启用 feature 时走 GMP，wasm 仍 malachite。
- 收益：131072-bit 乘法从 2.4× 降到约 1.0–1.1×；GCD 也随 GMP 降低；精确线代的大数系数间接受益。
- 风险：引入 C 依赖、破坏“核心零 FFI”；必须是 optional、默认关闭，并保持 CI 的 wasm 构建不受影响。

**P2-2：GCD 的常数因子**

- malachite 已 port HGCD/Lehmer，1.19–1.40× 主要是常数因子；若不做 GMP 后端，可优先检查：
  - 输入规模 16k/64k bit 的 `Natural::gcd` 是否走 HGCD 而非 binary；
  - 是否在 `Coeff8::gcd` 里先 `to_integer` 产生额外克隆（`coeff/mod.rs` 的 `gcd` 分支）；
  - `BigArena` 的读写锁/Arc 在 gcd 路径上是否可绕过。

---

## 6. 差距四：GCD / 平方自由分解

### 6.1 实测

| 场景 | zym | FLINT | Symbolica | 结论 |
|---|---:|---:|---:|---|
| `gcd_z` small | 0.0207 | 0.0791 | — | zym 快 3.8× |
| `gcd_z` medium | 0.0496 | 0.183 | 0.0446 | zym 仅慢 Symbolica 1.11×，远快 FLINT |
| `gcd_zp` small | 0.0287 | 0.0251 | — | 约 1.14× |
| `gcd_zp` medium | 0.0544 | 0.0542 | 0.0311 | **慢 Symbolica 1.75×**，与 FLINT 持平 |
| `squarefree_z` | 0.0175 | 0.0073 | — | **慢 FLINT 2.4×** |

### 6.2 实现差异

- zym：`zym-factor` 实现 Brown + Zippel-v1 + Yun；模路径用 **30-bit 素数**；Zippel 有支持锁定 + Newton，但**没有** Zippel-2/BMA、没有多元 Hensel GCD、没有子结果式 PRS、不输出余因子；`gcd_info` 的 `zippel_time=0.3456` 是 FLINT 的逐字移植，但丢掉了 FLINT 的 `eblend`/`iblend` 混合因子；变量置换/主变量选择未做（`docs/compare/README.md` §5.7）。
- FLINT：`fmpz_mpoly_gcd_brown` / `_zippel` / `gcd_hensel` / `gcd_subresultant`，Brown 用 **64-bit 素数**，有完整的变量排序与 gcd_info 代价模型。
- Symbolica：算法组合非常全：`heuristic_gcd`、`gcd_hu_monagan`、`gcd_hu_monagan_bivariate`、`gcd_zippel`、`gcd_shape_modular`、`gcd_multiple`（`symbolica/src/poly/gcd.rs:4084-4140,6802-6860,7747-7790`）。它会在不同输入形状上选不同算法，所以 3 变量 medium 的 1.75× 不奇怪。

### 6.3 改进方案

**P1-5：把 Brown 的素数从 30-bit 换成 59/64-bit**

- 位置：`crates/zym-factor/src/brown.rs`、`gcd_dispatch.rs`。
- 理由：同样的 CRT 精度，30-bit 需要约两倍素数轮数；FLINT 的 Brown 用 64-bit。
- 预期：`gcd_zp` medium 与 `gcd_z` 的常数因子 1.2–1.5×；需与 Zippel 的 30-bit 路径统一评估。

**P1-6：补算法组合（按投入产出排序）**

1. **变量置换/主变量选择**：FLINT `mpoly_gcd_info` 按次数/稀疏度排序变量；zym 固定最后一个生成元（`docs/hardening-audit-2026-11-19.md` §6.1）。
2. **`gcd_info` 的 eblend/iblend**：目前只保留了 0.005/0.004 系数。
3. **启发式 GCD + 双变量 Hu-Monagan**：对 3 变量 medium 这种“稀疏但不大”的输入，可能直接绕过 Zippel。
4. **Zippel-2/BMA**：FLINT 的 `fmpz_mpoly_gcd_zippel2` 目前完全缺失。
5. **多元 Hensel GCD**：当前 `hlift_quartic2` 只做一元两因子，且不在 GCD 路径上；FLINT 的 `gcd_hensel` 是多元递归。
6. **余因子输出**：`gcd_z` / `gcd_zp` 不输出 cofactor，限制了上层复用。

**P2-3：`squarefree_z` 的小双变量快路径**

- 位置：`crates/zym-factor/src/factor.rs:34-120`。
- 现状：`factor_squarefree` 先 `clear_denominators` + `content_and_pp`，再对每个变量求偏导并调用通用 `gcd`；对 `2*(x+y)^2*(y+1)` 这种极小输入，通用 GCD 派发/分配占主导。
- 做法：对 `nvars<=2` 且项数很小的情况走专用的双变量/一元 Yun；避免对已 primitive 的输入再做 content/clear 的拷贝。
- 预期：`squarefree_z` 从 2.4× 降到约 1.2×。

---

## 7. 差距五：`expand` 与 `diff`

### 7.1 `expand`：实测与实现

p4.1（2026-11-21，优化后的 zym）：

| 场景 | zym 16t | zym 1t | SymEngine | Symbolica | 倍数（vs 最佳） |
|---|---:|---:|---:|---:|---:|
| `(1+x+y+z)^8` | 0.227 | 0.219 | **0.092** | 0.122 | **2.47×** |
| `(1+x+y+z)^12` | 0.723 | 0.714 | **0.330** | 0.396 | **2.19×** |

11-21 复核当前二进制：0.221 / 0.731，与 p41 一致。

**zym 的实现**：

- `expand` 的纯多项式路径（`crates/zym-rules/src/algebra.rs:204-235`）调用 `MPoly::from_dag`，再 `to_dag`。
- `MPoly::from_dag` 对每个 `Mul` 节点直接 `mul_johnson`（`crates/zym-poly/src/mpoly.rs:285-292`），对每个 `Pow` 调 `pow_poly`。
- `pow_poly` 对 `base.len() <= 8 && e <= 48` 选择“反复乘稀疏基”，用 `mul_johnson`（`mpoly.rs:757-785`）。`(1+x+y+z)^8` 的基只有 4 项，所以每一步都是 `min_len=4 < 20`，即使改走路由器也会选 Johnson。
- 非纯多项式路径走 `Rewriter::bottom_up` + `expand_mul`，每个部分积都用 `arena.mul` 重建规范节点（`algebra.rs:58-93`）。

**参考实现**：

- SymEngine 的 `ExpandVisitor` 用 `umap_basic_num` 累积 `(coeff, term)`，递归 `Add`/`Mul`/`Pow`，最后一次性 `Add::from_dict`（`symengine/expand.cpp:22-120,448-458`）。它**不构造中间 Add/Mul 节点**。
- Symbolica 的 `expand_via_poly` 直接转成多项式并 `flatten`（`symbolica/src/expand.rs:120-190`）。

**根因**：`pow_poly` 的“稀疏基反复乘”是在 Johnson 代价模型下测出的局部最优；它让每一步都停留在 `min<20` 的 Johnson 分支，错过了 array 内核。SymEngine/Symbolica 用的是“由多项式引擎做平衡乘法/字典累积”，没有这个中间节点税。

### 7.2 `diff`：实测与实现

| 场景 | zym | Symbolica | 倍数 | 数据 |
|---|---:|---:|---:|---|
| `diff_nested` 一阶 | 0.00567 | 0.00337 | 1.68× | p4 |
| `diff_nested` 二阶 | 0.0388 | 0.0128 | 3.04× | p4 |
| `jacobian_5var` | 0.0815 | 0.0569 | 1.43× | p4 |

p4 同时记录：二阶 diff 相对上一版 zym **12.88 → 38.79 µs（3.01× 回归）**。p41 没有处理 diff，说明这是独立的回归/热路径问题。11-21 复核当前二进制：一阶 0.00946、二阶 0.0302，绝对值受主机影响，但仍是 Symbolica 的 2–3×。

**zym 的实现**：

- `diff_node` 对 `Mul` 的每个子节点构造一个“删掉该子节点再追加其导数”的 `Vec<ExprId>`，然后 `arena.mul`（`crates/zym-rules/src/diff.rs:52-80`）。对 k 元 Mul，这是 k 次完整重建。
- `diff_in` 把结果和所有中间节点都 intern 到 `RegionKind::Base`（`diff.rs:200-202`），没有 scratch 作用域；中间 DAG 永不回收。
- `Pow` 分支每次都重建 `e-1`、`pow`、`mul`（`diff.rs:81-112`）。
- Symbolica 的 `derivative_with_ws_into` 在 `Workspace` 里就地构造 Atom，最后每个节点 `normalize` 一次（`symbolica/src/derivative.rs:38-140,220-330`），没有全局 arena 的 interning 税。

**根因**：

1. **没有 scratch**：中间导数节点全部留在 Base region。
2. **Mul 的 k 次重建**：可以复用“前缀积/后缀积”，或先收集项再一次性 `add`。
3. **二阶回归**：p4 记录的是 zym 自身 3× 变慢，可能来自最近的 canonical fast path、ScratchScope 或 CPE/规则改动；需要用 `diff_nested` 的 order-1/2 做 build 级别的 bisect。

### 7.3 改进方案

**P0-6：`pow_poly`/`from_dag` 接入乘法路由器，并让 `pow_poly` 重新选策略**

- 位置：`mpoly.rs:285-292,757-785`。
- 做法：
  1. `from_dag` 的 `Mul` 分支改调 `crate::mul::mul(acc, cp, arena)`（模路径用 `mul_nmod`）。
  2. `pow_poly` 不再固定“稀疏基反复乘”；用 `array_eligible`/volume/pairs 做代价判断：
     - 如果平衡二分的中间结果会进入 array 区间（`min>=20 && max>=50 && fill<10`），用二分 + `mul()`；
     - 只有当所有中间结果都会被路由器判为 Johnson 时，才用稀疏基反复乘。
  3. `pow_poly_nmod` 同样接 `mul_nmod`。
- 预期：`expand` d=8/12 从 2.2–2.5× 降到约 1.0–1.3×；同时改善 `cancel`、`factor_squarefree_expr` 等所有走 DAG→MPoly 的路径。
- 风险：`pow_poly` 的当前启发式是 r6/p41 测过的；需要保留 A/B 开关，并在 `(1+x+y+z)^8/12`、Fateman、稀疏基上验证。

**P0-7：`diff` 用 scratch + 项累积**

- 位置：`diff.rs:52-80,181-202`。
- 做法：
  1. `diff`/`jacobian` 入口加 `ScratchScope`，中间节点进 Scratch，最终结果 `promote_to_base`。
  2. 对 `Mul`：用前缀积/后缀积，一次构造 k 个项；或先收集 `(coeff, factors)` 再用一次 `arena.add`。
  3. 对 `Pow` 的整数指数：避免每次重建 `e-1` 的 `Pow` 节点，可缓存 `b^(e-1)`。
  4. 对 `Mul` 中系数为常数的因子：直接乘系数，不重建整个因子列表。
  5. 用 p4 的 `diff_nested` 做 order-1/2 回归 bisect，定位 12.88→38.79 µs 的改动。
- 预期：一阶 1.3–1.7×；二阶 1.5–2×，并恢复/超过 p4 之前的 12.9 µs。
- 风险：scratch 的生命周期需要与 `diff` 结果的所有权配合；`ScratchScope` 已经在 expand/cancel 使用，可复用同一机制。

---

## 8. 差距六：JIT 单线程与批量求值回归

### 8.1 实测

p4（优化后的 zym，2026-11-21）：

| 场景 | zym 16t | zym 1t | 最佳参考 | 结论 |
|---|---:|---:|---|---|
| `jit_eval_medium` 65,536 | 2.374 | 4.302 | NumPy 3.799 | 16t 快 1.6×；**1t 慢 1.13×** |
| `jit_eval_medium` 1,000,000 | 15.39 | 67.45 | NumPy 89.43 | 16t/1t 都快 |
| `jit_eval_large_dag` 65,536 | 4.096 | 16.19 | Symbolica 6.552 | 16t 快 1.6×；**1t 慢 2.47×** |
| `jit_eval_large_dag` compile | 0.234 | 0.186 | Symbolica 3.896 | zym 快 16.6× |

p41 的 1t 大 DAG 优化后为 13.00 ms（16t 3.727），仍比 Symbolica 6.55 慢约 2.0×。11-21 当前二进制：65k 16t 2.07 / 1t 4.31；1M 16t 26.6 / 1t 65.2。**65k 的 16t 回归仍在**（历史 0.90 ms → 2.07–2.37 ms）。

p4 同时记录：medium 65,536 从 0.901→2.374 ms（2.63× 慢）、1M 从 6.119→15.39（2.51× 慢）、large-DAG eval 从 1.878→4.096（2.18× 慢）。NumPy 在同轮保持平直，所以这不是单纯的主机漂移。

### 8.2 实现差异

- zym：`eval_batch`（`crates/zym-jit/src/simd_eval.rs:108-155`）按 `PAR_CHUNK=4096` 分块，每个点在 AVX2 8-lane 内核里逐条指令从 `scratch[slot]` 读/写；`run_range` 先尝试 `eval_range_avx2`（`:378-520`），否则 `wide::f64x4`。
- CPE + slot reuse 把 large DAG 的指令从 737 降到 525、slot 从 459 降到 216；编译时间从 3.011 ms 降到 0.234 ms。
- p4 观察到**指令数没变**（525/216）但 eval 变慢，说明问题在机器码调度/访存局部性，而不是 lowering 的指令数。
- 参考：NumPy 的 `lambdify` 用向量化数组；Symbolica 的 `ExpressionEvaluator<f64>` 用其自己的 IR/求值器。两者都没有 zym 的“每指令 scratch load/store”那么重。

### 8.3 改进方案

**P1-7：对 JIT 批量内核做 A/B 与调度恢复**

- 位置：`crates/zym-jit/src/simd_eval.rs:378-520`、`crates/zym-jit/src/cpe.rs`、`crates/zym-jit/src/ir.rs` 的 slot 分配。
- 步骤：
  1. 用现有 `CompileOptions` 的 CPE 开关 + slot-reuse 变体，对同一 large DAG / medium fixture 做 **eval** 的 2×2 A/B（目前只有 compile 的 nocpe/noreuse 数据）。确认是 CPE 重排、slot 复用还是内核调度导致。
  2. 对 8-lane 内核做 profile：看 `scratch` 的 load/store 是否占主导；对连续的 `FmaAcc`/`Mul`/`Add` 链尝试寄存器内融合（相邻指令的 dst 只被下一条使用时不落 scratch）。
  3. 检查 `PAR_CHUNK=4096` 在 65k 点、40 指令的 medium 程序上是否切得太碎（16 个 chunk，每个 4096 点）；可尝试 8192/16384 或动态 chunk。
  4. 恢复 p4 之前 medium 65k 的 0.90 ms 水平；目标 1t 65k ≤ 3.8 ms（NumPy 持平），large-DAG 1t ≤ 8 ms。
- 风险：寄存器融合会增大内核复杂度；先用 A/B 确认瓶颈，不要盲目改。

---

## 9. 跨子系统根因归纳

### 9.1 `Coeff8` 的小值设计是对的，大值路径是“二等公民”

`Coeff8` 的 8 B tagged 设计在表达式/小系数场景非常强（SymEngine 40 B + GMP 分配，gmpy2 40 B + limbs）。但一旦进入大数：

- `to_bigval` 深拷贝；
- `BigVal` 每次运算都新建多个 `Integer` 并做有理 gcd；
- `BigArena` append-only，临时值不回收；
- 精确除法没有 `div_exact` 快路径。

这四点共同解释了：

- `det_z` n=8/16 的 12–25×；
- `solve_q` n=8 的 3.5–5×（multi-mod + 大数重构）；
- 大系数 `expand`/MNA/因式分解的常数因子。

**这是最值得先修的一条**：它不需要改算法，只需要把“大数临时值”从“全局 arena 的持久对象”改成“局部工作区的可复用值”。

### 9.2 路由器被绕过

- `MPoly::from_dag` 的 `Mul` 直接用 `mul_johnson`（`mpoly.rs:285-292`）。
- `pow_poly` 直接用 `mul_johnson`（`mpoly.rs:757-785`）。
- `pow_poly` 的策略选择基于 Johnson 的代价，而不是 `mul()` 路由器的实际选择。

结果：`expand`/`cancel`/`factor_squarefree_expr` 这些“DAG→多项式”入口，即使 `mul()` 已经有 array/threaded/NTT，也用不到。

### 9.3 阈值是“自家慢内核”的局部最优

几个关键阈值：

| 阈值 | 当前值 | 位置 | 为什么是局部最优 |
|---|---:|---|---|
| `FFLU_MAX` | 4 | `solve.rs:20` | 自家 fflu n=8 要 74 µs，只能把 n=8 推给 multi-mod；FLINT 是 15 |
| `SIMD_LU_MIN_DIM` | 32 | `det.rs:197` | 30-bit SIMD 在 n<32 不划算；FLINT 的 59-bit LU 在 n=32 更快 |
| `PARALLEL_LU_MIN_DIM` | 64 | `simd_lu.rs:396` | n=32/48 的 6 个首批素数（及 extra 批）串行；r6 的 16t/1t 相同就是证据 |
| `BLOCKED_U64_MIN_DIM` | 192 | `det.rs:582` | n=64–128 的 59-bit 路径仍在用 Fermat 逆 + 非分块 |
| `UNIVAR_SD_NTT_MIN_LEN` | 1400 | `mul/mod.rs:82` | sd_ntt 在 len<1400 仍慢于 KS；如果内核提速，交叉点应下移 |
| `SLICE_PAIRS_PER_CHUNK` | 200k | `array.rs:428` | d=8 只有 245k 对，只切 1 个 chunk |

修内核后必须**重测这些阈值**；否则会把“新内核”继续按“旧内核”的拐点路由，收益被吞掉。

### 9.4 纯 Rust vs GMP/FLINT 的工程差距

- 大整数：malachite 是纯 Rust 的最好选择之一，但和 GMP 的手写汇编 + fft_small 仍有 1.4–2.4×。
- 模 LU：FLINT 的 delayed/recursive LU 是多年调优；zym 的 SIMD LU 在 n≥256 已经反超，但在 n=32–128 的常数因子仍大。
- 傅里叶：zym 的 30-bit NTT 已经领先 FLINT（`univar_mul_zp`），50-bit sd_ntt 接近但还没到 fft_small 的水平。

结论：**不必追求“所有路径纯 Rust 都赢 GMP”**。可选 `gmp-accel` + 在可赢的路径（模 p NTT、稀疏乘、GPU）上继续领先，是更现实的组合。

### 9.5 小 case 的固定开销

det n=8、solve n=8、squarefree_z、`rules_expand` 的小输入都受固定开销影响：

- `DenseMatrix` 的 `Vec<Coeff8>` 分配/复制；
- `BigArena` 的 `RwLock`/`Arc`；
- Rayon 的 chunk 调度；
- 通用 GCD 派发的 6 段过滤器；
- `MPoly::from_dag` 的 `HashMap<ExprId, MPoly>` memo。

这些在绝对值上只有几十 µs，但在小 n 的比值上会被放大。优先修“每元素”路径，再修“每次调用”的固定开销。

---

## 10. 改进路线图

### 10.1 P0：先做这几件，收益最大、风险最低

| # | 改动 | 文件/函数 | 预期 | 风险 | 验证 |
|---:|---|---|---|---|---|
| 1 | Bareiss/FFLU 改成动态 128-bit，去掉先验 120-bit 界 | `det.rs:115-162`、`solve.rs:75-140` | det n=8/16 从 12–25× 到 1–2×；solve n=8 到约 1× | 溢出回退必须完整 | i128 vs 通用随机差分；极端值 fixture |
| 2 | `BigVal` 整数快路径 + 借用/就地 + `div_exact`，批量内核用局部工作区 | `coeff/mod.rs:258-271,373-445`、`bigint.rs:57-228` | 大数系数路径 2–5× | 规范表示唯一性 | `content_eq`/`hash_content`/随机差分 |
| 3 | n=24–64 的 6/8-prime 批次并行；复用 `pivot_vals`；`MontFp::inv` 用扩展 gcd | `simd_lu.rs:396,460-478,557` | det n=32/48 的 16t 3–6× | Rayon 小任务开销 | n=24/32/48 的 16t/1t A/B |
| 4 | `pow_poly`/`from_dag` 接入 `mul()`/`mul_nmod()`，用路由器代价重选二分/稀疏基 | `mpoly.rs:285-292,757-785` | expand d=8/12 2.2–2.5× → 1.0–1.3× | 现有启发式需保留 A/B | `(1+x+y+z)^8/12`、Fateman、cancel |
| 5 | 精确 array：i64 累加 + 预算检查 + 128×128 分块 + touched bitmap | `array.rs:862-946,428,704-714` | fateman d=8–12 2–4× | i64 溢出预算 | 随机/极端系数差分 |
| 6 | `diff` 用 scratch + 前缀积/后缀积 | `diff.rs:52-80,181-202` | 一阶 1.3–1.7×，二阶 1.5–2× | scratch 生命周期 | `diff_nested` order-1/2；与 SymPy 数值比对 |

### 10.2 P1：内核升级与阈值重测

| # | 改动 | 文件/函数 | 预期 |
|---:|---|---|---|
| 7 | 59-bit LU 用 blocked + `Nmod::inv` + 延迟归约；降 `BLOCKED_U64_MIN_DIM` | `det.rs:573-582,591-735`、`solve.rs:635-733` | det n=64/96/128、solve n=32/64 1.3–2× |
| 8 | KS 打包直接写 limb；sd_ntt radix-4/FMA 减归约；下调 crossover | `univar_ks.rs:93-186`、`sd_ntt.rs`、`mul/mod.rs:82` | univar 1.3–1.8×；bigint 可能受益 |
| 9 | GCD：59/64-bit Brown、变量排序、eblend/iblend、启发式/双变量 Hu-Monagan、Zippel-2、Hensel | `zym-factor/src/{brown,zippel,gcd_dispatch,gcd_info,hensel}.rs` | gcd_zp medium 1.5×，squarefree 2× |
| 10 | JIT：CPE/slot-reuse 的 eval 2×2 A/B；寄存器融合；chunk 调参 | `simd_eval.rs:378-520`、`cpe.rs`、`ir.rs` | 恢复 medium 65k 0.9 ms 量级；1t 大 DAG 接近 Symbolica |
| 11 | 重测所有阈值（FFLU_MAX / MULTI_MOD_ALWAYS_MAX / SIMD_LU_MIN_DIM / PARALLEL_LU_MIN_DIM / UNIVAR_SD_NTT_MIN_LEN） | 对应常量 | 避免“新内核 + 旧拐点” |

### 10.3 P2：可选加速与工程收尾

| # | 改动 | 说明 |
|---:|---|---|
| 12 | `gmp-accel` feature（`rug`/GMP） | native 可选；wasm 默认 malachite；直接关闭 bigint 1.4–2.4× 差距 |
| 13 | 双变量 squarefree 快路径 | 避免通用 GCD 派发；`squarefree_z` 2.4× → ~1.2× |
| 14 | RREF/nullspace 的 fflu/多模拐点 | `nullspace_z` 1.4×，优先级低 |
| 15 | 真实 GPU 上重跑 NTT/sparse | 当前 WSL2 `dzn` 下 GPU NTT/sparse 慢于 CPU，不是跨库差距；不要为它改算法 |
| 16 | 跨库回归门禁 | 每个 release 记录同会话比值，而不是绝对毫秒；对 A 级场景设 `ratio <= target` 门禁 |

### 10.4 一句话优先级

> **先修“小矩阵 + 大数临时值”**（P0-1/2/3），再修“精确 array + expand 路由”（P0-4/5/6），最后做“59-bit LU / KS / GCD 组合 / JIT”这些内核级工作（P1）。大整数如果短期追不上，直接用可选 GMP 后端，不要把纯 Rust 的 wasm 约束当成所有平台的约束。

---

## 11. 不建议做的事 / 权衡

1. **不要默认引入 GMP/FLINT 绑定**。`docs/design.md` 明确核心层零 C/C++ 强绑定、wasm 开箱即用；`gmp-accel` 只应是 optional、默认关闭。
2. **不要为了小 n 把 30-bit SIMD 换成 59-bit 标量**而不先修 59-bit 内核。r6 的 A/B 已经显示 30-bit 在 n=48/96/128 的 16t 更好；正确做法是“并行 30-bit + 优化 59-bit”，不是二选一。
3. **不要照抄 CUMODP 的 `fourier_reduction` 溢出写法**。zym 已修正（先移位后乘），这是正确优势；不要为了“对齐源码”退回去。
4. **不要在没有真实 GPU 的机器上根据 llvmpipe 数字改 GPU 算法**。当前 GPU NTT/sparse 慢是传输/dispatch 问题，参考库没有 GPU 对照；优先 CPU。
5. **不要只改阈值不改内核**。`FFLU_MAX=4`、`PARALLEL_LU_MIN_DIM=64` 是“慢内核”的局部最优；直接改成 FLINT 的阈值会让 zym 更慢。必须“先修内核，再重测阈值”。
6. **不要在 `expand` 里继续用“反复乘稀疏基 + Johnson”**。它对 Johnson 是最优，但错过了 array；应让路由器按实际内核代价选策略。
7. **不要把 `fateman_z` d=14 的当前反超当成“精确路径已经没问题”**。d=8/10/12 的 1.6–5.6× 仍然稳定；d=14 受 16t 和 FLINT 主机状态影响大。

---

## 12. 验证计划

### 12.1 同会话对拍

每次改动后，至少在同一会话跑：

```bash
# zym 16t / 1t
RAYON_NUM_THREADS=16 cargo run --release --example cross_bench -- --tag zym \
  > benchmarks/compare/results-<tag>/zym.jsonl
RAYON_NUM_THREADS=1  cargo run --release --example cross_bench -- --tag zym-1t \
  > benchmarks/compare/results-<tag>/zym-1t.jsonl

# FLINT / GMP（同一会话）
python3 benchmarks/compare/run_python.py --lib flint --only det_z --reps-scale 1.0
python3 benchmarks/compare/run_python.py --lib flint --only solve_q --reps-scale 1.0
python3 benchmarks/compare/run_python.py --lib flint --only fateman_z --reps-scale 1.0
python3 benchmarks/compare/run_python.py --lib flint --only univar_mul_z --reps-scale 1.0
```

### 12.2 需要新增的回归门禁

| 门禁 | 目标 |
|---|---|
| `det_z` n=8/16/32/48 vs FLINT | ≤2×（n=8/16）；≤1.5×（n=32/48） |
| `solve_q` n=8 vs FLINT | ≤1.2× |
| `fateman_z` d=8/10 vs FLINT | ≤1.5× |
| `rules_expand` d=8/12 vs SymEngine | ≤1.3× |
| `diff_nested` order-2 vs Symbolica | ≤1.5× |
| `univar_mul_z` len=500/2000 vs FLINT | ≤1.3× |
| `bigint_mul` 131072 vs FLINT | ≤1.5×（纯 Rust）/≤1.1×（gmp-accel） |
| `jit_eval_medium` 65k 16t | 恢复到 ≤1.1 ms |
| `jit_eval_large_dag` 1t | ≤8 ms |

### 12.3 正确性

所有性能改动必须同时满足：

- 现有 `cargo test --workspace` / `--release` 全绿；
- 跨库 checksum 逐值一致（`verify_p4.py` 的 0 mismatch 标准）；
- 新增 i128/i64 溢出回退、`div_exact`、BigVal 借用的随机差分测试；
- wasm 构建仍然绿（`cargo check --target wasm32-unknown-unknown -p zym-core -p zym-poly`）。

---

## 附录 A：r6 全量差距表（有参考实现的 case）

> 数据：`benchmarks/compare/results-r6/zym.jsonl` 与 `results/` 下的 FLINT/Symbolica/SymEngine/SymPy/gmpy2。`ratio = zym16 / best_ref_min`。只列 ratio>1 的 case；`—` 表示参考无该 case。

| ratio | case | params | zym16 | zym1t | best ref | best ms |
|---:|---|---|---:|---:|---|---:|
| 12.84 | det_z | n=16 | 0.3140 | 0.3052 | FLINT | 0.0244 |
| 11.61 | det_z | n=8 | 0.0173 | 0.0169 | FLINT | 0.0015 |
| 5.09 | fateman_z | d=8 | 0.6514 | 0.6496 | FLINT | 0.1281 |
| 5.07 | solve_q | n=8 | 0.0244 | 0.0245 | FLINT | 0.0048 |
| 4.63 | det_z | n=32 | 0.5661 | 0.6022 | FLINT | 0.1222 |
| 3.22 | det_z | n=48 | 1.4649 | 1.4842 | FLINT | 0.4543 |
| 2.96 | fateman_z | d=10 | 1.2633 | 2.1344 | FLINT | 0.4275 |
| 2.82 | det_z | n=64 | 2.5268 | 2.5438 | FLINT | 0.8962 |
| 2.44 | bigint_mul | bits=131072 | 0.4564 | 0.4446 | FLINT | 0.1873 |
| 2.38 | squarefree_z | vars=2, repeat=2 | 0.0175 | 0.0173 | FLINT | 0.0073 |
| 2.35 | det_z | n=96 | 5.9818 | 14.1012 | FLINT | 2.5415 |
| 1.85 | bigint_mul | bits=16384 | 0.0205 | 0.0202 | SymEngine | 0.0111 |
| 1.85 | solve_q | n=32 | 0.3764 | 0.3807 | FLINT | 0.2039 |
| 1.76 | univar_mul_z | len=500 | 0.0260 | 0.0259 | FLINT | 0.0148 |
| 1.75 | gcd_zp | medium | 0.0544 | 0.0529 | Symbolica | 0.0311 |
| 1.68 | fateman_zp | d=10 | 1.3398 | 1.8713 | Symbolica | 0.7954 |
| 1.68 | univar_mul_z | len=2000 | 0.1422 | 0.1278 | FLINT | 0.0846 |
| 1.55 | univar_mul_z | len=100 | 0.0039 | 0.0040 | FLINT | 0.0025 |
| 1.50 | fateman_z | d=12 | 2.1811 | 6.3154 | FLINT | 1.4506 |
| 1.49 | det_z | n=128 | 8.0640 | 35.2762 | FLINT | 5.4230 |
| 1.41 | nullspace_z | 32×64 | 2.4249 | 2.2430 | FLINT | 1.7247 |
| 1.38 | solve_q | n=64 | 1.4379 | 1.4624 | FLINT | 1.0450 |
| 1.18 | bigint_gcd | bits=16384 | 0.0035 | 0.0034 | FLINT/GMP | 0.00296 |
| 1.15 | fateman_z | d=14 | 4.4357 | 17.0569 | FLINT | 3.8676 |
| 1.11 | gcd_z | medium | 0.0496 | 0.0477 | Symbolica | 0.0446 |
| 1.10 | rref_z | 32×32 | 0.0109 | 0.0102 | FLINT | 0.0099 |
| 1.08 | rank_z | 32×48 | 1.0231 | 1.0251 | FLINT | 0.9441 |
| 1.03 | bigint_gcd | bits=1024 | 0.0006 | 0.0006 | FLINT/GMP | 0.00056 |

> `bigint_gcd` 的“best”取 FLINT/GMP 的最小值；SymPy(CPython) 在 65536 bits 的 0.0044 ms 不作为符号引擎算法参考。

## 附录 B：p4/p41 规则与 JIT 数据

| case | zym | 最佳参考 | 倍数 | 来源 |
|---|---:|---|---:|---|
| `rules_expand` d=8 | 0.227 | SymEngine 0.092 | 2.47× | p41 after |
| `rules_expand` d=12 | 0.723 | SymEngine 0.330 | 2.19× | p41 after |
| `diff_nested` order 1 | 0.00567 | Symbolica 0.00337 | 1.68× | p4 |
| `diff_nested` order 2 | 0.0388 | Symbolica 0.0128 | 3.04× | p4 |
| `jacobian_5var` | 0.0815 | Symbolica 0.0569 | 1.43× | p4 |
| `rules_cancel` | 0.1046 | Symbolica 0.0388† | 2.70×† | p4 |
| `jit_eval_medium` 65,536 (16t) | 2.374 | NumPy 3.799 | 0.63×（zym 快） | p4 |
| `jit_eval_medium` 65,536 (1t) | 4.302 | NumPy 3.799 | 1.13×（zym 慢） | p4 |
| `jit_eval_large_dag` 65,536 (1t) | 16.19 | Symbolica 6.552 | 2.47× | p4 |
| `jit_eval_large_dag` 65,536 (1t, p41) | 13.00 | Symbolica 6.552 | 1.98× | p41 |
| `jit_eval_large_dag` compile | 0.234 | Symbolica 3.896 | 0.06×（zym 快） | p4 |

† Symbolica 的 `rules_cancel` 是 `parse + normalize + cancel`，不是纯 `cancel`；纯 cancel 对 SymPy 的 4.746 ms，zym 快约 45×。

## 附录 C：不确定性与边界

1. **绝对时间会漂移**：同一台 WSL2 主机在不同负载/频率下，zym 与 FLINT 都会变慢；本文的 A/B 级结论优先采用同会话比值。r6 与 11-21 复核在方向上一致，但倍数可能相差 1.5–2×。
2. **小 n 的比值受固定开销影响大**：det n=8 的绝对时间只有几 µs（FLINT），zym 的 20× 差距远大于 Python 包装噪声，但再往下（n<8）不建议用比值做结论。
3. **`fateman_z` d=14 不稳定**：r6 是 FLINT 3.87 / zym 4.44；11-21 同会话是 FLINT 7.27 / zym 5.69。把 d=14 标成“接近/互有胜负”，不作为差距。
4. **`gcd_zp` medium 的 Symbolica 优势**：1.75× 是 r6 的数字，p4 同轮是 1.37×；Symbolica 的算法选择可能随输入形状变化，建议用更多 fixture 验证后再定目标。
5. **JIT 的 p4 回归**：p4 明确记录 NumPy 同轮平直，因此回归不是纯主机漂移；但 p41 只修了 1t 大 DAG，medium 65k 的 16t 回归仍需要复现/定位。
6. **源码行号**：本文引用的是 2026-11-21 当前工作区的行号；后续代码移动请以函数名/结构体名为准。

---

*本文没有修改任何源码；所有建议均为分析结论。复现命令与原始 JSONL 见各基准文档及 `benchmarks/compare/`。*
