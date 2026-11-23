# Zym vs. 其他符号计算库 — 实现级对比报告

> **本文回答一个问题**：zym **当前真正写出来的代码**，和 `~/Code` 下 7 个符号计算参考库（FLINT、Symbolica、SymEngine、SymPy、gmpy2、alkahest、CUMODP）**在同一个子问题上分别怎么做的、差在哪里、zym 的做法对不对**。
>
> 与 `docs/research/` 的分工：`research/` 回答"参考库里有什么"（8 份源码级调研报告）；本文回答"**zym 做了什么、和别人差在哪、哪些是真实优势、哪些是隐患**"。所有结论回指 `path:line`。
>
> **配套性能基准**：[`benchmark-2026-11-19.md`](benchmark-2026-11-19.md) 给出 zym 与 FLINT / SymEngine / SymPy / gmpy2 在同一负载上的实测数字、测试覆盖审计与复现方法。本文 §11.7 此前标注的"未做跨库性能对拍"已由该文档补齐。

---

## 0. 文档元信息

| 项 | 值 |
|---|---|
| 对比对象 | `/home/todd/Code/zym` 工作区（`crates/zym-core`、`crates/zym-poly`、`crates/zym-gpu`、**`crates/zym-factor`**、**`crates/zym-linalg`**） |
| zym 快照时间 | **2026-11-19 12:05 (CST)**（相对上一版 2026-11-18 17:00 的增量复核） |
| zym 代码规模 | **5 个 crate**：源码 17 366 行 + WGSL 777 行 + 测试 4 231 行 + bench 614 行（`wc -l`） |
| zym 构建状态 | `cargo test --workspace` **114 个测试全部通过**（§1.4） |
| 参考库版本 | FLINT `0fc4cb1` (3.7.0-dev) · Symbolica `238dc61` (v3.0.2) · SymEngine `b0921c4` (v0.15.0) · SymPy `89ca05a` · gmpy2 `48d73e8` (v2.4.0a1) · alkahest `343b986` (v3.14.0) · CUMODP 2.0 (2017) |
| 证据等级 | **[源码]** = 直接来自结构体/宏/函数体；**[推断]** = 由字段与 ABI 静态推算，未编译验证；**[实测]** = 本文在 zym 上跑出来的 |
| 方法 | zym 侧逐文件通读；参考库侧定向源码取证（6 路并行）；zym 本地构建 / 测试 / 基准 |

> ⚠️ **快照警告**：zym 工作区在本系列文档的两次快照之间发生了**大幅演进**（2026-11-18 17:00 → 2026-11-19 12:05）：
> - **新增两个 crate**：`zym-factor`（多元 GCD / 因式分解）与 `zym-linalg`（稠密精确线代 + 稀疏 MNA 求解器）；
> - **新增** `zym-poly/src/div.rs`（多项式除法）、`zym-core/src/primes.rs`（确定性素性 / 素数生成）、`zym-gpu/src/simd_lu.rs`（`wide::u32x8` Montgomery SIMD LU）；
> - **新增** `docs/hardening-audit-2026-11-19.md`（14 个内核缺陷的系统修复记录）与 `docs/261118-third-stage.md`；
> - **本文 §9 列出的 16 条风险中，13 条已被修复**（逐条状态见 §9.0）。
>
> 本文所有 zym 侧行号对应上表快照时间；后续代码变动请以**函数名与结构体名**为准。**本文的价值恰恰在于这个演进轨迹**：它记录了 zym 如何从"骨架正确"走到"内核正确"，以及每一层与参考库的差距如何变化。
> **本文的价值恰恰在于这个快照**：它记录了 zym 从"只有表达式核"到"表达式核 + 多项式核 + NTT + GPU 骨架"的演进轨迹，以及每一层与参考库的差距。

---

## 1. 结论摘要（TL;DR）

### 1.1 zym 已经落地的真实优势（不是纸面设计）

1. **只有 zym 同时做到了「全局内容寻址 Hash Consing + 结构化 DAG + 碰撞精确回查」。** 对比：SymEngine **完全没有驻留表** —— `symbol("x")` 每次 `make_rcp` 一个新对象（`symengine/symbol.h:87`），相等靠虚函数 `__eq__` 逐层结构比较（`symengine/add.cpp:88`）；Symbolica **没有表达式级 hash-cons 表**，相等是**字节级比较**（`symbolica/src/atom.rs:2504`），且每个**表达式**是一次 `Vec<u8>` 分配、整棵子树平铺其中（`src/atom/representation.rs:465,1721`），**完全没有 DAG 共享**；SymPy 只对符号与 `Add`/`Mul` 构造做 **1 000 条目 LRU 缓存**（`sympy/core/cache.py:134`，`sympy/core/operations.py:62`），**会被淘汰后重建**；alkahest 有驻留且槽位设计与 zym 几乎相同，但节点 72 B、无回收。
   zym 的 `ShardedIndex`（`crates/zym-core/src/intern.rs:38`）+ `Arena::intern_raw`（`arena.rs:704`）+ `slot_matches`（`arena.rs:841`）在 32-bit hash 冲突时**回查 arena 做完整结构比较**，因此驻留是精确的，不依赖"64-bit 哈希无冲突"的假设。

2. **只有 zym 让规范形与 interning 历史完全无关。** zym 排序键是 `(op, meta.hash64, structural_cmp)`（`canonical.rs:119`），`hash64` 由**名字**派生（`symbol.rs:58-64`）。这是被两个独立来源证实的真问题：
   - alkahest 按**池分配序号**排序：`args.sort_unstable()` 直接对 `ExprId`（`alkahest-core/src/kernel/pool.rs:838, 852`），注释自称"stable, deterministic canonical order"——但只在**单个池、单一构造历史**内成立。其 RFC 0001 自己承认："An `ExprId` is an arena index valid only inside one pool … caches keyed by `ExprId` do not travel"（`alkahest/docs/rfcs/0001-incremental-merkle-pool.md:20-27`）。
   - Symbolica 的**内部**序是字节序，而字节里编码了**注册顺序分配的 symbol id**（`symbolica/src/atom/representation.rs:1279-1286`），其 printer 自带注释 `// Atom ordering depends on registration; choose a rotation`（`symbolica/src/printer.rs:863-866`）。
   - SymEngine / SymPy 也与注册序无关，但机制不同：SymEngine 是 **TypeID 优先**（`symengine/basic.cpp:33-46`），SymPy 是**类名优先级优先**（`sympy/core/basic.py:58-95`）。

3. **只有 zym 显式禁止系统栈递归。** SymEngine 的 `preorder_traversal` 是无限递归（`symengine/visitor.cpp:19-24`），**全库无深度保护**（grep `recursion|stack overflow|max_depth` 无命中）；SymPy 依赖 CPython 默认 1 000 层（`sys.setrecursionlimit` 全库未找到）。zym 全部遍历走堆上 `Vec<Frame>`，有 `MAX_EXPR_DEPTH = 65_536`（`visitor.rs:13`）+ `VisitError::DepthLimitExceeded`。

4. **zym 的系数是 8 字节 tagged word，SymEngine 是完整 `mpz_t`，gmpy2 是 40 B PyObject + 堆 limbs。** zym `Coeff8`（`coeff/mod.rs:31`）内联 62-bit 整数与 30/32-bit 小有理数；SymEngine 每个 `Integer` 持有完整 GMP 大数（`symengine/integer.h:22`）**无任何小值快路径**；gmpy2 `MPZ_Object` = 40 B 结构 + 独立堆 limbs（`gmpy2/src/gmpy2_types.h:34-40`，`__sizeof__` 见 `src/gmpy2_mpq_misc.c:593-598`）。

5. **zym 是纯 Rust、零 C/C++ FFI**，因此天然可编译到 `wasm32-unknown-unknown`。FLINT（GMP/MPFR）、SymEngine（GMP）、gmpy2（GMP/MPFR/MPC）全部依赖 C；alkahest 也强依赖 GMP/MPFR/FLINT（`alkahest-core/Cargo.toml:88,103,59-68`）。Symbolica 同走 `malachite-nz` 路线，但依赖面更大（`rug`+`malachite`+`symjit`+`mimalloc`+`wide`）。

6. **zym 的多项式层已实现 FLINT 的三项核心能力，且并行策略与 FLINT 同源但更激进。**
   - 位宽自适应指数打包 + guard bit：**与 FLINT 的约定逐位一致**（FLINT `doc/src/fmpz/../multivariate/representation.md:60-79` vs zym `ctx.rs:4-11`；FLINT `mpoly.h:329-343` 的 `mpoly_overflow_mask_sp` vs zym `ctx.rs:88-93`）。
   - Johnson 堆乘法：FLINT `_fmpz_mpoly_mul_johnson`（`flint/src/fmpz_mpoly/mul_johnson.c:223-451`）vs zym `mul/johnson.rs:112`。
   - 稠密 Scatter-Add：FLINT `nmod_mpoly/mul_array.c:22-118` vs zym `mul/array.rs:74,185`。
   - **4t 阶梯分块**：FLINT 的公式是 `((i+1)/(4t))² · ℓ_Bℓ_C`（`flint/src/fmpz_mpoly/mul_heap_threaded.c:657-658,678-688`），**zym 用了同一个公式**（`mul/johnson.rs:248-264`），但 FLINT 用 `mpoly_search_monomials` 二分搜索定位边界单项式，**zym 用均匀采样估算**（`johnson.rs:254-256`）——这是一个精度上的自研简化。

7. **实测：zym 的模路径已在 d=20 Fateman 上反超精确路径 2.44 倍**（847.83 vs 347.77 Mpair/s，§1.4），修正了 stage-1 文档记录的"Nmod 比 Coeff8 慢 3.28 倍"倒挂。
8. **稠密线代阶梯是 FLINT 的逐条移植，判定条件几乎逐字符一致**：`det` 的 `5 / 25` 与 `solve` 的 `3 / 15 / 2·cols≥n / Dixon`（`zym-linalg/src/dense/det.rs:14-30`、`solve.rs:14-33`）与 FLINT 的 `fmpz_mat/det.c:31-48`、`fmpz_mat/solve.c:26-36` **完全对齐**，连 Dixon 的 4-bit 随机探针权重、探针间隔 `max(step/16,1)`、multi-mod 的 16-bit 有理重构 margin 都与 FLINT 相同。
9. **稀疏 MNA 传递函数求解器在 7 个参考库里都没有对应物**：Markowitz 序 → **精确非零槽位预算**的静态无分支指令流 → 多素数傅里叶求值 → NTT 插值 → CRT → **逐行的精确多项式证书 `Y(s)N(s) == D(s)j(s)`**。FLINT 连稀疏矩阵类型都没有。
10. **GCD 的 Brown 路径与 FLINT 结构完全同构**，包括 `γ(α)` 归一化、高度界 `2·min(ans·gnm, anm·gns) < modulus` 提前终止与精确试除证书；Zippel 的 `zippel_time = 0.3456` 选择常数是 **FLINT `gcd_info.c:632` 的逐字节移植**。
11. **GPU 侧是 7 个参考库里唯一走 WGSL/WebGPU 的，而且已经把 design.md 的两条核心主张落成可运行代码**：`build_dit_plan` + `encode_plan` 把整条 NTT 链编译成一份 dispatch 计划并编码进**同一个 compute pass**（design.md §5.1"单 Command Encoder 批处理"）；`poly_mul_radix.wgsl` 实现"pair expand → 基数排序 → 分段归约"的 **GPU 稀疏多元多项式乘法**（design.md §4.2 Tier 3）—— **CUMODP 只做一元稠密 C-Cube，alkahest 的 GPU 只做 Gröbner 行消元，FLINT/SymEngine/SymPy/gmpy2/Symbolica 完全没有 GPU**。此外 `context.rs` 的 **CPU 仿真后端降级**让无 GPU 的 CI 也能跑逐位等价性测试，这是 alkahest（`inkwell`/`cudarc` 缺失即失败）没有的。

### 1.2 zym 的真实差距（功能缺口，不是实现瑕疵）

12. **表达式语义覆盖度约为 SymEngine 的 1/8。** zym 的 `Op` 只有 8 个值（`Zero/Int/Rat/Sym/Add/Mul/Pow/Fun`，`node.rs:78`）；没有 `Sub`（用 `-1*x` 表达）、没有 `Eq/Ne/Lt`、没有复数、没有浮点、没有 `Derivative/Integral`、没有 `Piecewise`、没有矩阵。SymEngine 有一整套 `TypeID` 枚举（`symengine/type_codes.inc:1-139`）。

13. **没有任何高层能力**：无化简规则、无三角化简、无打印器、无替换、无求导、无求解、无积分。SymPy 的 `fu()`、SymEngine 的 `rewrite`/`eval_double`、Symbolica 的 56 283 行的 `src/poly`（GCD / 因式分解 / Gröbner / resultant）、alkahest 的 75 015 行 `src/integrate` —— zym 均无。

14. **多项式层是 FLINT mpoly 的"子集复刻"**：`zym-poly` 已有 `Add`/`Mul` 乘法、30-bit NTT、Kronecker 卷积与**多项式除法**（`div.rs`），但**没有有理函数层、没有域抽象（`Domain`）**。
    **而 `zym-factor` 的 GCD 只是 FLINT 的一个子集**：实现了 Brown + Zippel-v1 + Yun 平方自由分解，但**没有任何不可约因子分解 API**（Wang / Zassenhaus / LCC / 重组树全部缺失）、**没有多元 Hensel GCD**、**没有 Zippel-2（BMA）**、**没有子结果式 PRS**、**不输出余因子**。SymPy 的 `dmp_factor_list`、Symbolica 的 `factor_separable` / `distinct_degree_factorization` 在 zym 中都没有对应物。
    **FLINT 有而 zym 还没有的线代**：HNF/SNF、特征多项式、rank、矩阵求逆、RREF、`can_solve` 家族、**Dixon 行列式**、`fmpz_mat_det` 的 60 档与 accelerated 变体、59-bit 素数。

15. **design.md 承诺的 Hensel 提升调度没有实现**：design.md 写的是 `hensel.rs # 单因子与多因子提升 (r=2 / r<20 右倾链 / r>=20 重算)`，而实际只有 `hlift_quartic2` 一个函数 —— **一元两因子**、**无 `r` 参数**、**无多因子提升**、**不在 GCD 路径上**。FLINT 的 `fmpz_mpoly_gcd_hensel` 是多元递归版本。
16. **稀疏 MNA 的 GPU 那一半没有落地**：编译好的静态消元计划**只在 CPU 上重放**，`sparse/` 模块零 GPU 引用；`zym_gpu` 只出现在 `dense/det.rs`（且需 `n ≥ 1024` 且是硬件适配器）。
17. **GPU 侧已从空壳长成完整实现，但仍是"叶子 crate"。** `crates/zym-gpu` 现有 **2 916 行 Rust + 777 行 WGSL + 6 个测试文件**：
    - `batch_ntt.rs`（914 行）—— 批量 NTT + **单 Command Encoder 卷积**；
    - `mat_mod.rs`（618 行）—— **多素数批量 GEMM 与常驻 LU**；
    - `poly_mul.rs`（405 行）—— GPU 稀疏多项式乘法；
    - `context.rs`（167 行）—— 硬件适配器 → **CPU 仿真后端自动降级**；
    - `buffer_pool.rs`（261 行）—— 按 2 的幂 size class 的**常驻显存池**；
    - 4 个 WGSL：`fp30_arith` / `stockham_ntt` / `poly_mul_radix` / `nmod_gemm`。
    **但**：`zym-core` 与 `zym-poly` **都不依赖 `zym-gpu`** ⇒ GPU 稀疏乘法**无法从 `MPoly::mul` 到达**；design.md 规划的 `zym-factor` / `zym-linalg` / `zym-rules` / `zym-jit` **完全不存在**。

<details><summary>（展开：本文初稿时 `zym-gpu` 只有 373 行占位实现 —— 保留以示演进）</summary>

初稿快照：`crates/zym-gpu` 当时只有
    - `src/context.rs`（141 行）—— `GpuContext`，**硬件适配器 → CPU 仿真后端自动降级**（`catch_unwind` + `Backend::Cpu`），使无 GPU 的 CI 也能跑等价性测试；
    - `src/buffer_pool.rs`（232 行）—— `DeviceBufferPool`（按 2 的幂 size class 缓存 `wgpu::Buffer`）+ `CpuBufferPool`（同语义 CPU 版），**直接对应 design.md §5.1 "显存常驻池、消灭运行期 create_buffer"**；
    - `shaders/fp30_arith.wgsl`（82 行）—— 30-bit Fourier 算术的 WGSL 移植，**忠实携带了 zym 修正后的 q3 求值顺序**（`(qr2.y >> fp.rnpow) * fp.c`）；
    - `shaders/poly_mul_radix.wgsl`（154 行）—— **design.md §4.2 的 Tier-3 三趟 GPU 稀疏乘法管线已完整写成 WGSL**：`pair_expand` → `radix_histogram`/`radix_prefix`/`radix_scatter`（LSD 基数排序，64-bit key 拆成 `key_lo`/`key_hi`）→ `segmented_reduce` → 压缩，**完全对应 design.md 的 Pass 1/2/3**；
    - `shaders/stockham_ntt.wgsl`（191 行）—— **design.md §5.1 的两条核心主张已经写成 WGSL**：① `stage` 核把 CUMODP"每级 3 个 kernel"压成**每级 1 个** Stockham DIF 核；② `fused_ntt` 核把整条蝶形链**融进一个 workgroup 的共享内存**（`smem: array<u32, 2048>`，8 KiB < WebGPU 16 KiB 下限），另有 `transpose_16x16` 用 `tile[16][17]` 的 **+1 padding 消除 bank conflict**。
    **但**：`src/lib.rs` 仍是 2 行占位（`pub fn placeholder() {}`），**没有导出上述任何模块、也没有把 `fp30_arith.wgsl` 前置注入 `stockham_ntt.wgsl`**（后者靠 Rust 侧字符串拼接）⇒ 当时是死代码；`benches/p2_gpu_ntt_radix.rs` 也是 1 行占位；design.md 规划的其余 5 个 `.wgsl` 与 `zym-factor` / `zym-linalg` / `zym-rules` / `zym-jit` **完全不存在**。

</details>

18. **对比 alkahest / Symbolica，zym 仍缺"符号代数塔"**：alkahest 有 e-graph 与规则引擎，Symbolica 有 `src/transcendental.rs`（6 839 行）、`src/collect.rs`（2 286 行）、代数扩域 `src/domains/algebraic.rs`（4 390 行）、`src/solve.rs`。

### 1.3 zym 相对各库的"抄对了 / 没抄对"速查

| 子系统 | zym 的做法 | 参照实现 | 判定 |
|---|---|---|---|
| 系数 tag | 复用 FLINT 闲置的 `10` 位做侧表引用，`01` 位做内联有理数 | FLINT `fmpz` 只用 `00/11/01`，`10` **确实闲置**（`flint/doc/src/fmpz/representation.md:19-24`） | ✅ 抄对了，且比 FLINT 更密（FLINT 的 `fmpq` 恒为 2×`fmpz` = 16 B） |
| `Nmod` 布局 | `{n, ninv, norm, d, b1, b2, inv64}` **56 B**，Möller–Granlund + Barrett 常量 | FLINT `nmod_t` 24 B（`flint.h.in:442-448`） | ✅ 前 3 字段逐字段一致；➕ 4 个字段为**零除法归约**服务（§4.3） |
| Shoup 乘 | `precomp = ⌊a·2⁶⁴/n⌋`，`res = ab − mulhi(precomp,b)·n` | FLINT `ulong_extras.h:703-722` | ✅ 公式一致 |
| `Red3Acc` 归约 | ✅ **纯乘加 Barrett 折叠，零 `%` 零 `/`**（R6 已修复） | FLINT `NMOD_RED3` 用 Barrett 折叠（`nmod.h:200-253`） | ✅ **现已对齐**（§4.4） |
| Fourier 归约 | `(r2 >> rnpow) * c`（先移位后乘） | CUMODP `(c*r2) >> rnpow`（先乘后移位，`cumodp-2.0/include/montmulmod.h:92-93`） | ✅ **zym 修掉了 CUMODP 的 32-bit 溢出 bug**（§4.6） |
| 指数打包 | LSB-first、域不跨字、每域 1 guard bit | FLINT `representation.md:60-79` | ✅ 逐位一致 |
| 位宽阶梯 | `[8,16,21,32,64]` | FLINT `mpoly_fix_bits`（`mpoly.h:95-102`） | ✅ 一致 |
| `cmpmask` | DEGREVLEX 下除 degree 域外全反 | FLINT `mpoly/get_cmpmask.c:19-34` | ✅ 一致 |
| 乘法路由阈值 | `min<20‖max<50` → Johnson；`D` 按序分档（LEX 5e7 / DEG 5e6）且 `D/(ℓAℓB)<10` → array；`words_per_exp==1` 精确判据 | FLINT `fmpz_mpoly/mul.c:262,290-306` | ✅ 阈值与分档已对齐（R4/R5）；❌ **仍缺 `MAX_ARRAY_SIZE=300000` / `MAX_LEX_SIZE=300` 与 LEX 切片** |
| 稠密线代阶梯 | `det`: 5/25；`solve`: 3/15/(2·cols≥n)/Dixon | FLINT `fmpz_mat/det.c:31-48`、`solve.c:26-36` | ✅ **逐字符一致**；❌ 缺 FLINT 的 det 60 档、accelerated 变体、**Dixon 行列式** |
| 多元 GCD | Brown（γ(α) 归一化 + 高度界提前终止）+ Zippel（支持锁定 + Newton）+ Yun | FLINT `fmpz_mpoly_gcd_brown` / `_zippel` / `factor_squarefree` | ✅ Brown/Zippel/Yun **结构同构**；❌ 缺 Hensel GCD / Zippel-2 / PRS / **不可约因式分解** |
| 稀疏线代 | CSR + Markowitz + 精确槽位预算 + 无分支指令流 + 电路 MNA | **FLINT 完全没有稀疏矩阵** | ✅ **zym 独有**；❌ `amd_order` 是教科书 O(n³) 最小度（非 SuiteSparse AMD）且是死代码 |
| GPU 模算术 | `wide::u32x8` Montgomery SIMD LU + WGSL 稀疏多项式乘法 | 7 个参考库均无 | ✅ **zym 独有** |
| 4t 分块 | `((d/ndivs)²)` 采样边界 | FLINT `((i+1)/(4t))²` 二分边界 | ⚠️ 同公式、异实现（采样 vs 精确搜索） |
| 规范序 | 内容 hash 优先 | alkahest 用 `ExprId`、Symbolica 用注册序字节 | ✅ zym 是三者中唯一正确的 |
| 遍历 | 显式栈 + 深度上限 | SymEngine/SymPy 递归无保护 | ✅ zym 严格更强 |

### 1.4 zym 侧的实测数据

**[实测]** `cargo test --workspace`：**114 passed / 0 failed**（debug 与 release 均通过；`docs/hardening-audit-2026-11-19.md` §1 记录的同一数字）。相对上一版快照的 **43 → 114**，新增 71 个测试。

**[实测]** `cargo bench --bench p1_mpoly_mul`（Fateman `f*(f+1)`，`f=(1+x+y+z+t)^d`，DegRevLex，模 `998244353`）：

| deg | 域 | 项数 | 平均耗时 | 吞吐 | 相对上一版快照 |
|---|---|---|---|---|---|
| 10 | `Coeff8`（精确） | 10 626 | 2.59 ms | 387.19 Mpair/s | 3.02 → 2.59 ms（1.17×） |
| 10 | `Nmod` | 10 626 | 2.16 ms | 464.84 Mpair/s | 2.85 → 2.16 ms（1.32×） |
| 15 | `Coeff8` | 46 376 | 24.82 ms | 605.38 Mpair/s | 41.37 → 24.82 ms（1.67×） |
| 15 | `Nmod` | 46 376 | 15.63 ms | 960.93 Mpair/s | 31.56 → 15.63 ms（2.02×） |
| 20 | `Coeff8` | 135 751 | 127.51 ms | 885.51 Mpair/s | 324.68 → 127.51 ms（**2.55×**） |
| 20 | `Nmod` | 135 751 | **93.47 ms** | **1 207.96 Mpair/s** | 133.18 → 93.47 ms（**1.42×**） |

> 模路径 d=20 现在达到 **1.21 Gpair/s**（`docs/hardening-audit-2026-11-19.md` §4.3 记为 "1.21 Gpair/s at d=20"）。

**[实测]** zym 的 6 个 30-bit NTT 素数（`crates/zym-poly/src/fft/primes.rs:23-72`）自洽：用 Python 独立验证，全部满足 `v2(p-1) == max_log`、`g` 为模 `p` 原根、`2^max_log | p-1`。

**[实测]** zym 表中的 8 个 "FLINT 50-bit FFT 素数"与 FLINT 源码逐值一致（`flint/src/fft_small/mpn_mul.c:71-78`），`p = odd·2^v2 + 1` 分解全部正确。

### 1.5 design.md 中需要修正的论断（详见 §10）

