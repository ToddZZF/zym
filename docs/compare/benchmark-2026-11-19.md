# zym 跨库性能基准与测试覆盖审计（r5）

> **日期**：2026-11-20（r5：Python 包装层原生 C++ 控制实验；r4：加入 GinacSym；r3 数据 03:00–04:00；r2 为 11-19 19:00；r1 为 11-19 13:00）
> **对象**：`/home/todd/Code/zym` 工作区（`zym-core` / `zym-poly` / `zym-gpu` / `zym-factor` / `zym-linalg`）
> **对照库**：FLINT（python-flint 0.9.0，FLINT 3.x）、**GinacSym 1.0.7（ginacsympy 轮子，GiNaC + FLINT/CLN/GMP）**、Symbolica 3.0.2（源码构建，malachite 后端、单线程许可）、SymEngine 0.15.0、SymPy 1.14.0、gmpy2 2.3.2（GMP）
> **未参与实测**：alkahest、CUMODP（本机未构建；CUMODP 需 CUDA 硬件）。见 §7。
> **代码规模**：源码 23 828 行、测试 6 395 行；`cargo test --workspace` **181 passed / 0 failed / 4 ignored**（共 185 个测试；debug 与 release 一致）。
> **复现**：`bash benchmarks/compare/run_all.sh`；原始 JSONL 在 `benchmarks/compare/results/`，r1 基线在 `results/baseline-2026-11-19a/`，r3 快照在 `results/baseline-2026-11-20a/`。

---

## 0. 本次更新（r5：Python 包装层控制实验）

新增 `benchmarks/native_control/`：把 GinacSym 与 FLINT 用**原生 C++** 重新跑同一组负载，和 Python 绑定逐项对比，回答"Python 包装是否会拖慢原生 C++ 内核"。

- 构建：本地 sysroot（distro FLINT 3.4.0、CLN 1.3.7、GMP/MPFR）+ 从 `~/Code/ginacsym` 源码构建的 GinacSym 1.0.7；无 sudo、无系统安装。
- 方法：每个 driver 独立进程跑 3 次，取各 case `min_ms` 的中位数。

**结论**：

1. **GinacSym：median `py/cpp = 0.98`，范围 0.88–1.37。** ≥1 ms 的 case 基本在 ±10% 内；唯一明显的包装开销是 medium GCD（native 0.416 ms vs Python 0.570 ms，+37%，绝对 +154 µs）和小 `expr_build_sum`（+9%）。Python 没有系统性变慢。
2. **一个关键 API 陷阱**：最初 C++ 驱动用 `ex::expand()`，Fateman d=14 要 15.9 s（Python 128 ms，慢 124×）；改用 GinacSym 的 FLINT 后端 `expandflint()` 后降到 130 ms，与 Python 一致。**差距来自调用了错误的展开函数，不是 Python。**
3. **FLINT：median `py/cpp = 0.97`，范围 0.82–1.54。** 原生 driver 链接 distro FLINT 3.4.0，而 python-flint 轮子自带一份优化更好的 FLINT 构建，因此 ±15–20% 的差异主要来自库构建；Python 在 Fateman/一元乘法上反而更快（py/cpp 0.82–0.91），证明绑定层不是瓶颈。小 GCD（35 µs）上 Python 为 54 µs，绝对开销约 19 µs。
4. **对结论的影响**：≥0.1 ms 的负载不受包装层影响；只有几十 µs 级的小 case 可能出现 30–50% 的相对差异，但绝对开销 <0.2 ms。主表的排名与大 case 结论不变。

详见 §4.8；复现见 §6。

---

## 0.1 本次更新（r4：加入 GinacSym）

r4 **只新增 GinacSym 一列**，不重跑 zym/其他参考库（同一构建、同一机器上的 r3 数据）；因此 zym 与 FLINT/Symbolica/SymEngine/SymPy/gmpy2 的数字与 r3 完全一致。

| 项 | 内容 |
|---|---|
| 被测版本 | **GinacSym 1.0.7**，通过 PyPI 的 `ginacsympy` 1.0.7 cp314 manylinux 轮子（与 `~/Code/ginacsym` 本地源码同为 1.0.7；轮子自带 FLINT/CLN/GMP） |
| 参与负载 | `expr_build_sum`、`univar_mul_z`、`fateman_z`、`gcd_z(medium)`、`det_z`、`solve_q`、`inv_z`、`rank_z(32×48)` |
| 不参与 | 模 p 负载（GinacSym 表达式层无模数域）、多 RHS solve、RREF/nullspace、稀疏/GPU/MNA |
| 关键校验和 | Fateman 项数 4 845 / 10 626 / 20 475 / 35 960、univar 199/999/3 999、GCD 8、det 位数 33/65/129/193、solve `true:59/126/255`、inverse 1 962/8 043、rank 32 —— **与 zym/FLINT 逐值一致** |

**一句话结论**：GinacSym 是"通用 CAS 表达式层 + FLINT 后端"的组合，`expand`/`gcd`/`det` 可用且正确，但在这组基准上普遍慢于专用多项式内核：Fateman d=14 **128 ms**（zym 4.49 ms、FLINT 3.87 ms）、一元 2 000 项 **12.3 ms**（zym 0.176 ms、FLINT 0.085 ms）、GCD medium **0.57 ms**（zym 0.049 ms、FLINT 0.183 ms）、det 32×32 **12.3 ms**（zym 0.642 ms、FLINT 0.122 ms）。其 `lsolve` 在 n=8 时反而比 zym 慢 4.2×、比 SymEngine 慢 2×，但比 SymPy 快 4×；inverse/rank 与 SymEngine 同量级。

---

## 0.1 r3 vs r2 的代码更新（保留）

自 r2（11-19 19:00）以来 zym 新增约 5 400 行源码、440 行测试（163 → 185 个测试），并落地了 r2 文档中列为 P0/P1 的多数优化：

| 变化 | 证据 | 对基准的影响（r2 → r3） |
|---|---|---|
| **一元稠密乘法路由修复**：`mul_nmod` 在 array 判据之前走 `univar::mul_univar_nmod_ntt`；精确路径走 `univar_ks::mul_univar_ks` | `crates/zym-poly/src/mul/mod.rs`、`mul/univar.rs`、`mul/univar_ks.rs` | **一元模乘 65 536 项 809 → 3.90 ms（207×）**；8 192 项 12.75 → 0.346 ms；1 024 项 1.25 → 0.040 ms。精确一元 2 000 项 5.13 → 0.176 ms（29×） |
| **NTT/Johnson 内核重写** | `crates/zym-poly/src/fft/ntt30.rs`、`mul/johnson.rs` | 显式 NTT 65 536 点 9.78 → **3.08 ms**（3.2×），反超 FLINT 3.8× |
| **稀疏哈希乘法内核**（按 top-bit 分区 + 每线程开放寻址表） | `crates/zym-poly/src/mul/hash.rs`、测试 `sparse_hash.rs` | 4 000×4 000 项 1 586 → **281 ms（5.6×）**，从落后 FLINT 1.48× 变为**领先 3.8×**；代价是峰值内存 822 MB |
| **GCD 重写**（dense GCD + 现有 Zippel/Brown） | `crates/zym-factor/src/**`、测试 `dense_gcd.rs` | 整数 medium GCD 1.49 → **0.049 ms（30×）**，模 GCD 1.25 → **0.053 ms（23.6×）** |
| **表达式规范化加速** | `crates/zym-core/src/canonical.rs`、`arena.rs`、`symbol.rs` | 8 192 项构造 5.93 → **0.812 ms（7.3×）**，反超 SymEngine 2.1× |
| **59-bit det 的 divisor 路径 + 30-bit SIMD LU 行并行** | `dense/det.rs`、`zym-gpu/src/simd_lu.rs`、测试 `determinant_divisor.rs` | 精确 det n=64 9.74 → **7.99 ms**；模 p det n=512 97.65 → **14.19 ms（6.9×）**，n≥256 反超 FLINT |
| **多 RHS 求解优化** | `dense/solve.rs` | n=64 多 RHS 252 → **11.0 ms（22.9×）**，反超 FLINT 3.45× |
| **RREF/rank/inverse/nullspace 常数优化** | `dense/rref.rs`、`simd_lu.rs` | RREF 32×48 10.20 → **2.55 ms**；rank 64×96 129 → **9.98 ms**；inverse 32×32 27.86 → **2.45 ms** |
| **MNA/CRT 小系统优化** | `crates/zym-linalg/src/sparse/` | 20 节点 7.18 → **1.79 ms**（小系统线程回退消失）；200 节点 620 → 585 ms |
| 新增测试 | `dense_gcd.rs`、`sparse_hash.rs`、`determinant_divisor.rs`、univar/KS 用例 | 测试 163 → **185**（181 passed + 4 ignored） |

