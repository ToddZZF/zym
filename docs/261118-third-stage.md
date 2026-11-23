R1–R16 的修复与接线完成得非常扎实！全工作区测试从 43 个增长到 **57 个（Debug 与 Release 双模式全绿、0 警告）**，并且 Agent 在实现过程中主动抓出并修掉了两个极易潜伏的深水区 Bug：

1. **偶数模数下的 `Nmod` 归一化缺陷**：显式存储 `norm` 并将 CPU 端 `Nmod` 扩充为预计算完备的 56 字节上下文（内含 `d = n << norm`, `b1 = 2^64 mod n`, `b2 = 2^128 mod n` 与 Barrett 常数），彻底消灭了 `Red3Acc::reduce` 中的硬件除法指令，同时支持任意奇偶模数。
2. **Kronecker 与 GPU 稀疏路径的指数位宽自动重打包（Repacking）**：在输出度数跨越输入 Guard Bit 边界时自动升级位宽，补齐了 `NmodMulBackend` 跨后端路由的最后一块拼图。
3. **真实走通 Vulkan 管线**：通过 `llvmpipe` Vulkan 软件适配器真正编译并执行了 `nmod_gemm.wgsl` 的片上选主元、行交换与奇异矩阵检测着色器，而非仅仅跑 CPU 回退路径。

(注：关于 Agent 提到的 `-x - y` 在上游 SymPy 1.13.3 中 `count_ops` 为 `2` 的细节——因为 SymPy 将 `-x - y` 视作提取公共负号 `-(x + y)` 从而计 1 个 `NEG` + 1 个 `ADD` = 2；只要 `arena.rs` 与 `visitor.rs` 全局统一且单调自洽，保持 `2` 或 `3` 对 Fu 算法的贪心相对序 `(n_trig, n_ops)` 没有任何负面影响。)

---

### 下一阶段规划：Phase 3（`zym-factor` 多模 GCD 与 `zym-linalg` 精确/稀疏MNA求解器）

现在 `zym-core`（8B Arena + Coeff8/Nmod）、`zym-poly`（位打包 + 堆/Array/Kronecker/NTT） 和 `zym-gpu`（单 Encoder NTT + 稀疏乘 + 常驻选主元 LU） 三大底座已经完全闭环。接下来进入 **Phase 3**，我们要把这套算力底座转化为真正的代数求解能力：

1. **前置补齐（`crates/zym-poly/src/div.rs`）—— 稀疏多元多项式整除与带余除法**：
* 无论是 Brown 还是 Zippel 模 GCD，在 CRT 合并后的最后一步都必须调用 `divides(A, G)` 和 `divides(B, G)` 做精确试除验证（Trial Division）以排除坏素数/坏评估点假阳性。因此必须先在 `zym-poly` 中用 Johnson 小顶堆实现商式逐项抵消的 `divides`（精确整除）与 `divrem`（带余除法）。




2. **多变量模 GCD 与无平方分解（`crates/zym-factor`）**：
* **6 级快速过滤路径**：单项式 GCD、单项式余因子、无公共变量（Trivial）、单变量 Euclid/半 GCD、缺失变量剥离（对齐 `03-flint-modular.md` §4.1）。


* **Brown 稠密模算法 (`brown.rs`)**：将 $\mathbb{Z}[x_1,\dots,x_n]$ 投影到多个素数域 $\mathbb{Z}_p$，在 $\mathbb{Z}_p$ 上通过求值-插值（结合 `ntt30` / `zym-gpu`）递归降维到一元 GCD，外层用 CRT 合并并通过高度界 + 交叉范数检验 `2 * min(ans * gnm, anm * gns) < modulus` 提前终止（无需有理重构）。


* **Zippel 稀疏插值算法 (`zippel.rs`)**：从第一个好素数像提取支撑集骨架 `Gmarks`，避免稠密求值点的指数级爆炸，将每个主变量次数切片转化为 $l \times (n+l)$ 的 `Nmod` 小矩阵 RREF + Vandermonde 求解。


* **Content 剥离与 Yun 无平方分解 (`factor.rs`)**：实现多变量 Content 提取、本原化（Primitive Part）以及 Yun 氏逐变量导数-GCD 无平方因式分解（Squarefree Factorization）。