| design.md 论断 | 修正 |
|---|---|
| "SymEngine 的 `CSRMatrix` 除乘法外全部抛 `NotImplementedError`" | ❌ **反了**：`mul_matrix` **也**抛（`symengine/sparse_matrix.cpp:197-200`）。真正可用的是 `transpose`/`conjugate`/`elementwise_mul_matrix`；**全部线性代数**（LU/LDL/FFLU/FFLDU/QR/Cholesky/LU_solve/rank/det/inv/submatrix）都抛。`csr_matmat_pass1/pass2` 是**死代码**（已实现但全库无调用者） |
| "SymEngine 的 `eval_double` 在每次求值时都会因 `get_args()` 重新在堆上 `new Pow` 节点" | ❌ **关于 `Pow` 不成立**：`symengine/eval_double.cpp:71-80` 直接对 `double` 求 `std::pow`，不构造符号节点。**但论断的精神是对的** —— 真正的堆分配在 `Add::get_args()`（`symengine/add.cpp:397-413`）：每个系数 ≠ 1 的项都要新建一个 `Add` 节点 |
| "SymEngine 按含编译宏平移的 `TypeID` 哈希排序" | ⚠️ **部分属实**：确实按 `TypeID` 排序（`symengine/basic.cpp:33-45`），且 `TypeID` **用作哈希种子**（`symengine/add.cpp:72` `hash_t seed = SYMENGINE_ADD`）；但排序键里**没有哈希**（哈希只在 `RCPBasicKeyLess` 里做 tiebreak，`symengine/basic.h:228-239`）。**"编译宏平移" 被证伪**：`SYMENGINE_INCLUDE_ALL` 恒定义（`symengine/basic.h:43-48`），`type_codes.inc` 的所有条件条目**永远在场**，`TypeID` 数值**不随构建配置改变** |
| "Alkahest 的 72 B 节点（含 `Entry` 达 80 B）" | ⚠️ **72 B 属实**（`alkahest-core/src/kernel/pool.rs:212-256`：`ExprData` 56 B + 8 B 标志 + 8 B `zero_screen` = 72 B，无 padding）；**"含 `Entry` 达 80 B" 不精确** —— alkahest 的 IR 里**根本没有 `Entry` 类型**，真正的索引项是 `Slot{id:u32, hash:u32}` = **8 B**（`pool.rs:86-89`）。80 B 是 `boxcar::Entry<Node>` 的推算值，而 `boxcar` 源码不在本机，无法证实 |
| "Symbolica 的 `Atom` …… 每个节点是一次独立的 `Vec<u8>` 堆分配" | ⚠️ **粒度不对**：`Atom` 是 enum，每个变体持有一个 `RawAtom = Vec<u8>`（`symbolica/src/atom/representation.rs:465`）；但**整个表达式的子树被平铺进同一个 `Vec<u8>`**（`representation.rs:1721` `data.extend_from_slice(left); data.extend_from_slice(right);`）。即 **每个表达式一次分配**（不是每节点一次），代价是 **没有 DAG 共享**。"无子节点偏移表、第 k 个孩子需 O(k) 顺序扫描" **完全属实**（`representation.rs:2970,3002-3016`） |
| "SymEngine 32 B + 88~96 B 容器头" / "每整数 48 B" | ⚠️ **这些是 Debug/Teuchos 构建的数字**。默认 **Release**（自带 RCP，`symengine/CMakeLists.txt:556`）是：`Basic` **24 B**、`Integer` **40 B**、`Add` **88 B**、`Mul` **80 B**；Debug/Teuchos（`CMakeLists.txt:550`）才是 32/48/96/88。"GMP 分配"属实（`symengine/integer.h:22` 的 `mpz_class`） |
| "CUMODP 的源码中充斥着 114 处 `cudaThreadSynchronize`、254 处 `cudaMemcpy`" | ✅ `cudaThreadSynchronize` **114 处精确命中**（`cumodp-2.0/src/`，40 个非隐藏 `.cu`）。⚠️ `cudaMemcpy` 的 254 **在任何口径下都复现不了**：`src/` 299 处、`src/+include/` 391 处、全树 902 处；排除 `BigPrimeFieldFFT_3*` 后最接近 246–247 |
| "CUMODP 每次调用执行 275 次 `cudaMalloc` 的开销" | ❌ **混淆了两个量**：`src/` 里有 **342 个 `cudaMalloc` 调用点**（全树 803），但**单次调用**只做约 3 次（例：`list_stockham_host`，`cumodp-2.0/src/list_stockham.cu:655-666`） |
| "CUMODP 的 `list_stockham` 每级蝶形拆成 3 个全局内存 Kernel" | ✅ **属实，且比论断更糟**：每级 3 次 kernel launch **+ 3 次 `cudaThreadSynchronize`**（transpose / twiddle / butterfly，`cumodp-2.0/src/list_stockham.cu:617-628`，同步点在 `:301,486,575`） |

**被完整证实的高价值论断**："FLINT 闲置 `10` tag"、"alkahest 按 `ExprId` 排序"、"alkahest 无法回收死节点"（`alkahest/ARCHITECTURE.md:23-28` 自述）、"alkahest 72 B 节点"、"alkahest 的 `boxcar` 分块数组 + 分片索引"（`pool.rs:47-58,102-121`）、"FLINT 完全没有稀疏矩阵和 AMD/Markowitz"、"SymPy `fu()` 的 `has(tan, cot)` 全树扫描"（`sympy/simplify/fu.py:1656,1660`，每次 `fu()` 2 次全树扫描）、"Alkahest `NumericProgram` 不为死变量复用槽位"（`alkahest-core/src/eval/program.rs:338`）、"Symbolica 的 `SubSliceIterator` = `Checkpoint(usize)` 截断 + `Vec<u64>` 兼容位图"（`symbolica/src/id.rs:4987,5548-5560`）、"SymEngine 每次构造 Add/Mul 触发 3~4 次 malloc"（2 元 `Add` 简单路径实测 4 次）。

> **附带收获**：SymPy `fu()` 的默认度量是 `measure=lambda x: (L(x), x.count_ops())`（`sympy/simplify/fu.py:1578`）—— **zym 的 `NodeMeta { n_trig, n_ops }` 正是这个二元组的 Rust 化**，这是 zym 相对 SymEngine（其 `CountOpsVisitor` **不为负数计 NEG、不为有理分母计 DIV**，见 `symengine/visitor.cpp:314`）的一个**真实且重要的正确性优势**。但 zym 自己的 `count_ops` 实现与 SymPy 仍有偏差（§6.3 / R2）。

---

## 2. zym 当前实现的完整功能面

| 文件 | 行数 | 职责 | 对标 |
|---|---|---|---|
| `crates/zym-core/src/node.rs` | 406 | `Node8`（8 B POD）、`ExprId`、`Op`、`NodeFlags`、`FeatFlags`、`FunKind`、`NodeMeta`（16 B SoA） | SymEngine `Basic` / Symbolica `Atom` / alkahest `Node` |
| `crates/zym-core/src/arena.rs` | 1 112 | `ChunkedVec` 分块只追加向量、`RegionStorage`、`Arena`（Base/Scratch 双 Region）、`intern_raw`、`promote_to_base` | alkahest `boxcar` + Symbolica `AppendOnlyVec` |
| `crates/zym-core/src/intern.rs` | 113 | `Slot8`、`Shard`（128 B 对齐）、`ShardedIndex`（4..64 分片 `RwLock<HashTable<Slot8>>`） | alkahest 分片 intern |
| `crates/zym-core/src/canonical.rs` | 741 | Eager 规范化 `add`/`mul`/`pow`/`fun`/`neg`/`sub`、`cmp_canonical`、`structural_cmp` | SymPy `Add.flatten`/`Mul.flatten`、SymEngine `from_dict`、Symbolica `normalize.rs` |
| `crates/zym-core/src/symbol.rs` | 159 | `SymbolTable`（名字驻留 + 属性位 + 名字内容哈希） | SymPy `cacheit` 符号驻留 |
| `crates/zym-core/src/visitor.rs` | 224 | 显式栈前序/后序迭代器、`MAX_EXPR_DEPTH`、`count_ops` | SymEngine `visitor.h`、SymPy `count_ops` |
| `crates/zym-core/src/coeff/mod.rs` | 633 | `Coeff8`（8 B tagged）、四则运算、`hash_content`/`content_eq`/`cmp_content` | FLINT `fmpz` + `fmpq` |
| `crates/zym-core/src/coeff/bigint.rs` | 286 | `BigVal`（`malachite-nz` 有理数）、`BigArena`（Base/Scratch 双池，带 region tag） | FLINT `fmpz` 的 mpz 侧表 |
| `crates/zym-core/src/coeff/nmod.rs` | 217 | `Nmod`（24 B Möller–Granlund）、`Red3Acc`（192 B 延迟归约）、Shoup | FLINT `nmod_t` |
| `crates/zym-core/src/coeff/fp30.rs` | 230 | `Fp30`、`FourierPrime`（24 B）、`mul_hi_lo_16`、`fourier_reduction`、3 个 Fourier 素数 | CUMODP `fprime_t` |
| `crates/zym-poly/src/ctx.rs` | 256 | `MPolyCtx`：统一位宽指数域 + guard bit + `cmpmask` | FLINT `mpoly_ctx_t` |
| `crates/zym-poly/src/monomial.rs` | 148 | 单字/多字单项式加减、比较、整除、无分支 max/min | FLINT `mpoly` 内联 |
| `crates/zym-poly/src/mpoly.rs` | 665 | `MPoly` / `NmodMPoly`（SoA）、`from_dag`/`to_dag` | FLINT `fmpz_mpoly` |
| `crates/zym-poly/src/mul/johnson.rs` | 628 | Johnson 堆乘法 + **4t 阶梯分块多线程变体** | FLINT `_fmpz_mpoly_mul_johnson` |
| `crates/zym-poly/src/mul/array.rs` | 385 | 稠密 Scatter-Add（含并行 u128 累加器） | FLINT `nmod_mpoly_mul_array` |
| `crates/zym-poly/src/mul/mod.rs` | 65 | 四级乘法路由器 | FLINT 乘法分发器 |
| `crates/zym-poly/src/fft/primes.rs` | 186 | 6 个 30-bit NTT 素数 + 8 个 FLINT 50-bit 素数 + Miller–Rabin | FLINT `fft_small`、CUMODP 素数表 |
| `crates/zym-poly/src/fft/ntt30.rs` | ~470 | 30-bit NTT：radix-2/radix-4 Stockham、原地 Cooley–Tukey、批量变换、一元与 Kronecker 卷积、Fourier 表示转换 | CUMODP `list_stockham.cu` / `ct_fft_mont.cu`、FLINT `fft_small` |
| `crates/zym-poly/src/fft/mod.rs` | 15 | FFT 模块聚合导出 | — |
| `crates/zym-poly/src/div.rs` | 434 | 多项式除法：`divides`、一元 `divrem`/`gcd`、guard-bit 重打包 | FLINT `fmpz_poly_divrem`、`fmpz_mpoly` |
| `crates/zym-core/src/primes.rs` | 180 | 确定性 Miller–Rabin、`next/prev_prime`、`primitive_root`、素数批量生成 | FLINT `n_is_prime`、`n_nextprime` |
| `crates/zym-factor/src/gcd_dispatch.rs` | 271 | **6 段快速路径过滤器 + Brown/Zippel 选择** | FLINT `_fmpz_mpoly_gcd_algo_small` |
| `crates/zym-factor/src/gcd_info.rs` | 313 | `GcdInfo`（密度/时间估计）+ `Deflation`（缩放/膨胀） | FLINT `mpoly_gcd_info` |
| `crates/zym-factor/src/brown.rs` | 446 | Brown/Basu-Gao 稠密 GCD：多素数 + CRT + 高度界提前终止 | FLINT `fmpz_mpoly_gcd_brown` |
| `crates/zym-factor/src/zippel.rs` | 468 | Zippel 稀疏插值：`Gmarks` 支持锁定 + Newton 插值 | FLINT `fmpz_mpoly_gcd_zippel` |
| `crates/zym-factor/src/hensel.rs` | 337 | **仅**一元两因子 Hensel 提升（`hlift_quartic2`） | FLINT `fmpz_mpoly_gcd_hensel`（多元递归） |
| `crates/zym-factor/src/factor.rs` | 111 | Yun 平方自由分解（多元真形式）+ content 剥离 | FLINT `fmpz_mpoly_factor_squarefree` |
| `crates/zym-factor/src/zpoly.rs` | 343 | `MPoly` 上的 Z 算术助手（content/导数/高度/monic） | FLINT `fmpz_mpoly_*` 内联助手 |
| `crates/zym-factor/src/nmod_ops.rs` | 311 | `NmodMPoly` 上的 Brown/Zippel 模运算助手 | — |
| `crates/zym-linalg/src/dense/det.rs` | 360 | 行列式阶梯：`n<5` 余子式 / `n<25` Bareiss / 否则多模 LU+CRT | FLINT `fmpz_mat_det` |
| `crates/zym-linalg/src/dense/solve.rs` | 590 | 求解阶梯：`n≤3` Cramer / `n≤15` FFLU / `2·cols≥n` 多模 / 否则 Dixon | FLINT `fmpz_mat_solve` |
| `crates/zym-linalg/src/crt.rs` | 268 | `CrtAccumulator`（增量 Garner）+ 有理重构（连分数） | FLINT `_fmpq_reconstruct_fmpz` |
| `crates/zym-linalg/src/sparse/ordering.rs` | 218 | Markowitz 枢轴序 + 精确最小度序（AMD 风格） | **FLINT 完全没有** |
| `crates/zym-linalg/src/sparse/etree.rs` | 318 | 消元树 + **精确非零槽位预算** + 无分支指令流 | **FLINT 完全没有** |
| `crates/zym-linalg/src/sparse/mna_solver.rs` | 553 | **电路 MNA 传递函数求解器**（多素数傅里叶求值 + NTT 插值 + CRT + 精确证书） | **FLINT 完全没有** |
| `crates/zym-linalg/src/sparse/csr.rs` | 135 | 通用 CSR 矩阵 | **FLINT 没有稀疏矩阵** |
| `crates/zym-linalg/src/sparse/spoly.rs` | 181 | `SPoly`：`s` 的稀疏整系数一元多项式 | — |
| `crates/zym-linalg/src/dense/matrix.rs` | 215 | `DenseMatrix`（行主序 `Vec<Coeff8>`） | FLINT `fmpz_mat` |
| `crates/zym-gpu/src/lib.rs` | 84 | 聚合导出 + `GpuError`（8 个变体）+ `GpuResult` | — |
| `crates/zym-gpu/src/context.rs` | 167 | `GpuContext`：Vulkan→Metal→DX12→GL→all 依次尝试，失败则 **CPU 仿真后端**；`max_storage_buffers_per_shader_stage: 8` | alkahest `jit/backend.rs`（Rust 侧**无降级**） |
| `crates/zym-gpu/src/buffer_pool.rs` | 261 | `DeviceBufferPool`（2 的幂 size class）+ `CpuBufferPool` + `GpuPooledBuffer`/`CpuPooledBuffer`（`Drop` 自动归还） | CUMODP（**无池**，每次 `cudaMalloc`） |
| `crates/zym-gpu/src/batch_ntt.rs` | 914 | 批量 NTT + **单 Command Encoder 卷积** + 16×16 转置；`build_dit_plan` 生成完整 dispatch 计划 | CUMODP `src/list_stockham.cu`（每级 3 核 + 3 同步） |
| `crates/zym-gpu/src/mat_mod.rs` | 618 | 多素数批量 GEMM + **常驻 LU**（`batched_matmul` / `batched_lu`） | FLINT `nmod_mat_lu`（CPU）、alkahest Gröbner CUDA（每列 3 次往返） |
| `crates/zym-gpu/src/poly_mul.rs` | 405 | GPU 稀疏多项式乘法（pair expand → radix sort → segmented reduce） | CUMODP **无对应物**（只做一元稠密 C-Cube） |
| `crates/zym-gpu/shaders/fp30_arith.wgsl` | 82 | 30-bit Fourier 算术的 WGSL 移植 | CUMODP `include/montmulmod.h`（CUDA 版） |
| `crates/zym-gpu/shaders/stockham_ntt.wgsl` | 322 | **9 个 kernel**：`stage`/`scale`/`pointwise`/`bit_reverse`/`fused_ntt`/`fused_ntt_whole`/`dit_stage`/`dit_scale`/`transpose_16x16` | CUMODP `src/list_stockham.cu` |
| `crates/zym-gpu/shaders/poly_mul_radix.wgsl` | 162 | GPU 稀疏乘法：pair expand → LSD radix sort（`key_lo`/`key_hi`）→ segmented reduce | **7 个参考库均无** |
| `crates/zym-gpu/shaders/nmod_gemm.wgsl` | 154 | 16×16 分块 GEMM（`tile_a`/`tile_b` 共享瓦片）+ `normalize_row` + `lu_row_update` | FLINT `nmod_mat`（CPU） |
| `crates/zym-gpu/tests/*.rs` | 476 | 6 个测试文件：卷积 3 + mat_mod 3 + NTT 等价 2 + shader 校验 1 + 稀疏乘 1 + buffer_pool 1 | — |

**design.md 已规划但尚未落地的模块**：

```text
crates/zym-core/src/coeff/persist.rs        ✗
crates/zym-poly/src/mul/kronecker.rs        ✗
crates/zym-poly/src/fft/sd_ntt.rs           ✗（CPU 侧 30-bit NTT 已由 ntt30.rs 实现；
                                              仍缺 50-bit 浮点截断 NTT 与 WGSL 对拍）
crates/zym-py / zym-wasm / zym (facade)    ✗
crates/zym-gpu/shaders/{subres_eval}.wgsl                         ✗ 未实现
（其余 4 个着色器与全部 Rust 管线已落地，见 §8）
crates/zym-gpu → zym-poly 的接线（GPU 稀疏乘进入 mul 路由器）        ✗ 未实现
crates/zym-linalg/**（AMD/Markowitz、稀疏槽位编译、MNA 求解器）      ✗ 未实现
crates/zym-factor/**                                              ✗ 未实现
crates/zym-rules/** / zym-jit/** / zym-py/** / zym-wasm/**        ✗ 未实现
crates/zym-factor/**  (brown/zippel/hensel/factor/gcd_info/gcd_dispatch)         ✗
crates/zym-linalg/**  (bareiss/multi_mod/dixon/csr/ordering/etree/mna_solver)     ✗
crates/zym-rules/**  (cost/discr_net/ac_matcher/engine/trig)                     ✗
crates/zym-jit/**  (ir/cpe/interp/cranelift/llvm/wgsl_codegen)                    ✗
benches/p3_modular_gcd_linalg.rs / p5_circuit_mna.rs                              ✗
```

---

## 3. 子系统一：表达式表示与内存布局

### 3.1 节点布局并排

```text
┌─ zym: Node8 (8 B, repr(C), Pod) ─────────────────────────────┐
│ bit 63..56 │ 55..48 │ 47..32          │ 31..0                │
│ op: u8     │ flags  │ arity: u16      │ payload: u32         │
└───────────────────────────────────────────────────────────────┘
   8 个节点 / 64 B 缓存行；子节点在独立的 children: ChunkedVec<ExprId> 流
   平行冷表 NodeMeta (16 B): hash64 u64 | feat_mask u32 | n_trig u16 | n_ops u16
```

```text
┌─ SymEngine: Basic + RCP ────────────────────────────────────┐
│ Release（自带 RCP）：Basic 24 B │ Integer 40 B │ Add 88 B │ Mul 80 B
│ Debug/Teuchos：       Basic 32 B │ Integer 48 B │ Add 96 B │ Mul 88 B
│ Basic 成员：vptr 8 │ refcnt 4 │ pad 4 │ hash_ u64 │ typeID 4 │ pad 4
│ Add: Basic + umap_basic_num dict_   Mul: Basic + map_basic_basic dict_
└───────────────────────────────────────────────────────────────┘
```

```text
┌─ Symbolica: Atom (enum, 24/32 B) + Vec<u8> 堆块 ─────────────┐
│ enum { Num, Var, Fun, Pow, Mul, Add, Zero }                  │
│ 每个变体只有一个字段 data: RawAtom = Vec<u8>（24 B 头 + 堆块）│
│ 整棵子树平铺进同一个 Vec<u8>（每表达式 1 次分配，无 DAG 共享）│
└───────────────────────────────────────────────────────────────┘
```

```text
┌─ alkahest: Node (72 B) + boxcar::Entry (80 B) ───────────────┐
│ ExprData (56 B, 14 变体 owning enum，含 String/Vec/rug)      │
│ + mult_commutative + depth u32 + 3 个标志位                  │
│ 驻留槽 Slot (8 B) = { id u32, hash32 u32 }                   │
└───────────────────────────────────────────────────────────────┘
```

**每节点实际驻留成本**（以 2 元 `Add` 为例）：

| 库 | 节点本体 | 索引/元数据 | 子节点 | 合计 |
|---|---|---|---|---|
| **zym** | 8 B | 16 B (`NodeMeta`) + 8 B 驻留槽 | 8 B (2×`ExprId`) | **40 B** |
| SymEngine | Release 24 B / Debug 32 B (`Basic`) | 哈希表/红黑树节点（每项一次分配） | 2×8 B RCP（在 `Add` 的 map 内） | **Release ≈120 B / Debug ≈128 B** |
| Symbolica | 24–32 B + 堆块 | 无 | 子节点**字节内联** | **≈32 B + 整棵子树字节**（深度 d ⇒ O(子树大小)） |
| alkahest | 72 B | 8 B 槽 | `Vec<ExprId>` 单独分配 | **≥80 B**（官方 RSS ≈200 B/节点） |

> **Symbolica 的"深度 d ⇒ O(子树大小)"是关键差异**：它的 `Add` 把两个子 Atom 的字节**直接 extend 进自己的缓冲**（`symbolica/src/atom/representation.rs:1721`），所以一个深度 d 的表达式占用 O(总字节) 而不是 O(节点数)。zym 的分块 arena 是 O(节点数)。
>
> ⚠️ **粒度修正**：design.md 说 Symbolica "每个节点是一次独立的 `Vec<u8>` 堆分配"并不准确 —— 是**每个表达式一次分配**（整个子树平铺在一块 `Vec<u8>` 里）。代价不是"每节点一次堆分配"，而是**完全没有 DAG 共享**：同一个子表达式出现两次就存两份字节。

### 3.2 Hash Consing：四种"相等"实现

| 库 | 相等判定 | 驻留 | 哈希是否内容寻址 | 碰撞处理 |
|---|---|---|---|---|
| **zym** | `ExprId` 整数相等 | 全局分片驻留表 | **是** | 32-bit 相同才回查 arena 做完整结构比较（`arena.rs:841`） |
| SymEngine | 虚函数 `__eq__` 结构比较（`symengine/add.cpp:88`） | **无** | `__hash__` 内容哈希（`symengine/add.cpp:72`），仅用于 map 排序 | N/A |
| Symbolica | **字节级相等**（`src/atom.rs:2504`） | **无**（仅求值器 CSE，`src/evaluate/tree.rs:1366`） | `Hash for Atom` = 字节哈希（`src/atom.rs:3334`） | 求值器 CSE 用完整字节 key 校验（`src/atom/representation/compact.rs:46`） |
| SymPy | `_hashable_content()` 元组精确比较（`sympy/core/basic.py:519`） | 符号 + `Add`/`Mul` 的 1 000 项 LRU（`sympy/core/cache.py:134`） | `hash((class_name, *content))`（`sympy/core/basic.py:344`） | LRU 淘汰 → 同一符号可能被重建（`sympy/core/symbol.py:412`） |
| alkahest | `ExprData` 深比较（`alkahest-core/src/kernel/pool.rs:174`） | 全局分片驻留表 | `foldhash` + **每池随机种子**（`pool.rs:129,141`）⇒ **跨进程不可复现** | 32-bit 相同则深比较 `ExprData` |

**结论**：zym 与 alkahest 的驻留**机制**几乎同构（8 B 槽 `{id, hash32}`、128 B 对齐分片、读锁命中/写锁未命中重探测、只存 hash32 不重算节点哈希）。两者的关键差异只有两条，但都是致命的：

| | alkahest | zym |
|---|---|---|
| 哈希种子 | `RandomState`（每池随机） | **固定** `"ZYM_CAS0"` = `0x5A594D5F_4341_5330`（`arena.rs:308`） |
| 规范序 | 按 `ExprId`（池分配序号） | 按内容 hash64（名字/结构派生） |

所以 **zym 是 alkahest 的"正确版"**：同样的内存布局、同样的分片策略，但把两处"顺序依赖"换成了"内容依赖"。

### 3.3 规范序：四种内容寻址策略

```text
zym:       (op: u8, meta.hash64: u64, structural_cmp)          ← opcode 优先 + 内容 hash + 结构兜底
           canonical.rs:119-135
SymEngine: (TypeID enum 值, per-class compare())                ← 类型码优先
           symengine/basic.cpp:33-46
           map 键序 RCPBasicKeyLess = (hash, 结构)              ← 内部退化为 hash 优先
           symengine/basic.h:228-239
SymPy:     (class_key, (len(args), 递归 sort_key), exp, coeff)  ← 类名优先级优先
           sympy/core/expr.py:170-201 + sympy/core/basic.py:58-95
alkahest:  args.sort_unstable() on ExprId                       ← 依赖分配顺序
           alkahest-core/src/kernel/pool.rs:838, 852
Symbolica: 内部 = 字节序（含注册序 symbol id）                  ← 依赖注册顺序
           src/normalize.rs:27-39
           打印态 = 名字排序（与注册序无关）src/printer.rs:917,946
```