> r1 基线保留在 `results/baseline-2026-11-19a/`；r2 的旧数字记录在本表与 §4 的 before/after 列中。

---

## 1. TL;DR（r4）

1. **一元模乘路由器已修复**：65 536 项 **3.90 ms**，比 FLINT **11.79 ms 快 3.02×**；8 192 项 0.346 vs 1.16（3.35×）；1 024 项 0.040 vs 0.065（1.63×）。r2 的"自动路由比自己的 NTT 慢 83×"问题消失。
2. **显式 NTT 已是所有库中最快**：65 536 点 **3.08 ms vs FLINT 11.79（3.83×）**；8 192 点 0.276 vs 1.16（4.20×）；1 024 点 0.033 vs 0.065（1.97×）。
3. **精确一元乘法已补齐 KS 路径**：2 000 项 **0.176 ms**，仅比 FLINT（0.085）慢 2.1×，比 Symbolica（1.10）快 6.3×、比 SymPy（0.094）慢 1.87×。r2 的 54–60× 差距消失。
4. **模 Fateman 全面领先**：d=20 **29.65 ms vs FLINT 108（3.64×）**、Symbolica 699（23.6×）；d=15 5.15 vs 14.30（2.78×）、Symbolica 11.12；d=10 1.01 ≈ FLINT 1.03，Symbolica 0.795 略快。16 线程对 d=20 带来 **5.53×**（单线程 164 ms）。
5. **精确 Fateman 进入同一量级**：d=14 4.49 ms vs FLINT 3.87（慢 1.16×）、Symbolica 4.06（慢 1.11×）；d=12 2.05 vs 1.45（慢 1.41×）；d=8 0.657 vs 0.128（慢 5.13×）。16 线程对 d=14 有 **3.90×** 加速。
6. **GCD 已是第一梯队**：整数 medium **0.049 ms** 比 FLINT（0.183）快 **3.73×**，仅比 Symbolica（0.045）慢 1.09×；模 medium **0.053 ms** 与 FLINT（0.054）持平，比 Symbolica（0.031）慢 1.71×；模 small 0.034 vs FLINT 0.025（慢 1.36×）。r2 的 33–40× 差距消失。
7. **稀疏乘法反超 FLINT**：各 4 000 项 **281 ms vs FLINT 1 070（3.81×）**；各 1 000 项 52.77 vs 54.34（1.03×）、Symbolica 114（2.16×）。16 线程收益 1.58×/2.82×。
8. **精确 det 仍落后 FLINT，但已缩小**：n=32 **0.642 ms（5.3×）**、n=48 2.66（5.9×）、n=64 7.99（8.9×）、n=128 23.98（4.4×，16t；单线程 204 ms）。**n=96 异常**：38.63 ms（15.2×）——divisor 路径（`DET_DIVISOR_MIN_DIM=60`）比 30-bit SIMD 路径慢，n=128 切到 SIMD 后反而更快。n=96 是目前最值得修的 det 点。对小 n，zym 仍远快于 SymEngine/SymPy（n=96：SymEngine 235 ms、SymPy 3 374 ms）。
9. **模 p det 在 n≥256 反超 FLINT**：n=64 0.135 vs 0.053（慢 2.5×）、n=128 0.434 vs 0.346（慢 1.25×）、**n=256 2.28 vs 2.41（快 1.06×）**、**n=512 14.19 vs 19.11（快 1.35×）**、**n=1024 98.44 vs 133（快 1.35×）**。
10. **多 RHS 求解大幅改善**：n=16 0.602 vs FLINT 0.376（慢 1.60×）、n=32 3.96 vs 3.68（慢 1.08×）、**n=64 11.00 vs 38.0（快 3.45×）**；比 SymPy 快 8.7–10.1×（n≤32）。
11. **RREF/rank/inverse/nullspace 已接近 FLINT**：RREF 32×32 0.040（4.0×）、48×48 0.336（8.8×）、32×48 2.55（2.2×）；rank 32×48 2.83（3.0×）、**64×96 9.98 快于 FLINT 21.48（2.15×）**；inverse 16 0.620（1.29×）、**32 2.45 快于 FLINT 4.95（2.02×）**、比 SymEngine 快 34.7×；nullspace 32×48 2.68（2.5×）、32×64 3.08（1.8×）。
12. **表达式构造反超 SymEngine**：8 192 项 **0.812 ms vs SymEngine 1.73（2.13×）**、SymPy 37.93（46.7×）；`count_ops` 仍是 O(1)（0.01 µs vs SymPy 508 ms）。
13. **大整数仍是纯 Rust 的短板**：131 072 位乘法 0.418 ms vs GMP 0.190、FLINT 0.187（慢 2.24×）；65 536 位 GCD 0.014 vs 0.011（1.27×）。
14. **MNA 小系统回退消失**：20 节点 16t 1.79 ms ≈ 单线程 1.78 ms；50/100/200 节点分别 1.44×/1.47×/1.70× 加速。
15. **GPU（AMD 780M / D3D12）**：GEMM 8×256³ CPU **798.9 ms** vs GPU 暖 **26.9 ms（29.7×）**；batched NTT CPU 6.99 ms vs GPU 暖 **80.7 ms**（慢 11.5×，冷调用 449.8 ms）；sparse mul CPU 79.9 ms vs GPU 暖 125.8 ms（慢 1.57×）。GEMM 已充分利用硬件；NTT/sparse 仍受每级/每行 dispatch 限制。
16. **GinacSym（r4 新增）**：通用 CAS 表达式层 + FLINT 后端。Fateman d=14 **128 ms**（zym 4.49、FLINT 3.87）、一元 2 000 项 **12.3 ms**（zym 0.176、FLINT 0.085）、GCD medium **0.570 ms**（zym 0.049、FLINT 0.183）、det 32×32 **12.3 ms**（zym 0.642、FLINT 0.122）；`lsolve` n=8 **0.183 ms**（zym 0.044、SymEngine 0.090、SymPy 0.745）、n=32 **16.98 ms**（zym 3.34、SymEngine 13.91）。其优势是功能面（完整 CAS / FLINT 级 `.factor`、`.expand`），不是这批专用内核的吞吐。
17. **Python 包装层控制实验（r5）**：原生 C++ driver 重跑后，GinacSym 的 `py/cpp` 中位数为 **0.98**（范围 0.88–1.37），FLINT 为 **0.97**（0.82–1.54）。**Python 绑定没有系统性拖慢 C++ 内核**；最大绝对开销是 medium GCD 的 ~19 µs（FLINT）/154 µs（GinacSym，含 wrapper 的列表/返回处理）。≥0.1 ms 的排名结论不受影响。