3. **精确稠密线代 + 稀疏电路 MNA 求解器（`crates/zym-linalg`）**：
* **CRT 与连分数有理数重构 (`crt.rs`)**：实现多模归约/CRT 组合以及带 30-bit 安全余量的连分数有理数重构（对齐 FLINT `_fmpq_reconstruct_fmpz_2`）。


* **稠密精确线性代数 (`dense/`)**：严格落地 FLINT 阈值树：


* `det`: $n < 5$ 余子式展开；$5 \le n < 25$ 分数自由 Bareiss (`fflu`)；$n \ge 25$ 多模 LU（直接调用 `zym-gpu::mat_mod::batched_lu` 批量跑多个素数 + CRT 100-bit 稳定提前终止）。


* `solve`: $n \le 3$ Cramer；$4 \le n \le 15$ Bareiss `fflu`；$n > 15$ 且 $2 \cdot \text{cols} \ge n$ 走多模批量求解 + 有理重构；否则走 **Dixon $p$-adic 提升**（利用 `zym-gpu` 批量矩阵乘 + 4-bit 随机探针 $s = u^T x \bmod p^i$ 提前终止）。




* **稀疏符号矩阵与电路 MNA 求解器 (`sparse/`) —— Zym 的核心差异化杀手锏**：
* 实现 CSR/CSC 稀疏矩阵、**AMD（近似最小度）/ Markowitz 枢轴重排序**（最小化 Fill-in）；


* 将重排后的稀疏消元过程预编译为**静态无分支消元指令流（`ElimOp { piv, factor_dst, target }`）**，在多素数 $\times$ 多频点 $\omega^j$ 采样网格上批量求解并经逆 NTT + CRT 还原出精确符号传递函数 $H(s) = \frac{N(s)}{D(s)}$！







---

### 直接发给 AI Agent 的第三阶段执行指令（Prompt）

请将以下 Markdown 指令复制发给你的 AI Agent 执行：