| 性质 | zym | SymEngine | SymPy | alkahest | Symbolica（内部） |
|---|---|---|---|---|---|
| 与 interning 顺序无关 | ✅ | ✅ | ✅ | ❌ | ❌ |
| 与插入顺序无关 | ✅ | ✅ | ✅ | ✅（池内） | ❌ |
| 跨进程可复现 | ✅ 固定种子 | ✅ | ✅ | ❌ 随机种子 | ⚠️ 同注册序下 |
| 排序代价 | hash 命中 O(1) | `unordered_map`→`std::map` 重排 O(n log n)（`symengine/add.cpp:122-124`） | 递归 sort_key | id 排序 O(n log n) | 字节比较 O(len) |
| 排序是否分配内存 | 否（TLS 池） | **是**（每次比较重建 map） | 是 | 否 | 否 |

> **zym 相对 SymEngine 的实质改进**：SymEngine 的 `Add::compare` 每次比较都要把 `unordered_map` 重建为 `std::map`（`symengine/add.cpp:122-124`），这是纯浪费。zym 在构造期就按内容序排好（`canonical.rs:416` `sort_terms`），比较期只读已排序数组。
>
> **zym 相对 Symbolica 的实质改进**：Symbolica 把 symbol id 编进序列化字节，使内部序依赖注册序；其 printer 只能用"渲染成字符串再排序"获得与注册序无关的输出（`src/printer.rs:917`），一次 O(n log n) 字符串排序 + 分配。zym 的 `hash64` 在构造时一次算好，排序直接比较 `u64`。

### 3.4 遍历与递归安全

| 库 | 遍历方式 | 深度保护 |
|---|---|---|
| **zym** | 全部显式堆栈（`Vec<PreFrame>`/`Vec<PostFrame>`，`visitor.rs:27,77`） | ✅ `MAX_EXPR_DEPTH = 65_536`（`visitor.rs:13`）→ `VisitError::DepthLimitExceeded` |
| SymEngine | **递归**（`symengine/visitor.cpp:19-24,33-53`） | ❌ 全库未找到 `recursion`/`max_depth`/`stack overflow` |
| SymPy | 混合（`count_ops` 显式栈；`Basic.compare` 递归，`sympy/core/basic.py:440-448`） | ❌ 依赖 CPython 默认 1 000 层 |
| Symbolica | 迭代 + 显式回溯栈 | 未确认 |
| alkahest | 迭代 + Rayon 分层 + **分段栈**（`simplify/stack.rs:52-94`，16 MiB 段） | ✅ 但机制不同：为 Rayon worker 的 2 MiB 小栈兜底 |

**[源码]** zym 的 `Arena::promote_to_base`（`arena.rs:994`）与 `structural_cmp`（`canonical.rs:138`）同样是显式栈实现，注释明确写 "never recursion"。

### 3.5 符号表

| 库 | 驻留 | 哈希键 | 属性 |
|---|---|---|---|
| **zym** | `RwLock<HashMap<String, SymbolId>>` + `Vec<SymbolData>`（`symbol.rs:40-44`） | **名字 + 属性**（`symbol.rs:58-64`） | 5 个属性位（`symbol.rs:22-30`），可合并 |
| SymEngine | **无**（`symengine/symbol.h:87` 每次 `make_rcp`） | 名字（`symengine/symbol.cpp:9`） | 无 |
| SymPy | LRU 缓存（`sympy/core/symbol.py:412`） | 名字 + assumptions | assumptions 字典 |
| Symbolica | 全局 `str_to_id` + `ID_TO_STR: AppendOnlyVec`（`src/state.rs:271,289`） | **注册序 id**（进序列化字节） | `Symbol` 结构体属性 |
| alkahest | 符号名直接内联在 `ExprData::Symbol{name: String}`（`expr.rs:216`） | 名字 | `domain` + `commutative` |

> zym 的 `SymbolTable::intern_with_attrs`（`symbol.rs:71`）在已存在符号上再次注册时**合并**属性位并重算哈希（`symbol.rs:97-110`）——这是其他库都没有的语义，但它会**改变已驻留符号的 `hash64`**，进而改变所有引用该符号的节点的 `hash64`（见 §9 风险 R3）。

---

## 4. 子系统二：系数表示与有限域算术

### 4.1 `Coeff8` 的 tagged 布局

```text
Coeff8 (8 B)
bit 63 62 │ 61 60 │ 59      │ 58 ......................... 31 │ 30 .................. 0
┌─────────┬────────┬─────────┬──────────────────────────────┬───────────────────────┐
│ 00/11   │  ——    │   ——    │ 小整数（62-bit 二补码）        │                       │
│ 01      │  ——    │   ——    │ [num: i30 (61..32)] [den:u32]│ 小有理数内联           │
│ 10      │ kind:2 │ region  │  BigId (u32)                 │ 侧表引用               │
└─────────┴────────┴─────────┴──────────────────────────────┴───────────────────────┘
   tag=0 → 非负小整数 [0, 2^62-1]
   tag=3 → 负小整数 [-(2^62-1), -1]
   tag=1 → 内联小有理数（num 有符号 30-bit，den 无符号 32-bit > 1）
   tag=2 → 侧表引用；bit 61..60 = BigInt(0)/BigRat(1)；bit 59 = region(base/scratch)
```

（`coeff/mod.rs:36-184`；region 位是快照时刻新加入的，`coeff/mod.rs:52` `BIG_REGION_BIT`。）

**与 FLINT `fmpz` 的逐位关系** —— FLINT 自己的文档给出了权威编码表（`flint/doc/src/fmpz/representation.md:19-24`）：

| 顶部 2 bit | FLINT 含义 | zym 含义 |
|---|---|---|
| `00` | 值 `w` 本身，`0 ≤ w ≤ 2^62−1` | 同 |
| `11` | 值 `w` 本身，`−(2^62−1) ≤ w < 0` | 同 |
| `01` | **指针**：`4·(w − 2^62)` 是 `mpz_struct` 地址 | **内联小有理数**（30-bit num + 32-bit den） |
| `10` | **闲置** | **侧表 `BigId`** |

FLINT 的宏（`flint/src/flint.h.in:468-478`）：

```c
#define SMALL_FMPZ_BITCOUNT_MAX (FLINT_BITS - 2)               /* 62 */
#define COEFF_MIN (-((WORD(1) << SMALL_FMPZ_BITCOUNT_MAX) - WORD(1)))
#define COEFF_MAX ((WORD(1) << SMALL_FMPZ_BITCOUNT_MAX) - WORD(1))
#define PTR_TO_COEFF(x) (((ulong) (x) >> 2) | (WORD(1) << (FLINT_BITS - 2)))
#define COEFF_TO_PTR(x) ((mpz_ptr) ((ulong) (x) << 2))
#define COEFF_IS_MPZ(x) (((x) >> SMALL_FMPZ_BITCOUNT_MAX) == WORD(1))
```

⇒ **design.md 的论断"FLINT `fmpz` 只用了 `00/11/01` 三个状态，闲置了 `10`"完全属实**（`flint/doc/src/fmpz/representation.md:19-24` 明列 `10 = unused`）。zym 正是复用了这个闲置槽位 —— 但**语义不同**：FLINT 的 `01` 存的是 **GMP 指针**（右移 2 位利用 4 字节对齐），zym 的 `01` 存的是**内联有理数**、`10` 存**侧表索引**。所以 zym 的编码是 FLINT-**兼容**（不冲突）但**不互换**。

**与 FLINT `fmpq` 的对比**：FLINT 的 `fmpq` 恒为 `struct { fmpz num; fmpz den; }` = **16 B**（`flint/src/flint.h.in:453-460`），**没有内联有理数**；归约靠显式 `fmpq_canonicalise`（`flint/src/fmpq/canonicalise.c:14-43`）。**zym 的内联有理数比 FLINT 密度高一个数量级**——这是 zym 相对 FLINT 的真实增量。

### 4.2 精确算术快速路径

zym `Coeff8` 四则运算（`coeff/mod.rs:370,410`）分三层：

1. **双小整数** → 直接 `i128` 运算（`coeff/mod.rs:374-375`）。
2. **含小有理数** → `i128` 交叉相乘后 `from_rat_i128` 归约（`coeff/mod.rs:376-381`）。
3. **含大数** → `BigVal` 运算后 `demote` 回内联（`coeff/mod.rs:382-387`）。

`from_rat_i128` 用**二进制 GCD**（`gcd_u128`，`coeff/mod.rs:595`）归约；`BigVal::from_parts`（`bigint.rs:71`）用 `malachite-nz` 的 `Natural::gcd`（`bigint.rs:34`）—— **小路径与大路径用了两套不同的 GCD 实现**。

**FLINT 对照**：FLINT 的 promote/demote 是 `fmpz_set_si`（`flint/src/fmpz.h:146-157`）里显式判 `val >= COEFF_MIN && val <= COEFF_MAX`，demote 是 `_fmpz_demote_val`（`flint/src/fmpz/link/fmpz_gc.c:160-181`）。**FLINT 保证一个数值只有一个合法表示**（小值永远 inline，大值永远 mpz），所以 FLINT 不可能出现"同一个值有两种编码"的问题。zym 的 `Coeff8::demote`（`coeff/mod.rs:233`）也做了同样的保证，但 `Coeff8::from_big_int_id`（`coeff/mod.rs:138`）是**公开**的，绕过了 demote —— 见 §9 风险 R1。

**gmpy2 对照**：gmpy2 **不**在每次运算后调 `mpq_canonicalize`，只有 10 处手工改过 num/den 的地方才调（`gmpy2/src/gmpy2_convert_gmp.c:701,735,750`、`src/gmpy2_binary.c:121,786`、`src/gmpy2_mpq_misc.c:413,422,426,435`、`src/gmpy2_truediv.c:81`），其余靠 GMP 的 `mpq_*` 自带归约。**zym 必须在纯 Rust 里显式做归约**（`bigint.rs:71-90` + `coeff/mod.rs:202-229`），这一点与 gmpy2 的"隐式依赖 GMP"形成鲜明对比。

### 4.3 `Nmod`：FLINT `nmod_t` 的逐字段复刻

```text
FLINT nmod_t (flint.h.in:442-448)          zym Nmod (coeff/nmod.rs, 2026-11-19)
┌──────────┬──────────┬──────────┐          ┌──────────┬──────────┬──────────┬──────────┬──────────┬──────────┬──────────┐
│ n: ulong │ ninv     │ norm     │  24 B    │ n: u64   │ ninv     │ norm     │ d: u64   │ b1: u64  │ b2: u64  │ inv64    │  56 B
└──────────┴──────────┴──────────┘          └──────────┴──────────┴──────────┴──────────┴──────────┴──────────┴──────────┘
  ninv = floor((2^128 - 1)/(n<<norm)) - 2^64     同
  norm = flint_clz(n)                          同
                                             + d     = n << norm         （FLINT 在宏里现算，zym 预存为字段）
                                             + b1    = 2^64 mod n        （Barrett 折叠用）
                                             + b2    = 2^128 mod n       （Barrett 折叠用）
                                             + inv64 = floor(2^64 / n)  （无除法字归约用）
```

> ⚠️ **布局已变更**：zym 的 `Nmod` 从 **24 字节扩展到 56 字节**（`coeff/nmod.rs` 的 `const _: () = assert!(size_of::<Nmod>() == 56)`）。多出的 4 个字段是为了让 `Red3Acc::reduce` 与 `reduce_word` **完全避开 `%` 与 `/`**（见 §4.4）。代价是每个模数上下文从 24 B 涨到 56 B。
> ⚠️ **一处文档滞后**：`crates/zym-core/src/lib.rs` 的模块文档仍写着 "`Nmod == 24`"，与同文件里的 `assert!(size_of::<Nmod>() == 56)` **矛盾** —— 待修的注释 bug。

FLINT `nmod_init`（`flint/src/nmod.h:513-519`）：

```c
NMOD_INLINE void nmod_init(nmod_t * mod, ulong n)
{
    mod->n = n;
    mod->norm = flint_clz(n);
    mod->ninv = n_preinvert_limb_prenorm(n << (mod->norm));
}
```

zym `Nmod::new`（`coeff/nmod.rs:27-36`）数学等价，但用 **u128 除法**直接算 `ninv`：

```rust
let num = (((!d) as u128) << 64) | (u64::MAX as u128);
let ninv = (num / (d as u128)) as u64;
```

⇒ **zym 的 `ninv` 计算是一次 128-bit 除法，FLINT 是查表 + 几次乘法**（`flint/src/ulong_extras/preinvert_limb.c:127-144`）。`Nmod::new` 只在上下文创建时调用一次，**影响很小**；但 `Nmod::mul`（`coeff/nmod.rs:75-97`）每次调用都重算 `d = self.n << self.norm`，而 FLINT 把它**提到宏外**（`nmod.h:166-182` `NMOD_MUL_PRENORM` 把 `nxx` 提到 `do{}while` 外）。这是 zym 内层循环里一条**可以省掉的移位**。

**Shoup 乘**：两者公式**完全一致**。

```c
/* FLINT ulong_extras.h:703-709 */
ulong n_mulmod_precomp_shoup(ulong a, ulong n)
{ ulong a_precomp, r; udiv_qrnnd(a_precomp, r, a, UWORD(0), n); return a_precomp; }
/* FLINT ulong_extras.h:711-722 */
ulong n_mulmod_shoup(ulong a, ulong b, ulong a_precomp, ulong n)
{ ulong res, p_hi = n_mulhi(a_precomp, b);
  res = a * b - p_hi * n; if (res >= n) res -= n; return res; }
```

```rust
/* zym coeff/nmod.rs:115-130 */
pub fn precompute_shoup(self, w: u64) -> u64 { ((((w % self.n) as u128) << 64) / (self.n as u128)) as u64 }
pub fn mul_shoup(self, x: u64, w: u64, w_precomp: u64) -> u64 {
    let q = ((w_precomp as u128) * (x as u128)) >> 64;
    let prod = (w as u128) * (x as u128);
    let mut r = prod - q * (self.n as u128);
    if r >= self.n as u128 { r -= self.n as u128; }
    r as u64
}
```

⚠️ **一个语义差异**：FLINT 的 `n_mulmod_shoup(a, b, a_precomp, n)` 中 `a_precomp` 对应**固定操作数 `a`**，变量操作数是 `b`；zym 的 `mul_shoup(x, w, w_precomp)` 对应固定操作数 `w`，变量操作数是 `x`。**命名顺序相反但数学一致**——只要调用方不搞混即可。zym 当前 `mul_shoup` **在 zym 全库无调用点**（`precompute_shoup`/`mul_shoup` 只定义未使用），而 design.md §3.2 说"固定乘数一律走 Shoup"——**这条优化尚未接入任何内核**。

### 4.4 `Red3Acc`：归约实现（**已由慢 4 次除法改为零除法 Barrett 折叠**）

```text
FLINT NMOD_RED3 / nmod_red3_precomp_struct     zym Red3Acc (coeff/nmod.rs:175-217)
  预计算 floor(B²/n)，纯乘法折叠              3 次 128-bit % 归约
  无除法                                      每次调用重算 2^64 mod n
```

**旧实现（2026-11-18 快照）**：

```rust
pub fn reduce(&self, m: &Nmod) -> u64 {
    let n = m.n as u128;
    let b64 = ((1u128 << 64) % n) as u128;         // ← 每次调用一次 128-bit 除法
    let mut r = (self.w[2] % m.n) as u128;          // ← 又一次
    r = (r * b64 + (self.w[1] % m.n) as u128) % n;  // ← 又一次
    r = (r * b64 + (self.w[0] % m.n) as u128) % n;  // ← 又一次
    r as u64
}
```

⇒ **4 次 128-bit 除法/取模**。FLINT 的对应路径（`flint/src/nmod.h:200-253`）只用乘法。

**✅ 已修复（2026-11-19）**：现在的实现是**纯乘加 Barrett 折叠，零 `%` 零 `/`**：

```rust
pub fn reduce(&self, m: &Nmod) -> u64 {          // coeff/nmod.rs
    let w0 = m.reduce_word(self.w[0]);
    let w1 = m.reduce_word(self.w[1]);
    let w2 = m.reduce_word(self.w[2]);
    let r = m.add(m.mul(w2, m.b2), m.mul(w1, m.b1));
    m.add(r, w0)
}
```

其中 `reduce_word`（`coeff/nmod.rs:197-206`）用预计算的 `inv64 = ⌊2^64/n⌋` 做 Barrett 商估计：

```rust
let q = (((w as u128) * (self.inv64 as u128)) >> 64) as u64;
let r = w.wrapping_sub(q.wrapping_mul(self.n));
if r >= self.n { r - self.n } else { r }
```

⇒ 估计的商至多比真商小 1，故 `w - q·n ∈ [0, 2n)`，**一次条件减**即完成归约；且**对 `n > 2^63`（此时 `⌊2^64/n⌋ = 1`）同样正确**。

**影响面**：`mul_johnson_nmod` 内层每归并一个输出单项式调用一次 `reduce3`；`mul_array_nmod` 的大模数路径每输出单项式调用一次。这条修复与 B12（路由顺序修正）共同支撑了 d=20 模乘从 **133.18 ms → 93.47 ms**（§1.4）。

> **参考**：FLINT 的对应机制是 `nmod_red3_precomp_struct`（`flint/src/nmod.h:200-253`），预计算 `floor(B²/n)` 并用纯乘法折叠。zym 现在的 `b1`/`b2`/`inv64` 三字段与 FLINT 的思路**一致但更通用**（同时覆盖 `u64` 单字归约与 `u128` 归约）。

### 4.5 `Nmod::inv` 与 FLINT

zym `Nmod::inv`（`coeff/nmod.rs:134-158`）用 **i128 中间量的扩展欧几里得**。
FLINT 的 `fmpz_mod_inv` 用 `fmpz_gcdinv`（`flint/src/fmpz_mod/inv.c:20`），大数回退 GMP `mpz_invert`（`flint/src/fmpz/invmod.c:82,111`）。
FLINT **没有** Fermat 预计算的逆（`n_powinv` 在 FLINT 中**不存在**；最近的是 `n_powmod_ui_preinv`，`flint/src/ulong_extras/powmod_ui_preinv.c:14-54`）。
⇒ zym 的选择与 FLINT 一致（扩展欧几里得），无问题。

### 4.6 `Fp30` / `FourierPrime`：与 CUMODP 的逐行比对

```text
CUMODP fprime_t (cumodp-2.0/include/types.h:110-118)   zym FourierPrime (coeff/fp30.rs:86-101)
┌──────────┬──────────┬──────────┬──────────┬──────────┬──────────┐
│ p: sfixn │ c: sfixn │ npow     │ rpow     │ r        │ rnpow    │  24 B
└──────────┴──────────┴──────────┴──────────┴──────────┴──────────┘
   字段名、顺序、语义完全一致；唯一差别是 signedness（int32 vs u32）
```

CUMODP 的注释即权威语义（`include/types.h:108-117`）：

```c
///////////////////////
// p = c * 2^npow + 1
///////////////////////
typedef struct {
    sfixn p;      sfixn c;      sfixn npow;
    sfixn rpow;   // 2^rpow is the smallest POT larger than p
    sfixn r;      // r = 2^rpow % p
    sfixn rnpow;  // rnpow = rpow - npow
} fprime_t;
```

CUMODP 的初始化（`include/inlines.h:493-504`）与 zym 的 `FourierPrime::from_p`（`coeff/fp30.rs:108-122`）**数学等价**，且 zym 的 3 个内置素数与 CUMODP `init_fourier_prime` 的输出**逐字段相同**（469762049 → npow 26 / c 7 / rpow 29 / r 67108863 / rnpow 3；754974721 → 24/45/30/318767103/6；998244353 → 23/119/30/75497471/7）。

**素数来源差异**：
- CUMODP 的默认素数是 **469762049**（`src/main.c:34`、`src/stockham.cu:666`、`src/ct_fft_mont.cu:827`、`src/subproduct_tree.cu:431`）；另有 100 素数的 Fourier 素数表（`modpn/src/CONSTANTS.c:34-52`）和 512 素数表（`include/primesFFT.h:33-85`）。
- **`998244353` 不是 CUMODP 的素数**（两个表里都没有，全库 grep 无命中）。**它是 zym 自选的**，来自 FLINT/常见 NTT 生态。
- `754974721` 在 CUMODP 表中（`modpn/src/CONSTANTS.c:40`，= 45·2²⁴+1），但不是默认。

#### `fourier_reduction`：**zym 修掉了 CUMODP 的一个 32-bit 溢出 bug**

CUMODP 的唯一实现（`cumodp-2.0/include/montmulmod.h:77-105`）：

```c
sfixn fourier_reduction(sfixn a, sfixn b, const fprime_t * const fpp) {
    mul_hi_lo(&a, &b, fpp->rpow);          // q1, r1
    sfixn p = fpp->p, x = p - 1;
    mul_hi_lo(&b, &x, fpp->rpow);           // q2, r2
    a -= b;                                 // q1 - q2
    x *= fpp->c;                            // ← 先乘 c（signed int32，可能溢出！）
    x = (usfixn)x >> fpp->rnpow;            // ← 后移位
    a += x;
    a += (a >> BASE_1) & p;  a -= p;  a += (a >> BASE_1) & p;
    return a;
}
```

zym（`coeff/fp30.rs:211-222`）：

```rust
pub fn fourier_reduction(a: u32, b: u32, fp: &FourierPrime) -> u32 {
    let (q1, r1) = mul_hi_lo_shift(a, b, fp.rpow);
    let (q2, r2) = mul_hi_lo_shift(r1, fp.p - 1, fp.rpow);
    let mut t = q1.wrapping_sub(q2);
    let x = (r2 >> fp.rnpow).wrapping_mul(fp.c);   // ← 先移位后乘（不溢出）
    t = t.wrapping_add(x);
    t = t.wrapping_add(0u32.wrapping_sub(t >> 31) & fp.p);
    t = t.wrapping_sub(fp.p);
    t = t.wrapping_add(0u32.wrapping_sub(t >> 31) & fp.p);
    t
}
```

数学上 `q3 = c·r2 / 2^rnpow`。CUMODP 计算的是 `(c·r2 mod 2^32) >> rnpow`（**32-bit 有符号乘后溢出**）；zym 计算 `(r2 >> rnpow)·c`，其中 `r2 >> rnpow < 2^npow` 且 `c·2^npow < p < 2^30`，**不会溢出**。

**数值核验**（对 3 个素数各 10 万组随机 `(a,b)`，与精确 Montgomery 值 `a·b·R⁻¹ mod p` 比对）：

| 素数 | c | rpow/rnpow | CUMODP C 代码 vs 精确 | zym vs 精确 | 两者差异 |
|---|---|---|---|---|---|
| 469762049 | 7 | 29 / 3 | 0 处不符 | 0 处不符 | 0 |
| 998244353 | 119 | 30 / 7 | **93 851 处不符** | 0 处不符 | 93 851 |
| 754974721 | 45 | 30 / 6 | **87 389 处不符** | 0 处不符 | 87 389 |

具体例子：`p = 998244353, a = b = 1` → 精确值 `928055296`；CUMODP 的字面 C 代码返回 `22085632`；**zym 返回正确值**。

⇒ **zym 的 `fourier_reduction` 不是 CUMODP C 代码的逐字翻译，而是它的修正版。** zym 的默认素数 `469762049`（c = 7）下两者逐位相同，所以 zym 未受影响；但 zym 自选的 `998244353`（c = 119）**必须**用 zym 的顺序。CUMODP 自己的 modpn "improved Montgomery" 用的正是 zym 的顺序（先移位后乘 c，`modpn/src/inlineFuncsOld.h:257-284`），可佐证 zym 的顺序才是正确约定。

> **建议**：把 `coeff/fp30.rs:208-209` 的注释"CUMODP's two-multiplication Fourier reduction"改为"基于 CUMODP `montmulmod.h:77-105` 的两乘法 Fourier 归约，**q3 项的求值顺序已修正**（先移位后乘 c），以避免 `c ≥ 45` 时的 32-bit 溢出"。

#### `mul_hi_lo_16` / `mul_hi_lo_shift`：语义一致，机制不同

CUMODP 的 `mul_hi_lo`（`include/montmulmod.h:37-64`）用**一次 64-bit 乘**再按 `k` 切分；zym 的 `mul_hi_lo_16`（`coeff/fp30.rs:181-196`）用 **4 次 16-bit limb 乘**拼出同一结果，**不依赖 `u64` 乘法指令** —— 这是为 WGSL 基线（无 `shader_int64`）准备的，**CUMODP 没有对应物**（它直接用 `ulongfixnum` 乘）。

语义完全一致：两者都返回 `(⌊ab/2^k⌋, ab mod 2^k)`。约束上 CUMODP 允许 `k = 32`，zym 的 `debug_assert!(k > 0 && k < 32)`（`coeff/fp30.rs:201`）排除 `k = 32`（Rust 中 `>> 32` 是 UB）——对 CUMODP 的用法（`k = rpow ≤ 30`）无影响。

#### 无分支加减：完全等价

CUMODP（`include/inlines.h:67-92`）用**有符号** `sfixn`：

```c
sfixn add_mod(sfixn a, sfixn b, sfixn p) { sfixn r = a + b; r -= p; r += (r >> BASE_1) & p; return r; }
sfixn sub_mod(sfixn a, sfixn b, sfixn p) { sfixn r = a - b; r += (r >> BASE_1) & p; return r; }
```