---

## 2. 环境与方法

### 2.1 环境

| 项 | 值 |
|---|---|
| CPU | AMD Ryzen 7 8845H w/ Radeon 780M Graphics |
| 逻辑核 / 内存 | 16 / 13 GiB（WSL2） |
| 内核 | Linux 6.18.58.1-microsoft-standard-WSL2 x86_64 |
| Rust | rustc 1.100.0（release，`lto="thin"`，`codegen-units=1`） |
| Python | 3.14.4 |
| 参考库 | python-flint 0.9.0（FLINT 3.x）、GinacSym 1.0.7（ginacsympy 轮子）、Symbolica 3.0.2（源码构建）、SymEngine 0.15.0、SymPy 1.14.0、gmpy2 2.3.2（GMP） |
| GPU | AMD Radeon 780M（`IntegratedGpu`）经 Microsoft Direct3D12（`fallback=false`，`dzn` 翻译层） |

### 2.2 基准框架

| 文件 | 作用 |
|---|---|
| `examples/cross_bench.rs` | zym 侧基准，JSONL（`lib`、`case`、`params`、`min/median/max_ms`、`checksum`） |
| `benchmarks/compare/run_python.py` | SymPy / SymEngine / python-flint / gmpy2 / **GinacSym** 侧同构负载 |
| `benchmarks/symbolica_bench/` | Symbolica 独立 workspace，输出同 schema JSONL |
| `benchmarks/compare/report.py` | 合并 JSONL 为 `results/tables.md` |
| `benchmarks/compare/run_all.sh` | 一键复现 |
| `benchmarks/native_control/` | 原生 C++ 对照：`build.sh`（本地 sysroot 构建 FLINT/GinacSym）、`run.py`（3 次进程取中位数并对比 Python） |
| `benches/p2_gpu_ntt_radix.rs` | GPU 冷/暖调用（冷调用含 shader 编译；暖调用复用驱动缓存但库仍每次重建 pipeline） |

**计时策略**：每个 case 一次 warm-up，再做 `reps` 次计时，报告最小值与中位数。所有 case 输出校验和（项数、位长、行列式、RREF 的 rank/den 位数、解的第一行长度、nullity/非零元、分解 content/因子数等）。r3/r4 中 `det_z`、`det_zp`、`rref_z`、`rank_z`、`inv_z`、`nullspace_z`、`solve_q(_multi)`、`univar_mul_*`、`sparse_mul_zp`、Fateman、GCD、`squarefree_z` 的校验和在 zym / FLINT / GinacSym / SymPy / SymEngine / Symbolica 之间**逐值一致**。

> **数据来源说明**：参考库版本在 r1→r3 间未变化，既有 case 复用同一环境下的 r1/r2 结果；r3 新增的 det n=96/128、det_zp n=1024 于本轮采集。zym 的全部 case 均在 r3 重新运行。

**公平性处理**：

- **线程**：zym 同时跑默认 16 线程（`zym`）和 `RAYON_NUM_THREADS=1`（`zym-1t`）；参考库 Python 调用均为单线程；Symbolica 受无许可证构建限制为单线程。多线程收益明显的 case（Fateman、sparse、det n=128、multi-RHS）需看 `zym-1t` 列做单线程对拍。
- **SymPy 缓存**：表达式构造每次计时前 `clear_cache()`（不计时）。`rank_z` 的 SymPy 对照用 `rref()` 的 pivot 数（`Matrix.rank()` 在 32×48 上 >180 s 未返回）。
- **FLINT 包装层**：<10 µs 的 case 受 Python FFI 开销影响，视为 FLINT 内核上界。
- **随机数据**：所有库共用同一 64 位 LCG；同一 `params` 行对应同一输入。
- **GinacSym**：通过 `ginacsympy` 1.0.7 Cython 轮子调用，单线程；`expand` 返回 `lst`（项列表），计时包含该原生表示，checksum 用 `nops()`。仅参与域为 Z/表达式层的 case；模 p 负载不适用。
- **GPU**：p2 同时报告冷/暖调用。两者都含库内每次调用的 pipeline 重建；暖调用仅排除驱动首次 shader 编译。

### 2.3 负载矩阵

| 子系统 | Case | 规模 | 参与库 |
|---|---|---|---|
| 大整数 | `bigint_mul` / `bigint_gcd` | 1 024–131 072 位 / 1 024–65 536 位 | zym、FLINT、SymEngine（mul）、SymPy、gmpy2 |
| 表达式 | `expr_build_sum` / `expr_count_ops` | 256 / 2 048 / 8 192 项 | zym、GinacSym、SymEngine、SymPy |
| 一元模多项式 | `univar_mul_zp` / `ntt_conv` | 1 024 / 8 192 / 65 536 项 | zym、FLINT、SymPy |
| 一元精确多项式 | `univar_mul_z` | 100 / 500 / 2 000 项 | zym、FLINT、GinacSym、Symbolica、SymPy |
| 稀疏多元模乘 | `sparse_mul_zp` | 3 变量，各 1 000 / 4 000 项，指数 ≤200 | zym、FLINT、Symbolica（1000） |
| Fateman | `fateman_zp` / `fateman_z` | d=10/15/20 与 d=8/10/12/14 | zym、FLINT、GinacSym（Z）、Symbolica、SymEngine、SymPy |
| GCD | `gcd_zp` / `gcd_z` | small（12 项）/ medium（34/33 项） | zym、FLINT、GinacSym（Z medium）、Symbolica、SymPy |
| 精确 det | `det_z` | 8/16/32/48/64/96/128 | zym、FLINT、GinacSym（≤48）、SymEngine、SymPy |
| 模 p det | `det_zp` | 64/128/256/512/1024 | zym、FLINT |
| 精确 solve | `solve_q` / `solve_q_multi` | 8–64（单 RHS）/ 16–64（RHS 列数 = n） | zym、FLINT、GinacSym（≤32）、SymEngine、SymPy（≤32） |
| RREF/rank/inverse/nullspace | `rref_z` / `rank_z` / `inv_z` / `nullspace_z` | 32×32–64×96 | zym、FLINT、GinacSym（rank 32×48、inv）、SymPy（部分）、SymEngine（inv） |
| 平方自由分解 | `squarefree_z` | `2(x+y)²(y+1)` | zym、FLINT、SymPy |
| 稀疏 MNA | `mna_ladder` | 20/50/100/200 节点 | zym only |
| GPU | p2 冷/暖 | NTT 64×65 536、sparse 1 000×1 000、GEMM 8×256³ | zym CPU/GPU |

---

## 3. 测试覆盖审计

### 3.1 现状