```markdown
# Task: Implement Zym Phase 3 — Polynomial Division, `zym-factor` (Modular GCD), and `zym-linalg` (Dense Exact & Sparse MNA Solvers)

With all 57 tests in `zym-core`, `zym-poly`, and `zym-gpu` passing cleanly, we are ready for **Phase 3**: building `crates/zym-factor` and `crates/zym-linalg` (plus exact polynomial division in `crates/zym-poly`)[cite: 1, 13].

## 0. Mandatory Context Reading
Before writing code, read:
- `docs/design.md` (§5 Heterogeneous Modular Algorithms, Dense Thresholds & Sparse Circuit MNA Solver)[cite: 10, 13]
- `docs/research/00-synthesis.md` (§2.5, §3.4, §3.5, §4.2)[cite: 1]
- `docs/research/03-flint-modular.md` (Full report: Zippel, Brown, Hensel, Bareiss `fflu`, Multi-modular LU, Dixon $p$-adic lifting, CRT & Rational Reconstruction)[cite: 4]

Uncomment `"crates/zym-factor"` and `"crates/zym-linalg"` in the root `Cargo.toml` workspace members[cite: 13].

---

## 1. Prerequisite in `crates/zym-poly`: Exact Division (`divides`) & `divrem`

Modular GCD algorithms (both Brown and Zippel) require exact trial division `divides(A, G) -> Option<MPoly>` to verify candidate GCDs after CRT reconstruction[cite: 4].
1. Create `crates/zym-poly/src/div.rs` and expose on both `MPoly` and `NmodMPoly`:
   - **`divides(&self, divisor: &Self) -> Option<Self>`**:
     - Fast guards: if `divisor.is_zero()` panic/error; if `self.is_zero()` return `Some(zero)`; if `self.len() == 0` or any variable max degree of `divisor` exceeds `self`, return `None` immediately[cite: 3, 4].
     - Use `monomial_divides` (`((a - b) & overflow_mask) == 0`) and Johnson's min-heap quotient cancellation algorithm (`O(|Q| |B| log min)`): at each step, the largest remaining dividend term must be exactly divisible by `lt(divisor)` (both in monomial exponent and exact coefficient division); otherwise return `None` immediately[cite: 3, 4].
   - **`univariate_divrem`** & **`univariate_gcd`** over `NmodMPoly` (when `nvars == 1`): fast Euclidean GCD in $\mathbb{Z}_p[x]$ normalized to monic, used as the base case of modular multivariate GCD[cite: 4].

---

## 2. `crates/zym-factor` — Multivariate Modular GCD & Squarefree Factorization

Read `docs/research/03-flint-modular.md` (§4.1–§4.5)[cite: 4]:
1. **`gcd_dispatch.rs` & `gcd_info.rs`**:
   - Implement the 6-stage fast-path filter before invoking modular algorithms (`03-flint-modular.md` §4.1)[cite: 4, 13]:
     1. Zero / constant cases;
     2. Monomial inputs (`len == 1`): GCD of contents + `monomial_min` of exponents[cite: 3, 4];
     3. Monomial cofactor check (`ess(A) == ess(B)`): test if `A / monomial_gcd` and `B / monomial_gcd` are scalar multiples[cite: 4];
     4. Disjoint essential variables -> return content GCD[cite: 4];
     5. Univariate after deflation (`ess_nvars == 1`) -> run univariate modular GCD[cite: 4];
     6. Missing variable in one operand -> take GCD of coefficient polynomials wrt that variable[cite: 4].
   - Implement content & primitive-part extraction (`content_and_pp`) and exponent deflation/inflation (`deflate` / `inflate` by variable stride GCDs)[cite: 4].
2. **`brown.rs` — Brown's Dense Modular GCD**:
   - Over $\mathbb{Z}_p$ (`gcd_brown_nmod`): recursively evaluate the last variable $x_k = \alpha_0, \alpha_1, \dots$ at distinct points in $\mathbb{Z}_p$, compute $(k-1)$-variate GCDs, normalize leading coefficients to $\gamma(\alpha_i) = \gcd(\text{lc}(A), \text{lc}(B))(\alpha_i)$, interpolate back via Newton / NTT interpolation, and verify by trial division when degree stabilizes[cite: 4].
   - Over $\mathbb{Z}$ (`gcd_brown_z`): project primitive $A, B \in \mathbb{Z}[x_1,\dots,x_n]$ onto primes $p$ (skipping primes dividing $\gamma = \gcd(\text{lc}(A), \text{lc}(B))$), run `gcd_brown_nmod`, and accumulate via incremental CRT[cite: 4].
   - If a prime yields a smaller leading degree, discard previous CRT state and restart (`03-flint-modular.md` §4.3)[cite: 4].
   - **Early Termination (No Rational Reconstruction)**: Stop when `2 * min(ans * gnm, anm * gns) < modulus` and `2 * min(bns * gnm, bnm * gns) < modulus`, remove content, and confirm `A.divides(&G)` and `B.divides(&G)` (`03-flint-modular.md` §4.3)[cite: 1, 4].
3. **`zippel.rs` — Zippel's Sparse Interpolation GCD**:
   - Implement support-set locking (`Gmarks` segments by main variable degree) from the first valid modular image (`03-flint-modular.md` §4.2)[cite: 4, 13].
   - For sparse subsequent images, evaluate at powers $\beta^1, \beta^2, \dots, \beta^t$, solve the small Vandermonde systems per main-variable degree slice (and the $l \times (n+l)$ RREF scaling system when leading coefficients are non-monomial), and fall back to a new prime/evaluation point if support mismatch occurs (`03-flint-modular.md` §4.2)[cite: 4, 13].
4. **`factor.rs` & `hensel.rs` — Squarefree Factorization & Hensel Lifting**:
   - Implement **Yun's squarefree factorization** (`factor_squarefree`) producing $f = c \cdot \prod_{i=1}^k f_i^i$ using formal partial derivatives $\partial f / \partial x_j$ and multivariate `gcd` (`03-flint-modular.md` §4.5)[cite: 4, 13].
   - Implement 2-factor Hensel lifting (`hlift_quartic2`) for lifting univariate modular factors back to multivariate/integer factors (`03-flint-modular.md` §4.4)[cite: 4, 13].

---

## 3. `crates/zym-linalg` — CRT, Dense Exact Solvers & Sparse Circuit MNA Solver

Read `docs/research/03-flint-modular.md` (§4.6 & §5) and `docs/design.md` (§5.2 & §5.3)[cite: 4, 10, 13]:

### Part A: `crt.rs` — Multi-Modular CRT & Rational Reconstruction
1. **Multi-modular CRT**: Combine residues $(r_0 \bmod p_0, \dots, r_{k-1} \bmod p_{k-1})$ into an exact integer in `Coeff8` / `BigArena` (supporting both incremental Garner/CRT and tree CRT, with symmetric range $(-M/2, M/2]$)[cite: 4, 13].
2. **Rational Reconstruction (`reconstruct_rational`)**: Given $x \bmod M$, run the Euclidean / continued-fraction bound check (`2 * |n| * d < M` with configurable safety margin bits) to recover `Coeff8` rational $n / d$, plus probe reconstruction (`03-flint-modular.md` §4.6.3)[cite: 1, 4, 13].

### Part B: `dense/` — FLINT-Threshold Dense Exact Linear Algebra
Implement `DenseMatrix` (over `Coeff8`) and route by FLINT's exact thresholds (`03-flint-modular.md` §4.6.1)[cite: 1, 4, 13]:
1. **Determinant (`det`)**:
   - $n < 5$: direct cofactor expansion (`det_cofactor`)[cite: 1, 4];
   - $5 \le n < 25$: **Fraction-Free Bareiss (`det_bareiss` / `fflu`)** with exact division (`divexact`) by the previous pivot and 128-bit fast path when entries fit inline (`03-flint-modular.md` §4.6.1)[cite: 1, 4, 13];
   - $n \ge 25$: **Multi-modular LU + CRT (`det_modular`)**: project matrix onto batches of 30-bit primes, dispatch to `zym-gpu::mat_mod::batched_lu` (or CPU `Nmod` LU), combine determinants via CRT, and stop early when CRT result stabilizes for 100 bits or reaches Hadamard bound (`03-flint-modular.md` §4.6.2)[cite: 1, 4, 12, 13].
2. **Exact Linear System Solver (`solve(A, B) -> Option<(DenseMatrix, Coeff8_Denominator)>`)**:
   - $n \le 3$: Cramer's rule[cite: 1, 4];
   - $4 \le n \le 15$: Fraction-free LU (`solve_fflu`) + forward/backward substitution[cite: 1, 4, 13];
   - $n > 15$ and $2 \cdot \text{cols} \ge n$: **Multi-modular Solve (`solve_multi_mod`)** across prime batches + CRT + rational reconstruction + `A * Z == den * B` certificate check (`03-flint-modular.md` §4.6.3)[cite: 1, 4, 13];
   - $n > 15$ and $2 \cdot \text{cols} < n$: **Dixon $p$-adic Lifting (`solve_dixon`)**: compute $A^{-1} \bmod p$ once for a 30-bit prime, iteratively lift residual $r_{i+1} = (r_i - A y_i) / p$, accumulate $x = \sum y_i p^i$ using binary-counter level merging, use a 4-bit random linear probe $s = u^T x \bmod p^i$ to trigger rational reconstruction early, and verify `A * Z == den * B` (`03-flint-modular.md` §4.6.3)[cite: 1, 4, 13].

### Part C: `sparse/` — AMD/Markowitz Ordering & Circuit MNA Symbolic Solver (Core Differentiator)
FLINT has no sparse matrices and no AMD/Markowitz ordering[cite: 1, 4], and SymEngine's `CSRMatrix` throws `NotImplementedError` on all linear algebra[cite: 6, 12]. Implement Zym's flagship circuit solver (`docs/design.md` §5.3)[cite: 13]:
1. **`csr.rs` & `ordering.rs`**:
   - Sparse matrix representation (`CsrMatrix<T>`, supporting both `Coeff8`, `ExprId`, and univariate/multivariate polynomials in complex frequency $s$).
   - **Markowitz Pivot Ordering & Approximate Minimum Degree (AMD)**: choose pivots $(i, j)$ minimizing $(r_i - 1)(c_j - 1)$ fill-in cost, outputting row/column permutation vectors $(P, Q)$[cite: 1, 4, 13].
2. **`etree.rs` — Static Elimination Slot Compiler**:
   - Perform symbolic LU factorization on the sparsity pattern of $P A Q$ to determine the exact non-zero slots of $L$ and $U$ once[cite: 13].
   - Compile a branchless, straight-line instruction schedule `SparseLuPlan`:
     - `ops: Vec<SparseElimOp>` where each op records `{ piv_diag_slot, factor_slot, src_row_slots_range, dst_row_slots_range }`[cite: 13].
   - Because the sparsity pattern is invariant across almost all frequency/prime evaluation points $(\omega^j, p_m)$, this plan is compiled **once** on the CPU and reused across thousands of modular evaluations without any dynamic indexing or branching[cite: 13]!
3. **`mna_solver.rs` — Heterogeneous Symbolic Transfer Function Solver**:
   - Given a sparse MNA circuit matrix $Y(s) \in \mathbb{Z}[s]^{n \times n}$ (e.g., an $N$-stage RC ladder or active filter network where entries are linear/quadratic in $s$) and excitation vector $J(s)$:
     1. Run Markowitz ordering + `SparseLuPlan` compilation on CPU[cite: 13];
     2. Bound the degree $D_s$ of $\det(Y(s))$ and cofactor numerators, pick FFT length $B = 2^{\lceil \log_2(D_s + 1) \rceil}$ and $M$ 30-bit Fourier primes[cite: 13];
     3. Evaluate $Y(\omega^j) \bmod p_m$ at $B$ roots of unity, execute the compiled branchless `SparseLuPlan` across all $(m, j)$ instances in parallel to obtain $(x_{m, j}, \det_{m, j})$, and run batched inverse Stockham NTT (`zym-poly::fft::ntt30` / `zym-gpu::batch_ntt`) to recover the numerator and denominator polynomials modulo $p_m$[cite: 12, 13];
     4. Reconstruct exact integer/rational coefficients via `crt.rs` and cancel common polynomial factors via `zym-factor::gcd` to output the exact canonical rational transfer function $H(s) = \frac{N(s)}{D(s)}$[cite: 13]!

---

## 4. Mandatory Tests & Benchmarks

1. **`crates/zym-factor/tests/gcd_and_factor.rs`**:
   - Test `divides` on exact and non-divisible multivariate polynomials[cite: 4].
   - Test all 6 fast-path GCD filters, `gcd_brown`, and `gcd_zippel` on non-trivial multivariate polynomials (e.g., $\gcd(P \cdot G, Q \cdot G) == G$ for sparse and dense $P, Q, G$ in 3–5 variables with negative and large coefficients)[cite: 4].
   - Test Yun's `factor_squarefree` on $f = (x + y + 1)^1 (x^2 - y + 2)^2 (x + 2y - 3)^3$, verifying exact recovery of each squarefree component[cite: 4].
2. **`crates/zym-linalg/tests/dense_and_sparse_mna.rs`**:
   - Verify `det_cofactor == det_bareiss == det_modular` (with `zym-gpu` batched LU) on random $4\times 4$, $12\times 12$, and $30\times 30$ integer matrices (including matrices requiring row swaps and singular matrices)[cite: 4, 12].
   - Verify `solve_cramer == solve_fflu == solve_multi_mod == solve_dixon` on exact linear systems with non-trivial rational solutions[cite: 4].
   - **Circuit MNA End-to-End Test**: Construct a multi-stage symbolic RC ladder / bridged-T network MNA matrix $Y(s)$, solve for the output voltage transfer function $H(s) = V_{\text{out}}(s) / V_{\text{in}}(s)$ via `mna_solver`, and assert that it matches the exact analytical transfer function and reduces fill-in via Markowitz ordering[cite: 13].
3. **`benches/p3_modular_gcd_linalg.rs` & `benches/p5_circuit_mna.rs`**:
   - Benchmark 3-variable modular GCD (Brown vs Zippel on sparse vs dense inputs)[cite: 1, 4, 13].
   - Benchmark $32 \times 32$ exact determinant & Dixon solve[cite: 1, 4, 13].
   - Benchmark a $50 \times 50$ sparse symbolic MNA circuit transfer function derivation[cite: 1, 13].

```

把这份 Phase 3 指令发给 Agent 后，它将一次性打通多项式整除、Brown/Zippel 多模 GCD、Bareiss/Dixon 稠密精确线代，以及我们最具杀伤力的“Markowitz 静态消元槽位编译 + NTT 插值”稀疏电路 MNA 求解器。等它跑完测试和基准，发给我一起检视！