`r >> 31` 对负数是**算术右移** → 全 1 掩码 → `& p` = `p`。

zym（`coeff/fp30.rs:29-49`）用**无符号** `u32` + `0u32.wrapping_sub(r >> 31)` 生成等价掩码 —— **完全等价**，且不依赖"有符号右移是算术的"这一实现定义行为（Rust 的 `>>` 对 `u32` 是逻辑移位）。

一处小差异：zym 的 `Fp30::neg`（`coeff/fp30.rs:47-49`）用**分支**，CUMODP 的 `neg_mod` 是无分支的。结果相同，codegen 不同。

#### CUMODP 没有的东西（zym 若要照抄需另找）

| CUMODP 缺失项 | 说明 |
|---|---|
| `fourier_mul` | 全库不存在；CUMODP 只有 `fourier_reduction` |
| `montgomery_reduction` | 全库不存在 |
| `Fp62` / 双 `u32` 域元素 | 全库无 `bigfixnum`/`62-bit` 符号；`fprime_t.p` 是单个 `sfixn` ⇒ 素数 < 2³¹ |
| OpenCL 路径 | 全库无 `*.cl`/`*.clc`，grep "opencl" 无命中；**只有 CUDA** |
| (素数, 长度) 对照表 | 不存在；最大长度 = `2^npow`，由素数算出（`include/inlines.h:408-413`、`modpn/src/FMUL.c:2022-2028`） |
| 常驻显存池 | `fprime_t` 走 `__constant__` 内存，每次调用 `cudaMemcpyToSymbol`（`src/ct_fft_mont.cu:47,52-54`）——这正是 design.md §5.1 要消灭的开销 |

---

## 5. 子系统三：多元多项式引擎（`zym-poly`）与代数/线代内核（`zym-factor`、`zym-linalg`）

### 5.1 数据布局

```text
zym MPoly (SoA)                                FLINT fmpz_mpoly_struct (flint_types.h:107-117)
┌──────────────────────┬──────────────────────┐  ┌──────────────────────┬──────────────────────┐
│ coeffs: Vec<Coeff8>  │ exps: Vec<u64>      │  │ fmpz * coeffs (8)    │ ulong * exps (8)      │
│ (每项 8 B)           │ (每项 words×8 B)    │  │ slong alloc (8)      │ slong length (8)      │
│ ctx: MPolyCtx        │ bits, words_per_exp │  │ flint_bitcnt_t bits  │                      │
└──────────────────────┴──────────────────────┘  └──────────────────────┴──────────────────────┘
  行主序：exps[i*w .. (i+1)*w]                       同样行主序：exps[i*N .. i*N+N)      sizeof = 40
```

（zym `mpoly.rs:22-29`；FLINT `flint/src/fmpz_types.h:107-117`）

**三者同构**：FLINT `fmpz_mpoly`、SymPy `PolyElement`（`dict[monomial_tuple → coeff]`，`sympy/polys/rings.py:845-847`）、Symbolica `MultivariatePolynomial{coefficients: Vec<F::Element>, exponents: Vec<E>}`（`symbolica/src/poly/polynomial.rs:774-789`）、zym `MPoly` —— **都是"系数数组 + 指数数组分离"的 SoA 布局**。**zym 是三者中唯一把指数位打包成定长字数组的**。

| | zym | FLINT | SymPy | Symbolica |
|---|---|---|---|---|
| 指数表示 | 定长 bit-packed 字数组 | 定长 bit-packed 字数组 | Python tuple（每变量一个 `int`） | `Vec<u16>` 稠密向量 |
| 每变量位宽 | **统一** | 统一 | — | 每变量一个 `u16` |
| 溢出检测 | 每域 1 个 guard bit | 每域 1 个 guard bit | — | 靠 `u16` 溢出 |
| 比较 | XOR `cmpmask` + 整数比较 | 同 | tuple 比较 | tuple 比较 |
| 单项式乘法 | 1 条 `u64` 加法（`monomial.rs:13`） | 同（`mpoly.h:233-240`） | tuple 逐元素加 | 逐元素加 |
| 单项式整除 | 减法借位污染 guard bit（`monomial.rs:74`） | 同 | — | — |

### 5.2 指数编码：zym 与 FLINT 逐位一致

FLINT 的权威描述（`flint/doc/src/algorithms/multivariate/representation.md:60-79`）：

> - for `ORD_LEX` and `ORD_DEGLEX`, field `n - 1 - i` holds `e_i`, so that `e_0` is in the most significant position among the variables;
> - for `ORD_DEGREVLEX`, field `i` holds `e_i`;
> - for the degree orderings, field `n` holds the total degree `|e|`.
>
> The fields are concatenated, field 0 in the least significant bits, into the integer `Φ(e) = Σ_{j<k} f_j 2^{bj}`, which is stored in `N` words, least significant word first.
> - *single precision*, `8 <= b <= FLINT_BITS`: a word holds `⌊FLINT_BITS/b⌋` fields, **fields do not straddle words**, and unused high bits of a word are zero; `N = ⌈k / ⌊FLINT_BITS/b⌋⌉`.

**zym 的 `MPolyCtx::with_bits`（`ctx.rs:56-125`）逐条实现了同一约定**：

| FLINT | zym |
|---|---|
| Lex/DegLex：`var_field[i] = nvars-1-i` | `ctx.rs:70-72` ✅ |
| DegRevLex：`var_field[i] = i` | `ctx.rs:73-76` ✅ |
| degree 域在 slot `nvars` | `ctx.rs:63`（`nfields = nvars + deg`）+ `ctx.rs:152-159` ✅ |
| `N = ⌈k / ⌊64/b⌋⌉` | `ctx.rs:64`（`nfields.div_ceil(fields_per_word)`）✅ |
| 域不跨字 | `ctx.rs:62`（`fields_per_word = 64/bits`）✅ |
| guard bit = 每域最高位 | `ctx.rs:86-93`（`overflow_mask`）✅ |
| `cmpmask`：DEGREVLEX 下除 degree 域外全反 | `ctx.rs:96-109` ✅ |
| `MPOLY_MIN_BITS = 8` | `ctx.rs:12` ✅ |
| 位宽阶梯 8/16/21/32/64 | `ctx.rs:13` `BIT_WIDTHS = [8,16,21,32,64]` ✅ |

FLINT 的 `mpoly_ctx_init`（`flint/src/mpoly/ctx.c:14-64`）与 zym 的 `with_bits` 是同一份数学：

```c
mctx->nfields = mctx->nvars + mctx->deg;                                    /* :46 */
for (bits = 1; bits <= FLINT_BITS; bits++)                                  /* :48-52 */
    mctx->lut_words_per_exp[bits-1] = (mctx->nfields - 1)/(FLINT_BITS/bits) + 1;
for (bits = 1; bits <= FLINT_BITS; bits++) {                                /* :54-63 */
    new_bits = FLINT_MAX(bits, MPOLY_MIN_BITS);
    while (new_bits < FLINT_BITS && lut_words_per_exp[new_bits-1] == lut_words_per_exp[bits]) new_bits++;
    mctx->lut_fix_bits[bits-1] = new_bits;
}
```

⚠️ **一处细微差异**：FLINT 的 `words_per_exp` 是 `(nfields-1)/(64/bits) + 1`，zym 是 `nfields.div_ceil(64/bits)`。二者在 `nfields` 恰好整除时**差 1**（FLINT 少用一个字）。FLINT 的公式来自"最后一个域不放满"的保守约定，zym 的向上取整更紧凑但会让最后一个域可能占满整个字。**不影响正确性**，但 zym 的 `words_per_exp` 可能比 FLINT 大 1 ⇒ 内存略多。

**guard bit 的数学基础**（FLINT 文档 `representation.md:118-135`）：每域值 `< 2^(bits-1)` ⇒ 两域之和 `< 2^bits` ⇒ **不会跨域进位** ⇒ guard bit 置位即表示溢出。zym 的 `monomial_overflows`（`monomial.rs:44-51`）与 `monomial_divides`（`monomial.rs:74-81`）正是这一机制的直接实现。

**位宽升级**：FLINT 在乘法入口计算所需位宽（`flint/src/fmpz_mpoly/mul_johnson.c:471-475`）：

```c
Abits = _fmpz_vec_max_bits(maxBfields, ctx->minfo->nfields);
Abits = FLINT_MAX(MPOLY_MIN_BITS, Abits + 1);      /* ← +1 guard bit */
Abits = FLINT_MAX(Abits, B->bits);
Abits = FLINT_MAX(Abits, C->bits);
Abits = mpoly_fix_bits(Abits, ctx->minfo);
```

zym 的对应实现（`ctx.rs:203-233`）：

```rust
pub fn bits_for_max(&self, max_per_var: &[u64]) -> u8 {
    let need = max_var.max(if self.ord.has_degree_field() { degree } else { 0 });
    for &b in BIT_WIDTHS.iter() { if need < (1u64 << (b - 1)) { return b; } }   // ← 与 FLINT 的 "+1 guard" 等价
    panic!(...);
}
pub fn required_bits_for_sums(&self, a_max: &[u64], b_max: &[u64]) -> u8 { ... }
```

⇒ **语义一致**（FLINT 的 `+1` 与 zym 的 `need < 2^(b-1)` 是同一个不等式）。

### 5.3 单项式序：三种实现对照

```text
FLINT ordering_t (flint_types.h:25-31)   zym Ordering (ctx.rs:16-20)        SymPy (polys/orderings.py:194-199)
  ORD_LEX                                  Lex                                lex
  ORD_DEGLEX                               DegLex                             grlex
  ORD_DEGREVLEX                            DegRevLex                          grevlex
```

**恰好三家都是 3 个序**，这是一个干净的对照：

| | FLINT | zym | SymPy |
|---|---|---|---|
| Lex 语义 | 首非零差为正 | 同（`cmpmask` 全 0） | 同 |
| DegLex | 先总次数后词典 | 同 | grlex 同 |
| DegRevLex | 先总次数后**末**非零差为负 | 同（`cmpmask` 反转除 degree 域） | grevlex 同 |
| 比较实现 | XOR mask + 无符号字比较，从高字向低字（`mpoly.h:862-880`） | 同（`monomial.rs:55-69`） | tuple 比较 |
| 单字快路径 | `mpoly_monomial_cmp1`（`mpoly.h:769-781`） | `monomial.rs:56-60`（`words_per_exp == 1` 单独分支） | — |

**FLINT 的 `cmpmask` 生成**（`flint/src/mpoly/get_cmpmask.c:19-34`）与 zym 的 `ctx.rs:96-109` 逐条对应。唯一差别：zym **额外反转了 degree 域之上的填充位**（`ctx.rs:107-108` 注释解释：因为填充位在每个规范指数里恒为 0，反转无害）。FLINT 的实现只反转到 degree 域边界，填充位保持 0 —— **两者结果相同**，因为填充位在两边都是 0。

### 5.4 乘法：Johnson / Array / Kronecker-NTT / 4t 分块 四条路径

zym 路由器（`mul/mod.rs`，2026-11-19）：

```text
mul(A, B):
  min < 20 || max < 50                    → 单线程 Johnson 堆
  array_eligible（words_per_exp == 1 &&
                  D ≤ 按序分档上限 && D/(ℓA·ℓB) < 10 &&
                  D·元素大小 ≤ 64 MiB）    → 稠密 Scatter-Add（并行）
  Kronecker/NTT 可行且 fill-ratio 在 band 内 → FFT 卷积
  min ≥ 512                               → 4t 阶梯分块多线程 Johnson
  否则                                     → 单线程 Johnson 堆
```

> **⚠️ 路由顺序曾是一个真实缺陷（硬化审计 B12）**：路由器一度**先试 Kronecker/NTT 再试 array**，而实测 NTT 在这些体积下比并行 u128 scatter-add **慢 3–9 倍**。受控测量（同一二进制，`hardening-audit-2026-11-19.md` §2 B12）：

| Fateman d | Johnson | Kronecker | Array |
|---|---|---|---|
| 10 | 62.19 ms | 21.46 ms | **2.34 ms** |
| 15 | 1070.1 ms | 100.90 ms | **32.69 ms** |
| 20 | 9549.6 ms | 499.87 ms | **92.86 ms** |

> 修正后 p1 的 `Nmod` 路径：d=10 从 24.13 → **2.03 ms（11.9×）**，d=15 从 104.84 → **19.97 ms（5.2×）**。⇒ **Kronecker/NTT 在当前体积下几乎没有用武之地**，只在 fill-ratio 10–16 的 band 与未来更大的上限下才有价值（`docs/hardening-audit-2026-11-19.md` §6.2）。

FLINT 的分发器（`flint/src/fmpz_mpoly/mul.c:197-374`）：

| 序 | 条件 | 算法 | 行号 |
|---|---|---|---|
| 1 | `length < 1` | 零 | `:214-218` |
| 2 | `length == 1` | 单项式乘法 | `:219-228` |
| 3 | `nvars == 1 && bits ≤ 64` | **一元稠密** | `:232-236` |
| 4 | `min < 20 ‖ max < 50` | Johnson | `:262-266` |
| 5 | `bits > 64` | 堆（多线程若可用） | `:271-275` |
| 6 | `_try_dense` 成功 | 稠密 | `:309-316` |
| 7 | `try_array` | array（多线程池） | `:325-342` |
| 8 | 兜底 | threaded heap / Johnson | `:349-359` |

**逐条对照**：

| 项 | FLINT | zym | 判定 |
|---|---|---|---|
| `min<20 ‖ max<50` → Johnson | `mul.c:262` | `mul/mod.rs:28-31` | ✅ 一致 |
| 稠密 array 判据 | `dense ≤ 5·10⁷`（LEX）/ `5·10⁶`（DEG）且 `dense/(ℓ_Bℓ_C) < 10`（`mul.c:59-111`） | `D ≤ 5·10⁷` 且 `D/(ℓAℓB) < 10`（`array.rs:12-13,35-50`） | ⚠️ zym **只有一档**，FLINT 按 LEX/DEG 分档 |
| array 的"单字指数"判据 | 字面要求 `mpoly_words_per_exp(bits, ctx) == 1`（`mul.c:293-294`） | ✅ **已改为精确判据** `words_per_exp == 1`（`mul/array.rs:65` 的注释明确写 "The exact check for a single-word exponent vector. `bits <= 37` only …"） | ✅ **已对齐** |
| array 的硬上限 | `MAX_ARRAY_SIZE = 300000`、`MAX_LEX_SIZE = 300`（`nmod_mpoly/mul_array.c:22-23`） | ✅ **`MAX_DENSE_VOLUME_LEX = 50 000 000` / `MAX_DENSE_VOLUME_DEG_ORDER = 5 000 000`（正是 FLINT 的 LEX/DEG 分档）+ `MAX_DENSE_BYTES = 64 MiB`**（`mul/array.rs:17-22`） | 🟡 **分档与字节上限已对齐**，但 FLINT 的 `MAX_ARRAY_SIZE = 300000` / `MAX_LEX_SIZE = 300` 与 LEX 切片**仍未实现** |
| array 的 LEX 切片 | 把 `d_0` 维单独切出，只对剩余维做稠密数组（`mul_array.c:363-384`） | **无切片**（`array.rs:83-108`） | ❌ zym 的稠密体积计算是全维连乘 |
| 稠密（KS 前置）判据 | `dense < product_count/32`（`/128` 当 array 也可用）（`mul.c:23,55,57`） | **无独立的 dense-only 路径** | ❌ 仍缺一路（Kronecker 走的是 NTT 而非 FLINT 的 dense 判据） |
| Kronecker 代换 | `bits = bits1+bits2+loglen+sign`（`fmpz_poly/mulmid_KS.c:119-144`） | ✅ **已实现**（`fft/ntt30.rs` 的 `convolve_kronecker_nmod`）+ 已接入路由器（`mul/mod.rs` 的 `kronecker_prime` / `MAX_KRONECKER_FILL` / `MAX_KRONECKER_VOLUME`） | ✅ 已落地，但**当前数值上 array 路径更快**（见下） |
| 线程上限 | 分发器 `min/512`（`mul.c:256`）；独立入口 `min/16`（`mul_heap_threaded.c:899`） | `min/512`（`johnson.rs:204,472`） | ✅ 与分发器一致 |
| 4t 分块数 | `ndivs = nthreads*4`（`mul_heap_threaded.c:657`） | `ndivs = 4*threads`（`johnson.rs:207`） | ✅ 一致 |
| 4t 边界公式 | `((i+1)/(4t))² · ℓ_Bℓ_C`（`mul_heap_threaded.c:678-688`） | `(d/ndivs)² · ℓ_A` 采样（`johnson.rs:254-256`） | ⚠️ **同族公式，边界定位精度不同** |
| 边界定位方式 | `mpoly_search_monomials` 二分搜索（`mul_heap_threaded.c:510,534`） | **均匀采样估算** | ❌ zym 的边界是近似的 |
| 堆元素键 | 打包后的指数向量 | `(exp_a+exp_b) ^ cmpmask`（`johnson.rs:76`） | ✅ zym 的做法更优（比较时无需序上下文，`johnson.rs:52-63`） |
| 延迟归约 | 3 字累加器 `smul_ppmm + add_sssaaaaaa`（`mul_johnson.c:326-355`） | `Red3Acc` 192-bit（`johnson.rs:409`） | ⚠️ 机制相同，**但 zym 的归约慢**（§4.4） |
| array 累加器 | 1/2/3 字未归约累加器，128×128 分块（`mul_array.c:22-23,26-118`） | `u128` 或 `Red3Acc`，**一整块**稠密缓冲（`array.rs:247-300`） | ⚠️ zym 无分块 ⇒ 缓存局部性差 |
| array 的并行 | `_fmpz_mpoly_mul_array_threaded_pool_LEX/DEG`（`mul.c:325-342`） | Rayon 行块，每块私有 `u128` 缓冲（`array.rs:264-283`），512 MiB 上限（`array.rs:248`） | ✅ zym 的并行更细粒度，且有显存上限 |

**4t 分块的算法定位**——FLINT 源码注释（`flint/src/fmpz_mpoly/mul_heap_threaded.c:372-375`）：

```c
/*
    The workers calculate product terms from 4*n divisions, where n is the
    number of threads.
*/
```

**zym 的实现与 FLINT 的差别在于"切什么"**：

- FLINT 把**输入项**切成 4t 块，各块算完后**归并**输出（`_join_worker`，`mul_heap_threaded.c:596-623`）。
- **zym 反过来切"输出秩带"**：每带内只扫对应列区间（`johnson_band`，`johnson.rs:277-369` 的 staircase 扫描），使各分片的输出区间**互不相交且全局有序**，拼接即有序（`johnson.rs:225` `debug_assert!(is_strictly_descending(&out))`），**无需归并**。

⇒ **这是 zym 相对 FLINT 的一个真实算法改进**（虽然 FLINT 的分块策略在 `mpoly_search_monomials` 精确边界下有更好的负载均衡）。代价是 zym 的边界是**采样估算**，负载均衡不如 FLINT 精确。

**zym 的 `array_eligible` 判据缺陷值得单列**（§9 风险 R4）：

```rust
pub fn array_eligible(a: &MPoly, b: &MPoly) -> bool {
    if a.ctx.bits > 37 { return false; }   // ← 用 bits ≤ 37 代理 "单字指数"
    ...
    volume / pairs < MAX_FILL_RATIO
}
```

`bits ≤ 37` 只保证 `fields_per_word = 64/bits ≥ 1`；而"单字指数"要求 `words_per_exp = ceil(nfields/fields_per_word) == 1`。**当变量数多时（例如 10 个变量、bits = 37 ⇒ fields_per_word = 1 ⇒ words_per_exp = 11），zym 仍会走 array 路径**，而 FLINT 会拒绝。

### 5.5 精确路径与模路径的差异

| | 精确 (`MPoly`) | 模 (`NmodMPoly`) |
|---|---|---|
| 系数 | `Coeff8`（可能是大数） | `u64`（单字） |
| 累加 | `i128` 快路径 + `Coeff8` 慢路径（`johnson.rs:86-108`） | `Red3Acc` 192-bit（`johnson.rs:409`） |
| 归约时机 | 每对立即 `Coeff8::add` | 每个输出单项式归约一次（`johnson.rs:425`） |
| 并行 array | **单线程**（`array.rs:119-152` 只用 `i128` 稠密累加） | Rayon 并行（`array.rs:247-300`） |
| 实测 d=20 | 347.77 Mpair/s | **847.83 Mpair/s** |

> **精确路径的并行 array 尚未实现**（`array.rs:113-152` 的 `small_inputs` 分支是单线程 `i128` 稠密累加），这是精确路径慢于模路径的另一个原因。

### 5.6 30-bit NTT 与 Kronecker 卷积（`crates/zym-poly/src/fft/`）

zym 在本文成稿过程中落地了 `fft/primes.rs` + `fft/ntt30.rs` + `fft/mod.rs`，把 design.md §4.2 路由器里的第 3/4 档（Kronecker 代换 / FFT）从"规划"变成了"代码"。这是本次对比中**唯一一处 zym 领先于其原始设计文档、且正面追赶 FLINT / CUMODP 的新增能力**。

**API 面**（`fft/ntt30.rs`）：

| 函数 | 行 | 对标 |
|---|---|---|
| `ntt_forward` / `ntt_inverse` | `:75` / `:102` | 原地 Cooley–Tukey（decimation-in-time），含 `n⁻¹` 归一化 |
| `stockham_radix2_forward` / `_inverse` | `:134` / `:167` | CUMODP `src/list_stockham.cu` / `src/stockham.cu` |
| `ntt_radix4_forward` / `_inverse` | `:221` / `:270` | CUMODP `src/ct_fft_mont.cu`（Cooley–Tukey，含 radix-4 变体） |
| `ntt_batch_forward` / `_inverse` | `:317` / `:327` | design.md §5.1 的 **批量 `I_m ⊗ DFT_n` Stockham 调度** |
| `convolve_univariate` | `:351` | FLINT `fmpz_mod_poly_mul`（KS 路径）的 30-bit 版本 |
| `convolve_kronecker_nmod` | `:382` | **多元 Kronecker 代换卷积**（FLINT `fmpz_mpoly` 无对应公开 API） |
| `to_fourier` / `from_fourier` | `:453` / `:461` | CUMODP `frep` / `inv_frep`（`cumodp-2.0/include/montmulmod.h:107-120`） |
| `add_mod` / `sub_mod` | `:13` / `:20` | CUMODP `add_mod` / `sub_mod`（`cumodp-2.0/include/inlines.h:67-78`） |

**与 CUMODP 的逐点对照**：

| 项 | zym `ntt30.rs` | CUMODP |
|---|---|---|
| 无分支加减 | `0u32.wrapping_sub(r >> 31)` 掩码（`:13-25`） | `(r >> 31) & p`（有符号算术右移，`include/inlines.h:67-78`）⇒ **等价** |
| 蝶形内核 | radix-2 Stockham（out-of-place）+ radix-4 CT（in-place）+ radix-2 CT（in-place） | radix-2 Stockham（`list_stockham.cu`）+ Cooley–Tukey（`ct_fft_mont.cu`）+ Montgomery 变体（`stockham_mont.cu`） |
| **Montgomery / Fourier 表示** | `to_fourier`/`from_fourier` 用**普通模乘** `mul_mod(x, r, p)`（`:453-464`） | `frep`/`inv_frep` 用 `fourier_reduction`（`include/montmulmod.h:107-120`） |
| 模乘 | `((a as u64) * (b as u64)) % p`（`:27-29`） | `mul_mod` 用 `double` 倒数（不可移植）或 `fourier_reduction` |
| 批量变换 | `ntt_batch_forward`（`:317`） | `list_stockham_dev` / `ct_fft_mont.cu` 的批量入口 |
| 素数表 | 6 个 30-bit（`primes.rs:23-72`） | 100 个（`modpn/src/CONSTANTS.c:34-52`）+ 512 个（`include/primesFFT.h:33-85`） |

⚠️ **一处关键的架构分歧**：zym 的 CPU NTT **不使用** `fourier_reduction`，而是普通模乘。因此：

- **CPU 参考实现与未来的 WGSL 内核在算术上不同构**。WGSL 基线无 `u64`，只能用 `mul_hi_lo_16` + `fourier_reduction`（`coeff/fp30.rs:181-222`）。⇒ `ntt30.rs` 目前**不能**直接作为 WGSL kernel 的黄金参考；要么给 WGSL 写一条 `u64` 路径（依赖 `shader_int64`），要么给 CPU 加一条 Fourier 表示的 NTT 变体。
- 好消息是 zym **已经有** `to_fourier`/`from_fourier` 这对转换，补一条 Fourier 化的 NTT 变体成本不高。
- `to_fourier` 用 `r` 而不是 `fourier_reduction` 是**数学等价**的（`x·R mod p` 就是 Montgomery 编码），只是没有走 Montgomery 乘法。

**Kronecker 卷积的实现细节**（`convolve_kronecker_nmod`，`:382-451`）：把多元指数按混合基数展平成一维下标（`idx += vars[k] * strides[k]`），做长度 `next_pow2(volume)` 的 NTT 卷积，再按同样的 strides 还原回多元单项式。长度超过 `prime.max_len()` 时返回 `None`（`:405-407`）—— 这是**优雅降级**，比 FLINT 的"报错中断"（`modpn/src/FMUL.c:2022-2028` 的 `PrimeError=1`）更适合做路由器。