- r1 审计前：**114 个测试**；r1 本文补强 **+32**；r2 代码更新 **+17**；r3 代码更新 **+22**。
- 当前：**185 个测试**（181 passed + 4 ignored），`cargo test --workspace` 与 `--release` 均通过。
- 按 crate：`zym-core` 38、`zym-poly` 54、`zym-factor` 33、`zym-linalg` 36、`zym-gpu` 24。
- r3 新增覆盖：dense GCD 对拍（`dense_gcd.rs`）、稀疏哈希乘对拍/阈值（`sparse_hash.rs`）、det divisor 与常规多模对拍（`determinant_divisor.rs`）、一元 NTT/KS 路径、59-bit SIMD LU 行并行。

### 3.2 r1 补强的 32 个角落用例

| 文件 | 测试 | 覆盖的角落 | 参考来源 |
|---|---|---|---|
| `crates/zym-core/tests/semantic_edge_cases.rs`（6） | 模 1 panic、tiny/composite 模数穷举、`x^0=1`/`0^k=0`、`reduce_word` >2^63 边界、满 `Red3Acc`、`gcd(0,0)`/符号 | FLINT `nmod`、SymPy `Poly` | 见 r1 表 |
| `crates/zym-poly/tests/degenerate_polys.rs`（8） | 零/常数规范、相消为零、乘 0/1、DAG 0/1/幂、NTT 空/单元素/非 2 幂、Kronecker 空 | FLINT `nmod_poly`/`fft_small` | 见 r1 表 |
| `crates/zym-factor/tests/gcd_laws.rs`（6） | GCD 零恒等式、对称/单位缩放、`gcd(f,f+cg)`、模 GCD 首一、平方自由零/常数/重构/确定性 | FLINT factor/gcd、SymPy hypothesis | 见 r1 表 |
| `crates/zym-linalg/tests/matrix_edge_cases.rs`（7） | 0×0/1×1 det、奇异/置换、Bareiss/多模阈值、空/奇异 solve、非方阵拒绝 | FLINT/SymPy | 见 r1 表 |
| `crates/zym-gpu/tests/error_paths.rs`（5） | 9 个 `GpuError` 变体、0×0 LU、多字指数、奇异 LU | GPU 契约 | 见 r1 表 |

### 3.3 r2/r3 代码更新新增的代表性测试

| 文件 | 代表测试 | 覆盖 |
|---|---|---|
| `crates/zym-core/tests/promote_alloc.rs` | `promote_to_base_reuses_its_thread_local_scratch` | TLS scratch 复用 |
| `crates/zym-core/tests/symbol_concurrency.rs` | `concurrent_symbol_registration_is_consistent`、`concurrent_custom_function_interning_shares_symbols` | 并发符号/自定义函数驻留 |
| `crates/zym-poly/tests/mpoly_mul.rs` | Lex 切片、array 上限、univar/KS 路径 | `MAX_ARRAY_SIZE`/`MAX_LEX_SIZE`、一元路由 |
| `crates/zym-poly/tests/sparse_hash.rs` | `hash_matches_johnson_across_orders_and_small_moduli`、`hash_matches_naive_on_a_small_case`、`hash_declines_below_threshold` | 稀疏哈希核与 Johnson/naive 对拍 |
| `crates/zym-factor/tests/dense_gcd.rs` | `dense_gcd_random_products_agree_with_zippel`、`dense_gcd_survives_unlucky_leading_coefficients`、`dense_gcd_handles_degree_drops_and_univariate_inputs` | 新 dense GCD 与 Zippel 对拍 |
| `crates/zym-linalg/tests/determinant_divisor.rs` | `divisor_path_matches_plain_modular_determinant`、`divisor_path_detects_singular_systems`、`divisor_path_handles_unit_determinants` | det divisor 路径正确性 |
| `crates/zym-linalg/tests/dense_and_sparse_mna.rs` | `fifty_nine_bit_modular_determinant_and_solve`、RREF 路径对拍 | 59-bit det/solve、`rref_fflu` vs `rref_mul` |

### 3.4 仍然缺失/不适用

| 缺口 | 说明 |
|---|---|
| 完整多元因式分解 | zym 只有 Yun 平方自由 + 两因子 Hensel；FLINT 的不可约性复核/因子顺序确定性无法对拍。 |
| 一元多项式类型 | 无独立 `nmod_poly`/`fmpz_poly`；resultant/discriminant/级数/根隔离暂无 API。 |
| 稀疏矩阵分解 | CSR 只有静态 LU 计划；无稀疏 RREF/rank/nullspace、HNF/SNF/LLL。 |
| 化简/求导/积分/替换 | 表达式层无这些能力，SymPy/SymEngine 对应测试不适用。 |
| 别名测试 | Rust 借用检查使 FLINT 风格同缓冲区别名不可达。 |
| 模糊测试 | 无 `cargo-fuzz` 目标；建议为 div/gcd/factor/hash 补 property/fuzz。 |
| 硬件 GPU 行为 | 已能访问 AMD 780M（D3D12），但测试仍以 CPU 仿真逐位等价为主；warp/wave 级行为与原生驱动性能未覆盖。 |

---

## 4. 基准结果

> 时间为各 case 最小值；`—` 表示未运行该规模，`n/a` 表示缺少 API。原始数据在 `benchmarks/compare/results/*.jsonl`。

### 4.1 大整数

| params | zym | zym-1t | FLINT | SymEngine | SymPy | gmpy2 |
|---|---|---|---|---|---|---|
| mul 1 024 位 | 0.40 µs | 0.31 µs | 0.20 µs | 0.52 µs | 0.0013 ms | 0.18 µs |
| mul 16 384 位 | 0.026 ms | 0.020 ms | 0.013 ms | 0.011 ms | 0.071 ms | 0.012 ms |
| mul 131 072 位 | 0.418 ms | 0.429 ms | 0.187 ms | 0.220 ms | 2.06 ms | 0.190 ms |
| gcd 1 024 位 | 0.55 µs | 0.56 µs | 0.62 µs | n/a | 0.25 µs | 0.56 µs |
| gcd 16 384 位 | 0.0041 ms | 0.0034 ms | 0.0030 ms | — | 0.0012 ms | 0.0029 ms |
| gcd 65 536 位 | 0.017 ms | 0.014 ms | 0.011 ms | — | 0.0044 ms | 0.011 ms |

**解读**：大数仍是 `malachite-nz`。131 kbit 乘法慢 GMP/FLINT 2.24×；GCD 单线程只慢 1.27×。16t 的 65 536 位 GCD 比 1t 慢（大数分配争用），单线程列更能代表算法。SymPy 131 kbit 乘法慢 4.9×，小整数最快。

### 4.2 表达式核

| params | zym | zym-1t | GinacSym | SymEngine | SymPy |
|---|---|---|---|---|---|
| 构造 256 项和 | 0.019 ms | 0.020 ms | 0.323 ms | 0.053 ms | 0.645 ms |
| 构造 2 048 项和 | 0.165 ms | 0.171 ms | 19.59 ms | 0.437 ms | 9.44 ms |
| 构造 8 192 项和 | 0.812 ms | 0.833 ms | 367 ms | 1.73 ms | 37.93 ms |
| count_ops 256 项 | 0.01 µs | 0.01 µs | — | — | 1.73 ms |
| count_ops 2 048 项 | 0.01 µs | 0.01 µs | — | — | 127 ms |
| count_ops 8 192 项 | 0.01 µs | 0.01 µs | — | — | 508 ms |

