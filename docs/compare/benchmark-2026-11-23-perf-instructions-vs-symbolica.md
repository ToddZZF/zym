# zym vs Symbolica — 指令/周期计数对比与 1.5× 滞后项归因（2026-11-23）

> **日期**：2026-11-23（本会话全部为新鲜测量；既有记录只作参照）
> **主机**：AMD Ryzen 7 8845H（16 逻辑核 / 8 物理核），16 GiB，WSL2 Linux 6.18.58.1，perf 7.0.14 / valgrind 3.26.0
> **参考库**：Symbolica 3.0.2（harness 单线程，`integer-malachite` 构建）
> **主口径**：`perf stat -e instructions,cycles` 的**每调用指令数/周期数**（确定性），辅以 callgrind 函数级指令与调用计数、隔离 best-of-5 墙钟
> **数据**：`benchmarks/compare/results-perf/`（全量三腿 + `perf/` 逐对计数 + `isolated/` 隔离 5 次 + `callgrind/` 函数级画像）
> **树状态**：**Phase 5B.2 的 S1–S7 优化没有落地**——写入前对 136 个内核文件重验 SHA-256，与 `results-zv1/kernel-hashes-before.txt` **0 改动**；本报告测的就是 zv1 报告对应的代码树。harness 侧唯一改动是给两个 benchmark 入口加了 `--only-param`（按 params 精确筛选，见 §1.4）。

---

## 0. 一页结论

1. **指令口径（60 个公平 (用例, 参数) 对，1 线程 vs 1 线程，确定性）**：几何平均 **0.746×**（zym 比 Symbolica 少 25% 指令），**32/60 对 zym 更省指令**；**23 对 zym 指令超出 ≥1.5×**，全部集中在 Phase 5A/5B 代数路径。
2. **墙钟口径**：全量套件（新鲜）几何平均 **0.789×**（31/60 更快）；隔离 best-of-5（50 对，含 4 个补测族）里 **22 对 ≥1.5×**。旧有 / Phase 4 负载（JIT、线性求解、稀疏乘、factor_fp、univar_mul）zym 以 0.02–0.6× 的指令比**大幅领先**。
3. **滞后是"指令数问题"，不是"流水线问题"**：23 个滞后对的 zym IPC 与 Symbolica 相当（zym 2.4–3.7 vs Sym 2.4–3.8，仅 `rules_factor_expr xy` 1.75 与 `apart a2` 1.59 异常低）；周期比 ≈ 指令比。**反例**：`numerical_roots` zym 指令只有 Symbolica 的 0.53–0.75×，却因 IPC 2.3–3.0 vs 4.6–5.2 而墙钟慢 1.18–1.26×——这是唯一"周期主导"的滞后族。
4. **23 个滞后对按指令归并后仍是 §8 的 7 个子系统**，但本次函数级计数把责任落到了具体函数：
   - **S1 `factor_z`（4 对，1.75–6.45×）**：`factor_fp::divrem`（选素数阶段的完整 EDF 试除）是全部 4 个 variant 的第一热点（每调用 506–2273 次、13–32% 指令）；重组补乘积、`lc^(n-1)` 首一化、`__umodti3`×17k 次为次因。Symbolica 侧用有界 DDF 筛 + 度掩码不可约证书 + 子树 Hensel，`r>10` 才 LLL。
   - **S2 `factor_mpoly`/`factor_expr`（4 对，4.58–10.50×）**：`MPolyCtx::unpack`（trivar 每调用 2221 次）+ `divides`（哈希 + BinaryHeap）+ 私有 Arena 的 `drop_glue`（`factor_expr xy` 单项占 18.8%）。
   - **S3 结式/判别式（4 对，2.95–7.37×）**：二元 41 点精确求值 + Newton 插值（`zresultant_bivariate`+`univariate'2`+malachite 大整数 `mul_limb/sub/free` ≈ 33%）；一元 primitive-PRS 每层伪除 + content + `zpow`（Ducos 只做一次伪除 + 每系数一次精确除法）。
   - **S4 `apart`/`together`（3 对，1.65–5.25×）**：私有 Arena `drop_glue`（36 次析构 × 8.2k）+ `RegionStorage::new` + `memcpy` 323k——`together` 44% 的指令是 Arena 机制本身；`apart` 先 `together` 再分解的结构放大。
   - **S5 `rules_cancel`（1 对，7.13×）**：把 P·G/Q·G 整体展开（12/11 项）再做多元 GCD（Symbolica 在 normalize 阶段已把 G·G⁻¹ 消掉，其 cancel 内核只有 ~110k 且含逐次 re-parse）。
   - **S6 Fateman（7 对，1.57–3.00×）**：`pack_into`/`unpack`/`max_per_var` 每乘 9–10 次（d10 zp 合计 3.6M，10%）+ modular 内层 23.4 Ir/pair（Symbolica 9.2）；d20 zym **0.55× 指令 / 0.24× 墙钟领先**，架构不应回退。
   - **S7 `gcd_zp`（1 对，1.73×）**：`unpack` 122.6k（13.1%）+ 逐点重建求值结构 + i128 模逆插值；Symbolica 用 Zippel 紧次数界 + 批量求逆。
5. **可回收差距（按指令估算）**：S1 ≈ 19.6M/四例（84%）、S3 二元 ≈ 2.0M（85%）、S4 Arena ≈ 0.48M/together（44%）、S2 前端+表达式 ≈ 1.0–1.5M、S5 结构项 ≈ 0.55M（73%）、S6 内层+输出 ≈ 45–50%（zp d10）、S7 ≈ 0.34M（36%）。全部修复后 23 个滞后对预计全部落到 <1.5×，多数 <1.2×。

**一句话**：把 §8 的 S1–S7 修复真正落地（本次验证它们仍未实现），23 个滞后对就能翻盘；其中 S1 的"选素数做完整分解"与 S4 的"私有 Arena 税"是两块最大的、彼此独立可先行的收益。

---

## 1. 方法与可信度

### 1.1 主口径：每调用指令数 / 周期数（perf stat 双尺度回归）

对每个 (用例, 参数) 对，在**独立进程**里以两档 reps 运行 `perf stat -x, -e instructions,cycles`：

```
total(scale) = fixed + n(scale) × per_call      （n = reps + 2，1 次 warm-up + 1 次 priming + n 次计时）
per_call     = (total_B − total_A) / (n_B − n_A)
```

两尺度相减**同时消掉**进程启动、harness 初始化、输入构造与 checksum 的固定开销，不需要单独 tare。reps 档位按"每档 ≈150 ms 被测功"自适应（`n_A∈[3,2000]`、`n_B=4·n_A`，单次 perf 运行上限 3 s）。每档跑 2 次取中位数：指令数是确定性的（两次复跑差 <0.1%），周期数受频率影响取中位数并单独报告。

- **交叉验证**：`discriminant_z deg6` 的每调用指令数，perf=24,564 vs callgrind=24,461，偏差 **0.4%**；全部 16 对计数实验的两种口径一致。
- 脚本：`benchmarks/compare/perf_pairs.py`；原始 perf 输出在 `results-perf/perf/<tag>/`。

### 1.2 计数型实验：callgrind 函数级指令与调用次数