⇒ **这补上了我原先列为 P4 的"Kronecker 代换"缺口**（§12.2）。但要注意：**这个 Kronecker 卷积尚未接入 `mul/mod.rs` 的路由器** —— `mul()` 目前仍只有 Johnson / array / threaded 三条路径（`mul/mod.rs:23-47`）。

### 5.7 多元 GCD 与因式分解（`crates/zym-factor`，2 736 行）

zym-factor 是本文快照中**最新的 crate**，也是 zym 第一次真正进入"符号代数"领域。它实现的是 **FLINT `fmpz_mpoly_factor` 的一个子集**：多元 GCD（Brown + Zippel）与 Yun 平方自由分解。

#### 5.7.1 GCD 分发阶梯

`gcd_dispatch.rs` 的结构与 FLINT 的 `_fmpz_mpoly_gcd_algo_small`（`flint/src/fmpz_mpoly_factor/gcd_algo.c:1642-2000`）同构，但**过滤顺序与条件不同**：

| 阶段 | zym 条件 | file:line |
|---|---|---|
| 0 零/常数 | `is_empty()` 或 `is_constant()` | `gcd_dispatch.rs:68-104` |
| 1 单项式 | `len == 1` 两侧 | `:106-118` |
| 1b 整除 | `bp.divides(ap)` | `:120-135` |
| 2 单项式余因子 | 支撑集相同 + `scalar_multiple` | `:137-154` |
| 3 支撑不相交 | `support_a ∩ support_b == ∅` | `:156-165` |
| 4 缩放后一元 | `def_a == def_b` 且支撑是**同一个**变量 | `:167-185` |
| 5 缺变量 | `support_a \ support_b` 中的变量 | `:187-203` |
| 6 模算法 | `prefer_zippel()` → Zippel，否则 Brown（**Zippel 失败自动回退 Brown**） | `:205-233` |

**Brown vs Zippel 的数值门限是 FLINT 的逐字移植**（`gcd_info.rs:224-229`）：

```rust
pub fn prefer_zippel(&self) -> bool {
    let mvars = self.nvars as f64;
    self.zippel_time < self.brown_time
        && (mvars * (self.a_density + self.b_density) < 1.0
            || self.zippel_time < 0.01 * self.brown_time)
}
```

其中 `zippel_time = 0.3456` 是**硬编码常量**，与 FLINT 的 `I->zippel_time = 0.3456;`（`flint/src/mpoly/gcd_info.c:632`）**逐字节相同**；`brown_time = 0.005*te*(da+db) + 0.004*(tg + ta*da + tb*db)`（`gcd_info.rs:275-300`）保留了 FLINT 的 0.005/0.004 系数，但**丢掉了 FLINT 的 `eblend`/`iblend` 混合因子**。

**Z_p 路径有独立的一套阶梯**，唯一真正的数值门限在 `gcd_dispatch.rs:252-269`：**`density < 0.25` 且 `nvars >= 2`** ⇒ 走 Zippel，否则 Brown。FLINT 没有对应物（FLINT 用同一套 `mpoly_gcd_info` 代价模型，没有密度切分）。

#### 5.7.2 Brown / Zippel 的实现保真度

**Brown（`brown.rs`）= 稠密 Brown/Basu-Gao，多素数 + 整数 CRT，不用 Hensel。**

关键结构与 FLINT `fmpz_mpoly_factor/gcd_brown.c` **逐条对应**：

| 要素 | zym | FLINT |
|---|---|---|
| 主变量 `hi` 的 content 剥离并递归 | `brown.rs:67-75` | `gcd_brown.c` 同构 |
| `γ = gcd(lc(A), lc(B))` 递归求值 | `:108-112` | `gcd_brown.c:210` 的 `gammared` |
| 图像归一化使 `hi` 首项系数 = `γ(α)` | `:139` → `nmod_ops.rs:265-284` | `gcd_brown.c` 的 `nmod_mpolyn_scalar_mul_nmod(Gp, gammared, pctx)` |
| 点预算 `need = 2d + 2`（`d = min(deg_lo A, deg_lo B)`），硬上限 `need*6 + 256` | `:113-124` | `gcd_brown.c` 同构 |
| 高度界提前终止 `2·min(ans·gnm, anm·gns) < modulus` | `:302-315` | `gcd_brown.c:239-257` **结构完全相同** |
| **精确试除验证**（`divides` 证书） | `:166-168` | 同 |

差异：FLINT 用 **64-bit 素数**（`gcd_brown.c:149`）并返回**余因子** `Abar`/`Bbar`；zym 用 **30-bit 素数**且只返回 gcd。

**Zippel（`zippel.rs`）= 递归 Brown 骨架 + 支持锁定。**
- 首个有效图像的支撑被冻结进 `Gmarks` 段表（`:28-83`）；
- 插值点是几何 `β¹, β², …`（`:258-262`），最多 **10 个不同 β 基**（`:262`），要求 `β + 64 < p`；
- 逐段 Newton 插值（`:383-439` + `nmod_ops.rs:161-191`）；
- **无有理重构** —— Z 层重建就是 Brown 的整数 CRT + 精确试除（`brown.rs:351-366` `certify_candidate`）；
- Zippel 的 `Z` 层入口 `gcd_zippel_z`（`:446-448`）**复用 Brown 的多素数/CRT 驱动**，只替换每素数的 `Z_p` 生成器（`brown.rs:275-279`）。

#### 5.7.3 与 FLINT / SymPy / Symbolica 的差距

| FLINT 入口 | zym 对应 | 状态 |
|---|---|---|
| `fmpz_mpoly_gcd_brown` | `gcd_brown` / `gcd_brown_z` / `gcd_brown_nmod` | ✅ **接近**：同一 Brown/Basu-Gao、同一 γ(α)、同一高度界 CRT 终止 |
| `fmpz_mpoly_gcd_zippel` | `gcd_zippel` / `gcd_zippel_z` / `gcd_zippel_nmod` | ✅ **精神接近**：支持锁定 + Gmarks + Newton；缺 FLINT 的 `req_zip_images` 窗口定尺（zym 里那份是**死代码**） |
| `fmpz_mpoly_gcd_zippel2`（BMA） | — | ❌ **缺失** |
| `fmpz_mpoly_gcd_subresultant`（PRS） | — | ❌ **缺失** |
| `fmpz_mpoly_gcd_hensel`（**多元递归**） | `hlift_quartic2`（`hensel.rs:34`） | ❌ **不等价**：FLINT 的是多元递归 Hensel GCD；zym 的是**一元两因子**提升，**且根本没接进 GCD 路径** |
| `fmpz_mpoly_factor` / `_wang` / `_zassenhaus` / `_zippel` | — | ❌ **完全缺失**（无任何不可约因子分解 API） |
| `fmpz_mpoly_factor_irred` / `_lcc_wang` / `_lcc_kaltofen` | — | ❌ **缺失** |
| `fmpz_mpoly_factor_content` | `zpoly::content_and_pp` | 🟡 只提取 content，**不分解** |
| `fmpz_mpoly_factor_squarefree` | `factor_squarefree` | ✅ **等价**，且 zym 用的是**真正的多元 Yun**（与所有偏导数求 gcd） |
| `fmpz_mpoly_gcd_cofactors` | 隐式 | 🟡 无余因子输出 |

**SymPy 对照**：SymPy 的 `dmp_sqf_list`（`sympy/polys/sqfreetools.py:622-700`）把多元多项式当作主变量上的一元多项式**递归**套用 Yun，其 docstring 自己承认"would be better to use a dedicated algorithm for multivariate polynomials"（`:653-656`）。**zym 的实现比 SymPy 更正确**（真多元 Yun），与 FLINT 的 `_fmpz_mpoly_factor_squarefree`（`factor_squarefree.c:40-111`）等价。

**Symbolica 对照**：`MultivariatePolynomial::gcd`（PRS 风格）、`gcd_hu_monagan`、`gcd_hu_monagan_bivariate`、`heuristic_gcd`、`gcd_multiple`、`repeated_gcd`、`gcd_free_basis` —— **zym 全部缺失**；`factor.rs` 的 `factor_separable` / `distinct_degree_factorization` / `equal_degree_factorization` / `hensel_lift` 也全部缺失。

> ⚠️ **与 zym 自己 design.md 的最大落差**：design.md §"文件规划"写着 `hensel.rs # 单因子与多因子提升 (r=2 / r<20 右倾链 / r>=20 重算)`。**实际只有 `hlift_quartic2` 一个函数**：无 `r` 参数、无多因子（r ≥ 3）提升、无"右倾链"、无"重算"分支，且**是单变量限定**（`hensel.rs:116-118` 的 `dense_from_mpoly` 拒绝 `nvars != 1`），**并且不在 GCD 路径上**。

#### 5.7.4 死代码（值得清理）

`zippel::scaling_factors`、`zippel::nullspace_mod`、`zippel::rref_mod`、`Gmarks::req_zip_images`、`nmod_ops::Support`、`zpoly::eval_var_mod`、`zpoly::monic`、`zpoly::from_terms`、`gcd_info::coeff_abs_i128` —— 全部**导出但从未被调用**。其中 `scaling_factors` 尤其值得注意：硬化审计 B7 认定它**在数学上就是错的**（`l × (n+l)` 齐次系统的零空间维数 ≥ n，返回的向量从来不是一组像的缩放），现在被改造成"真正的标量倍数比例检验"，但**已从插值热路径中移除**。

---

### 5.8 精确线代与稀疏 MNA 求解器（`crates/zym-linalg`，2 948 行）

zym-linalg 分两层：**稠密精确线代**（FLINT 的移植）与**稀疏电路求解器**（FLINT 完全没有的东西）。

#### 5.8.1 稠密阶梯：与 FLINT 逐条对齐

**行列式**（`dense/det.rs:14-30`）：

```rust
pub const COFACTOR_MAX: usize = 5;
pub const BAREISS_MAX: usize = 25;
pub const CRT_STABLE_BITS: u32 = 100;

pub fn det(a: &DenseMatrix, big: &BigArena) -> Coeff8 {
    if n < COFACTOR_MAX { det_cofactor(a, big) }
    else if n < BAREISS_MAX { det_bareiss(a, big) }
    else { det_modular(a, big) }
}
```

FLINT 的对应（`flint/src/fmpz_mat/det.c:31-48`）：

```c
    if (dim < 5)       fmpz_mat_det_cofactor(det, A);
    else if (dim < 25) fmpz_mat_det_bareiss(det, A);
    else if (dim < 60) fmpz_mat_det_modular(det, A, 1);
    else { ... fmpz_mat_det_modular_accelerated ... }
```

⇒ **前两档阈值精确一致；FLINT 的 60 档与 accelerated 变体缺失，zym 也没有 Dixon 行列式路径**（design.md §5.2 提到的"Dixon 行列式因子加速"**未实现**）。另外 zym 用 **30-bit 素数**，FLINT 用 **59-bit**（`flint/src/nmod_mat.h:431` `NMOD_MAT_OPTIMAL_MODULUS_BITS`），同等精度下 zym 需要约两倍的素数。

**求解**（`dense/solve.rs:14-33`）：

```rust
pub const CRAMER_MAX: usize = 3;
pub const FFLU_MAX: usize = 15;

if n <= CRAMER_MAX          { solve_cramer(a, b, big) }
else if n <= FFLU_MAX       { solve_fflu(a, b, big) }
else if 2 * cols >= n       { solve_multi_mod(a, b, big) }
else                        { solve_dixon(a, b, big) }
```

FLINT 的对应（`flint/src/fmpz_mat/solve.c:26-36`）：

```c
    if (nrows(A) <= 3)                          return fmpz_mat_solve_cramer(...);
    else if (nrows(A) <= 15)                    return fmpz_mat_solve_fflu(...);
    else if (2 * ncols(B) >= nrows(A))          return fmpz_mat_solve_multi_mod_den(...);
    else                                        return fmpz_mat_solve_dixon_den(...);
```

⇒ **逐字符一致**，包括 multi-mod 与 Dixon 的切换条件。Dixon 路径也是**真的**：p-adic 数字用**二进制计数器块累加**（`solve.rs:308-337`）、探针权重是 **4-bit 随机**（`:491-499`，与 FLINT `solve_dixon_den.c:247` "weights < 2^4" 一致）、探针间隔 `max(step/16, 1)`（`:280-287`，FLINT `probe_gap`）、连分数重构 margin 30。

**多模重构**用 `CrtAccumulator`（`crt.rs:54-106`）做**增量 Garner**，每步 **O(1)**：

```rust
pub fn add_checked(&mut self, residue: u64, prime: u64) -> bool {
    let Some(inv) = inv_mod_integer(&m_mod, &p) else { return false };  // 素数不互素 ⇒ 不改动状态
    let delta = (&diff * inv) % &p;
    self.value = &self.value + &self.modulus * delta;
    self.modulus = &self.modulus * p;
    true
}
```

**硬化审计 B5** 记录的"每次加素数都重建整个组合、O(k²) 大整数工作"就是被这个改掉的（`det_modular 32×32` 从 2.17 → **0.93 ms**）。

> ⚠️ 但 `crt.rs` 里的 **`crt_tree`（平衡组合树）与 `crt_combine` 都是死代码**（导出、有单测、生产路径只用 `CrtAccumulator`）。

#### 5.8.2 稀疏 MNA：FLINT 完全没有的能力

`crates/zym-linalg/src/sparse/` 是 zym 相对所有参考库**最独特**的部分：

| 模块 | 内容 | FLINT 对应 |
|---|---|---|
| `ordering.rs` | **Markowitz 枢轴序**（代价 `(r_i−1)(c_j−1)` + 符号 fill 记账）+ **精确最小度序**（AMD 风格） | ❌ **完全没有**（FLINT 只有稠密矩阵类型，`flint/src/` 下 `*csr*`/`*sparse*` 搜索为空） |
| `etree.rs` | 消元树 + **精确非零槽位预算**（`n_slots` 就是含 fill 的精确 L+U 非零数）+ **无分支指令流**（扁平的 `Vec<SparseElimOp>`，按 `pivot_ops` 分组） | ❌ **完全没有** |
| `mna_solver.rs` | **电路 MNA 传递函数求解器**：Markowitz 序 → 编译静态计划 → 多素数傅里叶求值 → NTT 插值 → CRT → **精确多项式证书** | ❌ **完全没有** |
| `csr.rs` | 通用 CSR 矩阵 | ❌ 没有稀疏矩阵类型 |
| `spoly.rs` | `SPoly`：`s` 的稀疏整系数一元多项式 | — |

**MNA 求解器的完整流水线**（`mna_solver.rs:119-228`）：
1. Markowitz 序 + `compile_sparse_lu` → `SparseLuPlan`；
2. 次数界 `d_s` → FFT 长度 `b = next_pow2(d_s+1)`（`d_s > 100 000` 或 `b > 2²²` ⇒ `DegreeTooLarge`）；
3. 至多 24 个 `p ≡ 1 (mod b)` 的素数（`p < 2³⁰`），**已知的 NTT 表素数优先**（走批量 Stockham 逆变换），其余走本地 Cooley–Tukey；
4. 每个素数下，把矩阵与 RHS **一次性**归约成稠密模系数向量（`SPoly::to_dense_mod`），对 `b` 个频点做 Horner 求值并**重放已编译计划**（`par_iter().map_init`，无分配）；
5. 任一频点主元为零 ⇒ 换基点重试（至多 12 次）；
6. 逆 NTT 插值 + CRT 重组（每个分母系数一个 `CrtAccumulator`）；
7. **精确证书**：逐行验证 `Y(s)·N(s) == D(s)·j(s)` 这个**多项式恒等式**（`:487-497`）；
8. 用 **`zym_factor::gcd`** 做约分（`:535`）+ `primitive_positive` 规范化。

> **证书强度**：FLINT 用**试除证书**，zym 用**精确多项式恒等式** + **精确试除**，两者都比"概率性判定"更强 —— 结果**可证明正确**，这是 zym 相对 FLINT/SymPy 的一个真实优势。

> ⚠️ **但 design.md §5.3 的 GPU 那一半没有实现**：编译好的静态计划**只在 CPU 上重放**（`par_iter().map_init`，`:271-296`），`sparse/` 模块里**零 GPU 引用**；`zym_gpu` 只出现在 `dense/det.rs`（`det_modular` 的首素数批次在 `n ≥ GPU_LU_MIN_DIM = 1024` 且适配器是硬件时走真 GPU）。design.md 说的"把无分支索引表直接喂给 `zym-gpu` 做批量 `Z_p` 消元"**尚未落地**。

> ⚠️ **`amd_order` 不是 SuiteSparse AMD**：它是**教科书级精确最小度**（O(n³)，无元素吸收、无超节点、无近似度上界、无商图压缩），而且**在生产路径上是死代码** —— MNA 求解器用的是 **Markowitz**（`mna_solver.rs:136-140`）。文档注释里"approximate-minimum-degree"的措辞与实现不符。

#### 5.8.3 与 FLINT 稠密线代的差距清单

**zym-linalg 有而 FLINT 没有**：稀疏矩阵与 CSR、符号稀疏 LU 与静态槽位预算、AMD/Markowitz 序、电路 MNA 传递函数求解器、GPU 批量模 LU、`crt_tree`。

**FLINT 有而 zym-linalg 没有**：`fmpz_mat_det` 的 60 档与 accelerated 变体、**Dixon 行列式**、`fmpz_mat_det_modular_given_divisor`、**59-bit 素数**、**HNF/SNF 全家桶**、**特征多项式**、**rank / randrank / randdet**、**矩阵求逆**、**RREF**、`can_solve` 家族、multi-mod 的**探针路径**（zym 的 multi-mod 是"盲"的，每个素数都重构每个元素；FLINT 先重构一个随机投影再决定）、**Dixon 的自适应调参**（FLINT 有 `flint_fmpz_mat_solve_tuning` 的 `probe_frac`/`blind_steps`，zym 用固定常量 `max_digits = 160`）、**Dixon 的位数升级**（zym 固定 `p ≈ 2³⁰`）、`nmod_mat` 作为一等类型（zym 只有临时 `Vec<u32>`）。

**FLINT 有而 zym-linalg 没有（IO/杂项）**：`fmpz_mat_print`、`fmpz_mat_concat`、`fmpz_mat_gram`、`fmpz_mat_chol_d`、`fmpz_mat_col_partition`。

---

## 6. 规范化算法：三家的对照

### 6.1 zym 的 `add` / `mul`

```text
zym add (canonical.rs:449)                    SymPy Add.flatten (sympy/core/add.py:236-442)
  flatten_into(Op::Add)  ← 递归展开嵌套 Add      flatten(args) → c_part, nc_part
  term_key(term)  → (coeff, body_op, hash)    terms: dict[Expr, Number] 收集
  sort_terms(keys)   ← 按 (body_op, hash, 结构) _addsort(newseq) → args.sort(key=cmp_to_key(Basic.compare))
  线性扫描合并同基底项，系数相加                terms[s] += c
  常数项折叠到 const_sum                       coeff 折叠到 coeff
  排序 → intern_node                            coef 置于 slot 0 → 重建
```

```text
zym mul (canonical.rs:510)                    SymPy Mul.flatten (sympy/core/mul.py:212-741)
  flatten_into(Op::Mul)                        flatten(args)
  系数折叠（乘法）                              coeff *= c
  factor_key → (base, exp)                    c_powers: list[(base, exp)]
  sort_factors                                 _gather(c_powers) 合并同基底指数
  同 base 指数相加 → 重建 Pow                    有理指数基底合并 + 数字基底 GCD 提取
  排序 → intern_node                           _mulsort(c_part) → 系数置 slot 0
```

**zym 相对 SymPy 的简化**：

| 能力 | SymPy | zym |
|---|---|---|
| 有理指数基底合并（`2^{1/3}·6^{1/4}` → `2^{1/3+1/4}·3^{1/4}`） | ✅ `mul.py:601-647` | ❌ `factor_key`（`canonical.rs:598`）只认**整数**指数，其余当不透明 Pow |
| 数字基底 GCD 提取 | ✅ | ❌ |
| `I`（虚数单位）处理 | ✅ `mul.py:653-675` | ❌（无复数） |
| `Order` 对象（`O(x)`）提升 | ✅ `add.py:282-289` | ❌ |
| `Mul` 的 `Pow` 数值基求值 | ✅ `add.py:336-342` | 部分（`pow` 折叠 `(x^a)^b`） |
| `Add` 全部为负时的特殊计费 | ✅ `function.py:3405-3406` | ❌（见 §9 R2） |

### 6.2 SymEngine 的 `from_dict` 对照

SymEngine 的规范化是**字典驱动**的（`symengine/add.cpp:140-230` `Add::from_dict`、`symengine/mul.cpp:115-147` `Mul::from_dict`），并有 `is_canonical` 断言（`symengine/add.cpp:348-384`、`symengine/mul.cpp:17-76`）在 debug 构建下检查规范形（`symengine/symengine_assert.h:44-47`，默认 `no`，`CMakeLists.txt:510-511`）。

**zym 没有 `is_canonical` 等价物** —— 这是个缺口：**zym 的规范形正确性只能靠测试间接保证**。建议补一个 debug-only 的 `is_canonical` 断言（类似 SymEngine），或至少加一个 property test。

### 6.3 `count_ops`：zym 与 SymPy 的**实测不一致**

zym 的两处实现：

- `arena.rs:885-986` `compute_meta` —— 缓存到 `NodeMeta::n_ops`。对 `Op::Mul`：`arity-1` **加上** 负系数 `+1`、非平凡分母 `+1`。
- `visitor.rs:158-190` `subtree_ops` —— `Arena::count_ops` 重算。对 `Op::Mul`：**只有** `children.len()-1`，**没有** NEG/DIV 修正。

**两者对同一表达式给出不同的数。**

SymPy 的权威规则（`sympy/core/function.py:3364-3434`）：

| 节点 | SymPy 代价 |
|---|---|
| `Symbol` / `Constant` | 0 |
| `Integer(n>0)` | 0 |
| `Integer(n<0)` | **1 (NEG)**（`function.py:3367-3368`） |
| `Rational(1/2)` | **1 (DIV)**（`function.py:3369-3370`） |
| `Rational(-1/2)` | **2** |
| `Mul`，k 个参数 | `k-1` (MUL)（`function.py:3424`） |
| `Mul` 首项系数为负 | **+1 (NEG)**（`function.py:3373-3374`） |
| **`Mul` 首项恰为 `-1`** | Mul 被**溶解**（`a.as_two_terms()[1]`，`function.py:3375-3376`）⇒ **只有 NEG，没有 MUL** |
| **`Mul` 分母非平凡** | **+1 (DIV)** 且 Mul 被溶解 ⇒ **没有 MUL**（`function.py:3386-3391`） |
| `Add`，k 个参数 | `k-1`（`function.py:3399-3404`） |
| `Add` 全部项为负 | **+1 (NEG)**（`function.py:3405-3406`） |
| `Pow(b,-1)` | **1 (DIV)**（`function.py:3410-3412`） |
| `Pow(b,e)` 一般 | **1 (POW)** |
| `sin(x)` / 任意 `Function` | **1** |

**具体差距**（SymPy vs zym-arena vs zym-visitor）：

| 表达式 | SymPy | zym `arena.rs` | zym `visitor.rs` |
|---|---|---|---|
| `x/2` | **1** | **3** | **2** |
| `-x` | **1** | **3** | **2** |
| `-x - y` | **3** | **7** | **5** |
| `2*x` | 1 | 1 ✓ | 1 ✓ |
| `x**2` | 1 | 1 ✓ | 1 ✓ |
| `sin(x)` | 1 | 1 ✓ | 1 ✓ |
| `x + y` | 1 | 1 ✓ | 1 ✓ |

**根因**：SymPy 把 `Mul` 首项的 `-1` 当作**符号**（NEG **吸收**了乘法），把有理分母当作**除法**（DIV **吸收**了乘法）。zym 无条件地额外计入 `Mul` 节点的 `arity-1`，造成**重复计数**。

> **影响**：design.md §6.1 说代价比较器"直接读取 `NodeMeta` 中的 `(n_trig, n_ops)` 二元组"，并声称"严格保留 SymPy Fu 的数学直觉"。**当前实现并不满足这个声称** —— 见 §9 风险 R2。

> **zym 的 `meta_aggregation_matches_sympy_count_ops` 测试名暗示它声称与 SymPy 一致**（`crates/zym-core/tests/layout_and_reproducibility.rs`）—— 该测试实际只验证了 zym 自身两个来源的一致性或若干简单用例，建议核对。

---

## 7. 并发与内存管理