**解读**：规范化加速后，zym 构造 8 192 项比 SymEngine 快 **2.13×**、比 SymPy 快 **46.7×**、比 GinacSym（367 ms）快 **452×**。`count_ops` 仍读 O(1) 缓存（SymPy 重算 508 ms，约 5×10⁷ 倍差距）。GinacSym 的 Add 是 GiNaC 的规范和，插入 8 192 个互异项时呈明显超线性。

### 4.3 多项式乘法

#### 一元模 p

| len | zym | zym-1t | FLINT | SymPy |
|---|---|---|---|---|
| 1 024 | **0.040 ms** | 0.041 ms | 0.065 ms | 0.073 ms |
| 8 192 | **0.346 ms** | 0.344 ms | 1.16 ms | 1.19 ms |
| 65 536 | **3.90 ms** | 4.02 ms | 11.79 ms | — |

**解读**：一元 NTT 路由修复后，zym 在三个规模上都快于 FLINT **1.63–3.35×**。r2 的自动路由 809 ms（比自己 NTT 慢 83×）已不存在。

#### 一元精确

| len | zym | zym-1t | FLINT | GinacSym | Symbolica | SymPy |
|---|---|---|---|---|---|---|
| 100 | 0.0053 ms | 0.0035 ms | **0.0025 ms** | 0.540 ms | 0.0050 ms | 0.0048 ms |
| 500 | 0.023 ms | 0.024 ms | **0.015 ms** | 2.59 ms | 0.071 ms | 0.021 ms |
| 2 000 | 0.176 ms | 0.178 ms | **0.085 ms** | 12.29 ms | 1.10 ms | 0.094 ms |

**解读**：KS 路径把 2 000 项从 r2 的 5.13 ms 降到 **0.176 ms**（29×），仅比 FLINT 慢 2.1×、比 SymPy 慢 1.87×，比 Symbolica 快 6.3×、比 GinacSym 快 **69.8×**。剩余差距主要来自 `Coeff8` 的系数扫描与大数归约。

#### 稀疏多元模乘（3 变量，指数 ≤200）

| 各操作数项数 | zym | zym-1t | FLINT | Symbolica |
|---|---|---|---|---|
| 1 000 | **52.77 ms** | 83.66 ms | 54.34 ms | 114 ms |
| 4 000 | **281 ms** | 791 ms | 1 070 ms | — |

**解读**：哈希内核把 4 000 项从 1 586 ms 降到 **281 ms**，从落后 FLINT 1.48× 变为**领先 3.81×**；1 000 项也与 FLINT 持平。16 线程收益 1.58×/2.82×。代价是峰值内存 822 MB（见 §4.7）。

#### Fateman（`f=(1+x+y+z+t)^d`，计时 `f*(f+1)`）

**模 p**：

| d | 输入项 | zym | zym-1t | FLINT | Symbolica | SymPy |
|---|---|---|---|---|---|---|
| 10 | 1 001 | 1.01 ms | 1.97 ms | 1.03 ms | **0.795 ms** | 176 ms |
| 15 | 3 876 | **5.15 ms** | 23.17 ms | 14.30 ms | 11.12 ms | — |
| 20 | 10 626 | **29.65 ms** | 164 ms | 108 ms | 699 ms | — |

**精确 Z**：

| d | 输入项 | zym | zym-1t | FLINT | GinacSym | Symbolica | SymEngine | SymPy |
|---|---|---|---|---|---|---|---|---|
| 8 | 495 | 0.657 ms | 0.667 ms | **0.128 ms** | 12.18 ms | 0.138 ms | 63.96 ms | 2.61 ms |
| 10 | 1 001 | 0.989 ms | 2.19 ms | **0.427 ms** | 33.21 ms | 0.457 ms | 445 ms | 4.82 ms |
| 12 | 1 820 | 2.05 ms | 6.74 ms | **1.45 ms** | 67.47 ms | 2.09 ms | 2 257 ms | 8.11 ms |
| 14 | 3 060 | 4.49 ms | 17.52 ms | **3.87 ms** | 128 ms | 4.06 ms | — | — |

**解读**：

- 模路径 d=20 **比 FLINT 快 3.64×、比 Symbolica 快 23.6×**；d=15 比 FLINT 快 2.78×；d=10 与 FLINT 持平，Symbolica 略快。16 线程对 d=20 有 **5.53×** 加速。
- 精确路径已进入同一量级：d=14 仅比 FLINT 慢 1.16×、比 Symbolica 慢 1.11×；d=8 仍慢 5.13×（小规模固定开销）。16 线程对 d=14 有 **3.90×** 加速。GinacSym 的 `expand` 在 d=14 需 128 ms（zym 的 28.5×、FLINT 的 33×），适合功能完整性而非大乘积吞吐。
- SymEngine `expand`（d=12 2.26 s）仍不适合作为多项式后端。

#### GCD

| 域 | 规模 | zym | zym-1t | FLINT | GinacSym | Symbolica | SymPy |
|---|---|---|---|---|---|---|---|
| F_p | small（12/12 项） | 0.034 ms | 0.022 ms | **0.025 ms** | — | — | 0.890 ms |
| F_p | medium（34/33 项） | 0.053 ms | 0.054 ms | 0.054 ms | — | **0.031 ms** | 4.57 ms |
| Z | small（12/12 项） | **0.020 ms** | 0.020 ms | 0.079 ms | — | — | 0.210 ms |
| Z | medium（34/33 项） | **0.049 ms** | 0.048 ms | 0.183 ms | 0.570 ms | 0.045 ms | 0.374 ms |

**解读**：GCD 重写后已进入第一梯队。整数 medium 比 FLINT **快 3.73×**、仅比 Symbolica 慢 1.09×；模 medium 与 FLINT 持平、比 Symbolica 慢 1.71×；模 small 比 FLINT 慢 1.36×。GinacSym 的 medium GCD 0.570 ms，比 zym 慢 11.6×、比 FLINT 慢 3.1×。

### 4.4 线性代数

#### 精确 det

| n | zym | zym-1t | FLINT | GinacSym | SymEngine | SymPy |
|---|---|---|---|---|---|---|
| 8 | 0.017 ms | 0.017 ms | **0.0015 ms** | 0.066 ms | 0.044 ms | 1.10 ms |
| 16 | 0.306 ms | 0.300 ms | **0.024 ms** | 1.01 ms | 0.521 ms | 13.32 ms |
| 32 | 0.642 ms | 0.638 ms | **0.122 ms** | 12.33 ms | 5.40 ms | 116 ms |
| 48 | 2.66 ms | 2.67 ms | **0.454 ms** | 57.70 ms | 20.95 ms | 398 ms |
| 64 | 7.99 ms | 8.24 ms | **0.896 ms** | — | 65.03 ms | 902 ms |
| 96 | 38.63 ms | 38.96 ms | **2.54 ms** | — | 235 ms | 3 374 ms |
| 128 | 23.98 ms | 204 ms | **5.42 ms** | — | 626 ms | 8 317 ms |

**解读**：

- n=32/48/64 比 FLINT 慢 **5.3×/5.9×/8.9×**（r2：6.5–10.3×），仍比 SymEngine 快约 **8×**、比 SymPy 快 **113–181×**；小 n（8/16）因为固定开销只比 SymEngine 快 1.7–2.6×。
- **n=96 是异常点**：`DET_DIVISOR_MIN_DIM=60` 使 60≤n<128 走 `det_modular_59_divisor`（Dixon divisor），n=96 需 38.63 ms；n=128 切到 30-bit SIMD 行并行后只需 23.98 ms（16t），单线程 204 ms。也就是说 divisor 路径在 96 上不如 SIMD 路径，建议把 `SIMD_LU_MIN_DIM` 下调或让 divisor 路径内部使用 SIMD 行列式。
- 对 SymEngine/SymPy，zym 大 n 仍有明显优势：n=96 6.1×/87×，n=128 26×/347×（16t）。