`benchmarks/compare/callgrind_pairs.py`：对 16 个代表对（覆盖 S1–S7）× 双腿，用同一双尺度法在 callgrind 下解出**每调用**的函数级 self-Ir 与调用次数（`callgrind_annotate` 取自成本；`calls=` 记录取调用数；解析器修正了调用点 inclusive 记录重复计数的 14× 膨胀，并用 `summary:` 行对账）。产物：`results-perf/callgrind/{zym-1t,symbolica}/*.tsv`。

### 1.3 墙钟：隔离 best-of-5（交错测量）

`run_p5ab_isolated.sh`（23 族 × 5 次 × {zym-1t, symbolica} 交错进程）+ 4 个补测族（`fateman_zp`、`gcd_zp`、`rules_cancel` 的同样 5 次交错）。**全量套件的单次 leg 只作漂移记录**——本次 `zym-1t` leg 里 `discriminant_z` 两个 variant 被瞬时主机争用污染（31 µs vs 孤立复跑 2.0/3.2 µs，checksum 一致），已用隔离 best-of-5 替代，不进入结论。

漂移探针（`--drift-probe`，2000 万 LCG + 100 万 u128 乘加）：start 3.391 ms → mid 3.525 ms → end 3.096 ms（end/start=0.91，窗口稳定；比 11-22 会话的 5.25→3.69 干净）。

### 1.4 harness 修正（两条，均已修复后重测）