| 机制 | zym | alkahest | Symbolica | SymEngine | SymPy |
|---|---|---|---|---|---|
| 节点存储 | `ChunkedVec`：64K/块，`OnceLock` + `AtomicUsize`，**无锁读**（`arena.rs:35-184`） | `boxcar::Vec`：分块、无锁、引用稳定（`pool.rs:278`） | 每节点 `Vec<u8>` 堆分配 + mimalloc + TLS 回收池（`src/state.rs:1587-1649`） | 每节点 `make_rcp` 堆分配 | Python 对象 + refcount |
| 驻留索引 | 4..64 分片 `RwLock<HashTable<Slot8>>`，128 B 对齐（`intern.rs:23-36`） | 同构（`pool.rs:102-143`） | **无** | **无** | LRU 缓存（`sympy/core/cache.py:134`） |
| 命中路径 | 读锁 + `find` | 读锁 + `find` | 字节比较 | 虚函数 `__eq__` | 字典查找 |
| 未命中路径 | 写锁 → 重探测 → 追加 | 写锁 → 重探测 → `make` → `boxcar::push` | — | — | — |
| 回收 | **Base/Scratch 双 Region**，`reset_scratch` O(1)（`arena.rs:1088`）；大数池同步回收（`base_big`/`scratch_big` + region 位） | **无** —— 只能丢弃整个 pool（`ARCHITECTURE.md:23-27`） | Python GC / TLS 池上限 20M（`src/state.rs:1592-1593`） | RCP 引用计数 | LRU 淘汰 |
| 哈希种子 | **固定** `"ZYM_CAS0"` | **每池随机** | — | — | — |
| 并行 | Rayon（`zym-poly`） | Rayon + DashMap memo + 分段栈 | Rayon（部分操作） | 线程安全默认**关闭** | 单线程 |

**zym 相对 alkahest 的两处硬优势**：

1. **回收能力**。alkahest 的自述："There is no `clear`, no `truncate`, no refcount and no GC: **the only way to reclaim interned nodes is to drop the whole pool.**"（`alkahest/ARCHITECTURE.md:23-27`）。zym 的 Scratch Region 是 O(1) 清空的（`arena.rs:1088`），且快照时刻新增的大数 region 位让 `BigArena` 与 Region 生命周期**联动**（`bigint.rs:200-253`、`coeff/mod.rs:147-165`）。

2. **确定性哈希种子**。alkahest 用 `foldhash::fast::RandomState::default()`（`pool.rs:129,141,152`），跨进程不可复现；zym 用固定种子（`arena.rs:308`）。

**SymEngine 的线程安全**：默认 `WITH_SYMENGINE_THREAD_SAFE` 关闭（`symengine/CMakeLists.txt:31,515`）；即便开启，也只是把 `Basic::hash_`（`basic.h:105`）与 refcount 变成原子，而 `Basic::hash()` 仍是非原子的 check-then-set（`basic-inl.h:7-12`）[推断]。`Add::from_dict` 甚至在 thread-safe 构建下**主动禁用**字典窃取优化（`symengine/add.cpp:155,192`）。

---

## 8. GPU 与异构计算

| 库 | GPU 后端 | 内核 | 同步策略 | WGSL/wgpu |
|---|---|---|---|---|
| **zym** | **`wgpu`**（`crates/zym-gpu/Cargo.toml`：`wgpu` + `pollster` + `naga`，可离线构建） | **4 个着色器 / 17 个 kernel / 4 条 WGSL 管线 + 1 条 SIMD 管线**：`fp30_arith` + `stockham_ntt`(9 kernel) + `poly_mul_radix`(5) + `nmod_gemm`(3)；**新增 `simd_lu.rs`（`wide::u32x8` Montgomery LU，纯 CPU SIMD）** | ✅ **单 Command Encoder 批提交** + **常驻显存池** + **`is_hardware()` 门控**（`context.rs:128`）；**✅ 已通过 `NmodMulBackend` trait 接入 `MPoly` 的乘法路由器**（`zym-poly/src/mul/mod.rs:124`，阈值 `SPARSE_BACKEND_MIN_PAIRS = 4096`） | **WGSL 已有 4 个**，`subres_eval` 未写 |
| alkahest | **CUDA/NVPTX**（`cudarc` 0.19 + inkwell） | 2 个：逐点表达式求值（`jit/nvptx.rs`）、mod-p 行消元 PTX（`poly/groebner/cuda.rs`） | ❌ **每消一个主元列 3 次整矩阵 D2H/H2D 往返**（`cuda.rs:480-545`） | ❌ grep `wgpu\|wgsl\|spirv` **零命中** |
| CUMODP | **CUDA**（`nvcc` → `libcumodp.so`，`src/Makefile:18,112-113`） | 30+ 个 `.cu`（`fft_aux` / `list_stockham` / `stockham_mont` / `ct_fft_mont` / `subproduct_tree` / `subres` / `cudaGcd` / `taylor_shift` / `BigPrimeFieldFFT_3|4`） | ❌ `fprime_t` 走 `__constant__` 每次 `cudaMemcpyToSymbol`（`src/ct_fft_mont.cu:47,52-54`） | ❌ 仅 CUDA |
| Symbolica | 无原生 GPU；CUDA 仅作为**代码生成**（`src/evaluate/export.rs:518-620`） | — | — | ❌ |
| FLINT | **完全没有** | — | — | ❌ grep `CUDA\|GPU` 零命中 |
| SymEngine | 无（仅 CUDA **代码打印**，`symengine/printers/codegen.cpp:686`） | — | — | ❌ |
| gmpy2 | 无 | — | — | ❌ |

**结论**：**7 个参考库里没有一个使用 WGSL/WebGPU**。alkahest 是 CUDA，Symbolica 是"生成 CUDA C++ 源码交给用户编译"，CUMODP 是 CUDA + modpn。**zym 选择 wgpu 是真正独辟蹊径的一条路** —— 也意味着**没有现成的 GPU 实现可以照抄**，所有 kernel 都得自己写。

### 8.1 zym 已落地的 GPU 资产

| zym 资产 | 行数 | 对照 | 评价 |
|---|---|---|---|
| `zym-gpu/src/lib.rs` | 84 | — | ✅ 已导出全部模块；`GpuError` **9 个变体**（`Unavailable` / `EmptyInput` / `LengthMismatch` / `NonPowerOfTwo` / `TransformTooLarge` / `UnsupportedPrime` / `TooManyExponentWords` / `SingularMatrix` / `Backend`）；**4 个拼接后的 WGSL 常量**（`FP30_ARITH_WGSL` / `POLY_MUL_WGSL` / `NMOD_GEMM_WGSL` / `STOCKHAM_NTT_SRC`）用 `concat!` 把 `fp30_arith.wgsl` 前置注入其它着色器 |
| `zym-gpu/src/context.rs` | 167 | alkahest `jit/backend.rs` | ✅ **优于 alkahest**：Vulkan→Metal→DX12→GL→all 依次尝试（`context.rs:59-65`），失败则 `catch_unwind` → `Backend::Cpu`。**无 GPU 的 CI 也能跑等价性测试**。`max_storage_buffers_per_shader_stage: 8`（`context.rs:93-95`）—— 注释说明稀疏乘管线需要 7 个 storage buffer，基线 WebGPU 下限是 8 |
| `zym-gpu/src/buffer_pool.rs` | 261 | CUMODP（**无池**，每次 `cudaMalloc`） | ✅ `DeviceBufferPool` 按 2 的幂 size class（`size_class`，`:18`）+ usage bits 缓存 `wgpu::Buffer`；`CpuBufferPool` 提供同语义 CPU 版，使复用门限可测（测试 `buffer_pool_allocates_nothing_after_warmup`）；`GpuPooledBuffer`/`CpuPooledBuffer` 用 `Drop` 自动归还 |
| `zym-gpu/src/batch_ntt.rs` | 914 | CUMODP `src/list_stockham.cu` | ✅ **正面命中 design.md §5.1**：`build_dit_plan`（`:389-520`）把整条变换编译成一份 **dispatch 计划**（bit-reversal → 融合内层 DIT → 外层 DIT → 逆变换缩放），`encode_plan`（`:536-547`）把**整份计划编码进同一个 compute pass**；`gpu_batch_convolution`（`:783-797`）把 **A 正变换 + B 正变换 + 逆变换三个 plan 编码进同一个 pass**，最后**一次** mapped readback |
| `zym-gpu/src/mat_mod.rs` | 618 | FLINT `nmod_mat_lu`（CPU）、alkahest Gröbner CUDA | ✅ **多素数批量 GEMM + 常驻 LU**：`gpu_batched_lu_inner`（`:470`）在 **CPU 侧生成静态 pivot 调度表**（`for pivot in 0..n` × `for target in pivot+1..n` × 每个素数），把全部 dispatch 编码进**一个 encoder**，矩阵全程**常驻显存**（无 D2H/H2D 往返） |
| `zym-gpu/src/poly_mul.rs` | 405 | CUMODP（**无对应物**） | ✅ GPU 稀疏多项式乘法；CPU 仿真版 `sparse_mul_cpu` 用**同样的 Montgomery 乘 + 稳定排序**，保证与 GPU 逐位一致 |
| `shaders/fp30_arith.wgsl` | 82 | CUMODP `include/montmulmod.h`（CUDA 版） | ✅ **忠实移植且保留修正**：`fourier_reduction` 的 q3 项写作 `(qr2.y >> fp.rnpow) * fp.c`（**先移位后乘**），与 zym `coeff/fp30.rs:216` 一致，**没有退回 CUMODP 的 32-bit 溢出写法**；`frep` 用 `fourier_reduction(a, r2)` 实现 `a·R` |
| `shaders/stockham_ntt.wgsl` | 322 | CUMODP `src/list_stockham.cu` | ✅ **9 个 kernel**：`stage`（Stockham DIF，**每级 1 kernel**）、`scale`、`pointwise`、`bit_reverse`、`fused_ntt`（`smem[2048]` = 8 KiB < WebGPU 16 KiB 下限，整条蝶形链融进一个 workgroup）、`fused_ntt_whole`、`dit_stage`、`dit_scale`、`transpose_16x16`（`tile[16][17]` **+1 padding 消除 bank conflict**） |
| `shaders/poly_mul_radix.wgsl` | 162 | **7 个参考库均无** | ✅ **正面命中 design.md §4.2 的 Tier 3**：`pair_expand` → `radix_histogram`/`radix_prefix`/`radix_scatter`（LSD 基数排序，64-bit key 拆 `key_lo`/`key_hi`）→ `segmented_reduce` → 压缩 |
| `shaders/nmod_gemm.wgsl` | 154 | FLINT `nmod_mat`（CPU） | ✅ 16×16 分块 GEMM（`tile_a`/`tile_b` 共享瓦片，标准 SGEMM 布局）+ `normalize_row`（Fermat 逆 `pow_mont(pv, p-2)`）+ `lu_row_update` |
| `zym-gpu/src/simd_lu.rs` | 361 | **7 个参考库均无**（FLINT/Symbolica 只用标量 C/Rust） | ✅ **纯 CPU 的 `wide::u32x8` Montgomery SIMD LU**：消元全程在 Montgomery 域，每次域乘都是 CUMODP 式的 `fourier_reduction`（两次 16-bit limb 乘 + 移位 + 加 + 掩码修正），**每条向量指令更新 8 个行元素，零硬件除法、零数据相关分支**。实测（`mod_kernel_bench`，6 素数）：n=128 时 **3.22 ms vs `u128 %` 的 6.69 ms（2.08×）**，n=256 时 **14.33 ms vs 53.56 ms（3.74×）**；`batched_lu_cpu` 在 **n ≥ 128** 切换到 SIMD |

**zym 的数据布局已为 GPU 就绪**：`Node8`（8 B POD）、`Coeff8`（8 B POD）、`FourierPrime`（24 B POD）、`Nmod`（24 B POD）全是 `bytemuck::Pod`/`Zeroable`，**可以零拷贝直接映射成 storage buffer**。`FourierPrime` 的 24 字节布局与 CUMODP 的 `fprime_t` **逐字段同名同序**（`cumodp-2.0/include/types.h:110-118`）—— `fp30_arith.wgsl` 的 `FpCtx` 结构体就是 `FourierPrime` 的 6 个字段 + `r2` + padding。

**WGSL 着色器与 zym-core 的算术一致性**：`fp30_arith.wgsl` 的 `mul_hi_lo_16` / `mul_hi_lo_shift` / `fourier_reduction` / `add_mod` / `sub_mod` 与 `coeff/fp30.rs:181-222,29-49` **逐行对应**（含无符号掩码写法 `0u - (r >> 31u)` 对应 Rust 的 `0u32.wrapping_sub(r >> 31)`）。

### 8.2 GPU 侧实测数据（`benches/p2_gpu_ntt_radix.rs`）

**[实测]** 本机**没有硬件 GPU**，wgpu 回落到 **llvmpipe（LLVM 21.1.8，256 bit）软件 Vulkan**（`device_type: Cpu, fallback: true`），因此下表的 "gpu" 列是**软件光栅化**下的数字：

| benchmark | cpu ms | gpu ms | 备注 |
|---|---|---|---|
| `ntt_batch 64 × 65536` | 16.63 | 134.63 | 逆向 105.88 ms —— **软件 Vulkan 下 GPU 反而慢 8×** |
| `sparse_mul 1000 × 1000` | 82.32 | 416.66 | **软件 Vulkan 下 GPU 慢 5×** |
| `gemm 8 × 256 × 256 × 256` | 804.82 | **97.64** | **GPU 快 8.2×** —— 16×16 分块 + 共享内存瓦片在数值密集任务上的优势，即使跑在 llvmpipe 上也成立 |

⇒ **可谨慎解读的结论**：分块 GEMM 是**真正数据并行**的（16×16 瓦片 + 共享内存 + `workgroupBarrier`），因此在软件光栅化下仍然大幅领先 CPU 朴素实现；而 NTT 与稀疏乘的瓶颈在**访存与排序**，软件 Vulkan 的带宽与延迟无法体现 GPU 优势，**必须在真实硬件上复测**才能判断。

⚠️ 这张表**不能**用来宣称 zym 的 GPU 更快 —— 它是在**没有 GPU 的机器上**跑出来的，只能说明：(a) 管线**能跑通**；(b) CPU 仿真后端的**等价性**成立；(c) 分块 GEMM 的**算法形态**是对的。

### 8.3 与 CUMODP / alkahest 的 GPU 经验逐条对照

| CUMODP / alkahest 的做法 | zym 的做法 | 是否解决 |
|---|---|---|
| CUMODP：`fprime_t` 走 `__constant__`，每次调用 `cudaMemcpyToSymbol`（`cumodp-2.0/src/ct_fft_mont.cu:47,52-54`，全库 12 处） | `FourierPrime` 是 CPU 侧 POD，`FourierPrime` + `r2` 直接打包进 **uniform buffer**（`fp30_arith.wgsl` 的 `FpCtx`） | ✅ 是 |
| CUMODP：每级蝶形 **3 次 kernel + 3 次 `cudaThreadSynchronize`**（`cumodp-2.0/src/list_stockham.cu:617-628`） | `stockham_ntt.wgsl` 的 `stage` 核（**每级 1 kernel**）+ `fused_ntt`（`smem[2048]` 内融合全链）+ `transpose_16x16`（`tile[16][17]`） | ✅ **已实现并跑通** |
| CUMODP：每调用约 3 次 `cudaMalloc`（`cumodp-2.0/src/list_stockham.cu:655-666`），全库 342 个调用点 | `DeviceBufferPool` 常驻池（2 的幂 size class，`Drop` 自动归还） | ✅ **已实现** |
| CUMODP：每次变换都重新提交、反复同步 | `build_dit_plan`（`batch_ntt.rs:389`）把整条链编译成**一份 dispatch 计划**，`encode_plan`（`:536`）编码进**同一个 compute pass**；`gpu_batch_convolution`（`:783-797`）把 **A 正 + B 正 + 逆**三个 plan 编码进同一个 pass，最后**一次** mapped readback | ✅ **已实现**（design.md §5.1"单 Command Encoder 批处理"） |
| CUMODP：`list_stockham` 只做一元 | zym 的 `convolve_kronecker_nmod`（`fft/ntt30.rs:382`）直接做**多元** | ✅ **zym 更进一步** |
| CUMODP：GPU 上无稀疏多元多项式乘法（只有稠密 C-Cube） | `poly_mul_radix.wgsl` 的 pair expand → radix sort → segmented reduce | ✅ **zym 独有**（7 个参考库均无） |
| CUMODP：无批量多素数线性代数 | `mat_mod.rs` 的 `batched_matmul` / `batched_lu`（8 个素数一次提交） | ✅ **zym 独有** |
| alkahest：每消一个主元列 **3 次整矩阵 D2H/H2D 往返**（`alkahest-core/src/poly/groebner/cuda.rs:480-545`） | `gpu_batched_lu_inner`（`mat_mod.rs:470`）在 CPU 侧生成静态 pivot 调度表，全部 dispatch 编码进**一个 encoder**，矩阵**全程常驻显存** | ✅ **已解决** |
| alkahest / Symbolica：**无 WGSL**，只有 CUDA | zym 用 `wgpu` + WGSL（4 个着色器） | ✅ **独辟蹊径**（也意味着没有现成实现可抄） |

**CUMODP 的 GPU 经验（可借鉴的负面教材）**：

| design.md 的论断 | 核验结果 |
|---|---|
| "114 处 `cudaThreadSynchronize`、254 处 `cudaMemcpy`" | 见 §10 逐条核验 |
| "CUMODP 的 `list_stockham` 每级蝶形拆成 3 个全局内存 Kernel" | `src/list_stockham.cu` 确有 1-D/2-D FFT 列表实现；modpn 的 `EX_Mont_FFTMul_OPT2_AS_GENE` 在长度超限时**报错**（`modpn/src/FMUL.c:2022-2028`） |
| "CUMODP 每次调用执行 275 次 `cudaMalloc`" | 见 §10 |

**alkahest 的 GPU 反模式**（zym design.md §5.1 已识别，本文确认）：

```rust
// alkahest-core/src/poly/groebner/cuda.rs:480-545（节选）
// Swap rows pr ↔ pivot_row_idx (CPU side, then re-upload)
if pr != pivot_row_idx {
    let mut host = stream.clone_dtoh(&mat_dev)...;
    for c in 0..self.n_cols { host.swap(...); }
    mat_dev = stream.clone_htod(&host)...;
}
// Normalise pivot row (CPU)
let piv_val = { let h = stream.clone_dtoh(&mat_dev)...; h[pivot_row_idx * self.n_cols + col] };
```

⇒ **每消一个主元列 3 次整矩阵往返**，数据从不常驻显存。这正是 design.md §5.1 "显存常驻 + 单 Command Encoder 批处理"要消灭的场景。

**alkahest 的 GPU 内核 #1**（`jit/nvptx.rs`）值得 zym 的 `zym-jit` 借鉴其**端到端形态**：inkwell 直接发 NVPTX，`alkahest_eval(double* out, const double* in, u64 n_pts)`，SoA 输入 `in[v*n_pts + t]`，block = 256，**一线程一采样点，无共享内存**，只做标量 `f64`。这是"符号 DAG → 直线型 SSA → GPU"的完整闭环，与 design.md §6.2 的 Tier 2 设想一致。

**alkahest 的 `mlir` crate 是一个警示**：它只输出**文本 MLIR**（`alkahest-mlir/src/lib.rs:79-86` 返回 `String`），三个 stage（`ArithMath` / `StableHlo` / `Llvm`，`lib.rs:58-67`），**没有 GPU dialect**。而 `alkahest-core` 的 GPU 路径**完全绕开 MLIR**，直接用 inkwell 发 NVPTX。这说明：MLIR 路线并没有简化 GPU 落地。

---

## 9. zym 内部的发现与风险清单（源码级）

> 本节是本文档中**对 zym 自身**最重要的部分。以下每一条都在 zym 的当前源码中核实过。

### 9.0 风险状态总表（2026-11-19 复核）

本文上一版（2026-11-18 快照）提出的 16 条风险，**13 条已被修复**，3 条仍然开放：

| # | 风险 | 状态 | 修复位置 / 现状 |
|---|---|---|---|
| R1 | `Coeff8::hash_content` 对"同一值的不同表示"给出不同哈希 | 🔴 **仍开放** | `coeff/mod.rs` 的 `hash_content` 未变：小整数走 `mix64`、大数走十进制串 `fnv1a64`。**公开的 `from_big_int_id`/`from_big_rat_id` 仍可构造出冗余表示**，一旦触发即破坏 hash-consing 唯一性 |
| R2 | `count_ops` 两个互相不一致的实现，且都不匹配 SymPy | ✅ **已修复** | `visitor.rs:146` 的 `count_ops` 现在只读 `NodeMeta::n_ops`（单一真相源）；`arena.rs` 的 `compute_meta` 已实现 SymPy 的"符号/除法吸收乘法"规则（`unit_num` 吸收一条 MUL 边、`all_negative` 时 NEG 计入），`-x - y` = 3、`x - y` = 1 |
| R3 | 符号属性合并会改变已驻留节点的哈希 | ✅ **已修复** | `symbol.rs` 新增 `assert_attrs_unchanged`：属性改为**不可变**，重复注册不同属性直接 panic（`symbol.rs:125-131`） |
| R4 | `array_eligible` 用 `bits ≤ 37` 代理"单字指数" | ✅ **已修复** | `mul/array.rs:65` 的注释明确写 "The exact check for a single-word exponent vector. `bits <= 37` only …"，改用 `words_per_exp == 1` |
| R5 | array 路径缺 FLINT 的硬上限与 LEX 切片 | 🟡 **部分修复** | `mul/array.rs:17-22` 新增 `MAX_DENSE_VOLUME_DEG_ORDER = 5 000 000` / `MAX_DENSE_VOLUME_LEX = 50 000_000`（**正是 FLINT 的 LEX/DEG 分档**）+ `MAX_DENSE_BYTES = 64 MiB`；**但 FLINT 的 `MAX_ARRAY_SIZE = 300000` / `MAX_LEX_SIZE = 300` 与 LEX 切片仍未实现** |
| R6 | `Red3Acc::reduce` 每次调用做 4 次 128-bit 除法 | ✅ **已修复** | `coeff/nmod.rs` 的 `Red3Acc::reduce` 改为**纯乘加 Barrett 折叠**（`reduce_word` + 预计算的 `b1 = 2^64 mod n`、`b2 = 2^128 mod n`），**零 `%` 零 `/`** |
| R7 | `Nmod::mul` 每次重算 `d = n << norm` | ✅ **已修复** | `d` 已成为 `Nmod` 的**预计算字段** |
| R8 | Shoup 乘法与 NTT/Kronecker "已实现但未接线" | ✅ **已修复** | `precompute_shoup`/`mul_shoup` 现在被 `fft/ntt30.rs`（NTT 旋转因子）与 `mpoly.rs`（标量乘）**实际调用**；`mul/mod.rs` 也新增了 Kronecker 路由与 `NmodMulBackend` trait |
| R9 | `structural_cmp` 的 fallback 分支不一致 | ✅ **已修复** | `canonical.rs:324-346` 的 `cmp_bodies` 改为**逐因子比较**（`body_factor(a, i)`），不再退化到"比较整个 Mul 节点" |
| R10 | `SymbolTable::intern_with_attrs` 需要 `&mut self` | 🟡 **设计取舍（未改）** | `arena.rs:544` 仍是 `&mut self`。这是有意的（避免符号注册的锁竞争），代价是多线程无法并行注册符号 |
| R11 | `ChunkedVec::reserve` 溢出后计数器已被推进 | ✅ **已修复** | 改为 `fetch_update` + `checked_add`，**只有落在容量内才推进计数器**（`arena.rs:85-100`），不再毒化 Arena |
| R12 | `promote_to_base` 每次分配 `HashMap` + `Vec` | 🟡 **未改（低优先）** | `arena.rs:1106` 仍用 `HashMap<u32, ExprId>` memo；不在"零分配热路径"承诺范围内 |
| R13 | `fourier_reduction` 注释与 CUMODP 实际语义不符 | ✅ **已修复** | `coeff/fp30.rs:207-213` 新增显式 "**Erratum / intentional deviation:**" 说明 q3 项的求值顺序差异与不回退的理由 |
| R14 | GPU 的 LU 路径没有部分主元 | ✅ **已修复** | `zym-gpu/src/mat_mod.rs` 现在做**部分主元**：CPU 路径搜索非零主元并换行（`:258-288`），GPU 路径**协作换行**（`:612`）并处理换行符号奇偶（`:673`） |
| R15 | CPU 参考实现与 WGSL 内核算术不同构 | ✅ **已修复** | `fft/ntt30.rs` 的 NTT 已改为** Montgomery 域**（`fourier_reduction`、旋转因子从 `R` 起步、逆变换用 Montgomery 缩放的 `n⁻¹`），与 WGSL 内核同构 |
| R16 | GPU 稀疏乘与 NTT 无法从 `MPoly::mul` 到达 | ✅ **已修复** | `zym-poly/src/mul/mod.rs:124` 新增 `NmodMulBackend` trait（`mul_with_backend`、`is_accelerated`），由 `zym-gpu` 的 `GpuContext` 实现（`zym-gpu/src/lib.rs:93`），并有 `SPARSE_BACKEND_MIN_PAIRS` 阈值 |

**另有 14 个本报告未覆盖的内核缺陷**，由 zym 自己的 `docs/hardening-audit-2026-11-19.md` 发现并修复（其中几个是我的 R1–R16 未捕捉到的**真 bug**，值得单列）：