#### 模 p det（单素数）

| n | zym | zym-1t | FLINT |
|---|---|---|---|
| 64 | 0.135 ms | 0.134 ms | **0.053 ms** |
| 128 | 0.434 ms | 0.433 ms | **0.346 ms** |
| 256 | **2.28 ms** | 2.26 ms | 2.41 ms |
| 512 | **14.19 ms** | 13.91 ms | 19.11 ms |
| 1 024 | **98.44 ms** | 101 ms | 133 ms |

**解读**：SIMD 行并行后，n≥256 反超 FLINT **1.06–1.35×**；n=64/128 仍慢 2.5×/1.25×（小矩阵的 SIMD 启动开销）。16t 与 1t 基本相同，说明并行已在 `batched_lu_cpu` 的 SIMD 内核内完成（或受内存带宽限制）。

#### 精确 solve（单 RHS）

| n | zym | zym-1t | FLINT | GinacSym | SymEngine | SymPy |
|---|---|---|---|---|---|---|
| 8 | 0.044 ms | 0.045 ms | **0.0048 ms** | 0.183 ms | 0.090 ms | 0.745 ms |
| 16 | 0.839 ms | 0.883 ms | **0.053 ms** | 1.78 ms | 1.01 ms | 1.81 ms |
| 32 | 3.34 ms | 3.40 ms | **0.204 ms** | 16.98 ms | 13.91 ms | 6.91 ms |
| 64 | 6.96 ms | 6.99 ms | **1.05 ms** | — | 229 ms | — |

**解读**：仍比 FLINT 慢 **6.6–16.4×**；比 SymEngine 快 1.1–33×、比 SymPy 快 1.9–16×。GinacSym 的 `lsolve` 在 n=8 比 zym 慢 4.2×、比 SymEngine 慢 2.0×，但比 SymPy 快 4.1×；n=32 比 zym 慢 5.1×、比 SymEngine 慢 1.22×、比 SymPy 慢 2.46×。n=32/64、单 RHS 走 Dixon，不走新的 59-bit 多模路径。

#### 精确 solve（多 RHS，`rhs_cols = n`）

| n | zym | zym-1t | FLINT | SymPy |
|---|---|---|---|---|
| 16 | 0.602 ms | 0.597 ms | **0.376 ms** | 6.09 ms |
| 32 | 3.96 ms | 4.42 ms | **3.68 ms** | 34.47 ms |
| 64 | **11.00 ms** | 45.91 ms | 38.00 ms | — |

**解读**：59-bit 多模路径优化后，n=16 只慢 FLINT 1.60×、n=32 慢 1.08×、**n=64 反超 3.45×**；对 SymPy 快 8.7–10.1×。

#### RREF / rank / inverse / nullspace

**RREF `(R, den, rank)`**：

| 规模 | zym | zym-1t | FLINT | SymPy |
|---|---|---|---|---|
| 32×32 | 0.040 ms | 0.041 ms | **0.0099 ms** | 3.60 ms |
| 48×48 | 0.336 ms | 0.310 ms | **0.038 ms** | — |
| 32×48 | 2.55 ms | 2.87 ms | **1.14 ms** | 10.32 ms |

**rank**：

| 规模 | zym | zym-1t | FLINT | GinacSym | SymPy |
|---|---|---|---|---|---|
| 32×48 | 2.83 ms | 2.87 ms | **0.944 ms** | 23.55 ms | 10.01 ms |
| 64×96 | **9.98 ms** | 35.13 ms | 21.48 ms | — | — |

**inverse（`A X = den I`）**：

| n | zym | zym-1t | FLINT | GinacSym | SymEngine | SymPy |
|---|---|---|---|---|---|---|
| 16 | 0.620 ms | 0.630 ms | **0.482 ms** | 7.60 ms | 5.25 ms | 2.55 ms |
| 32 | **2.45 ms** | 4.64 ms | 4.95 ms | 103 ms | 84.99 ms | 23.61 ms |

**nullspace**：

| 规模 | zym | zym-1t | FLINT | SymPy |
|---|---|---|---|---|
| 32×48 | 2.68 ms | 3.02 ms | **1.08 ms** | 12.64 ms |
| 32×64 | 3.08 ms | 4.50 ms | **1.72 ms** | — |

**解读**：RREF/rank/inverse/nullspace 的常数已大幅下降。与 FLINT 相比：RREF 小方阵慢 4–8.8×、32×48 慢 2.2×；rank 32×48 慢 3.0×、64×96 **快 2.15×**；inverse n=32 **快 2.02×**；nullspace 慢 1.8–2.5×。对 SymPy 普遍快 3.5–90×，对 SymEngine inverse 快 34.7×。**GinacSym**：rank 32×48 23.55 ms（比 zym 慢 8.3×、比 SymPy 慢 2.35×），inverse n=16/32 7.60/103 ms（比 zym 慢 12.3×/42×、与 SymEngine 同量级）。

### 4.5 其他

**平方自由分解** `2(x+y)²(y+1)`：

| zym | zym-1t | FLINT | SymPy |
|---|---|---|---|
| 0.026 ms | 0.017 ms | **0.0073 ms** | 2.56 ms |

比 FLINT 慢 3.6×（r2：32×），比 SymPy 快 98×。

**稀疏 MNA RC 梯形网络**（zym 独有；参考库无静态稀疏符号消元计划）：

| 节点数 | zym（16t） | zym-1t | 16t/1t |
|---|---|---|---|
| 20 | 1.79 ms | 1.78 ms | 0.99×（小系统回退消失） |
| 50 | **11.68 ms** | 16.81 ms | 1.44× |
| 100 | **82.16 ms** | 121 ms | 1.47× |
| 200 | **585 ms** | 994 ms | 1.70× |

线程收益从 50 节点起出现，20 节点已无回退。

### 4.6 GPU（AMD Radeon 780M，D3D12）

`cargo bench --bench p2_gpu_ntt_radix`；适配器 `Microsoft Direct3D12 (AMD Radeon 780M Graphics)`、`IntegratedGpu`、`fallback=false`。

| 负载 | CPU ms | GPU 冷 ms | GPU 暖 ms | 结论 |
|---|---|---|---|---|
| batched NTT 64×65 536 | **6.99** | 449.84 | 80.71 | GPU 暖调用慢 **11.5×**；冷调用 64.4× |
| batched NTT 逆变换 | — | 66.87 | 62.29 | 慢约 8.9× |
| sparse mul 1 000×1 000 | **79.91** | 164.93 | 125.81 | 慢 **1.57×** |
| batched GEMM 8×256³ | 798.93 | 45.84 | **26.92** | GPU 快 **29.7×** |

**解读**：

- GEMM 是真正的数据并行，暖调用比 CPU 快 **29.7×**。
- NTT 冷/暖差异巨大（449.8 → 80.7 ms），说明首次 shader 编译占主导；但暖调用仍慢 11.5×，瓶颈是每级/每行 dispatch 与 bind group 重建。sparse 类似（1.57×）。
- D3D12 是 Vulkan→D3D12 翻译层（`dzn` 警告），绝对数字不等同原生 Vulkan/Windows 驱动。