1. **`--only-param`**：给 `examples/cross_bench.rs` 的 `report` 加精确 params 过滤（Symbolica 侧同步）；使逐对计数成为可能。内核（crates/*）零改动。
2. **`report_eval` 漏过滤**：第一轮计数发现 `jit_eval_*` 各档位的 perf 总量雷同（29M Ir / min 0.0418 ms）——`report_eval`（JIT 批量求值路径）未走 params 过滤，导致每次运行把 1024/65536/1M + llvmpipe GPU 管道一起跑。已修复并重测 12 行（`results-perf/perf/zym-1t-jitfix/` 回补主表）；修正后 `jit_eval_medium compile`=70.1k Ir（墙钟 4.2 µs 自洽）、`eval 1M cpu`=601.9M Ir / 205.8M cyc（IPC 2.93）。Symbolica 侧 `timed_out` 一开始就带了过滤，无需重测。

### 1.5 公平性

- Symbolica 受许可证限制单线程；**公平列是 `zym-1t`（RAYON_NUM_THREADS=1）vs Symbolica**。16t 列（`zym` 默认 Rayon）只用于展示并行收益，不是同核对比。
- 两侧使用同一 `params`（同一 LCG 数据、同一 checksum 语义，`verification` 语义沿用 harness 的 checksum 字段）。
- Symbolica 的素数选择含随机成分（二元结式每次调用可见 `is_prime` 27.4k 指令），其指令数有 ±3% 级波动；zym 侧确定性。

---

## 2. 总览

| 口径 | 对数 | 几何平均 (zym/Sym) | zym 更优 | ≥1.5× 滞后 |
|---|---:|---:|---:|---:|
| **每调用指令数（perf，公平 1t）** | 60 | **0.746×** | **32** | **23** |
| 每调用周期数（perf，公平 1t） | 60 | ≈0.80× | 30 | 20 |
| 墙钟，全量套件新鲜 leg（min） | 60 | 0.789× | 31 | 21 |
| 墙钟，隔离 best-of-5（min） | 50 | 1.026×（隔离套件偏代数族，不含 JIT/线代大胜项） | 22/50 | 22 |

- **zym 大幅领先（指令比 ≤0.6×）**：`solve_lin_sys_16` 0.07×、`solve_poly_higher` 0.04–0.43×、`univar_mul_z` 0.06–0.65×、`ac_replace_sum` 0.07–0.84×、`jit_eval_*` 0.05–0.57×、`factor_fp` 0.22–0.57×、`sparse_mul_zp` 0.60×、`fateman_zp d20` **0.55×**、`isolate_real_roots quintic/wilkinson` 0.27/0.65×、`solve_univar` 0.40–0.52×、`rules_expand` 0.86–0.91×。
- **zym 滞后（指令比 ≥1.5×）**：23 对，全部是 Phase 5A/5B 代数路径（§3–§4）。
- **方向不一致的两对**：`numerical_roots`（指令 0.53–0.75×，周期 1.16–1.19×，墙钟 1.18–1.26×）与 `isolate_real_roots deg12_mixed`（指令 1.05×，周期 1.13×，墙钟 1.44×）——见 §4.8。

---

## 3. 慢 1.5× 以上的功能（公平对比：zym-1t vs Symbolica 单线程）

**主表：隔离 best-of-5 墙钟 ≥1.5× 的 22 对**（`best` = 5 次隔离进程的最小值；med = 中位数之比；Ir 比来自 §1.1）：

| # | 用例 | 参数 | 墙钟 best 比 | med 比 | Ir 比 | 周期比* | IPC (zym/Sym) |
|---|---|---|---:|---:|---:|---:|---|
| 1 | factor_mpoly | trivar_lcc | **9.70×** | 9.39× | 10.50× | 10.78× | 3.07 / 3.15 |
| 2 | rules_factor_expr | xy_squared_diff | **9.13×** | 8.80× | 7.09× | 10.53× | 1.75 / 2.60 |
| 3 | resultant_z | bivar_deg5 | **9.07×** | 8.55× | 7.37× | 8.59× | 2.89 / 3.37 |
| 4 | rules_factor_expr | x12_minus_1 | **7.80×** | 7.57× | 6.66× | 7.32× | 2.43 / 2.67 |
| 5 | factor_z | non_monic_prod | **6.84×** | 6.95× | 6.45× | 6.78× | 2.71 / 2.85 |
| 6 | rules_apart | a1 | **6.46×** | 6.78× | 5.25× | 7.05× | 2.09 / 2.81 |
| 7 | factor_z | swinnerton_dyer_s3 | **4.64×** | 4.39× | 4.58× | 4.39× | 3.09 / 2.96 |
| 8 | factor_z | swinnerton_dyer_s4 | **4.59×** | 4.71× | 4.35× | 4.69× | 2.70 / 2.91 |
| 9 | rules_cancel | vars3 deg6 | **4.95×** | 2.98× | 7.13× | 5.29× | 3.27 / 2.43 |
| 10 | factor_mpoly | bivar_deg6 | **3.63×** | 3.57× | 4.58× | 4.01× | 3.15 / 2.76 |
| 11 | rules_together | four_terms | **3.57×** | 3.58× | 4.38× | 3.79× | 2.89 / 2.51 |
| 12 | discriminant_z | deg8 | **3.44×** | 3.43× | 3.13× | 3.46× | 2.94 / 3.25 |
| 13 | discriminant_z | deg6 | **3.31×** | 3.35× | 2.95× | 5.18× | 2.64 / 4.64 |
| 14 | resultant_z | univar_deg8 | **2.91×** | 2.88× | 3.02× | 2.85× | 2.90 / 2.74 |
| 15 | fateman_zp | d10 | **2.38×** | 2.38× | 3.00× | 2.43× | 3.66 / 2.96 |
| 16 | fateman_z | d8 | **2.22×** | 2.21× | 2.14× | 2.24× | 3.41 / 3.58 |
| 17 | rules_apart | a2 | **2.16×** | 2.32× | 1.65× | 2.62× | 1.59 / 2.52 |
| 18 | fateman_zp | d15 | **2.06×** | 2.02× | 2.80× | 2.10× | 3.57 / 2.67 |
| 19 | fateman_z | d10 | **1.98×** | 1.96× | 1.86× | 1.98× | 3.51 / 3.73 |
| 20 | factor_z | cyclotomic_24 | **1.95×** | 1.70× | 1.75× | 1.76× | 2.79 / 2.80 |
| 21 | fateman_z | d12 | **1.63×** | 1.63× | 1.69× | 1.88× | 3.44 / 3.82 |
| 22 | fateman_z | d14 | **1.60×** | 1.61× | 1.57× | 1.82× | 3.31 / 3.82 |

\* 周期比 = (zym Ir/zym IPC)/(Sym Ir/Sym IPC)，与 §1.1 的 cycles_per_call 一致（≤±2%）。

**近阈值（不计入 22 对，但给出结论）**：

| 用例 | 参数 | 墙钟 best | Ir 比 | 周期比 | 定性 |
|---|---|---:|---:|---:|---|
| isolate_real_roots | deg12_mixed | 1.44× | 1.05× | 1.13× | 指令持平；周期/内存 + "zym 不含细化到 2^-24 的 untimed" 口径差 |
| gcd_zp | medium | 1.27× | 1.73× | 1.38× | 指令差 1.73× 但墙钟只 1.27×（zym IPC 3.57 更高） |
| numerical_roots | deg10 / deg20 | 1.26× / 1.18× | **0.75× / 0.53×** | 1.16× / 1.19× | **指令领先、周期落后**：zym IPC 2.3–3.0 vs Sym 4.6–5.2，是分支/访存形态问题，不是算法问题 |

---

## 4. 逐子系统归因（S1–S7，函数级计数证据）

> 每个子系统给：两侧每调用指令数（perf）→ zym 侧 top 函数（callgrind self-Ir/调用次数）→ Symbolica 侧 top 函数 → 算法对照（源码行号）→ 根因。

### 4.1 S1：一元 Z 因式分解（`factor_z`，4 对）

| variant | zym Ir | Sym Ir | 比 |
|---|---:|---:|---:|
| cyclotomic_24 | 11,389,071 | 6,503,942 | 1.75× |
| non_monic_prod | 2,175,959 | 337,323 | 6.45× |
| swinnerton_dyer_s3 | 2,595,673 | 567,071 | 4.58× |
| swinnerton_dyer_s4 | 18,848,437 | 4,334,465 | 4.35× |

**zym 热点（callgrind，每调用）**：

| 函数 | cyclo_24 | non_monic | s4 | 说明 |
|---|---:|---:|---:|---|
| `factor_fp::divrem` | 3.61M / **2273 次** | 358k / 506 | 2.54M / 1517 | 选素数阶段的完整 EDF 试除（10 素数筛）+ 重组试除 |
| `factor_fp::mulmod` | 1.04M / 1511 | 84k | 685k | EDF/CEZ 内层 |
| `hensel::poly_mul_int` | – | – | 1.01M / 1876 | Hensel + 重组候选乘积 |
| `hensel::sym_mod`/`imod` | – | 91k / 2267 | 915k / 12680 | 逐系数对称归约 |
| `poly_divrem_monic_mod` | 244k / 120 | 92k / 80 | – | Hensel |
| `__umodti3` | **240k / 17120 次** | – | – | u128 取模（`int_mod_u64` 路径） |
| malloc+free | 946k | 244k | 1.93M | malachite 分配 |

**Symbolica 热点**：cyclotomic 的第一名是 `Vector::basis_reduction_approximate`（**LLL，650k，10.1%**——证实其 cyclo 路径确实走了 van Hoeij 型 LLL，r=13>10）；non_monic 是 `hensel_lift_with_strategy`×4（9.4k，lc 直接进提升）+`quot_rem_univariate_monic`×17.7；s4 的重组只有 **`recombine_lifted_factors`×1（175k）**——子树精确分裂后每层子问题用更小的 Gelfond 界，子集枚举只乘被选因子。

**算法对照**：`factor_z.rs:592-628` 从 p=3 起最多 10 个素数，每个先 `is_squarefree_dense` 再**完整 `factor_dense`（Yun+DDF+CZ EDF）只为数因子个数**；Symbolica `factor.rs:10187-10239` 对 d<32 只试 **1** 个素数、`screen_univariate_mod_prime`（:9630-9688）只做**有界 DDF**（EDF 明确推迟到 :10580 选中后一次），`factor_count==1` 直接判不可约（:10218），`8≤d≤31 且高系数`另有最多 8 个 DDF-only scout + 度掩码不可约证书（:10260-10349，本组 s3/s4 若触发可零 Hensel 零重组）。非首一：zym `:1190-1220` 用 `lc^(n-1)·f(x/lc)` 把界抬到 2^61（digits 18），Symbolica `:8718-8732` 把 lc 当 γ 带进提升，界只用原系数（digits 8）。重组：zym `:479-484` 每候选重建"未选中因子"的补乘积；Symbolica `:10053-10143` 只乘被选因子并对余下部分整除，且 r>10 才 LLL（:9905）。

**根因（按可避免指令）**：① 选素数的完整分解（cyclotomic 的 divrem 3.61M、x12 经由 S2 的 899k、s4 的 1517 次 divrem 主体）≈ 四例合计 **~12.5M**；② 重组补乘积（s4 `poly_mul_int`+`divrem` 的候选部分）≈ **9.7M**；③ `lc^(n-1)`（non_monic Hensel 1.10M→~0.2M）≈ **0.9M**；④ 表示/分配（`__umodti3` 17k 次、malloc/free ≈2M 分摊）为次因。

### 4.2 S2：多元 Z 因式分解与 `factor_expr`（4 对）

| 用例 | zym Ir | Sym Ir | 比 |
|---|---:|---:|---:|
| factor_mpoly trivar_lcc | 2,787,506 | 265,475 | **10.50×** |
| factor_mpoly bivar_deg6 | 2,189,291 | 478,244 | 4.58× |
| rules_factor_expr x12_minus_1 | 3,492,361 | 524,330 | 6.66× |
| rules_factor_expr xy_squared_diff | 945,741 | 133,458 | 7.09× |

**zym 热点（trivar 每调用）**：`MPolyCtx::unpack` **224k / 2221 次**（8.1%）、`MPoly::divides` 216k / **34 次**（≈6.4k/次：SipHash `DefaultHasher::write` 157.5k/2100 次 + `hash_one` 112.4k/1050 次在内）、`free` 157k、`Coeff8::from_rat_i128` 140k/816、`max_per_var` 97.5k / **244 次**。**xy_squared_diff 的第一名是 `drop_glue<Box<[OnceLock…;1024]>>` 147.9k / 18 次 = 18.8%**——两次私有 `Arena::new(1)` 的 ChunkedVec 目录析构。x12 的第一名是 `factor_fp::divrem` **899k / 955 次（27.1%）**——S1 的 10 素数筛在整数路径上的复制。

**Symbolica 热点（trivar）**：`heap_division_packed_exp` 26k / **8 次**、`try_div` 66 次 6.6k、`gcd_nontrivial` **4 次** 5.8k；x12：`hensel_lift_with_strategy`×7（15.6k）+ F_p `quot_rem_univariate_monic`×39（21.5k）。

**算法对照**：zym 的 Yun 用全变量偏导 + `gcd_dispatch` 六级过滤 + Char–Geddes–Gonnet 启发式（`heuristic.rs:35`，每层 2 次 `MPoly::divides` 认证）；Symbolica 只对最低次数变量求一次偏导并用 `gcd_with_cofactors` 同趟取余因子（`factor.rs:3104-3149`），其 multivariate gcd 先走 heuristic（对 rationa/algebraic 域直接 None）再 Zippel/Hu–Monagan。Symbolica 在进 Wang 之前有**精确二次判别式分裂**（`factor.rs:4794-4830`，`exact_square_root` 判 Δ 是否完全平方）与单变量特化不可约侦察（:4724-4787）；zym 直接进 Wang LCC（`factor_mpoly.rs:788-868`，每 alpha 点一次一元分解 + 完整提升）。`factor_expr`：zym `algebra.rs:543-590` 两次私有 Arena + `copy_expr_from` + expand + `from_dag` + 拷回；Symbolica `try_to_rational_polynomial` 一次（33k）。

**根因**：① GCD 归一化前端净额 ≈ 2.0M（bivar 43.6%、trivar 49.7% 的 `factor_squarefree` inclusive）；② `factor_expr` 表达式转换 + 私有 Arena ≈ 0.43–0.47M/调用（xy 单独 39%）；③ x12 的 10 素数筛 ≈ 1.5–1.9M（与 S1 同一修复）；④ trivar 的 Wang LCC（`try_lcc_factorization` 815k/调用）与 bivar 提升/重组常数。

### 4.3 S3：结式与判别式（4 对）

| 用例 | zym Ir | Sym Ir | 比 |
|---|---:|---:|---:|
| resultant_z univar_deg8 | 65,128 | 21,533 | 3.02× |
| resultant_z bivar_deg5 | 2,348,645 | 318,715 | **7.37×** |
| discriminant_z deg6 | 28,304 | 9,596 | 2.95× |
| discriminant_z deg8 | 46,599 | 14,895 | 3.13× |

**zym 热点（bivar）**：`Natural::mul_limb_ref` 244k、`free` 193k、`Integer::sub` 166k、`zresultant_bivariate` 159k、`zresultant_univariate'2` 156k——**41 点精确求值 × 5 层 PRS + O(width²) 大整数 Newton 插值**。一元/判别式：`zresultant_univariate'2` 11.4k/8.3k + `mul_limb` 8.3k/6.4k——primitive PRS 每层 2 轮伪除 + content gcd + `zpow_int`。

**Symbolica 热点（bivar）**：F_p `Mul` 36.4k、`Rem` 30.8k、`is_prime` 27.4k、`quot_rem_impl` 22.7k——**单模像 Ducos + CRT**（本输入确定性界 2·10⁴·8⁵=6.56e8 < 2³⁰，一个素数即终止；每次调用的 `is_prime` 27k 是其随机选素数的固定开销）。一元：`ducos_next_subresultant_adjacent` 5.0k + `IntegerRing::mul` 4.7k + `exact_div_owned` 2.7k（每输出系数两次精确除法，无 content、无幂）。

**算法对照**：`resultant.rs:774-788` 因 `bound≤256` 走 41 点插值（:583-650）；Symbolica `resultant.rs:660-733` 的 `resultant_crt` + :177-221 的 `resultant_ducos`（一元）。判别式两边都是 `res(f,f′)`；差异全在一元 PRS 形态与二元求值策略。

**根因**：二元路径 **7.05× 指令差**（205 次 big-int PRS vs 1 个模像）占 S3 绝对差 95%+；一元/判别式是纯常数因子 3.0×（每层结构化工作 + malachite 堆分配 vs Symbolica `Single(i64)/Double(i128)` 不分配）。

### 4.4 S4：有理函数变换（`apart`/`together`，3 对）

| 用例 | zym Ir | Sym Ir | 比 |
|---|---:|---:|---:|
| rules_apart a1 | 3,437,871 | 655,313 | 5.25× |
| rules_apart a2 | 1,208,994 | 733,008 | 1.65× |
| rules_together four_terms | 1,066,377 | 243,539 | 4.38× |

**zym 热点（together 每调用）**：`drop_glue<Box<[OnceLock…;1024]>>` **295.8k / 36 次**、`memcpy` 80.4k、`RegionStorage::new` 57.4k、`free` 45.8k——**Arena 机制 ≈ 44%**；真正算多项式的部分（`MPoly::factor` 内层）只占一半不到。apart a1：`memcpy` **323.5k / 7343 次**（`num_den` 通分把 deg4 分母抬到 deg16 的爆炸）+ 同样的 drop_glue 295.9k / **36 次**（8.2k/次）+ `intern_raw` 123.6k + `johnson_rows` 115.5k。

**Symbolica 热点（together）**：`free` 15.6k、`malloc` 11.5k、`AtomView::normalize` 11.3k——总 237.9k。apart a1：`free` 77k、`to_vec` 64k、`malloc` 60.7k、MPoly drop 41.9k——总 650k，其中分母因式分解只占 ~53k（`apart_factored_denominators` 对分母**只分解一次**，然后 `UnivariatePolynomial::diophantine` + `p_adic_expansion`）。

**算法对照**：zym `apart_impl`（`algebra.rs:976`）先盲调 `together`，`together`（:738-787）对每个分子项的**同一个**分母各 `MPoly::from_dag` 两次并各 `factor` 一次（无去重，a1 的 deg-4 分母被分解 3 次），通分输出把 a1 抬到 deg14/deg16；apart 尾部再对派生分母做**第二次** `factor_univariate_z`（:1035）。Symbolica `together` 走 `to_factorized_rational_polynomial`（每分母 factor 一次，30.5k），`apart` 走 `apart_factored_denominators`（一次多项式部分 quot_rem + 一次 factor + Diophantine + p-adic 展开， powered denominator 不再展开）。

**根因**：① 分母因式分解被重复 3–4 次**且单次极贵**（私有 Arena 占 61%，`factor_multivariate_z` 186.9k vs 裸 `factor_univariate_z` 47.0k）；② `apart` 前置 `together` 的次数放大（memcpy 7343 次）；③ `num_den`/`dgcd` 的 `Coeff8::div` 大有理数往返。

### 4.5 S5：有理式约分（`rules_cancel`，1 对）

**786,899 vs 110,441 = 7.13×**（墙钟 4.95×，best/median 分歧大：Symbolica 的 cancel 含逐次 re-parse，波动大）。

zym：`MPolyCtx::unpack` 55.5k、`memcpy` 49.5k、`MPoly::divides` 45.5k、`free` 45.0k、`DefaultHasher::write` 31.0k——先 `num_den`+`from_dag` 展开 P·G/Q·G（12/11 项），再 CGG 启发式 GCD（342k inclusive）+ 2 次商 `divides`。Symbolica：`parse_with_atom_info` 15.7k + `normalize'2` 7.8k——`normalize.rs:322-420` 的 `merge_factors` 在解析期就把 G·G⁻¹ 合并成 1，`cancel` 只剩对已约分表达式的检查。

**根因**：结构项（展开 + 多项式 GCD）≈ 550k = 差值的 **73%**；其余是 `from_dag` 的 HashMap 记忆化（242k/2 次）与 `num_den` 的空通分（103k、21 次 `arena.mul`）。

### 4.6 S6：Fateman 多元乘法（7 对）

| 用例 | zym Ir | Sym Ir | 比 |
|---|---:|---:|---:|
| fateman_z d8 | 5,952,052 | 2,784,366 | 2.14× |
| fateman_z d10 | 16,608,278 | 8,933,612 | 1.86× |
| fateman_z d12 | 43,540,717 | 25,713,332 | 1.69× |
| fateman_z d14 | 104,650,043 | 66,487,974 | 1.57× |
| fateman_zp d10 | 35,017,715 | 11,680,631 | **3.00×** |
| fateman_zp d15 | 398,258,751 | 142,404,286 | 2.80× |
| fateman_zp d20 | 2,773,278,677 | 4,999,283,687 | **0.55×（zym 领先）** |

**zym 热点（d10 zp 每调用）**：Rayon `bridge_producer_consumer` 24.1M（69%，1 线程也走 `into_par_iter`）+ `degree_sliced_nmod` 内层 5.72M（**23.4 Ir/pair**，含 `mulq` + 3 条 panic 分支）、`pack_into` 1.47M、`unpack` 1.45M、`max_per_var` 671.5k（**9 次/乘**）。exact d10：`degree_sliced_i64` 两闭包 13.6M（81%）+ `pack_into` 1.47M + `unpack` 484k——**输出恢复路径（emit/pack）与派发层重复扫描是 exact 的主要差**。

**Symbolica 热点**：`DenseIntegerMul::run` 7.64M（**83%**——32×32 分块 i64 MAC 扫全盒）+ `mul_dense` 974k；zp 的 `multiply_direct_u128` 10.51M（**89%**，**9.2 Ir/pair**，u128 惰性累加 + 每输出一次 Montgomery）。

**算法对照**：两边都是稠密全盒卷积（zym degree-sliced `(2d+1)³` 每片、Symbolica mixed-radix `(2d+1)⁴`）；差在**内层常数**（zym 每对 20 条指令 vs Symbolica 9 条、无 bounds 检查）与**输出/打包税**（zym `pack_into` 5 次运行时除法 + memset，emit 闭包未内联）。d20 时 Symbolica 的 2^20 内核上限把它踢回逐对稀疏路径（IPC 1.52），zym 的 degree-sliced 1.05 MiB 工作集以 0.24× 墙钟碾压——**这是 zym 的架构优势，不要动**。

### 4.7 S7：模 GCD（`gcd_zp` medium，1 对）

**938,817 vs 543,968 = 1.73×**（墙钟只 1.27×，zym IPC 3.57 > Sym 2.85）。

zym：`MPolyCtx::unpack` **122.6k / 1214 次（13.1%）**、`gcd_univar_raw` 70.1k、`NmodMPoly::divides` 59.5k（SipHash+BinaryHeap）、`eval_lo` 49.5k、`nmod_ops::interpolate` 44.9k（i128 `__divti3/__modti3` 批量）。Symbolica：`sample_polynomial` 32.7k、`construct_new_image_single_scale` 32.4k、`univariate_gcd` 29.5k、`LastVariableEvaluationContext::evaluate` 25.6k——Zippel 紧次数界（need≈4）+ 移位转置 Vandermonde 批量求逆 + 单点 `try_div` 认证。

**根因**：eval 结构重建 + unpack ≈ 146–152k；每窗口精确试除认证 ≈ 188k 净超出；i128 模逆 ≈ 15%。

### 4.8 方向不一致的两族（周期/口径主导）

- **`numerical_roots`（deg10/deg20）**：zym 指令只有 0.53–0.75×，但 IPC 2.33–2.99 vs Symbolica 4.62–5.22，周期比 1.16–1.19×，墙钟 1.18–1.26×。zym 的逐根迭代是分支密集的标量循环（Durand–Kerner/试位混合），Symbolica 走宽度更大的向量友好内核。修复方向是微架构（分支消除、批量同型运算），不是算法替换。
- **`isolate_real_roots deg12_mixed`**：指令 1.05×、周期 1.13×、墙钟 1.44×。注意 zym 的 note 明确"细化到 2^-24 untimed"，Symbolica/FLINT 含精确二分——墙钟差的一部分是口径差，剩余部分是区间算术的分配形态。

---

## 5. 修复方案（按可回收差距 × 实现成本排序）

> 行号基于当前树（= zv1 树）。"预期"是按本次计数实验外推的指令回收量；P0 = 独立、低风险、高收益，建议最先做。

### P0-1【S1+S2】DDF-only 素数筛（一次修复，覆盖 5 个滞后对）
- `factor_fp.rs` 新增 `pub(crate) fn factor_count_dense`（复用 `factor_fp.rs:305-334` 的 DDF，返回 `Σdeg(block)/d`，不跑 EDF）；`factor_z.rs:592-628` 与 `:1142-1175` 的筛素数循环改用它；`d<32` 只试 1 个好素数（对齐 `factor.rs:10190-10239`），保留 `:609` 的 `factor_count==1` 不可约早退；选中素数上只做**一次** `factor_dense`（EDF）。
- **预期**：cyclotomic 11.39M→~4M；x12 3.49M→~1.5M；s3 2.60M→~1.0M；s4 18.85M→~9M（筛部分）。对应 `divrem` 调用数 2273/955/1517→几十次。

### P0-2【S1】删重组补乘积 + LLL 阈值 r>6
- `factor_z.rs:479-484` 删 `comp = int_mul_reduced(...)`，用 `:454-457` 已增量维护的候选乘积 + 常数项预筛 `self.h[0] % cand[0]==0` + 早退 `int_divrem`；`:652` 的 LLL 阈值从 `r>12` 降到 `r>6`（Symbolica 是 r>10，`:9905`）。
- **预期**：s4 重组 11.8M→~1.6M（Symbolica 同路径实测 175k 单次），s4 总量落到 ~7M；non_monic 同步受益。

### P0-3【S4】私有 Arena 去税（不动泄漏语义）
- `factor_mpoly.rs:957-962`：`active_vars<=1` 时在 `Arena::new(1)` **之前**直接下发 `factor_univariate_z`（省 114k/调用 = 61%）；表达式级私有 Arena 改 thread-local 复用 + 退出时 `base_big.clear()`，或让 `ChunkedVec` 初始目录按 shards 惰性（`MAX_CHUNKS=1024` 是 8.2k/次析构的来源）。**泄漏审计必须全绿复测**（`base_big_delta==0`）。
- **预期**：`together` 1.07M→~0.6M；`factor_expr xy` 0.95M→~0.6M；`apart a1` 3.44M→~2.8M。

### P0-4【S4】`apart` 直取 (num,den) + 分母只分解一次 + 分数自由消元
- `algebra.rs:976` 删前置 `together`；`:743-761` 按 ExprId/MPoly 去重后再 `factor` 并缓存 `from_dag` 结果；`:777-787` 分子直接构造 `Σ n_i·(L/d_i)`、只挂一次 `Pow(L,-1)`；`:850-892` 的 `dgcd/ddivrem` 整系数情形用 `div_exact`。
- **预期**：a1 3.44M→~1.2M（memcpy 7343 次→数百次）；together 单调用 1.07M→~0.5M。

### P1-5【S3】二元结式 modular CRT + 一元 Lazard–Ducos
- `resultant.rs:774-788`：`bound≤256` 分支改 30-bit 模像 + Ducos + F_p Newton 插值 + 本地 Garner/symmetric CRT（界 `2·‖f‖₁^deg g·‖g‖₁^deg f`，本输入一像即终止；先做一次模次数探针，deg 25 而非 40）。`resultant.rs:434-482` 换 Ducos 子结式递推（一次初始伪除、每输出系数一次精确除法、无 content、无 `zpow_int`），加 i128 快路径。
- **预期**：bivar 2.35M→~0.4M（调查估算，未构建验证）；univar/disc 3.0×→~1.2×。

### P1-6【S5】cancel 顶层结构化预约分
- `algebra.rs:345-357`：先按顶层 Mul 的正/负幂因子用 ExprId hash-consing 相等性抵消（Symbolica 在 normalize 做的事），把剩余部分才交给 `num_den`+GCD；`mpoly.rs:254-335` 的 `HashMap<ExprId,MPoly>` 换 post-order `Vec<Option<MPoly>>`；`div.rs:91` 换 foldhash/packed key。
- **预期**：787k→~150k（Symbolica 110k 含 re-parse）。

### P1-7【S2】`from_dag`/`num_den`/`divides`/`max_per_var` 减负
- `num_den`（`algebra.rs:274-308`）子分母全为 1 时直通；`div.rs:52-220` 换 hashbrown+foldhash + `words_per_exp==1` packed key；`max_per_var` 写调用者 buffer（`mpoly.rs:238-248`）；`heuristic.rs:123-140` 内层不做重复 `divides`。
- **预期**：trivar 的 unpack/divides/哈希四项 555k（20%）砍半以上；bivar 同步。

### P1-8【S1】lc 直接进 Hensel + 界换 Landau–Mignotte + u64 取模
- `factor_z.rs:1190-1220` 不做 `lc^(n-1)` 首一化，按 `factor.rs:8718-8732` 以 γ=lc 带入提升；`:1060-1076`/:235-254 界换 `2^n·‖c‖₂·|lc|`；`hensel.rs:209-223` 的字符串取模换 malachite 原语（cyclotomic 的 17,120 次 `__umodti3` 即此项）。
- **预期**：non_monic 2.18M→~0.8M（Hensel 1.10M→~0.2M）。

### P1-9【S2】Wang LCC 前的精确二次判别式分裂
- `factor_mpoly.rs:788-868` 前：对某活跃变量为二次时算 Δ 并用精确多项式开方判完全平方（zym-poly 已有 resultant/discriminant 基础设施；Symbolica `factor.rs:4653-4678`）。
- **预期**：trivar 对可分裂输入直接绕过 LCC 与多元提升（本 fixture 的 trivar 在 Symbolica 只有 4 次 gcd、8 次 heap_division，10.5× 差距的大头即此）。

### P2-10【S6】乘法内核输出税 + nmod 内层 unchecked
- `array.rs:753-782` 镜像 `:957-990` 的 unchecked 宏、`m.n≤u32::MAX` 走 u64 乘积路径（23.4→~10–12 Ir/pair）；`ctx.rs:211-291` 预计算 shift/mask、`words_per_exp==1` 快路径去 5 次除法与 memset；`array.rs:998-1045` emit 闭包 `#[cold]` 化；`max_per_var` 线程化传参（9 次→1 次）。
- **预期**：fateman_zp d10 35M→~20M；fateman_z d10 16.6M→~12M。**不要动 degree-sliced `(2d+1)³` 架构**（d20 领先 0.24× 的来源）。

### P2-11【S7】gcd_zp 求值结构提升 + 批量求逆 + 紧次数界
- `brown.rs:331-350` 一次性算 `eval_dims`/gather 列表/`max_per_var` 进 `BrownScratch`；`dense_mod.rs:77-84` `column` 填调用者缓冲；`nmod_ops.rs:168-198` Montgomery 批量求逆替代逐差商 i128 求逆；1–2 个随机探针取紧 GCD 次数界（need 5→4）。
- **预期**：939k→~0.6M（unpack 122.6k→~30k；认证 206k→~80k）。

### P2-12【周期主导族】`numerical_roots` / `isolate deg12`
- `numerical_roots`：把逐根标量迭代改为按根批量同型步（消除分支失配，IPC 2.3→4+），或预分配区间数组改善访存；`isolate deg12`：先统一"细化到 2^-24 是否计时"的口径（harness note），再谈优化。

**汇总**：P0 四项预计把 22 个滞后对中的 **9–11 对**压到 1.5× 以下（S1×4、S4×3、S2 的 xy、S1 经 S2 的 x12）；P1 五项再收 8–9 对（S3×4、S5、S2×2、S1 尾项）；P2 三项收尾（S6×7 中的 6 对、S7、周期族）。全部落地后指令口径 23 对 >1.5× 预计 ≤3 对，总几何平均有望从 0.746× 进入 **<0.55×**。

---

## 6. 与 zv1 报告（§8）的一致性核验与新发现

**一致**：23 个滞后对集合相同（隔离口径 22 对 + gcd_zp 1.27× 边缘）；S1 的 divrem 主导、S2 的前端/表达式、S3 的 41 点插值、S4 的 Arena 税与重复分解、S5 的结构项 73%、S6 的内层 23.4 Ir/pair 与输出税、S7 的 unpack 13%——全部被本次独立计数复现。

**新增/更正**：
1. Symbolica cyclotomic_24 **确实走 LLL**（`basis_reduction_approximate` 650k = 其总量的 10.1%）——§8.11 里"快路径 = LLL 成功 vs 回退"的推断获得了函数级证据。
2. Symbolica 二元结式每次调用含 `is_prime` 27.4k（随机选素数），其 318.7k 中约 8.5% 是这个固定开销。
3. Symbolica `rules_cancel` 的 harness 每次调用**重新 parse** 表达式（15.7k），其 110k 不是纯 cancel 内核；zym 对应开销（arena/parse 固定部分）已被两尺度法扣除，对比仍偏保守。
4. zym 的 fateman 1 线程路径仍经过 Rayon `into_par_iter`（bridge 24.1M = zp d10 的 69%）——1t 下这是纯开销，P2-10 可顺带修（`chunk_count==1` 时走同步路径）。
5. `factor_fp::divrem` 在全部 4 个 factor_z variant + x12 上都是第一热点（506–2273 次/调用），把 §8 "选素数做完整分解"的结论从 inclusive 口径落到了单一函数证据。
6. `report_eval` 过滤缺陷（§1.4）是本轮新发现并已修复；受影响的 12 行已重测，不影响任何 §3–§5 结论。
7. `rules_cancel` 的 best/median 分歧（4.95× vs 2.98×）来自 Symbolica 逐次 re-parse 的抖动，指令比 7.13× 更能代表稳态差距。

---

## 7. 数据与复现

```
# 全量三腿 + 逐对 perf 计数（~35 min）
bash benchmarks/compare/run_perf_comparison.sh
# 隔离 best-of-5 墙钟
P5AB_OUT=benchmarks/compare/results-perf/isolated \
  bash benchmarks/compare/run_p5ab_isolated.sh zym-1t symbolica
# callgrind 函数级计数（16 对 × 双腿）
python3 benchmarks/compare/callgrind_pairs.py --bin target/release/examples/cross_bench \
  --tag zym-1t --env RAYON_NUM_THREADS=1 --pairs-file benchmarks/compare/results-perf/zym-1t.jsonl \
  --cases factor_z,factor_mpoly,rules_factor_expr,resultant_z,discriminant_z,rules_apart,rules_together,rules_cancel,fateman_z,fateman_zp,gcd_zp \
  --params '<substring||...>' --out benchmarks/compare/results-perf/callgrind/zym-1t
# 合并
python3 benchmarks/compare/merge_perf.py
```

| 路径 | 内容 |
|---|---|
| `results-perf/{zym-1t,zym,symbolica}.jsonl` | 全量套件三腿（171/171/78 行，checksum 与 zv1 语义一致） |
| `results-perf/drift.tsv` | 漂移探针 start/mid/end |
| `results-perf/perf/{zym-1t,symbolica}.tsv` | 逐对指令/周期（双尺度回归；`zym-1t-jitfix/` 为 §1.4 修正后的 12 行） |
| `results-perf/perf/pairs.{tsv,md}` | 合并表（附录 A 的来源） |
| `results-perf/isolated/*.jsonl` | 隔离 best-of-5（130 对腿 ×5 + 补测 4 族） |
| `results-perf/callgrind/{zym-1t,symbolica}/` | 函数级 self-Ir 与调用次数（每对 `.a/.b.callgrind` + `.tsv` + `summary.tsv`） |

**限制**：perf `cycles` 在 WSL2 上有 ±3–5% 抖动（已用中位数+双尺度差分抑制）；Symbolica 随机选素数带来 ±3% 指令波动；本报告未运行 `cargo test`/门禁（未改任何内核代码；harness 两处修改已单独说明）。

---

## 附录 A：60 个公平 (用例, 参数) 对的完整计数表

| # | 用例 | 参数 | zym Ir/调用 | Sym Ir/调用 | Ir 比 | zym IPC | Sym IPC | 周期比 | 墙钟比(全量) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | **factor_mpoly** | `{"variant":"trivar_lcc","p":0}` | 2,787,506 | 265,475 | **10.50×** | 3.07 | 3.15 | 10.78× | 11.93× |
| 2 | **resultant_z** | `{"variant":"bivar_deg5","p":0}` | 2,348,645 | 318,715 | **7.37×** | 2.89 | 3.37 | 8.59× | 10.55× |
| 3 | **rules_cancel** | `{"vars":3,"deg":6}` | 786,899 | 110,441 | **7.13×** | 3.27 | 2.43 | 5.29× | 6.20× |
| 4 | **rules_factor_expr** | `{"variant":"xy_squared_diff","p":0}` | 945,741 | 133,458 | **7.09×** | 1.75 | 2.60 | 10.53× | 5.44× |
| 5 | **rules_factor_expr** | `{"variant":"x12_minus_1","p":0}` | 3,492,361 | 524,330 | **6.66×** | 2.43 | 2.67 | 7.32× | 8.42× |
| 6 | **factor_z** | `{"variant":"non_monic_prod","p":0}` | 2,175,959 | 337,323 | **6.45×** | 2.71 | 2.85 | 6.78× | 6.54× |
| 7 | **rules_apart** | `{"variant":"a1","p":0}` | 3,437,871 | 655,313 | **5.25×** | 2.09 | 2.81 | 7.05× | 4.59× |
| 8 | **factor_mpoly** | `{"variant":"bivar_deg6","p":0}` | 2,189,291 | 478,244 | **4.58×** | 3.15 | 2.76 | 4.01× | 4.44× |
| 9 | **factor_z** | `{"variant":"swinnerton_dyer_s3","p":0}` | 2,595,673 | 567,071 | **4.58×** | 3.09 | 2.96 | 4.39× | 3.97× |
| 10 | **rules_together** | `{"variant":"four_terms","p":0}` | 1,066,377 | 243,539 | **4.38×** | 2.89 | 2.51 | 3.79× | 3.70× |
| 11 | **factor_z** | `{"variant":"swinnerton_dyer_s4","p":0}` | 18,848,437 | 4,334,465 | **4.35×** | 2.70 | 2.91 | 4.69× | 5.06× |
| 12 | **discriminant_z** | `{"variant":"deg8","p":0}` | 46,599 | 14,895 | **3.13×** | 2.94 | 3.25 | 3.46× | 31.57× |
| 13 | **resultant_z** | `{"variant":"univar_deg8","p":0}` | 65,128 | 21,533 | **3.02×** | 2.90 | 2.74 | 2.85× | 2.95× |
| 14 | **fateman_zp** | `{"d":10,"p":998244353,"in_terms":1001}` | 35,017,715 | 11,680,631 | **3.00×** | 3.66 | 2.96 | 2.43× | 2.33× |
| 15 | **discriminant_z** | `{"variant":"deg6","p":0}` | 28,304 | 9,596 | **2.95×** | 2.64 | 4.64 | 5.18× | 30.79× |
| 16 | **fateman_zp** | `{"d":15,"p":998244353,"in_terms":3876}` | 398,258,751 | 142,404,286 | **2.80×** | 3.57 | 2.67 | 2.09× | 2.05× |
| 17 | **fateman_z** | `{"d":8,"in_terms":495}` | 5,952,052 | 2,784,366 | **2.14×** | 3.41 | 3.58 | 2.24× | 2.03× |
| 18 | **fateman_z** | `{"d":10,"in_terms":1001}` | 16,608,278 | 8,933,612 | **1.86×** | 3.51 | 3.73 | 1.98× | 1.99× |
| 19 | **factor_z** | `{"variant":"cyclotomic_24","p":0}` | 11,389,071 | 6,503,942 | **1.75×** | 2.79 | 2.80 | 1.76× | 1.89× |
| 20 | **gcd_zp** | `{"size":"medium","vars":3,"p":998244353,"a_terms":34,"b_terms":33}` | 938,817 | 543,968 | **1.73×** | 3.57 | 2.85 | 1.38× | 1.80× |
| 21 | **fateman_z** | `{"d":12,"in_terms":1820}` | 43,540,717 | 25,713,332 | **1.69×** | 3.44 | 3.82 | 1.88× | 1.39× |
| 22 | **rules_apart** | `{"variant":"a2","p":0}` | 1,208,994 | 733,008 | **1.65×** | 1.59 | 2.52 | 2.62× | 1.15× |
| 23 | **fateman_z** | `{"d":14,"in_terms":3060}` | 104,650,043 | 66,487,974 | **1.57×** | 3.31 | 3.82 | 1.82× | 1.48× |
| 24 | rules_collect | `{"variant":"three_var_50","p":0}` | 1,532,323 | 1,137,530 | 1.35× | 3.43 | 1.94 | 0.76× | 0.74× |
| 25 | gcd_z | `{"size":"medium","vars":3,"a_terms":34,"b_terms":33}` | 891,948 | 735,967 | 1.21× | 3.64 | 2.68 | 0.89× | 1.05× |
| 26 | diff_nested | `{"order":1,"var":"x"}` | 35,378 | 32,647 | 1.08× | 2.50 | 2.78 | 1.21× | 1.15× |
| 27 | diff_nested | `{"order":2,"var":"x"}` | 119,285 | 113,415 | 1.05× | 2.77 | 2.87 | 1.09× | 1.15× |
| 28 | isolate_real_roots | `{"variant":"deg12_mixed","p":0}` | 1,588,158 | 1,519,611 | 1.05× | 2.53 | 2.73 | 1.13× | 2.10× |
| 29 | rules_expand | `{"d":8,"vars":4}` | 1,234,629 | 1,350,411 | 0.91× | 4.09 | 3.58 | 0.80× | 0.88× |
| 30 | jacobian_5var | `{"vars":5,"entries":25}` | 424,291 | 467,452 | 0.91× | 2.71 | 2.41 | 0.81× | 0.89× |
| 31 | rules_expand | `{"d":12,"vars":4}` | 3,534,371 | 4,117,769 | 0.86× | 4.20 | 3.61 | 0.74× | 0.81× |
| 32 | ac_replace_sum | `{"rule":"pow","terms":1000,"hits":1000}` | 9,476,622 | 11,315,831 | 0.84× | 3.83 | 2.29 | 0.50× | 0.58× |
| 33 | numerical_roots | `{"variant":"deg10","p":0}` | 107,921 | 143,354 | 0.75× | 2.99 | 4.62 | 1.16× | 1.26× |
| 34 | univar_mul_z | `{"len":100}` | 73,678 | 112,901 | 0.65× | 4.60 | 4.14 | 0.59× | 0.53× |
| 35 | isolate_real_roots | `{"variant":"wilkinson_8","p":0}` | 358,230 | 553,806 | 0.65× | 3.15 | 2.73 | 0.56× | 0.56× |
| 36 | sparse_mul_zp | `{"vars":3,"terms":1000,"p":998244353}` | 567,955,578 | 948,908,469 | 0.60× | 2.60 | 1.75 | 0.40× | 0.40× |
| 37 | jit_eval_large_dag | `{"phase":"eval","n_pts":65536,"tier":"cpu"}` | 53,984,102 | 94,119,407 | 0.57× | 2.65 | 4.55 | 0.98× | 0.86× |
| 38 | factor_fp | `{"variant":"deg40_p65537","p":65537}` | 7,189,638 | 12,616,287 | 0.57× | 3.50 | 2.71 | 0.44× | 0.47× |
| 39 | fateman_zp | `{"d":20,"p":998244353,"in_terms":10626}` | 2,773,278,677 | 4,999,283,687 | 0.55× | 3.48 | 1.52 | 0.24× | 0.24× |
| 40 | numerical_roots | `{"variant":"deg20","p":0}` | 428,166 | 804,560 | 0.53× | 2.33 | 5.22 | 1.19× | 1.18× |
| 41 | solve_univar | `{"eq":"factored5"}` | 401,565 | 775,309 | 0.52× | 3.08 | 1.94 | 0.33× | 0.43× |
| 42 | solve_poly_higher | `{"variant":"quartic_factorable","p":0}` | 203,007 | 471,040 | 0.43× | 3.11 | 1.91 | 0.26× | 0.41× |
| 43 | factor_fp | `{"variant":"deg40_p998244353","p":998244353}` | 9,062,748 | 22,319,318 | 0.41× | 3.58 | 2.94 | 0.33× | 0.36× |
| 44 | solve_univar | `{"eq":"quad"}` | 108,701 | 271,463 | 0.40× | 2.99 | 1.83 | 0.25× | 0.33× |
| 45 | factor_fp | `{"variant":"deg20_p65537","p":65537}` | 1,402,292 | 4,320,675 | 0.32× | 3.62 | 3.71 | 0.33× | 0.39× |
| 46 | jit_eval_medium | `{"phase":"eval","n_pts":1024,"tier":"cpu"}` | 616,930 | 1,944,613 | 0.32× | 2.89 | 3.74 | 0.41× | 0.39× |
| 47 | jit_eval_medium | `{"phase":"eval","n_pts":1000000,"tier":"cpu"}` | 601,900,241 | 1,899,072,068 | 0.32× | 2.93 | 3.57 | 0.39× | 0.39× |
| 48 | isolate_real_roots | `{"variant":"quintic","p":0}` | 69,796 | 255,246 | 0.27× | 2.90 | 3.10 | 0.29× | 0.30× |
| 49 | univar_mul_z | `{"len":500}` | 388,136 | 1,679,222 | 0.23× | 4.37 | 4.36 | 0.23× | 0.18× |
| 50 | factor_fp | `{"variant":"deg20_p998244353","p":998244353}` | 3,858,385 | 17,299,483 | 0.22× | 3.70 | 3.67 | 0.22× | 0.22× |
| 51 | ac_replace_sum | `{"rule":"pair","terms":1000,"hits":500}` | 12,148,064 | 56,481,474 | 0.22× | 3.32 | 3.63 | 0.24× | 0.23× |
| 52 | jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 70,106 | 558,818 | 0.13× | 2.68 | 2.51 | 0.12× | 0.10× |
| 53 | ac_replace_sum | `{"rule":"pair","terms":1000,"hits":0}` | 9,946,934 | 143,989,802 | 0.07× | 3.90 | 4.89 | 0.09× | 0.08× |
| 54 | solve_lin_sys_16 | `{"vars":16,"components":2,"component_size":8,"regime":"large"}` | 1,681,561 | 25,449,688 | 0.07× | 3.22 | 3.16 | 0.06× | 0.06× |
| 55 | solve_lin_sys_16 | `{"vars":16,"components":2,"component_size":8,"regime":"small"}` | 1,537,296 | 23,304,580 | 0.07× | 3.51 | 2.60 | 0.05× | 0.07× |
| 56 | univar_mul_z | `{"len":2000}` | 1,563,811 | 24,498,031 | 0.06× | 4.60 | 4.30 | 0.06× | 0.06× |
| 57 | solve_poly_higher | `{"variant":"cubic","p":0}` | 228,707 | 4,075,213 | 0.06× | 2.94 | 2.89 | 0.06× | 0.07× |
| 58 | jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 1,763,498 | 38,747,125 | 0.05× | 3.14 | 2.30 | 0.03× | 0.06× |
| 59 | solve_poly_higher | `{"variant":"quartic_irreducible","p":0}` | 486,786 | 11,427,888 | 0.04× | 3.00 | 3.14 | 0.04× | 0.05× |
| 60 | ac_replace_sum | `{"rule":"pow","terms":1000,"hits":0}` | 693 | 2,644,432 | 0.00× | nan | 4.54 | - | 0.00× |