| 编号 | 缺陷 | 影响 |
|---|---|---|
| B1 | 精确除法误拒了有效的有理系数商（`MPoly::divides`） | `(3/7·x⁶ − …) ÷ (721x⁶ + …)` 这类整除被判为不整除 |
| B2 | **乘法快路径退出时丢弃已累加的系数**（`johnson.rs` 的 `accumulate`） | 混合小/大或有理系数的乘积**系数错误** —— 这是最严重的一个 |
| B3 | `pack` 只用 `debug_assert!`，release 下**静默的 guard-bit 溢出** | 高次（≥128）一元除法、插值输出、MNA 的 `SPoly→MPoly` 转换会**静默破坏单项式序** |
| B4 | `normalize_image` 没有除掉单位首项系数 | 插值结果与真值差一个单位因子，导致 Zippel 反复回退到 Brown |
| B5 | 复合模数下用**有符号**模数归约小整数 | 模数 > `i64::MAX` 时归约到错误的余数 |
| B6 | `i128::MIN` 取负溢出 | debug panic / release 回绕 |
| B7 | Zippel 的缩放系统**数学上就是错的**（`l×(n+l)` 齐次系统的零空间维数 ≥ n） | 结果被 `let _ =` 丢弃；现在改为精确的 γ-归一化 |
| B8 | `power_points` 违反契约返回短序列 | β-群永远凑不够 `need` 个像 |
| B9 | **重复素数破坏多模求解的模数**（`solve_multi_mod`） | CRT 重建用的模数与余数实际计算的模数不一致 |
| B10 | MNA 重建溢出了默认 8-bit 单项式域 | 传递函数次数 > 127 的电路**单项式字被破坏** |
| B11 | 静态稀疏 LU 计划的零主元处理 | **审计后确认行为正确**（`solve_mod` 返回 `None` → 最多 12 次换基点重试 → 换素数 → `VerificationFailed`，**绝不给出错误比值**），已补测试钉住 |
| B12 | 乘法路由器**先试 NTT 再试 array**，而后者快 3–9× | d=10/d=15 的模乘走错了内核；修复后 d=10 的 Nmod 从 24.13 → **2.03 ms（11.9×）** |
| B13 | Dixon 的探针间隔条件恒真，每次探针都重新物化 | 160 位提升的物化次数 156 → 约 57；Dixon 32×32 从 1.035 → **0.982 ms** |

> **值得单独强调 B2**：这是一个**会静默产生错误系数**的缺陷（不是崩溃、不是性能问题），只有属性/模糊测试能抓到。这也说明本文的 §9 清单虽然有价值，但**不可能覆盖全部** —— 真正的保障来自系统性的差分测试与属性测试。


### R1 — `Coeff8::hash_content` 对"同一值的不同表示"给出不同哈希（潜在 hash-consing 分裂）

> **状态（2026-11-19 复核）**：🔴 **仍开放（本次复核未修复）**

**证据**：`coeff/mod.rs:493-508`：

```rust
pub fn hash_content(self, big: &BigArena) -> u64 {
    match self.as_small_int() {
        Some(v) => mix64(0x1000_0000_0000_0000 ^ (v as u64)),
        None => match self.as_small_rat() {
            Some((n, d)) => mix64(0x2000_0000_0000_0000 ^ ...),
            None => {
                let s = big.with(self.big_id().unwrap(), |v| v.to_string_value());
                fnv1a64(s.as_bytes()) ^ 0x3000_0000_0000_0000
            }
        },
    }
}
```

**问题**：小整数 `5` 的哈希是 `mix64(0x1000… ^ 5)`；大整数 `5`（若存在）的哈希是 `fnv1a64("5") ^ 0x3000…`。**两者不相等**，而 `content_eq`（`coeff/mod.rs:510`）会判定它们**相等**。

**触发条件**：只有通过公开的 `Coeff8::from_big_int_id`（`coeff/mod.rs:138`）或 `from_big_rat_id`（`coeff/mod.rs:143`）才能构造出"小值的冗余大数表示"。内部路径（`from_i128` `coeff/mod.rs:192`、`from_rat_i128` `coeff/mod.rs:202`、`demote` `coeff/mod.rs:233`）都保证表示唯一，所以**当前没有活跃 bug**。

**后果**：一旦触发，`intern_raw`（`arena.rs:704`）会为**数学上相等**的两个系数建立**两个不同的 ExprId**，`slot_matches`（`arena.rs:841`）根本不会被调用（因为 `hash32` 不同），于是 hash-consing 的唯一性被破坏 —— 而整个规范的序、相等、CSE 都建立在"内容相同 ⇒ 同一 id"上。

**对照**：FLINT 从结构上杜绝了这个可能 —— `fmpz_set_si`（`flint/src/fmpz.h:146-157`）与 `_fmpz_demote_val`（`flint/src/fmpz/link/fmpz_gc.c:160-181`）保证一个数值只有一个合法表示。

**建议**：把 `from_big_int_id` / `from_big_rat_id` 改为 `pub(crate)`，或在其中先做 demote 检查；或在 `hash_content` 里对"值能装进内联范围的大数"走与小整数相同的 `mix64` 路径。

### R2 — `count_ops` 有两个互相不一致的实现，且都不匹配 SymPy

> **状态（2026-11-19 复核）**：✅ **已修复**

见 §6.3 的完整表格。**两处实现对同一表达式给出不同的数**（`arena.rs:885` vs `visitor.rs:158`）。

**建议**：(a) 删除 `visitor.rs` 的重算版本，改为直接读 `NodeMeta::n_ops`（它已经在构造时算好了，遍历一次 O(n) 就能拿到根节点的 `n_ops`）；(b) 若要真正对齐 SymPy，需要按 SymPy 的"符号/除法吸收乘法"规则重写 `compute_meta` 的 `Op::Mul` 分支与 `Op::Add` 分支。

### R3 — `SymbolTable` 合并属性位会改变已驻留节点的哈希

> **状态（2026-11-19 复核）**：✅ **已修复**

`symbol.rs:97-110` 的 `merge_attrs` 在属性变化时重算 `hash64`。但**已经驻留的引用该符号的节点**（`Op::Sym` 的 `hash_leaf` 用 `self.symbols.hash64(sym)`，`arena.rs:619`）**不会重新计算**。于是同一符号在属性变更前后会产生**两个不同的 `hash64`**，而它们指向**同一个 `SymbolId`** —— 违反"同内容 ⇒ 同哈希"。

**对照**：FLINT / SymEngine / SymPy 都没有"可变属性"的概念；alkahest 的 `ExprData::Symbol{domain, commutative}` 是不可变的。

**建议**：要么禁止属性变更（属性在建符号时定死），要么在合并属性时**重算所有引用该符号的节点的哈希**（代价高），要么把属性从哈希输入中移除（`hash_leaf` 只用名字）。

### R4 — `array_eligible` 用 `bits ≤ 37` 代理"单字指数"，判据不等价

> **状态（2026-11-19 复核）**：✅ **已修复**

见 §5.4 的分析。FLINT 要求字面 `mpoly_words_per_exp(bits, ctx) == 1`（`flint/src/fmpz_mpoly/mul.c:293-294`），zym 的 `bits ≤ 37`（`mul/array.rs:39,56`）在多变量场景下**会放行本该拒绝的输入**。

**建议**：改用 `ctx.words_per_exp == 1` 直接判定。

### R5 — `array` 路径缺少 FLINT 的硬上限与 LEX 切片

> **状态（2026-11-19 复核）**：🟡 **部分修复**

zym 的 `MAX_DENSE_VOLUME = 50_000_000`（`mul/array.rs:12`）意味着最多分配 `5·10⁷ × 8 B = 400 MB` 的稠密缓冲（模路径是 `u128` ⇒ **800 MB**）。FLINT 的 `MAX_ARRAY_SIZE = 300000`、`MAX_LEX_SIZE = 300`（`flint/src/nmod_mpoly/mul_array.c:22-23`）远比 zym 保守，而且它把 `d_0` 维切出去单独处理（`mul_array.c:363-384`）。

**建议**：引入 `words_per_exp == 1` 硬判据 + 一个按字节数（而非元素数）计算的上限，并对模路径的 `u128` 累加器单独设限（`mul/array.rs:248` 已有 512 MiB 的并行缓冲上限，但**单块**仍无上限）。

### R6 — `Red3Acc::reduce` 每次调用做 4 次 128-bit 除法

> **状态（2026-11-19 复核）**：✅ **已修复**

见 §4.4。建议：把 `b64 = 2^64 mod n` 与 Barrett 常量预计算进 `Nmod`（或新增 `NmodRed3` 上下文），归约改为纯乘法折叠。

### R7 — `Nmod::mul` 每次重算 `d = n << norm`

> **状态（2026-11-19 复核）**：✅ **已修复**

FLINT 把它提到宏外（`flint/src/nmod.h:166-182`）。在 `mul_johnson_nmod` 的热路径上这是一条可省掉的移位。

### R8 — Shoup 乘法与 NTT/Kronecker 都"已实现但未接线"

> **状态（2026-11-19 复核）**：✅ **已修复**

- **Shoup 乘法**：`precompute_shoup` / `mul_shoup`（`coeff/nmod.rs:115,121`）**只被测试调用**（`crates/zym-core/tests/coeff_and_mod_arith.rs:131-132`），**没有任何内核调用者**。design.md §3.2 声称"固定乘数一律走 Shoup 预计算"——**这条优化尚未接入任何内核**。
- **NTT / Kronecker**：`fft/ntt30.rs` 的 `ntt_forward` / `ntt_batch_forward` / `convolve_kronecker_nmod` **只被 `crates/zym-poly/tests/ntt30.rs` 调用**，**没有被 `mul/mod.rs` 的路由器引用**。⇒ 30-bit NTT 与多元 Kronecker 卷积目前是"**有实现、无入口**"的能力。

> 这两条是本清单里**成本最低、收益最直接**的两项：实现已就位、正确性已被测试覆盖，只差一次路由接线。

### R9 — `structural_cmp` 的 fallback 路径存在不一致的分支

> **状态（2026-11-19 复核）**：✅ **已修复**

`canonical.rs:138-205` 的 `structural_cmp` 在 `Op::Sym` 分支里，若名字相同则 `return Ordering::Equal`（`canonical.rs:179`）——这在 Sym 无子节点时是正确的。但 `cmp_bodies`（`canonical.rs:309`）在 `body_len` 不同时会退化为比较**整个 Mul 节点**（`canonical.rs:338`），与 `body_len == 1` 时比较**单个因子**（`canonical.rs:311-318`）的规则不同。两条路径给出的序**不是同一个序**。

由于 `cmp_term_keys`（`canonical.rs:345`）先比 `body_op` 再比 `hash`，只有 hash 碰撞时才会走到这个不一致的分支，因此**实践中极难触发**；但它是**比较器不满足传递性**的形式化隐患，排序结果在碰撞下可能不是全序。

### R10 — `SymbolTable::intern_with_attrs` 需要 `&mut self`，`Arena` 因此不能被并发地创建符号

> **状态（2026-11-19 复核）**：🟡 **设计取舍，未改**

`Arena::symbol`（`arena.rs:521`）取 `&mut self`，因为 `SymbolTable.symbols: Vec<SymbolData>` 不在锁内。这是有意的设计（避免符号注册的锁竞争），但意味着**多线程并行构造表达式时无法并行注册符号**。若未来需要，可在 `SymbolTable` 里把 `symbols` 换成 `RwLock<Vec<SymbolData>>` 或 `ChunkedVec`。

### R11 — `ChunkedVec::reserve` 溢出后计数器已被推进，Arena 永久中毒

> **状态（2026-11-19 复核）**：✅ **已修复**

`arena.rs:80-88`：`fetch_add` 之后才 `assert!(start + n <= CAPACITY)`。断言失败时计数器已经越界，后续所有 `reserve` 都会失败。FLINT 的做法是分配失败时返回错误而非 panic。

### R12 — `promote_to_base` 每次调用都分配一个 `HashMap` + `Vec`

> **状态（2026-11-19 复核）**：🟡 **未改（低优先）**

`arena.rs:994` 的 `promote_to_base` 用 `HashMap<u32, ExprId>` 做 memo，每层调用一次。虽然不在"零分配热路径"承诺的范围内，但与 design.md 的"零分配"叙事有落差。

### R13 — `fourier_reduction` 的注释与 CUMODP 的实际语义不符

> **状态（2026-11-19 复核）**：✅ **已修复**

`coeff/fp30.rs:208-209` 的注释称其为 "CUMODP's two-multiplication Fourier reduction"，但 CUMODP 的 q3 项是 `(c·r2) >> rnpow`（先乘后移位，`cumodp-2.0/include/montmulmod.h:92-93`），zym 是 `(r2 >> rnpow)·c`（先移位后乘）。**zym 是对的**，但注释应说明这是**修正**而非翻译，否则后来的维护者可能"对齐"回 CUMODP 的写法而引入 32-bit 溢出。

### R14 — GPU 的 LU 路径没有部分主元，遇到需要换行的矩阵会静默给出错误行列式

> **状态（2026-11-19 复核）**：✅ **已修复**

**[源码]** `crates/zym-gpu/src/mat_mod.rs:524-545`（GPU 侧调度表生成）：

```rust
for pivot in 0..n {
    for (pi, prime) in primes.iter().enumerate() { push(..., true,  mat_params(prime, pi, np, n, n, n, pivot, 0)); }
    for target in (pivot + 1)..n {
        for (pi, prime) in primes.iter().enumerate() { push(..., false, mat_params(prime, pi, np, n, n, n, pivot, target)); }
    }
}
```

pivot 是**静态的 `0..n`**：**没有数据相关的选主元、没有行交换**。着色器侧 `normalize_row`（`crates/zym-gpu/shaders/nmod_gemm.wgsl:115-137`）直接算 `inv_m = pow_mont(pv, p - 2u, fp)`，**不检查 `pv == 0`**；而 `pow_mont(0, p-2) = 0`，于是整行被乘成 0。

**[源码]** CPU 路径 `batched_lu_cpu`（`mat_mod.rs:204-260`）则做了完整的部分主元：在第 `col` 列**搜索非零主元**、**交换行**、并维护符号 `sign`；找不到时返回 `GpuError::SingularMatrix { prime, column }`。

**后果**：
- 需要换行的矩阵（例如首元素为 0）⇒ **GPU 侧静默得到 `det = 0`**，CPU 侧得到正确值。两条路径**结果不同**。
- 奇异矩阵 ⇒ CPU 侧**报错**，GPU 侧**静默返回 `det = 0`**（数值上恰好"对"，但无法区分"奇异"与"选主元失败"）。

**为什么测试没抓到**：`batched_resident_lu_matches_determinants`（`crates/zym-gpu/tests/mat_mod.rs:108`）用随机矩阵，8 个素数下对角主元几乎必然非零，两条路径因此一致。

**建议**：GPU 侧加一个"对角主元为 0 ⇒ 报错/触发重试"的前置检查（廉价：回读 `pivot_values` 后在 CPU 判定）；或在 CPU 调度表生成阶段做一次试算以确定换行方案 —— 这正是 design.md §5.3 "Step 1 [CPU-控制] 预编译静态槽位"的精神。

### R15 — CPU 参考实现与 WGSL 内核在 NTT 路径上算术不同构，黄金参考链断裂

> **状态（2026-11-19 复核）**：✅ **已修复** —— `fft/ntt30.rs` 的 NTT 已整体迁到 Montgomery 域

**[源码]** `crates/zym-poly/src/fft/ntt30.rs` 的 NTT 用**普通模乘**（`mul_mod` = `((a as u64)*(b as u64)) % p`，`:27-29`）；而 `shaders/stockham_ntt.wgsl` 与 `shaders/poly_mul_radix.wgsl` **全程使用 Montgomery 表示**（`mont_mul` = `fourier_reduction`）。

⇒ `ntt30.rs` **不能**直接充当 WGSL 内核的黄金参考：两者算的是同一个数学对象，但走的不是同一条数值路径。

**已有的缓解**：`ntt30.rs` 有 `to_fourier`/`from_fourier`（`:453,461`）；`poly_mul.rs` 的 CPU 仿真版 `sparse_mul_cpu`（`:16-73`）**确实**用 Montgomery 乘（`fourier_reduction`）⇒ **稀疏乘路径的 CPU/GPU 是同构的**，缺的只是 NTT 路径。

**建议**：给 `ntt30.rs` 加一条 Montgomery 变体（`to_fourier` → NTT → `from_fourier`），或直接让 `ntt30.rs` 改用 Montgomery 表示。

### R16 — GPU 稀疏乘与 NTT 无法从 `MPoly::mul` 到达

> **状态（2026-11-19 复核）**：✅ **已修复**

**[源码]** `crates/zym-core/Cargo.toml` 与 `crates/zym-poly/Cargo.toml` **都不依赖 `zym-gpu`**（grep 无命中）⇒ `zym-gpu` 是叶子 crate，GPU 稀疏乘只能通过 `zym_gpu::sparse_mul(...)` 直接调用；`mul/mod.rs` 的路由器（`:23-47`）完全不知道 GPU 的存在。

**这未必是缺陷**（依赖方向 `zym-gpu → zym-poly` 是正确的），但意味着：**"GPU 稀疏乘"目前是一条并行的、旁路的主线，而不是 `MPoly::mul` 的一条路由分支**。

**建议**：在 `zym-poly` 定义抽象 `MulBackend` trait（`Exact` / `Nmod` / `Gpu`），由 `zym-gpu` 实现；或在 `zym` facade crate 里做路由。这样 §5.6 的 Kronecker/NTT 与 §8 的 GPU 路径才能真正汇合。

---

## 10. design.md 论断核验