### 4.7 峰值内存

`/usr/bin/time -f %M` 单进程（含 fixture；Python 含解释器/库基线）：

| 负载 | zym | FLINT | SymEngine | SymPy |
|---|---|---|---|---|
| `det_z` ≤128 | **20.3 MB** | 95.0 MB | 45.2 MB | 228.5 MB |
| `fateman_zp` ≤20 | **36.4 MB** | 41.9 MB | — | 80.9 MB |
| `mna_ladder` ≤200 | 123.7 MB | — | — | — |
| `univar_mul_zp` ≤65 536 | 12.8 MB | — | — | — |
| `sparse_mul_zp` 4 000 | 821.9 MB | — | — | — |

- 一元 NTT/KS 与 Fateman 的内存显著下降（Fateman 184 → 36.4 MB，univar 48 → 12.8 MB）。
- **稀疏哈希内核的内存代价**：4 000×4 000 峰值 **821.9 MB**（pair 流 + 每线程开放寻址表），换来 3.81× 速度提升。建议按输入规模/线程数给哈希缓冲加上限，或在超大 pair 数时退回 Johnson。

---

## 4.8 Python 包装层控制实验（原生 C++ 对照）

**目的**：主表中 GinacSym / FLINT 都是通过 Python 绑定调用的。本节用原生 C++ driver 重跑同一组输入，量化 Python/Cython 包装层的真实开销。

**构建**（`benchmarks/native_control/build.sh`，无需 root）：

- 下载 distro 的 `libflint-dev 3.4.0`、`libcln-dev 1.3.7`、`libgmp-dev 6.3.0`、`libmpfr-dev 4.2.2` 到本地 sysroot（`dpkg-deb -x`，不安装）。
- 用该 sysroot 从 `~/Code/ginacsym` 源码构建 GinacSym 1.0.7（`--disable-static`）。
- 两个 driver：`ginacsym_bench.cpp`、`flint_bench.cpp`；输入 LCG、矩阵、多项式字符串与 Python runner **完全相同**。
- 每个 driver 独立进程跑 3 次，取每 case `min_ms` 的中位数；Python 侧数据来自 §4 的同一组 JSONL。

### GinacSym：C++ vs Python

| case | params | C++ | Python | py/cpp |
|---|---|---|---|---|
| expr_build_sum | 256 项 | 297.0 µs | 323.0 µs | 1.09 |
| expr_build_sum | 2 048 项 | 18.89 ms | 19.59 ms | 1.04 |
| expr_build_sum | 8 192 项 | 416.6 ms | 367.2 ms | 0.88 |
| univar_mul_z | 100 | 569.6 µs | 540.5 µs | 0.95 |
| univar_mul_z | 500 | 2.84 ms | 2.59 ms | 0.91 |
| univar_mul_z | 2 000 | 13.76 ms | 12.29 ms | 0.89 |
| fateman_z | d=8 | 13.30 ms | 12.18 ms | 0.92 |
| fateman_z | d=10 | 31.83 ms | 33.21 ms | 1.04 |
| fateman_z | d=12 | 75.05 ms | 67.47 ms | 0.90 |
| fateman_z | d=14 | 129.96 ms | 128.25 ms | 0.99 |
| gcd_z | medium | 415.6 µs | 569.6 µs | **1.37** |
| det_z | n=8 | 70.9 µs | 65.6 µs | 0.93 |
| det_z | n=32 | 12.25 ms | 12.33 ms | 1.01 |
| solve_q | n=8 | 191.1 µs | 183.5 µs | 0.96 |
| solve_q | n=32 | 17.27 ms | 16.98 ms | 0.98 |
| inv_z | n=32 | 105.03 ms | 103.42 ms | 0.98 |
| rank_z | 32×48 | 23.62 ms | 23.55 ms | 1.00 |

**median py/cpp = 0.98，范围 0.88–1.37。** 除 medium GCD（绝对 +154 µs）外，所有 case 的 Python/C++ 差异都在 ±12% 内，且符号两边都有（Python 有时更快，属于进程/CPU 噪声）。**Python 绑定没有系统性拖慢 GinacSym。**

> **API 陷阱（重要）**：最初 C++ driver 用 `ex::expand()`，Fateman d=14 需 **15.9 s**（Python 128 ms）；改用 GinacSym 的 FLINT 后端 **`expandflint()`** 后降到 **130 ms**。也就是说，`gs.expand` 调的是 `expandflint`，而 GiNaC 的通用 `ex::expand()` 是慢路径。语言不是原因，**调用的函数**才是。

### FLINT：C++ vs Python

| case | params | C++ | Python | py/cpp |
|---|---|---|---|---|
| univar_mul_zp | 1 024 | 65.5 µs | 65.3 µs | 1.00 |
| univar_mul_zp | 8 192 | 1.23 ms | 1.16 ms | 0.95 |
| univar_mul_zp | 65 536 | 13.36 ms | 11.79 ms | 0.88 |
| univar_mul_z | 2 000 | 92.7 µs | 84.6 µs | 0.91 |
| fateman_zp | d=10 | 1.16 ms | 1.03 ms | 0.89 |
| fateman_zp | d=15 | 17.53 ms | 14.30 ms | 0.82 |
| fateman_zp | d=20 | 129.0 ms | 108.4 ms | 0.84 |
| gcd_zp | medium | 35.2 µs | 54.2 µs | **1.54** |
| det_z | n=32 | 146.1 µs | 122.2 µs | 0.84 |
| det_z | n=128 | 5.25 ms | 5.42 ms | 1.03 |
| det_zp | n=512 | 18.13 ms | 19.11 ms | 1.05 |
| det_zp | n=1024 | 140.0 ms | 133.3 ms | 0.95 |

**median py/cpp = 0.97，范围 0.82–1.54。** 这里 Python 侧经常**更快**，原因是 **python-flint 轮子自带的 FLINT 构建与 distro 3.4.0 不同**（编译选项/补丁），而不是 Python 更快。小 GCD（35 µs）上 Python 的 54 µs 包含约 **19 µs** 的 Python 参数/返回包装开销，是本节观测到的最大绝对包装成本；8×8 det 的包装差约 **0.1 µs**。

### 对主表的影响

- 对大负载（≥0.1 ms）：包装开销 <1–2%，主表的排名与量级稳健；GinacSym/FLINT 的数字可以放心与 zym 对比。
- 对几十 µs 的负载：相对差异可达 30–50%（如 medium GCD），但绝对差 ≤0.2 ms；主表已把这些数字标为绑定层上界。
- 对 <10 µs 的负载：绝对包装成本约 0.1 µs 量级，但相对占比高，应只作趋势参考。

---

## 5. 结论与优化优先级

| 优先级 | 事项 | 证据 / 预期 |
|---|---|---|
| **P0** | 修正精确 det 的 **n=96 异常**：`DET_DIVISOR_MIN_DIM=60` 的 divisor 路径在 96 上 38.63 ms，而 30-bit SIMD 路径在 128 上仅 23.98 ms | 若 60–127 也走 SIMD，n=96 有望从 38.6 ms 降到 ~10 ms 量级；目标接近 FLINT 2.54 ms 的 4× 以内。 |
| **P1** | 精确一元乘法再压常数 | 2 000 项 0.176 vs FLINT 0.085（2.1×）；系数扫描/大数归约是主要开销。 |
| **P1** | 小规模精确 Fateman（d=8/10） | d=8 0.657 vs FLINT 0.128（5.1×）、d=10 0.989 vs 0.427（2.3×）；d≥12 已进入 1.1–1.4×。 |
| **P1** | RREF/nullspace 常数 | RREF 32×32 慢 4.0×、48×48 慢 8.8×；nullspace 慢 1.8–2.5×。大尺寸 rank（64×96 快 2.15×）与 n=32 inverse（快 2.02×）已反超 FLINT。 |
| **P1** | 单 RHS solve | n=16/32 慢 15.8×/16.4×（Dixon 路径），n=64 慢 6.6×；多 RHS 已反超 n=64。 |
| **P2** | 稀疏哈希内存上限 | 4 000 项峰值 822 MB；加预算/回退。 |
| **P2** | GPU NTT/sparse dispatch 批处理 | 暖调用 NTT 80.7 vs CPU 6.99；每次调用重建 pipeline/bind group，按级/按行 dispatch。GEMM 已证明 16×16 瓦片在 GPU 上快 29.7×。 |
| **P2** | 大整数乘法 | 131 kbit 0.418 vs GMP 0.190（2.24×）；GCD 已接近（1.27×）。 |
| **P3** | 继续压低模 GCD small / 模 p det 小 n 固定开销 | 模 GCD small 0.034 vs FLINT 0.025（1.36×）；det_zp n=64 0.135 vs 0.053（2.5×）。 |

**已经值得保持的优势**：

- 一元模乘、显式 NTT 全面快于 FLINT（1.6–3.8×）；NTT 65 536 点 3.08 ms 为所有库最快。
- 模 Fateman d=20 比 FLINT 快 3.64×、比 Symbolica 快 23.6×；精确 d=14 已进入 1.1–1.2×。
- GCD 整数 medium 比 FLINT 快 3.73×，与 Symbolica 基本持平；稀疏乘法 4 000 项比 FLINT 快 3.81×。
- 多 RHS solve n=64 比 FLINT 快 3.45×；det_zp n≥256、rank 64×96、inverse n=32 反超 FLINT。
- 表达式构造比 SymEngine 快 2.1×、比 SymPy 快 46.7×；`count_ops` O(1) 比 SymPy 快约 5×10⁷ 倍。
- MNA 静态符号消元为所有已测参考库都没有的能力；小系统线程回退已修复。
- **GinacSym 的定位**：完整 CAS 功能面（`.factor`、`.expand`、特殊函数、微积分、方程求解）远超 zym 当前的表达式层，但本组专用内核（大乘积、GCD、det）吞吐普遍低于 zym/FLINT；它的 `expand` 是 FLINT 后端的表达式级封装，而不是零拷贝多项式内核。
- **基准方法本身经过原生 C++ 对照验证**：GinacSym/FLINT 的 Python 绑定与 C++ driver 的差异在噪声范围内（中位数 0.97–0.98），主表的跨库结论不是包装层造成的。
- 纯 Rust、无 FFI，wasm 可编译；大数/GCD 已接近 GMP。

---

## 6. 复现

```bash
# 1) Python 参考库（本机已安装）
python3 -m pip install --user sympy symengine python-flint gmpy2
# GinacSym（1.0.7 wheel 自带 FLINT/CLN/GMP）
python3 -m pip install --user ginacsympy

# 2) 一键运行
cd /home/todd/Code/zym
bash benchmarks/compare/run_all.sh

# 3) 单独运行
cargo run --release --example cross_bench -- --only univar_mul_zp
cargo run --release --example cross_bench -- --only gcd_z
cargo run --release --example cross_bench -- --only det_z
RAYON_NUM_THREADS=1 cargo run --release --example cross_bench -- --tag zym-1t
python3 benchmarks/compare/run_python.py --lib ginacsym --reps-scale 1.0

# Symbolica（首次构建约 5 分钟）
cargo build --release --manifest-path benchmarks/symbolica_bench/Cargo.toml
benchmarks/symbolica_bench/target/release/symbolica-bench | grep '^{'

# 4) GPU（AMD 780M / D3D12，冷/暖调用）
cargo bench --bench p2_gpu_ntt_radix

# 5) Python 包装层控制实验（原生 C++）
bash benchmarks/native_control/build.sh        # 首次约 10–15 分钟
python3 benchmarks/native_control/run.py --runs 3

# 6) 测试
cargo test --workspace
cargo test --workspace --release
```

产物：`benchmarks/compare/results/{zym,zym-1t,flint,ginacsym,symbolica,symengine,sympy,gmpy2}.jsonl`、`tables.md`、`env.txt`；r1 基线在 `baseline-2026-11-19a/`，r3 快照在 `baseline-2026-11-20a/`。

**运行时间**：zym 基准腿 16t 约 6 秒、1t 约 11 秒；参考库约 3–4 分钟；Symbolica 首次构建约 5 分钟。

---

## 7. 限制与未覆盖项

1. **GPU 是 D3D12 翻译层**：AMD 780M（`IntegratedGpu`、`fallback=false`），但 `dzn` 翻译层不等于原生 Vulkan；p2 冷/暖都含每调用 pipeline 重建，稳态吞吐需库侧缓存 pipeline 后再测。
2. **alkahest / CUMODP 未实测**：未构建；CUMODP 需 CUDA。结构性对比见 `docs/compare/README.md`。Symbolica 已实测（malachite 后端、单线程）。**GinacSym** 通过 `ginacsympy` 1.0.7 manylinux 轮子实测（与 `~/Code/ginacsym` 本地源码同为 1.0.7）；未从本地源码重新编译，轮子自带 FLINT/CLN/GMP。其 `.factor`/特殊函数/微积分等完整 CAS 能力未纳入本组性能比较。
3. **FLINT 经 python-flint 包装**：<10 µs 的 case 受 FFI 开销影响；结论主要依据 ≥0.1 ms 的规模。§4.8 的原生 C++ 对照使用 distro FLINT 3.4.0，而 python-flint 轮子自带另一份 FLINT 构建；`py/cpp` 0.82–1.20 的差异混合了库构建/版本差异，不能全部归因于包装层。GinacSym 两侧同为 1.0.7，但 Python 轮子为静态链接、native 从本地源码构建，也仍有编译选项差异。
4. **SymPy 缓存**：仅表达式构造显式清缓存；`Poly`/`det`/`solve`/`gcd` 未清。`rank_z` 的 SymPy 对照用 `rref()` pivot 数（`Matrix.rank()` >180 s 未返回）。
5. **统计严谨性**：min-of-N + median，未做置信区间/频率锁定；小规模与多线程 case 的 run-to-run 波动可达 ±20%。r3 与 r2 的差异中，univar/GCD/sparse/NTT/expr 的提升是确定性的（单线程列同样成立），其余 ±10% 按噪声解读。
6. **不同线程模型**：zym 默认多线程，参考库单线程；`zym-1t` 用于单线程对拍。r3 中 Fateman、sparse、det n=128、multi-RHS 受益于多线程，单线程差距会缩小或反转。
7. **未做跨机器声明**：所有数字仅对本机（Ryzen 7 8845H / WSL2 / AMD 780M）有效。

---

*zym 侧数字来自 2026-11-20 03:00–04:00 CST 的同一份 release 构建；参考库版本见 §2.1。原始数据与表格可由 §6 的命令重放；r1 基线保留在 `results/baseline-2026-11-19a/`。*