| # | design.md 的论断 | 核验结果 | 证据 |
|---|---|---|---|
| 1 | "FLINT `fmpz` 只用了 `00/11/01` 三个状态，闲置了 `10`" | ✅ **属实** | `flint/doc/src/fmpz/representation.md:19-24` 明列 `10 = unused`；宏见 `flint/src/flint.h.in:468-478` |
| 2 | "Symbolica 的 `Atom` 虽紧凑，但每个节点是一次独立的 `Vec<u8>` 堆分配且无子节点偏移表，访问第 k 个孩子必须 O(k) 顺序扫描" | ⚠️ **粒度需修正，核心结论属实**：`Atom` 是 enum，各变体持一个 `RawAtom = Vec<u8>`（`symbolica/src/atom/representation.rs:465`），但**整棵子树平铺进同一个 `Vec<u8>`**（`:1721` `data.extend_from_slice(left); data.extend_from_slice(right);`）⇒ **每个表达式一次分配**（不是每节点一次），代价是**没有 DAG 共享**。"无子节点偏移表 + 第 k 个孩子 O(k) 顺序扫描" **完全属实**（`:2970` `ListIterator{data,length}`、`:3002-3016` `fn nth` 逐个 `next()`） | `symbolica/src/atom/representation.rs:465,1279-1286,1721,2970,3002-3016` |
| 3 | "Alkahest 按分配顺序 `ExprId` 排序，导致同一数学式在不同线程/构建顺序下规范形不同" | ✅ **属实** | `alkahest-core/src/kernel/pool.rs:838, 852`：`args.sort_unstable()` 直接对 `ExprId`；`alkahest/docs/rfcs/0001-incremental-merkle-pool.md:20-27` 自承"an arena index valid only inside one pool" |
| 4 | "SymEngine 按含编译宏平移的 `TypeID` 哈希排序" | ⚠️ **部分属实，"编译宏平移"被证伪**：确实按 `TypeID` enum 值排序（`symengine/basic.cpp:33-45`），且 `TypeID` **用作哈希种子**（`symengine/add.cpp:72` `hash_t seed = SYMENGINE_ADD`）；但排序键里**没有哈希**（哈希只在 `RCPBasicKeyLess` 里 tiebreak，`symengine/basic.h:228-239`）。`SYMENGINE_INCLUDE_ALL` 恒定义（`symengine/basic.h:43-48`），`type_codes.inc` 的所有条件条目**永远在场** ⇒ **`TypeID` 数值不随构建配置平移** | `symengine/basic.cpp:33-45`、`symengine/basic.h:43-48,228-239`、`symengine/add.cpp:72` |
| 5 | "SymEngine 在每次构造 `Add`/`Mul` 时都会触发 3~4 次 `malloc`" | ✅ **属实（简单路径实测 4 次）**：`Add` 用 `umap_basic_num`（`symengine/add.h:31`）哈希表，`Mul` 用 `map_basic_basic`（`symengine/mul.h:77`）红黑树，每个表项一个堆节点。2 元 `Add` 简单路径 = 1 桶数组 + 2 哈希节点 + 1 `Add` 对象 = **4 次 malloc**。**注意**：当操作数本身是 `Add`/`Mul` 时整个字典被**复制**（`symengine/add.cpp:432`），真实开销随操作数规模增长 | `symengine/add.cpp:427-477,432`、`symengine/mul.cpp:364-416`、`symengine/dict.h:33-57` |
| 6 | "SymEngine 32 B + 88~96 B 容器头" | ⚠️ **这些是 Debug/Teuchos 构建的数字**。默认 **Release**（自带 RCP，`symengine/CMakeLists.txt:556`）：`Basic` **24 B**、`Mul` **80 B**、`Add` **88 B**；Debug/Teuchos（`CMakeLists.txt:550`）才是 32 / 88 / 96 | `symengine/basic.h:96-124`、`symengine/symengine_rcp.h:339,348`、`symengine/add.h:29-30`、`symengine/mul.h`、`symengine/dict.h:33-57` |
| 7 | "SymEngine 每整数 48 B + GMP 分配" | ⚠️ **数字对应 Debug/Teuchos 构建**：`Integer` 持有 `integer_class i` = `mpz_wrapper`（`symengine/integer.h:22`；默认 `INTEGER_CLASS=gmp`，`CMakeLists.txt:106`）= `mpz_t` 16 B + `Basic` ⇒ Release **40 B** / Debug **48 B**（不含 GMP limb 堆分配）。"GMP 分配"属实；且 SymEngine **不对整数驻留**（`symengine/integer.h:197` 每次 `make_rcp` 新对象，仅 `zero`/`one`/`minus_one` 是单例） | `symengine/integer.h:18-22,197`、`symengine/mp_class.h:52-71`、`symengine/CMakeLists.txt:106` |
| 8 | "SymEngine 的 `CSRMatrix` 除乘法外全部抛 `NotImplementedError`" | ❌ **论断方向反了**：`CSRMatrix::mul_matrix` **也**无条件抛 `NotImplementedError`（`symengine/sparse_matrix.cpp:197-200`）。实测 `CSRMatrix` 中 `rank()`(:178)、`det()`(:182)、`inv()`(:187)、`add_matrix()`(:192)、`mul_matrix()`(:197)、`add_scalar()`(:212)、`mul_scalar()`(:218) 全部抛；仅 `elementwise_mul_matrix()`(:202)、`conjugate()`(:226)、`transpose()`(:238) 在**结果也是 CSRMatrix** 时可用。辅助函数 `csr_matmat_pass1/pass2`（`sparse_matrix.cpp:534,570`）虽已实现但**全库无调用者**（死代码）。**即：SymEngine 的稀疏矩阵乘法根本没实现。** | `symengine/sparse_matrix.cpp:178-245,534,570`；`symengine/matrix.h:514-516` |
| 9 | "FLINT 完全没有稀疏矩阵和 AMD/Markowitz 重排序" | ✅ **属实**：FLINT 只有稠密 `fmpz_mat`/`nmod_mat`/`fmpz_mod_mat` 与 `nmod_mat_solve`；**没有**稀疏矩阵类型、**没有** AMD/Markowitz 枢轴重排（grep `amd\|markowitz` 无命中） | `flint/src/nmod_mat/`、`flint/src/fmpz_mat/` |
| 10 | "SymPy `fu()` 频繁调用整树扫描 `rv.has(tan, cot)`" | ✅ **属实**：`sympy/simplify/fu.py:1656`、`:1660` 两处 `rv.has(tan, cot)`，`:1662` 一处 `rv.has(sin, cos)`。**附带证实**：同一函数的默认度量是 `measure=lambda x: (L(x), x.count_ops())`（`fu.py:1578`）—— 这正是 zym `NodeMeta { n_trig, n_ops }` 的原型，**zym 的二元代价模型忠实于 SymPy Fu**（但 `count_ops` 的实现有偏差，见 §6.3） | `sympy/simplify/fu.py:1578,1656,1660,1662` |
| 11 | "SymEngine 的 `eval_double` 在每次求值时都会因 `get_args()` 重新在堆上 `new Pow` 节点" | ❌ **关于 `Pow` 不成立**：`:71-80` 的 `bvisit(const Pow &x)` 直接对 `double` 求 `std::pow`，**不构造符号节点**；`Pow::get_args()`（`symengine/pow.cpp:266-269`）只返回 `{base_,exp_}`。**但论断的精神是对的** —— 真正的堆分配在 `Add::get_args()`（`symengine/add.cpp:397-413`）：每个系数 ≠ 1 的项都新建一个 `Add` 节点 | `symengine/eval_double.cpp:55-80`、`symengine/add.cpp:397-413`、`symengine/pow.cpp:266-269` |
| 12 | "Alkahest 的 `NumericProgram` 不为死变量复用槽位" | ✅ **属实**：`alkahest-core/src/eval/program.rs:338` 对每个新节点执行 `slot_of.insert(id, slot(template.len())?)` —— 槽位序号**单调递增**，没有活跃性分析、没有空闲表。注释里的"buffer 可复用"指的是**跨多次求值复用同一块 scratch buffer**（`program.rs:148-150`），**不是跨节点复用槽位** | `alkahest-core/src/eval/program.rs:264-272,338,490,496` |
| 13 | "CUMODP 的源码中充斥着 114 处 `cudaThreadSynchronize`、254 处 `cudaMemcpy`" | ✅ `cudaThreadSynchronize` **114 处精确命中**（`cumodp-2.0/src/`，40 个非隐藏 `.cu`；最多的三个文件：`taylor_shift.cu` 28、`fastPolyEvaluation.cu` 21、`subres_p.cu` 18）。⚠️ `cudaMemcpy` 的 254 **任何口径都复现不了**：`src/` 299、`src/+include/` 391、全树 902；排除 `BigPrimeFieldFFT_3*` 后最接近 246–247 | `cumodp-2.0/src/*.cu` 逐文件 grep |
| 14 | "CUMODP 每次调用执行 275 次 `cudaMalloc`" | ❌ **混淆了"调用点"与"单次调用次数"**：`src/` 有 **342 个 `cudaMalloc` 调用点**（`src/+include/` 436，全树 803），但**单次调用只做约 3 次**（例：`list_stockham_host`，`cumodp-2.0/src/list_stockham.cu:655-666`：`X_d`、`W`、`Y` 三个 malloc + 3 次 memcpy） | `cumodp-2.0/src/list_stockham.cu:655-666` |
| 15 | "CUMODP 的 `list_stockham` 每级蝶形拆成 3 个全局内存 Kernel" | ✅ **属实，且比论断更糟**：每级 **3 次 kernel launch + 3 次 `cudaThreadSynchronize`**（transpose / twiddle / butterfly，`cumodp-2.0/src/list_stockham.cu:617-628`；同步点在 `:301,486,575`）。`2a`/`2b` 是按 `i >= E_THD` 二选一的变体，不是同时执行 | `cumodp-2.0/src/list_stockham.cu:296,299,479,483,574,617-628` |
| 16 | "alkahest 72 B 节点（含 `Entry` 达 80 B）" | ⚠️ **72 B 属实，"含 `Entry` 达 80 B" 不精确**：`Node` = `ExprData`(56 B) + 8 B 标志 + 8 B `zero_screen` = **72 B 无 padding**（`alkahest-core/src/kernel/pool.rs:212-256`）。但 alkahest 的 IR 里**没有 `Entry` 类型**（仅 `primitive/mod.rs:244` 与 `integrate/classics.rs:81` 两个同名但无关的 `Entry`）；真正的索引项是 `Slot{id:u32,hash:u32}` = **8 B**（`pool.rs:86-89`）。80 B 是 `boxcar::Entry<Node>` 的推算值，而 **`boxcar` 源码不在本机**，无法证实 | `alkahest-core/src/kernel/pool.rs:86-89,212-256`；`alkahest-core/Cargo.toml:115` |
| 17 | "alkahest 无法回收中间死节点，长会话必 OOM" | ✅ **属实** | `alkahest/ARCHITECTURE.md:23-27`："There is no `clear`, no `truncate`, no refcount and no GC: the only way to reclaim interned nodes is to drop the whole pool." |
| 18 | "gmpy2 的 GMP `_mp_d` 指针可被 realloc 破坏、绝不可跨设备借用" | ✅ **属实** | `gmpy2/src/gmpy2_types.h:34-40`（`MPZ_Object` 内嵌 `mpz_t`，其 `_mp_d` 是堆指针）；`__sizeof__` 明确把 limbs 算作**独立分配**（`gmpy2/src/gmpy2_mpq_misc.c:593-598`） |
| 19 | "Symbolica 的 `SubSliceIterator`：显式回溯栈 + `Checkpoint(usize)` 栈截断 + `u64` 兼容位图" | ✅ **完全属实**：`symbolica/src/id.rs:5548-5560` 的 `SubSliceIterator` 含 `iterators: Vec<PatternIter>`（堆上的显式回溯状态）、`compatibility_flag: Vec<u64>`（兼容位图）、`frame: Option<Checkpoint>`；`Checkpoint(usize)` 定义在 `id.rs:4987`，`restore()` 执行 `match_stack.truncate(self.0)`（`:4989-5000`）；位图用法见 `:6122` `self.compatibility_flag[k] & (1 << (self.processed_iterators - 1)) != 0`，宽度 64 ⇒ 模式数上限 64 | `symbolica/src/id.rs:4987,4989-5000,5548-5560,5770,5824,5860,5882,6122,6178,6276` |
| 20 | "alkahest 的 `boxcar` 分块数组 + 分片索引设计" | ✅ **属实**，且 zym 抄得几乎一模一样 | `alkahest-core/src/kernel/pool.rs:47-72`（设计注释）、`:102-143`（分片）、`:85-98`（8 B 槽） |
| 21 | "CUMODP 的 `list_stockham` 每级蝶形拆成 3 个全局内存 Kernel" → zym 应"把每级蝶形融进 workgroup 共享内存" | ✅ **已落地**：`stockham_ntt.wgsl` 的 `stage` 核（每级 1 kernel）+ `fused_ntt`（`smem[2048]` = 8 KiB < 16 KiB 下限）+ `transpose_16x16`（`tile[16][17]` +1 padding） | `crates/zym-gpu/shaders/stockham_ntt.wgsl:36-37,86,145,220,303` |
| 22 | "单 Command Encoder 批量管线…彻底消灭运行期 `create_buffer` 开销" | ✅ **已落地**：`build_dit_plan`（`batch_ntt.rs:389`）生成完整 dispatch 计划，`encode_plan`（`:536`）编码进**同一个 compute pass**；`gpu_batch_convolution`（`:783-797`）把 A 正 + B 正 + 逆三个 plan 编码进同一 pass，最后**一次** mapped readback；`DeviceBufferPool` 按 2 的幂 size class 常驻显存 | `crates/zym-gpu/src/batch_ntt.rs:389-520,536-547,783-797`、`src/buffer_pool.rs:18,30-91` |
| 23 | "GPU 稀疏乘法：Pair Expansion → Radix Sort → Segmented Reduce" | ✅ **已落地**：`poly_mul_radix.wgsl` 的 `pair_expand` → `radix_histogram`/`radix_prefix`/`radix_scatter` → `segmented_reduce` → 压缩，64-bit key 拆 `key_lo`/`key_hi` | `crates/zym-gpu/shaders/poly_mul_radix.wgsl:66-137` |
| 24 | "GPU 批量多模求解 / 批量稀疏 LU" | ⚠️ **部分落地**：多素数批量 GEMM 与常驻 LU 已实现（`mat_mod.rs`），但**是稠密 LU**，且**没有稀疏槽位编译**（design.md §5.3 Step 1 的 AMD/Markowitz + 静态槽位表未做）。GPU LU 也**没有部分主元**（见 R14） | `crates/zym-gpu/src/mat_mod.rs:82,166,470` |
| 25 | "所有转置核统一采用 `tile[16][17]`（+1 Padding 消除 Shared Memory Bank Conflict）" | ✅ **属实**：`stockham_ntt.wgsl` 的 `tile: array<array<u32, 17>, 16>`。**但** `nmod_gemm.wgsl` 的 `tile_a`/`tile_b` 是**无 padding 的 16×16** —— 该访问模式（`tile_b[t][lid.x]`）是标准 SGEMM 布局，不需要 padding，故不构成缺陷 | `crates/zym-gpu/shaders/stockham_ntt.wgsl:37`、`shaders/nmod_gemm.wgsl:33-34` |
| 26 | "行列式 `det(A)`：n<5 余子式 / 5≤n<25 分数自由 Bareiss / n≥25 多模素数 LU + CRT（含 100-bit 稳定提前终止与 Dixon 行列式因子加速）" | 🟡 **部分落地**：`n<5` 余子式、`n<25` Bareiss、`n≥25` 多模 LU + CRT + **100-bit 稳定提前终止**全部实现（`zym-linalg/src/dense/det.rs:14-30`）。**但 FLINT 的 60 档与 accelerated 变体缺失**（FLINT `fmpz_mat/det.c:37-47`），**"Dixon 行列式因子加速"未实现** | `crates/zym-linalg/src/dense/det.rs:14-30,185-359`；`flint/src/fmpz_mat/det.c:31-48` |
| 27 | "线性求解 `solve(A, B)`：n≤3 Cramer / 4≤n≤15 分数自由 LU（fflu）/ n>15 且 2·cols≥n 走 GPU 批量多模求解 / 否则 Dixon p-adic 提升" | 🟡 **阶梯完全对齐，但 GPU 那一档没做**：判定条件 `n≤3 / n≤15 / 2·cols≥n / Dixon` 与 FLINT `fmpz_mat/solve.c:26-36` **逐字符一致**，Dixon 的 4-bit 探针权重、`max(i/16,1)` 探针间隔也与 FLINT 相同；但 **multi-mod 分支是 CPU/Rayon 实现，从不走 `zym_gpu`**（`solve.rs:164-172`） | `crates/zym-linalg/src/dense/solve.rs:14-33,164-172` |
| 28 | "稀疏求解器：CPU AMD/Markowitz 静态消元槽位编译 + GPU 批量 Z_p 消元与 NTT 插值" | 🟡 **CPU 一半已落地，GPU 一半未落地**：Markowitz 序 + 消元树 + **精确非零槽位预算** + 无分支指令流全部实现（`sparse/etree.rs`、`sparse/ordering.rs`）；但编译好的计划**只在 CPU 上重放**（`sparse/mna_solver.rs:271-296`），`sparse/` 模块**零 GPU 引用** | `crates/zym-linalg/src/sparse/etree.rs:15-51,190-309`、`sparse/mna_solver.rs:271-296` |
| 29 | "Brown 稠密模 GCD + 高度界提前终止 / Zippel 稀疏插值 / 单因子与多因子提升 (r=2 / r<20 右倾链 / r>=20 重算) / Yun 无平方分解" | 🟡 **Brown / Zippel / Yun 已落地，Hensel 调度未落地**：Brown 的高度界提前终止与 FLINT `gcd_brown.c:239-257` 结构相同；Zippel 的支持锁定 + Newton 已实现；Yun 是**真多元**形式（优于 SymPy）。**但 Hensel 只有 `hlift_quartic2`（一元两因子）** —— 无 `r` 参数、无多因子、无右倾链，且**不在 GCD 路径上** | `crates/zym-factor/src/brown.rs:302-315`、`zippel.rs:28-83`、`factor.rs:62-108`、`hensel.rs:34-109` |

---

## 11. 未解问题与源码缺口

1. **zym 与 FLINT 的乘法 / GCD / 线代性能对拍**未做（FLINT 未在本机编译）。这是最能暴露 §5.4、§5.7、§5.8 所列差距的一项。
2. **Symbolica 的 `SubSliceIterator`**（design.md §6.1 引用的 AC 匹配迭代器）本轮仍未取证。
3. **alkahest / Symbolica 的 e-graph 与规则引擎**未做 zym 侧的对照（zym 尚无对应物）。
4. **GPU 侧的 Sparse MNA 移植**尚未落地（§5.8.2）—— 这条路径的可行性只有设计推演，没有实现证据。
5. **不可约因式分解**（Wang / Zassenhaus / LCC）在 zym 中完全没有实现，**也没有任何设计稿**。
6. **本文未做跨库的性能对拍**（除 zym 自身基准）：FLINT / Symbolica / alkahest 均未在本机编译，因此所有跨库性能比较都是**结构性**的（分配次数、内存布局、算法复杂度），而非实测吞吐。§5.7/§5.8 中"与 FLINT 逐字符一致"的结论是**源码比对**得出的，不是实测。
7. **`crates/zym-core/src/lib.rs` 的模块文档仍写 `Nmod == 24`**，与同文件的 `assert!(size_of::<Nmod>() == 56)` 矛盾 —— 一处待修的注释 bug。
8. **并行会话仍在修改 zym**，本文的行号会随代码变动失效。

---

## 12. 结论与优先级建议

### 12.1 zym 已经做到的（值得保持）

| # | 优势 | 相对谁 |
|---|---|---|
| 1 | 内容寻址 Hash Consing + 碰撞回查 arena | 优于 SymEngine / Symbolica / SymPy（无驻留或 LRU 淘汰） |
| 2 | 规范序与 interning 历史无关（固定种子 + 名字派生 hash） | 优于 alkahest（`ExprId` 序）、Symbolica（注册序字节） |
| 3 | 8 B POD 节点 + 独立子索引流 + 冷元数据 SoA | 优于 SymEngine（32 B + 容器头）、Symbolica（深拷贝字节树）、alkahest（72 B owning） |
| 4 | 显式栈遍历 + 深度上限 | 优于 SymEngine / SymPy（无保护） |
| 5 | 8 B tagged 系数（62-bit 整数 + 内联 30/32-bit 有理数） | 比 FLINT `fmpq`（16 B）更密；比 SymEngine / gmpy2 小 5–7 倍 |
| 6 | 纯 Rust 大数（`malachite-nz`），wasm-clean | 优于所有 C/C++ 依赖的库 |
| 7 | Base/Scratch 双 Region 生命周期管理 | 优于 alkahest（无回收） |
| 8 | 指数编码与 FLINT 逐位一致（guard bit / cmpmask / 位宽阶梯） | 与 FLINT 对齐，可直接对拍 |
| 9 | 4t 输出秩带切分（切输出而非切输入，免归并） | 优于 FLINT 的切输入 + 归并 |
| 10 | `fourier_reduction` 修掉了 CUMODP 的 32-bit 溢出 | 优于 CUMODP 源码 |
| 11 | `Nmod` 布局与 FLINT `nmod_t` 逐字段一致 | 与 FLINT 对齐 |
| 12 | Shoup 乘公式与 FLINT 一致 | 与 FLINT 对齐（但尚未接入内核，R8） |
| 13 | 30-bit NTT（radix-2/4 Stockham + CT + 批量）+ **多元** Kronecker 卷积（`fft/ntt30.rs`） | CUMODP 有 `list_stockham.cu`/`ct_fft_mont.cu` 但只做一元；FLINT 的 `fft_small` 是 50-bit 浮点。zym 的**多元** Kronecker 卷积（`convolve_kronecker_nmod`）在两者中都无直接对应物 |
| 14 | **GPU 稀疏多元多项式乘法**（`poly_mul_radix.wgsl` + `poly_mul.rs`） | **7 个参考库均无**：CUMODP 只做一元稠密 C-Cube，alkahest 只做 Gröbner 行消元，FLINT/SymEngine/SymPy/gmpy2/Symbolica 无 GPU |
| 15 | **单 Command Encoder 批提交**（`build_dit_plan` + `encode_plan`，`batch_ntt.rs:389,536`） | 优于 CUMODP 的"每级 3 kernel + 3 同步"与 alkahest 的"每主元列 3 次整矩阵往返" |
| 16 | **常驻显存池**（`DeviceBufferPool`，2 的幂 size class） | 优于 CUMODP（全库 342 个 `cudaMalloc` 调用点，无池） |
| 17 | **GPU 无硬件时的 CPU 仿真后端**（`context.rs:38-41`） | 优于 alkahest（`inkwell`/`cudarc` 缺失即失败）；使 11 个 GPU 等价性测试能在无 GPU 的 CI 上跑 |
| 18 | **多素数批量 GEMM + 常驻 LU**（`mat_mod.rs`，8 个素数一次提交） | 优于 FLINT 的 CPU `nmod_mat_lu`（无 GPU 路径）、CUMODP（无批量线代） |
| 19 | **`wide::u32x8` Montgomery SIMD LU**（`simd_lu.rs`） | **7 个参考库均无**：FLINT/Symbolica 的模消元都是标量；实测 n=128 **2.08×**、n=256 **3.74×** 于 `u128 %` |
| 20 | **稠密线代阶梯与 FLINT 逐字符对齐**（`det` 5/25、`solve` 3/15/multi-mod/Dixon） | 与 FLINT `fmpz_mat/det.c`、`solve.c` 判定条件完全一致（**缺 FLINT 的 60 档与 Dixon 行列式**） |
| 21 | **稀疏矩阵 + 符号稀疏 LU + 静态槽位预算 + Markowitz/最小度序**（`zym-linalg/src/sparse/`） | **FLINT 完全没有**（`flint/src/` 无任何稀疏矩阵类型）；FLINT 只有稠密 `fmpz_mat`/`nmod_mat` |
| 22 | **电路 MNA 传递函数求解器 + 精确多项式证书** | **7 个参考库均无**；证书（`Y(s)N(s) == D(s)j(s)`）比 FLINT 的试除证书更强 |
| 23 | **Brown 多元 GCD 与 FLINT 结构同构**（`γ(α)` 归一化 + 高度界提前终止 + 精确试除） | 与 FLINT `fmpz_mpoly_gcd_brown` 同构（**30-bit 素数而非 64-bit，且不输出余因子**） |
| 24 | **真多元 Yun 平方自由分解** | **优于 SymPy**：SymPy 的 `dmp_sqf_list` 把多元当一元递归套 Yun（其 docstring 自承），zym 与 FLINT 等价 |

### 12.2 修复建议的当前状态（2026-11-19 复核）

上一版提出的 16 项修复建议里，**13 项已完成**。下表保留原始条目并标注状态，未完成的仍需跟进。

| 优先级 | 事项 | 状态 / 依据 |
|---|---|---|
| **P0** | 统一 `count_ops` | ✅ **已完成**（R2）：`count_ops` 只读 `NodeMeta::n_ops`；`compute_meta` 已实现 SymPy 的"符号/除法吸收乘法"规则 |
| **P0** | `array_eligible` 改用精确的 `words_per_exp == 1` | ✅ **已完成**（R4） |
| **P0** | array 路径加入按字节数上限 | ✅ **已完成**（R5 部分）：`MAX_DENSE_BYTES = 64 MiB` + LEX/DEG 分档。**仍缺** FLINT 的 `MAX_ARRAY_SIZE = 300000` / `MAX_LEX_SIZE = 300` 与 LEX 切片 |
| **P0** | 给 GPU 的 LU 路径补上主元失效检测 | ✅ **已完成**（R14）：GPU 路径已实现**部分主元 + 协作换行 + 换行符号奇偶处理** |
| **P0** | ~~把 `zym-gpu` 的模块导出并接进 `lib.rs`~~ | ✅ **已完成** |
| **P0** | ~~在 `zym-poly` 定义 `MulBackend` trait，让 GPU 稀疏乘进入路由器~~ | ✅ **已完成**（R16）：`NmodMulBackend`（`mul/mod.rs:124`）+ `GpuContext` 实现 + `SPARSE_BACKEND_MIN_PAIRS = 4096` |
| **P1** | `Red3Acc` 归约改为预计算的 Barrett 折叠 | ✅ **已完成**（R6）：纯乘加折叠，零 `%` 零 `/`；`Nmod` 因此从 24 B 扩到 **56 B** |
| **P1** | `Nmod::mul` 把 `d = n << norm` 提到调用外 | ✅ **已完成**（R7）：`d`/`b1`/`b2`/`inv64` 成为字段 |
| **P1** | ~~把 `fft/ntt30.rs` 的 `convolve_kronecker_nmod` 接入 `mul/mod.rs` 路由器~~ | ✅ **已完成**（R8）；但实测发现 **Kronecker 在当前体积下比 array 慢 3–9×**，价值局限于 fill-ratio 10–16 的 band |
| **P1** | ~~给 `ntt30.rs` 增加一条 Fourier 表示的 NTT 变体~~ | ✅ **已完成**（R15）：NTT 整体迁到 Montgomery 域 |
| **P1** | ~~把 Shoup 乘接入固定标量路径~~ | ✅ **已完成**（R8）：NTT 旋转因子与 `MPoly` 标量乘都已走 Shoup |
| **P1** | 让 `fp30_arith.wgsl` 与 `coeff/fp30.rs` 有自动化的逐值等价性测试 | ✅ **已完成**：`tests/ntt_equivalence.rs` 的 `batched_ntt_is_bit_exact_with_cpu_reference`（覆盖 6 个 30-bit 素数与 8 素数批） |
| **P1** | **`Coeff8::from_big_int_id` / `from_big_rat_id` 收为 `pub(crate)` 或加 demote 检查** | 🔴 **仍开放**（R1）：**本清单唯一未修复项**，消除 hash-consing 分裂的隐患 |
| **P2** | ~~属性位合并策略~~ | ✅ **已完成**（R3）：属性不可变，重复注册不同属性直接 panic |
| **P2** | 补一个 debug-only `is_canonical` 断言（参照 SymEngine 的 `Add::is_canonical`） | ⬜ **仍未做**（§6.2） |
| **P2** | `promote_to_base` 的 memo 改为复用缓冲 | ⬜ **仍未做**（R12，低优先；不在零分配热路径上） |
| **P3** | ~~修正 `fp30.rs` 的注释~~ | ✅ **已完成**（R13）：已加 "Erratum / intentional deviation" 说明 |
| **P3** | ~~修 `structural_cmp` 的 fallback 分支一致性~~ | ✅ **已完成**（R9）：`cmp_bodies` 改为逐因子比较 |
| **P3** | ~~`ChunkedVec::reserve` 溢出时回滚计数器~~ | ✅ **已完成**（R11）：改用 `fetch_update` + `checked_add` |
| **P3** | **在真实 GPU 上重跑 `benches/p2_gpu_ntt_radix.rs`** | ⬜ **仍未做**：本机只有 llvmpipe 软件 Vulkan（NTT 慢 11×、稀疏乘慢 5.5×），数字不具参考性；`is_hardware()` 已能自动区分 |
| **P4** | 补齐 FLINT 乘法路由的其余分支：一元稠密（`nvars==1`）、多字指数（`bits > 64`）的 KS/FFT | ⬜ **仍未做** |
| **P4** | **FLINT 的 `MAX_ARRAY_SIZE = 300000` / `MAX_LEX_SIZE = 300` 硬上限与 LEX 切片** | ⬜ **仍未做**（R5 剩余部分） |
| **P4** | **Brown/Zippel 的变量置换**（FLINT `mpoly_gcd_info` 按次数/稀疏度排序） | ⬜ **仍未做**（`docs/hardening-audit-2026-11-19.md` §6.1）：主变量固定为最后一个生成元；不影响正确性，只影响稠密 GCD 性能 |
| **P4** | **Hensel 多因子提升与重组树**（当前只支持两因子 `hlift_quartic2`） | ⬜ **仍未做**（`docs/hardening-audit-2026-11-19.md` §6.5） |
| **P4** | **把 SIMD (`wide`) 扩展到 `gauss_jordan` 与 `matmul_mod_p`** | ⬜ 候选：当前二者的 `Nmod`/延迟归约变体已在 `%` 的 1.07–1.32× 内，尚未上关键路径（`docs/hardening-audit-2026-11-19.md` §6.4） |
| **P4** | **稀疏 MNA 的 GPU 移植** | ⬜ 候选：静态消元计划本身是扁平槽位、无分支的指令流，格式已 GPU-portable；当前逐点工作量太小，不值得每点一次 dispatch（`docs/hardening-audit-2026-11-19.md` §4.4） |


### 12.3 一句话总结

> **zym 的"骨架"是对的，而且比所有参考库都更干净**：它把 alkahest 的分片驻留做对了（内容寻址而非 `ExprId` 序）、把 Symbolica 的紧凑编码做对了（8 B POD 而非深拷贝字节树）、把 FLINT 的数值与多项式数学做对了（tag 布局、`nmod_t`、guard bit、`cmpmask`、4t 分块公式），并且补上了参考库都没有的两块：**可回收的 Region 生命周期**与**显式栈深度保护**。
>
> **zym 的"肉"厚了一层，但还有大缺口**：新增的 `zym-factor`（多元 GCD：Brown + Zippel + Yun）与 `zym-linalg`（FLINT 逐条移植的稠密线代 + **FLINT 完全没有的稀疏 MNA 求解器**）把 zym 从"表达式核 + 多项式核"推进到"**有真实代数能力的引擎**"。GPU 侧单 Encoder 批提交、常驻显存池、CPU 仿真降级、GPU 稀疏多元多项式乘法、`wide::u32x8` Montgomery SIMD LU 全部落地并跑通。
>
> **但三个承诺仍未兑现**：(a) **不可约因式分解完全缺失**（Wang / Zassenhaus / LCC / 重组树）；(b) **Hensel 提升只有一元两因子版**，且不在 GCD 路径上，design.md 承诺的 `r=2 / r<20 / r>=20` 调度不存在；(c) **稀疏 MNA 的 GPU 那一半没做**，编译好的静态计划只在 CPU 上重放。
>
> **zym 当前最该做的已经变了**：上一版说"先把已有的数学做对"（`count_ops` / `array_eligible` / `Red3Acc`）——**这三条本轮全部修复**（R2/R4/R6），连同另外 10 条风险共 13 条已关闭，测试从 43 涨到 114，性能 d=20 模乘快了 1.42×。现在最该做的是**补上 FLINT 已有而 zym 仍缺的那几块**：HNF/SNF、特征多项式、rank、矩阵求逆、Dixon 行列式、FLINT 的 60 档 determinant、以及**多元不可约因式分解**。
>
> **其次是把"已实现但未接线"的东西接上**（`crt_tree` / `crt_combine` / Zippel 的 `scaling_factors` 等一批死代码；`amd_order` 实现了却不用，solver 用的是 Markowitz）—— 清理这些比加功能更能降低维护风险。
>
> **最后是加功能**（GPU kernel、规则引擎、Gröbner）—— 工作量大但不会推翻已有正确性。

---

*本文所有 zym 侧结论基于 2026-11-18 12:57 (CST) 的工作区快照。参考库结论基于各自 commit（见 §0）。任何"未取证"均已显式标注，未做无证据推断。*
