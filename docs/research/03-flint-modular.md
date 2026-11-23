# FLINT (3.7.0-dev, `0fc4cb1`) — 多变量 GCD/因式分解与精确线性代数的模算法

> 所有 `path:line` 均相对 `/home/todd/Code/flint`，源码为 C。本文只做静态阅读，未修改任何源码、未跑构建。
> 重点回答：Zippel / Brown / Hensel 的真实代码路径与稀疏度利用方式；fmpz_mat 何时用分数自由消元、何时用多模 + Dixon p-adic；跨模依赖在哪一层；GPU 化的第一刀切在哪。

---

## 0. 结论摘要（TL;DR）

1. **Z 上的多变量 GCD 没有单一的"模算法"，而是一个 6 级决策树**：monomial / monomial-cofactor / trivial / univariate / univariate-divisor / missing-var 这些 O(1) 或一次单变量 GCD 的快速路径先被穷举，剩下的才进入 PRS / Brown / Hensel / Zippel / Zippel2(BMA) 五个真算法，用 `mpoly_gcd_info_t` 的浮点代价模型选序（`src/fmpz_mpoly_factor/gcd_algo.c:1670-1968`）。
2. **Brown 在 FLINT 里不做有理重构**。它做的是"Z 上 CRT + 高度界终止"：`bound = 2·γ·max(‖A‖∞,‖B‖∞)`，每加一个素数后用 `2·min(ans·bnm, anm·bns) < modulus` 判定（`src/fmpz_mpoly_factor/gcd_brown.c:132-137, 240-257`）。有理重构（`_fmpq_reconstruct_fmpz_2`）只出现在**矩阵**路径（`src/fmpz_mat/solve_dixon_den.c:141`）。
3. **Zippel 有两套实现**：Z 上的外层版本 `fmpz_mpolyl_gcd_zippel` 用逐素数 CRT + "系数位宽不再变化"作为插值收敛判据（`src/fmpz_mpoly_factor/gcd_zippel.c:227-250`）；真正利用稀疏度的是 Z/p 上的 `nmod_mpolyl_gcdp_zippel_smprime` / `nmod_mpolyl_gcds_zippel`，后者把每个主变量次数切片变成一个 **l×(n+l) 的 nmod 矩阵并做 rref** 来解缩放因子（`src/nmod_mpoly_factor/gcd_zippel.c:344-431`）。
4. **Hensel 提升的"树"只在多因子时出现，且按因子数分档**：r=2 → 专用双因子提升；2<r<20 → "quartic"（用 `U[k]=B[k]·U[k+1]` 的右倾乘积链，O(r) 每层）；r≥20 → "quintic"（每步重算全乘积，更省内存）（`src/fmpz_mpoly_factor/mpoly_hlift.c:515-520`）。
5. **所有模算法在"每素数"这一层完全独立**，跨模依赖只有三类标量/小对象：①模数乘积 `modulus`/`pprod`；②用于提前终止的探针值（Zippel 的 `changed`+`coeffbits`，Brown 的像次数比较，矩阵的 `s = u·x` 线性投影）；③已重构目标的**支撑集**（Zippel 的 `Gmarks`，Brown 的 `G->exps`）。GPU fan-out 的自然边界就是"每素数一次 reduce + 一次求解"，同步点是每轮的 CRT/判据。
6. **多模矩阵乘法/求解的素数个数是解析式的**：`num_primes = 1 + ceil((bits − 63 + 58)/58)`，满位素数从 `2^62` 起、其余从 `2^59` 起（`src/fmpz_mat/mul_multi_mod.c:48-68`，`src/nmod_mat.h:431`）。64 位机上 `NMOD_MAT_OPTIMAL_MODULUS_BITS = 59`。
7. **fmpz_mat 的消元选择有硬阈值**：`det`：n<5 cofactor、n<25 Bareiss、n<60 模法、否则 `dim < |bits|` 才用普通模法、不然先算 det 的因子（`src/fmpz_mat/det.c:24-38`）；`solve`：n≤3 Cramer、n≤15 分数自由、`2·cols ≥ n` 多模、否则 Dixon（`src/fmpz_mat/solve.c:23-30`）。这些是 Zym 选择后端时可直接照抄的判据。
8. **FLINT 完全没有稀疏矩阵类型，也没有 AMD/Markowitz 重排序**（全库 grep 无命中）。fill-in 只靠"选主元用 `find_pivot_any` + 分数自由 vs 模法二选一"间接缓解（`src/fmpz_mat/fflu.c:44`）。这是 Zym 可以明显超越的一处结构性空白。
9. **`fmpz_mod_mat` 的乘法不是快速模乘路径**：它是 `fmpz_mat_mul` 之后整体取模（`src/fmpz_mod_mat/mul.c:14-19`，`src/gr/fmpz_mod.c:1071-1082`）。真正的 Z/p 快速路径在 `nmod_mat`（u32/u52/fp50/k52 SIMD 内核 + Strassen，`src/nmod_mat/impl.h:131-166`，`src/nmod_mat/mul.c:495-600`）。
10. **GPU 第一刀应切在 `nmod_mat` 的批量 (素数 × 行块) 上，而不是切在多变量 GCD 高层**：多模求解里每素数一次 `nmod_mat_lu/nmod_mat_solve` 已被证实可并行（`src/fmpz_mat/solve_multi_mod_den.c:104-109, 316-323`），数据布局是连续 `ulong`，无分支，正是 shader 形态；而 GCD 的每个"模像"内部仍然纠缠 Zippel 矩阵、marks、除法检验，且每轮都要回到 CPU 改判据。

---

## 1. 版本、源码地图与依赖

- 版本：`3.7.0-dev`（`VERSION`），HEAD `0fc4cb181 Merge pull request #2957 from vneiger/nmod_poly_loops`。
- 规模：`src/` 下 333 个目录、10540 个 `.c/.h` 文件、共 102,413 行。
- 外部依赖：GMP（`fmpz` 大幅数）、MPFR（`arf`/`arb`）、可选 BLAS（`FLINT_USES_BLAS`，`src/nmod_mat/mul.c:533`）、可选 AVX-512/IFMA、NEON。
- 本报告实际阅读的文件（行号范围 = 全文或核心段）：

| 主题 | 文件 |
| --- | --- |
| Z 上 mpoly GCD 决策 | `src/fmpz_mpoly_factor/gcd_algo.c:1-2160` |
| Z 上 Brown / Zippel / Hensel | `src/fmpz_mpoly_factor/gcd_brown.c:1-309`、`gcd_zippel.c:1-273`、`gcd_hensel.c:1-437` |
| Z/p 上 Zippel 核心 | `src/nmod_mpoly_factor/gcd_zippel.c:1-907`、`zip_helpers.c:1-321`、`mpoly_hlift_zippel.c:586-781` |
| Z/p 上 Brown 调用点 | `src/nmod_mpoly/gcd.c:1559-1680` |
| 多因子 Hensel | `src/fmpz_mpoly_factor/mpoly_hlift.c:1-521`、`src/nmod_mpoly_factor/mpoly_hlift.c` |
| 因式分解流水线 | `src/fmpz_mpoly_factor/factor.c:1-833`、`factor_content.c`、`factor_squarefree.c`、`irred_zippel.c:1-1094`、`lcc_kaltofen.c`；`src/nmod_mpoly_factor/factor.c:1-1056`；`src/fmpq_mpoly_factor/factor.c:1-27`；`src/fmpz_mod_mpoly_factor/factor.c:580-650`、`gcd_algo.c:1540-1680` |
| 代价模型 | `src/mpoly/gcd_info.c:235-660`、`src/mpoly/fill_marks.c:14-65` |
| fmpz_mat 线性代数 | `det.c`、`det_bareiss.c`、`det_modular*.c`、`det_divisor.c`、`solve.c`、`solve_dixon.c`、`solve_dixon_den.c:1-1517`、`solve_multi_mod_den.c:1-439`、`solve_bound.c`、`fflu.c`、`rref.c`、`rref_fflu.c`、`rref_mul.c`、`nullspace.c`、`rank.c`、`inv.c`、`charpoly.c`、`charpoly_modular.c`、`mul.c`、`mul_multi_mod.c`、`multi_mod_ui.c`、`multi_CRT_ui.c` |
| 模矩阵 | `src/nmod_mat/{mul,lu,lu_classical_delayed,det,rref,nullspace,rank}.c`、`impl.h`；`src/fmpz_mod_mat/{mul,lu,det,rank,nullspace,solve,charpoly}.c`；`src/gr/{fmpz_mod,nmod}.c` |
| 布局常量 | `src/fmpz_types.h`、`src/nmod_types.h`、`src/mpoly_types.h`、`src/flint.h.in`、`src/fmpz.h`、`src/nmod_mat.h`、`src/fmpz_mat.h`、`src/mpn_extras/generic/flint-mparam.h` |

---

## 2. 字节级内存布局

### 2.1 `fmpz`（8 bytes，单字 tag）

```
fmpz (8 bytes, little-endian word view)
bit 63 62           61..0
+------+-------------------------------+
| tag  | payload                       |
+------+-------------------------------+
  tag = 00  -> 非负 small，值在 bits 0..61
  tag = 11  -> 负 small，bits 0..61 为 two's-complement（值域 -(2^62-1)..-1）
  tag = 01  -> zz_ptr: (x >> 2) 是一个 zz_struct* 指针
  tag = 10  -> 未使用
```

- `SMALL_FMPZ_BITCOUNT_MAX = FLINT_BITS - 2 = 62`（`src/flint.h.in:468`）。
- `COEFF_MAX = 2^62 − 1`，`COEFF_MIN = −(2^62 − 1)`（`src/flint.h.in:471-472`）。
- `COEFF_IS_MPZ(x) := ((x) >> 62) == 1`（`src/flint.h.in:478`）；`FMPZ_TO_ZZ(x) = (zz_ptr)((ulong)(x) << 2)`（`src/fmpz_types.h:29`）。
- 堆对象 `zz_struct { int alloc; int size; nn_ptr ptr; }` = 16 bytes（`src/fmpz_types.h:20-24`）。
- 直接后果：`fmpz` 数组对**小系数是 8 bytes/元素、零指针追逐**；一旦某个系数超过 62 bit，该元素变成指针，整个数组退化为"每元素一次 cache miss"。这对 GPU 是硬约束：**只有落在 62 bit 内的系数块可以直传显存**。

### 2.2 `fmpz_mat_struct`（32 bytes 头 + 连续 `fmpz` 块）

```
offset 0   entries   fmpz*        -> r*c 个 fmpz，行主序，stride 可能 > c
offset 8   r         slong
offset 16  c         slong
offset 24  stride    slong
```

`src/fmpz_types.h:84-92`。**没有稀疏结构、没有 row pointer 数组**——FLINT 的 `fmpz_mat` 永远是稠密矩形。

### 2.3 `nmod_mat_struct`（56 bytes 头 + 连续 `ulong` 块）

```
offset 0   entries  ulong*    -> r*c 个 ulong（每元素 8 bytes）
offset 8   r        slong
offset 16  c        slong
offset 24  stride   slong
offset 32  mod.n    ulong
offset 40  mod.ninv ulong
offset 48  mod.norm flint_bitcnt_t (8 bytes 对齐)
```

`src/nmod_types.h:23-29` + `src/flint.h.in:442-448`。
**这是 Zym 最该复制的布局**：`(r,c,stride)` 头 + 行主序 `ulong`，可直接映射成 `(batch, rows, cols)` 的 GPU buffer；`ninv`/`norm` 是每素数一份的标量，天然可以塞进 uniform/constant buffer。

### 2.4 `fmpz_mpoly_struct`（40 bytes；指数与系数分离成两条连续数组）

```
offset 0   coeffs  fmpz*            length 个 fmpz
offset 8   exps    ulong*           length*N 个 ulong（N = words_per_exp）
offset 16  alloc   slong
offset 24  length  slong
offset 32  bits    flint_bitcnt_t   （每指数位宽；<= FLINT_BITS 时是 "sp" 打包）
```

`src/fmpz_types.h:108-115`。
- 指数是 **bit-packed**：`bits` 位/变量，按 `mpoly_gen_offset_shift_sp` 算出的 `(word offset, shift)` 取值（`src/fmpz_mpoly_factor/gcd_algo.c:62`）。`MPOLY_MIN_BITS = 8`（`src/mpoly_types.h:26`）。
- 单字打包（`bits <= 64`, `N = 1`）时每个单项式恰好 8 bytes 指数；这是所有 Zippel / Brown 热循环的前提（`gcd_algo.c:53` 处 `FLINT_ASSERT(A->bits <= FLINT_BITS)`）。
- 若某变量度数超过 64 bit 容量，`bits > FLINT_BITS`，则 `N > 1`，必须先 `repack_bits` 到 `FLINT_BITS` 才能走快路径（`gcd_algo.c:2039-2052`, `2057-2093`）。

### 2.5 `nmod_mpoly_struct`（48 bytes）

```
offset 0   coeffs       ulong*
offset 8   exps         ulong*
offset 16  length       slong
offset 24  bits         flint_bitcnt_t
offset 32  coeffs_alloc slong
offset 40  exps_alloc   slong
```

`src/nmod_types.h:46-53`。Z/p 上系数是裸 `ulong`（非打包），所以 8 bytes/系数、**无 tag、无指针**——这正是可以整段送上 GPU 的形态。

### 2.6 `mpoly_ctx_struct` 与 `mpoly_gcd_info_struct`

- `mpoly_ctx_struct { slong nvars; slong nfields; ordering_t ord; int deg; int rev; slong lut_words_per_exp[64]; unsigned char lut_fix_bits[64]; }`（`src/mpoly_types.h:32-42`）——`FLINT_BITS=64` 的 LUT 常驻，`mpoly_words_per_exp` 是纯查表。
- `mpoly_gcd_info_struct`（`src/mpoly_types.h:111-149`）是一个**结构体数组 + 一个字符块 arena**：12 个 `ulong*/slong*` 指针分别指向 `Amax_exp/Amin_exp/Astride/Adeflate_deg/Alead_count/Atail_count`、B 侧同构 6 个、`Gmin_exp/Abarmin_exp/Bbarmin_exp/Gstride/Gterm_count_est/Gdeflate_deg_bound`，再加上 `double Adensity; double Bdensity; double hensel_time, brown_time, zippel_time, zippel2_time; slong *perm×4; unsigned int can_use; char *data;`。实测每个数组长度 = `nvars`，`data` 一次性分配所有数组（`mpoly_gcd_info_init`）。**这是"一次 alloc、多条 SoA 数组"的典型**，可直接照搬成 Rust 的 `struct GcdInfo { data: Vec<u64>, /* slices */ }`。

### 2.7 `nmod_t` / `fmpz_comb_struct`

- `nmod_t { ulong n; ulong ninv; flint_bitcnt_t norm; }` = 24 bytes（`src/flint.h.in:442-448`）。`ninv` 是 `n^{-1} mod 2^64` 风格的 Barrett 预计算；`norm = clz(n)`。
- `fmpz_comb_struct { flint_mpn_crt_struct *crt; slong num_primes; nn_ptr primes; }`（`src/fmpz.h:640-649`）——**多模 reduce / 多模 CRT 都是"一次建 comb 树、之后每元素 O(num_primes) 次乘加"**，是 FLINT 里唯一称得上"批量取模/合并"的数据结构，由 `fmpz_multi_mod_ui` / `fmpz_multi_CRT_ui` 使用（`src/fmpz_mat/multi_mod_ui.c:71`, `multi_CRT_ui.c:62`）。

---

## 3. 生命周期、不可变性与并发

- **没有引用计数、没有 GC、没有 arena 共享**。多项式/矩阵都是"struct 自持指针 + `_init/_clear/_fit_length`"，`flint_malloc/flint_free` 直通 libc。短命缓冲用 `TMP_ALLOC/TMP_START`（栈式，`gcd_algo.c:449, 477-530`）。
- **规范化是 eager 的**：`fmpz_mpoly` 保持"指数按序、无重复单项式、无零系数"（`_fmpz_mpoly_set_length` 后必须 `sort_terms`；`fmpz_mpoly_is_canonical` 在 `_factor_irred_compressed` 入口断言，`src/fmpz_mpoly_factor/factor.c:122`）。所有算法都以规范形为输入假设，因此**没有 hash consing、没有 interning**：同一个多项式在不同中间结果里是多份拷贝。
- **并发模型是"fork-join + 静态分块"**：
  - 全局 `global_thread_pool`，`flint_request_threads(&handles, limit)` + `thread_pool_wake` + 主线程也算一份工作（`src/fmpz_mat/multi_CRT_ui.c:115-140`, `multi_mod_ui.c:143-172`）。
  - 工作量的阈值化公式固定为 `limit = work / MIN_WORK_PER_THREAD`，再夹到 `[1,1024]`：`FMPZ_MAT_SOLVE_MIN_WORK_PER_THREAD = 1000000`（`src/fmpz_mat.h:368`），`FMPZ_MAT_CRT_MIN_WORK_PER_THREAD = 1024`（`src/fmpz_mat.h:410`）。
  - **每素数/每行块写不相交**：`_mod_worker` 按行段写 `mod_A[l][i][j]`（`multi_mod_ui.c:68-83`）；`_crt_worker` 按行段写 `Centries`（`multi_CRT_ui.c:57-63`）；`mm_solve_worker` 每线程写自己的 `Xbatch[k]`（`solve_multi_mod_den.c:104-109`）。因此**无锁、无原子操作**。
  - 随机数用**调用栈上的 `flint_rand_t`**（`gcd_algo.c:249-253`, `gcd_hensel.c:49`, `irred_zippel.c` 由调用者传入 `state`），不是线程局部全局态——这点对 GPU 化友好（种子可显式传参）。
- **`flint_fmpz_mat_force_small_primes` 全局开关**（`src/fmpz_mat/solve.c:16`）：测试用，把一切素数降到 2、2^16、2^30。说明"素数大小"是纯策略参数、与正确性无关。

---

## 4. 规范化与核心算法

### 4.1 Z 上 mpoly GCD：入口与决策树

入口 `fmpz_mpoly_gcd` → `_fmpz_mpoly_gcd_algo(G, NULL, NULL, A, B, ctx, MPOLY_GCD_USE_ALL)`（`src/fmpz_mpoly/gcd.c:45`）。
`_fmpz_mpoly_gcd_algo` 只做一件事：按 `bits <= FLINT_BITS` 分流到 small/large（`gcd_algo.c:2155-2158`）；large 分支尝试把 `bits` repack 到 64，失败则 deflate 后再试（`gcd_algo.c:2039-2093`）。

`_fmpz_mpoly_gcd_algo_small` 的执行顺序（`gcd_algo.c:1642-1968`，可直接照抄为 Zym 的调度器）：

```
1  length==1          -> _do_monomial_gcd                        (gcd_algo.c:1670-1674)
2  ess(A)==ess(B) 形状 -> _try_monomial_cofactors                  (:1707)
3  Gstride / Adeflate_deg / Gmin_exp 计算                        (:1712-1739)
4  两个 ess 无公共变量 -> _do_trivial                             (:1761-1765)
5  只有 v_in_both 一个变量 -> _do_univar(单变量 GCD)              (:1783-1787)
6  A_ess_nvars 或 B_ess_nvars == 1
     且 deflate 度 <= 100 -> _try_univar_divisor                 (:793-799, 1802-1814)
7  有变量只出现在一侧 -> _try_missing_var                          (:1832-1847)
8  mpoly_gcd_info_set_perm + _set_estimates（随机点估计次数界）    (:1856-1861)
9  若 gcd 平凡 -> trivial；若 A|B 或 B|A -> _try_divides          (:1866-1894)
10 algo 位指定单一算法（HENSEL/PRS/ZIPPEL）则直接跳转              (:1903-1919)
11 measure_brown + measure_bma
12 mvars < 3 -> _try_brown                                         (:1924-1930)
13 否则按代价模型在 ZIPPEL2 / BROWN 之间选序，失败再 ZIPPEL         (:1931-1965)
```

`_set_estimates` 是唯一允许"随机抽样"的探测（`gcd_algo.c:237-357`）：取一个 63 bit 素数、随机 `alpha[j]`，在 Z/p 上算 nvars 个**单变量** GCD，用来估计 `Gdeflate_deg_bound[j]` 和 `Gterm_count_est[j]`；最多试 10 次（`:288`），失败则退回 `min(Adeflate_deg, Bdeflate_deg)`。`ignore_limit = A->length/4096 + B->length/4096`，下限 9999（`:269-270`）——**超长多项式不做稠密单变量估计**。

代价模型（`src/mpoly/gcd_info.c`）是纯浮点乘积：

- `te = Π (1 + max(deg_A, deg_B))`（稠密数据量），`tg = Π (1 + d_G + 0.005 d_G^2)`，`ta/tb` 同理（`:255-278`）。
- `hensel_time = 0.005·te·(density_A+density_B)·eblend + 0.004·(iblend·stgab + (1−iblend)·mtgab)`（`:300-302`）。
- `brown_time` 同式，但 `iblend`/`eblend` 在 `Gdeflate_deg_bounds_are_nice` 时用 `mpoly_gcd_info_get_brown_upper_limit` 修正（`:386-395`, `:299-306`）。
- `zippel_time = 0.3456`（**常数**，`gcd_info.c:638`）——Zippel 的代价模型是"先验乐观"，只在 Brown 明显更贵时胜出。
- 选择条件：仅当 `zippel2_time < brown_time` 且 (`mvars·(density_A+density_B) < 1` 或 `zippel2_time < 0.01·brown_time`) 才先 BMA（`gcd_algo.c:1941-1946`）。`0.01` 是"必须好两个数量级"的强门槛。

### 4.2 Zippel 稀疏插值

#### 4.2.1 入口与数据结构

- Z 上：`fmpz_mpolyl_gcd_zippel`（`src/fmpz_mpoly_factor/gcd_zippel.c:56-273`），输入已 perm+deflate 成 LEX 序、`bits<=64`。
- Z/p 上递归剥离变量：`nmod_mpolyl_gcdp_zippel_smprime`（`src/nmod_mpoly_factor/gcd_zippel.c:572-907`）。
- 真正做"稀疏象"的是 `nmod_mpolyl_gcds_zippel`（`nmod_mpoly_factor/gcd_zippel.c:149-482`）。

核心数据结构是 `n_polyun_t`（"sparse univariate of polynomials"）+ **marks**：

- `mpoly1_fill_marks` 把多项式按 `gen(0)` 的指数切成连续段，输出 `marks[i]` = 每段起点的 term 下标，末尾再补 `Alen`（`src/mpoly/fill_marks.c:14-65`）。于是 `[marks[i], marks[i+1])` 就是"x_0^i 的系数多项式"在 `exps/coeffs` 里的连续区间——**这是把稀疏多项式变成"压缩行存储"的一次性转换**，之后所有求值/插值都在段上做。
- `n_polyun_t Z` 用相同 `exps[]`（这里是打包的 `(e0,e1)`，见 `pack_exp2`，`zip_helpers.c:214`）逐段挂一个 `n_poly_t`（系数数组）。

#### 4.2.2 主算法（`nmod_mpolyl_gcdp_zippel_smprime`）

```
gcdp(A,B,var):
  if var<2: 退化到 _do_bivar_or_univar                      :603-604
  content_xvar(A), content_xvar(B) 提出，做单变量 gcd 检验   :625-644
  gamma = gcd(lc_xvar(A), lc_xvar(B))                      :646-650
  Gdegbound = min(deg_x0 A, deg_x0 B)                      :653-655
  bound = 1 + min(deg_xvar A, deg_xvar B) + deg(gamma)     :658-660  <-- 所需象数上界
  outer_loop:
    alpha 递减取新点（不重复 start_alpha）                  :667-682
    gamma(alpha)==0 或 A(alpha)/B(alpha) 退化 -> 换点        :682-691
    Geval = gcdp(A(alpha),B(alpha),var-1)  (递归)           :696-699
    若 Geval==1 -> 直接返回 G=1                              :704-711
    deg 比当前界大 -> 换点；变小 -> 重置 modulus            :713-721
    H = 首个象（interp_lift_sm_mpoly）                      :748-751
    modulus = (x - alpha)                                   :753-754
    Gmarks = fill_marks(H); perm 按段长度升序               :757-786
    req_zip_images 计算（下详）                             :774-786
  inner_loop:
    alpha 递减；求值；Geval = gcds_zippel(...)              :788-819
    success==0 -> modulus=1, 回 outer（界变了）             :820-824
    Geval 归一化后 nmod_mpolyn_interp_mcrt_sm_mpoly         :829-840
    modulus *= (x - alpha)                                  :841-842
    have_enough = deg(modulus) >= bound                     :844
    if changed && !have_enough -> inner_loop                :846-847
    else: 去 content、转 mpoly、make_monic、**试除 A/G 与 B/G**
          成功 -> 返回；失败 -> 恢复 H，继续/重来           :849-876
```

**稀疏度的利用点**：`Gmarks`（支撑集按主变量分段的稀疏结构）从**第一个模像**就固定下来，后续所有插值只在这套 monomial 上做线性求解；`n_poly_add_zip_must_match` 在发现"象里出现支撑集外的新项"时立即返回 0（`nmod_mpoly_factor/gcd_zippel.c:87-125`），从而把整个 betas 组作废（`goto next_betas`）。

#### 4.2.3 压缩象的线性代数（`nmod_mpolyl_gcds_zippel`）

给定 `l` 个插值点 `alpha^(k+1)`，对每个主变量次数切片 `s`（`Gmarks[s+1]-Gmarks[s] = n` 项）构造

```
        n                      l
 | 单项式在 alpha^(k+1) 的取值 |   ZG[s].coeffs[k]  0 ... |
 |        ...                  |         ...              |
 |_____________________________|____0____...____ZG[s].coeffs[l-1]|
                     l 行，l+n 列
```

（`nmod_mpoly_factor/gcd_zippel.c:344-380` 的注释给出了精确布局），然后 `nmod_mat_rref(ML+s)`（`:382`），要求前 n 列是单位阵（`:384-386`），再把 `ML+s` 的右下 `l×(l+1)` 窗口竖着拼到累计矩阵 `MF`，用 `nmod_mat_init_nullspace_tr(Msol, MF)` 求零空间（`:390-422`）。当零空间恰为 1 维时，这一维就是各象的缩放因子 `s_k`（`:435-441`），最后 `n_polyun_zip_solve` 逐段解 Vandermonde（`zip_helpers.c:275-321` → `n_poly/zippel_helpers.c:273-330`，O(n²) 的 Newton/Horner 混合）。

**失败/重试策略（全部是硬编码计数）**：

| 计数器 | 初值 | 位置 |
| --- | --- | --- |
| `betas_tries_left` | 10 | `nmod_mpoly_factor/gcd_zippel.c:242` |
| `underdetermined_left` | 3 | 同上 `:243`（`Msol` 维数 >1） |
| `exceeded_left` | 3 | 同上 `:244`（`Gdeg > Gdegbound`） |
| `zip_fails_remaining` | 3 | `nmod_mpoly_factor/mpoly_hlift_zippel.c:673` |
| `req_zip_images` | `(Σ len)/(#seg−1)`，再夹 `max len`，+1 | `nmod_mpoly_factor/gcd_zippel.c:774-786`（Z 版同式 `src/fmpz_mpoly_factor/gcd_zippel.c:178-190`） |
| `kfails_left`（lcc） | 4 | `src/fmpz_mpoly_factor/irred_zippel.c:671` |

`s < 0`（异常）、`Gdeg` 变小、零空间维数不对，分别走三条不同的重试路径（`:248-252`, `:293-307`, `:424-431`），语义是：**"点坏"→ 换所有 betas；"界坏"→ 回外层重置模数；"支撑集坏"→ 回外层重来**。

#### 4.2.4 Z 上的 Zippel 外壳（逐素数 CRT）

`fmpz_mpolyl_gcd_zippel`（`src/fmpz_mpoly_factor/gcd_zippel.c:56-273`）：

- 素数从 `p = 2^63` 起取 `n_nextprime`（`:112-122`）；先在一个素数上求出模像 `Gp`，`Gdeg` 必须 ≤ `min(deg_x0 A, deg_x0 B)`，否则换素数（`:142-144`）。
- 把 `Gp` 提升到 Z（`fmpz_mpoly_interp_lift_p`，`:160`），算 `Gmarks` 与 `req_zip_images`（`:165-190`）——**支撑集来自第一个素数，此后不再改变**。
- 内层循环每加一个素数，`fmpz_mpoly_interp_mcrt_p` 返回 `changed` 与 `coeffbits`（`src/fmpz_mpoly_factor/interp.c:82-116`）：逐项 `fmpz_CRT_ui` 后比较是否变化、记录最大位宽。
- 终止：`changed == 0` 时去 content、做 `fmpz_mpoly_divides` 试除（`:238-249`）；若 `coeffbits > coeffbitbound` 则回外层重置模数（`:230-235`）。`coeffbitbound` 来自 `fmpz_mpoly_factor_bound_si`（Mignotte 型界，`src/fmpz_mpoly_factor/factor_bound_si.c:44-49`：`sqrt(Π(d_i+1)/√(d_i+1)…)` 形式，实为 `ceil((Π(d_i+1))^(1/2)/2^(n/2))·|f|∞·2^n`）。
- 复杂度：象数 ≈ `1 + min deg + deg γ`；每象代价 = 一次 nvars−1 维 GCD + O(支撑集大小 × 段数) 的插值；总体对稀疏多项式是 O(项数·象数)，对稠密多项式退化为 O(Π deg)。

### 4.3 Brown 稠密模算法

入口 `fmpz_mpolyl_gcd_brown`（`src/fmpz_mpoly_factor/gcd_brown.c:69-309`），由 `_try_brown` 调用（`gcd_algo.c:1568-1636`）。

**主变量选择**：不是 Brown 自己选，而是由 `mpoly_gcd_info_set_perm` / `measure_brown` 决定 `brown_perm`，约定**主变量在最后一位**（`gcd_brown.c:101`：`mpoly_gen_offset_shift_sp(..., nvars-1, ...)`）。`measure_brown` 选主元变量规则由 `measure_zippel` 类似逻辑（tail/lead count 最小者，`gcd_info.c:570-603`），Brown 版另用 `get_brown_upper_limit` 估计"度稳定点"。

```
brown(A,B):
  去 content：cA,cB,cG=gcd(cA,cB)                                :120-128
  gamma = gcd(lc(A), lc(B))                                       :130
  bound = 2 · gamma · max(height(A), height(B))                   :132-137
  p = 2^(FLINT_BITS-1) = 2^63
choose_prime:
  p = nextprime(p)；若 p >= UWORD_MAX_PRIME -> 失败返回          :153-159
  if gamma mod p == 0 -> 换素数                                   :162-166
  Ap = A mod p, Bp = B mod p（mpolyn 形式）                       :178-179
  Gp = nmod_mpolyn_gcd_brown_smprime(Ap,Bp, nvars-1, I, Sp)       :183-184
  if Gp 是常数 -> G=1，直接成功（Abar=A,Bbar=B）                   :190-196
  度数一致性检查：Gp 的主变量次数 k 与已 CRT 的 G 比较
    若 k 更小 -> 丢弃当前 G，重置 modulus=1，换素数               :198-215
    若 k 更大 -> 只报错？不：保持 modulus=1 从头开始               :211-214
  归一化 lc(Gp)=gamma mod p，CRT 到 G/Abar/Bbar                    :217-231
  modulus *= p
  if modulus <= bound -> 换素数                                   :235-238
  /* 高度检验：避免一直等到 bound */
  anm,ans = max,sum |coeff(Abar)|；gnm,gns 同理；bnm,bns 同理      :240-246
  if 2·min(ans·gnm, anm·gns) < modulus 且 B 侧同样 < modulus -> 成功 :248-257
  否则继续加素数（注意：不清空 modulus）                            :259-260
```

要点：
- **不用有理重构**，靠"高度界 + 交叉项检验"判定已完成（`:254`）。这是 Brown 与 Dixon 的本质区别。
- **模像不匹配时采取"丢弃重来"而非局部修补**（`:204-214`），因为 CRT 是从头累积的 Z 上对象。
- 每素数的内层是 `nmod_mpolyn_gcd_brown_smprime`，若失败降级到 `_lgprime`（`src/nmod_mpoly/gcd.c:1642-1656`），smprime 与 lgprime 的区别是"模数小于 2^32 时可用 32 位乘加/查表加速"，Z 侧 `p=2^63` 只可能走 lgprime。
- **并行粒度**：只并行最外层主变量（`nmod_mpoly/gcd.c:1597-1600`）：`thread_limit = min(deflate_deg_lc)/8`，再夹 `(lenA+lenB)/1024`。每素数内部不并行。

### 4.4 Hensel 提升

#### 4.4.1 GCD 的单因子提升（`fmpz_mpolyl_gcd_hensel`，`src/fmpz_mpoly_factor/gcd_hensel.c:17-437`）

- 评估点用整数 `alpha[i]`，位宽逐轮增大：`alpha_bits` 从 0（先试全零）起，每轮 `++`，上限 `FLINT_BITS/2 = 32`（`:92-110`）。`alpha` 的绝对值 `< 2^alpha_bits`（`:114-124`）。
- 逐变量剥离：`Aevals[i] = A(x_{i+1}=alpha_i, ...)`（`:134-145`）；只要主变量次数 `deg_X` 掉一次就换点（`:140-144`）。
- 在 `Aevals[0]` 上做单变量 GCD 得到 `g`（`:148-150`）；`gdegx` 与上界 `Gdeg` 的关系决定动作：`gdegx > Gdeg` → 换点；`gdegx < Gdeg` → 更新界并**换点重试**（要求"两次见证同一上界"才继续，`:165-179`）。
- `gdegx == Adegx` 或 `== Bdegx` 时直接试 `divides`（`:180-203`）。
- 两个余因子都非平凡时，用 **Calkin–Wilf 枚举的有理线性组合** `hbar = mu1·abar + mu2·bbar` 造一个"单因子" `H`，并要求 `deg(hbar) = max(Adegx,Bdegx) − gdegx` 且 `gcd(hbar,g)` 是常数（`:248-293`），最多试 10 个 `mu`（`:250-258`）。
- 提升：对 `k = 1..n` 调用 `fmpz_mpoly_hlift(k, Htfac, 2, alphas, ..., Hevals+k, Hdegs, ctx)`（`:338-349`），即**一次只加一个变量、保持 2 个因子**——这是"单因子提升"含义。
- 提前终止：任一 `hlift` 失败或 `Glcs/Hlcs` 在评估点归零 → `next_alpha`；最终用 `divides(A,G) && divides(B,G)` 验证（`:376-381`）。

#### 4.4.2 多因子提升的树结构（`fmpz_mpoly_hlift`，`src/fmpz_mpoly_factor/mpoly_hlift.c:502-521`）

```
r == 2            -> _hlift_quartic2     (专用双因子，O(1) 中间量)
2 < r < 20        -> _hlift_quartic      (U[k] = B[k] * U[k+1] 的右倾乘积链)
r >= 20           -> _hlift_quintic      (每 j 重算 B[0]*B[1]*...*B[r-1])
```

- "quartic"：预计算 `U[k] = B[k]·U[k+1]`（k=r−2..1，`mpoly_hlift.c:240-243`），每层 j 只需 O(r) 次乘法与一次 pfrac；内存 O(r·degs[m])。
- "quintic"：每层算 `e = A − Π B[i]`，若 `e==0` 提前终止（`:446-450`），再做一次 pfrac 与一次全乘积（`:470-473`）；乘法数 O(r) 但常数更大，胜在内存。
- 两族都靠 **`tdeg = Σ(B[i].length−1) > degs[m]` 提前判失败**（`:147-152`, `:345-349`）。

#### 4.4.3 多因子 Zippel 提升（`nmod_mpoly_hlift_zippel`，`src/nmod_mpoly_factor/mpoly_hlift_zippel.c:586-781`）

同时提升 r 个因子，用 `req_zip_images` 个"zip 象"恢复每个因子的系数向量；`n_polyu3_mod_hlift` 做的是"三变量模数下的 pfrac + 提升"；失败计数 `zip_fails_remaining=3` 后换 `betas`（`:705-716`）。最后用 `nmod_mpoly_mul(B[0…r−1]) == A` 做**精确验证**（`:744-751`）。

### 4.5 因式分解流水线

- **Z**（`src/fmpz_mpoly_factor/factor.c:686-798`）：`factor_content`（按变量提内容，`factor_content.c:25-60` 的 `_split`）→ 逐因子 `_compressed_content_to_irred` → `_fmpz_mpoly_factor_squarefree`（**Yun 式的逐变量导数/GCD 循环**，`factor_squarefree.c:38-80`）→ `_factor_irred`。
- `_factor_irred` 先做 `mpoly_compression_set`：若 `is_irred` 直接输出、`is_trivial` 进主路径、否则投影到更少变量再递归（`factor.c:470-483`）。**压缩/投影是"降维再升维"的核心技巧**，与 Zippel 的 deflate 同源。
- 主路径分派（`factor.c:144-345`）：`deg_x0==1` 直接返回；`==2` 走二次公式（判别式平方根 + GCD 分裂，`:19-98`）；`nvars<2` 走单变量；`nvars==2` 且**稠密**（`(d0+1)(d1+1) <= 400` 或 `length >= 0.2·(d0+1)(d1+1)`）才用稠密双变量 `fmpz_bpoly_factor`，否则落到通用稀疏路径（`:177-212`，注释明确说 issue #2408 的稀疏高次用例上稠密法慢几个数量级）。
- lcc（首项系数分解）：`fmpz_mpoly_factor_lcc_wang` 失败后降级 `lcc_kaltofen`（用 LLL/短向量在首项系数因子里选组合，`irred_zippel.c:811-824`）。
- **Z/p**（`src/nmod_mpoly_factor/factor.c:236-574`）：`tdensity = length / binom(tot_deg+nvars, nvars)`；`>0.005` 先 Wang 后 Zippel，`≤0.005` 先 Zippel 后 Wang（`:472-501`）；`>0.001` 才试 lgprime，否则 lgprime Zippel 优先（`:503-520`）。Zassenhaus 兜底（`:523-536`）。
- **Q**：`fmpq_mpoly_factor` 就是 "对 `A->zpoly` 调 `fmpz_mpoly_factor`，再把 `A->content` 塞进常数项"（`src/fmpq_mpoly_factor/factor.c:15-27`）。
- **Z/p^k（fmpz_mod）**：若模数**能装进 `ulong`**，直接把数据转成 `nmod_mpoly` 并调 `nmod_mpoly_factor_algo`（`src/fmpz_mod_mpoly_factor/factor.c:592-611`）——即**所有小素数因式分解代码完全复用**；否则走自己的 `smprime` 三件套（Wang/Zippel/Zassenhaus，`factor.c:155-213`）。

### 4.6 fmpz_mat：精确线性代数的算法选择

#### 4.6.1 选择条件与阈值（源码原文）

```
det:   n < 5      -> fmpz_mat_det_cofactor          (src/fmpz_mat/det.c:24-25)
       n < 25     -> fmpz_mat_det_bareiss           (:26-27)
       n < 60     -> fmpz_mat_det_modular           (:28-29)
       n >= 60    -> bits = max_bits(A)
                     n < |bits| ? det_modular : det_modular_accelerated  (:31-38)

solve: n <= 3     -> solve_cramer                   (src/fmpz_mat/solve.c:23-24)
       n <= 15    -> solve_fflu (分数自由)          (:25-26)
       2*cols >= n-> solve_multi_mod_den            (:27-28)
       else       -> solve_dixon_den (p-adic)       (:29-30)

rref:  r<=3 || c<=2 || (r<=20 && c>r) || (20<r<=100 && c > r + (r-20)/80*r)
                  -> rref_fflu                    (src/fmpz_mat/rref.c:21-22)
       else       -> rref_mul (模 + 证书)          (:23-24)

rank:  |max_bits| <= (FLINT_BITS-4)/2 = 30 -> rank_small_inplace  (src/fmpz_mat/rank.c:28-29)
       min(r,c) < 25                       -> fflu                 (:30-31)
       else                                -> rref                 (:32-33)

can_solve: n <= 15 -> can_solve_fflu，否则 _auto_den         (src/fmpz_mat/can_solve.c:20-23)
charpoly:  n<=8 或 n < bitcount(max_bits) -> Berkowitz         (src/fmpz_mat/charpoly.c:79-89, 115-118)
           否则 -> charpoly_modular                            (:118)
```

`Bareiss` 就是 `fflu`（`det_bareiss.c:22` 调 `fmpz_mat_fflu(tmp, det, perm, tmp, 1)`）。`fflu` 的关键实现细节（`src/fmpz_mat/fflu.c`）：

- 主元选择：`fmpz_mat_find_pivot_any`（`:44`）——**取当前列第一个非零元，不做数值/稀疏优化**，这正是没有 Markowitz 的直接证据。
- 分数自由消元的除法是**精确除法**：`fmpz_divexact(E(j,k), E(j,k), den)`（`:140`），`den` 是上一轮主元（`:145`）。
- 快速路径：`small = |max_bits| <= SMALL_FMPZ_BITCOUNT_MAX`（62）时全程用 `smul_ppmm`/`udiv_qrnnd_preinv` 的 128 位整数预算（`:62-129`），一旦商超过 `COEFF_MAX` 就降级回 `fmpz` 慢路径（`:106-107`, `:120-122`, `:156-157`）。

#### 4.6.2 多模 + CRT（det）

`fmpz_mat_det_modular_given_divisor`（`src/fmpz_mat/det_modular_given_divisor.c:37-137`）：

```
bound = ceil(2·det_bound(A) / d)                    :64-66
p 起点 = 2^59 (NMOD_MAT_OPTIMAL_MODULUS_BITS)        :72
while prod <= bound:
  p = next_good_prime(d, p)      // 跳过整除 d 的素数   :83
  rank = nmod_mat_lu_with_pivots(P, pivs, A mod p)     :89
  if rank != n && certify_singular_lu_mod_p(...)  -> det=0 :93-97
  xmod = Π diag(Amod) · parity · (d mod p)^{-1}         :99-106
  fmpz_CRT_ui(xnew, x, prod, xmod, p, 1)               :108
  if xnew == x: stable_prod *= p; if !proved && bits(stable_prod)>100 -> break :110-115
  else: stable_prod = p                                :118
  prod *= p; x = xnew                                  :121-122
det = x · d                                            :129
```

- **"稳定即停"**：连续同一素数上 CRT 结果不变，就把 `stable_prod` 累乘；不要求证明时 100 bit 稳定即返回（`:110-115`）。这是"启发式提前终止"的典型参数。
- `det_modular_accelerated` 先调用 `fmpz_mat_det_divisor`：解 `A x =（±1 向量）`（Dixon），对每个分量做有理重构取分母，`d = Π den_i`，从而把模数需求从 `|det|` 降到 `|det|/d`（`det_divisor.c:35-53`；`det_modular_accelerated.c:16-23`）。

#### 4.6.3 Dixon p-adic 与多模求解（`solve_dixon_den.c`）

这是 FLINT 里参数最多、最"工程化"的一段（1517 行）。结构：

1. **初始素数故意小**：`p = 2^30` 起（`_fmpz_mat_solve_dixon_den_limited:1458`，`_fmpz_mat_find_good_prime_and_lu2(..., 30, 0)`），注释说 2^30 的 LU 与三角解比 2^59 便宜约 2×，而每 bit 提升成本相同；若提升很长，在 `i·cols >= n/2` 之后重新选一个 2^59 素数（`:1041-1078`）。
2. **数字大小策略**：`_fmpz_mat_solve_dixon_choose_k`（`:1406-1422`）：`bits<150 → k=1`；否则用多模矩阵乘时 `k = bits/(50+bits/150)`，否则 `k = bits/58`。`kexp_target` 在有多模 matvec 时取 `2·bits(A)/(bits(p)−1)`（`:765-766`），并**倍增**逼近（`:891`），避免为中等规模解付一次大 Newton 逆的代价。
3. **二进制计数器累加数字块**：`lev[DIXON_MAX_LEVELS]`（64 层）+ `pow2[j]=p^(2^j)`，每步向低位归并（`:1113-1139`），把 `x += y·p^i` 的 O(i) 代价摊成 O(log i)；最终 `_dixon_materialise` 一次组装（`:634-672`）。
4. **探针（probe）**：维护 `s = u^T x mod p^i`（`u_i < 2^4`，`n·cols` 个随机小权重，`:816-826`），每 `i/16` 步至少探一次（`:1217-1238`），用 `_fmpz_mat_solve_probe_reconstruct` 尝试 `num/den`：先试 `den=1` 与上次的 `den_prev`，要求 `bits(t)+30 <= bits(m)`（2^-30 假阳性率）；否则退到连分数（`fmpq_get_cfrac`）找"商 >= 2^30 bit"的收敛子（`:524-631`）。**探针把重构提前到约 `bits(num)+bits(den)` 而不是 `2(bits(num)+bits(den))`**。
5. **证书**：`n‖A‖·2^{bits(Z)} + den·‖B‖ < m` 则解被证明（`_fmpz_mat_solve_reconstruct_attempt:296-390`）；若不成立但"显式验证更便宜"，就 `fmpz_mat_mul(A,Z)` 与 `den·B` 直接比较（`:360-382`），并在 `KZ<=4 && KA>=8` 时改走 classical 乘法（`:374-377`）。
6. **加速 matvec**：当 `n>=24 && bits<=20000` 或 `n>=100` 时，把 `A^{-1} mod q` 与 `A` 预归约到 `np ≈ bits/58` 个素数（`dixon_mm_init:411-453`），每步用 `flint_parallel_do` 在素线上并行（`dixon_mm_mul:481-490`）。
7. **多模求解**（`solve_multi_mod_den.c`）：一次批量归约 `MM_BATCH=32` 个素数（`:135`），批大小从 1 几何增长（`:211`, `:327`），每素数的 `nmod_mat_solve` 并行（`:316-323`），只保留解向量（`res[i]`），**只在重构尝试时才做一次全局 CRT**（`:220`, `:265`），避免 O(#primes²) 的 CRT。

调参表 `flint_fmpz_mat_solve_tuning`（`solve_dixon_den.c:41-49`）：`mul_quad=0.8, mul_C=64, nmod_op=2, comb_op=2, switch_factor=2, probe_frac=0.1, blind_steps=8`；另有 `warmup=8`（`:742`）、`den_margin=16`（`:725`, 失败后倍增 :1286-1287）、`ieff<=8` 时允许"盲试"（`:1264-1269`）、失败后退避 `next_full = i + max(1, ieff/4)`（`:1290`）。
预计算逆的阈值：模数 ≥ 16384 bit 才用 `fmpz_preinvn`（`:107`）。

#### 4.6.4 rref / nullspace / fill-in

- `rref_fflu`：先 `fflu` 得行阶梯，再**自下而上用精确除法**把非主元列消成约化形（`src/fmpz_mat/rref_fflu.c:57-72`），最后把主元列置 `den`/0（`:75-84`）。
- `rref_mul`：用 **16 bit 素数**（`1<<16`，`src/fmpz_mat/rref_mul.c:137`）在 Z/p 上 `nmod_mat_lu_with_pivots`，再构造证书：解 `B·E2 = den·C`，验证 `is_in_rref_with_rank`，并检查**非主元行乘零空间基 `F·D == 0`**（`rref_mul.c:65-98`）。16 bit 是为了"小素数不太可能坏 + 模运算短"（注释 `:135-136`）。若 `rank == ncols` 直接返回单位阵（`:150-155`）。
- `nullspace`：调 `rref`，再按主元/非主元列直接读系数，非主元列放 `-den`（`src/fmpz_mat/nullspace.c:29-68`）。**没有独立的零空间算法，也没有 fill-in 控制**。
- fill-in 问题的实质：`fflu`/`rref_fflu` 用 `find_pivot_any`，遇到零元才换列；`nmod_mat_lu` 用 `nmod_mat_lu_with_pivots` 的 Markowitz 式*局部*选主元（`nmod_mat/ple.c` 有 PLE），但仍是稠密存储。**全库无 AMD/Markowitz 排序、无稀疏矩阵类型**：`rg -i "markowitz|minimum degree|fill-in"` 在 `src/` 下无实现命中。

### 4.7 fmpz_mod_mat 与 nmod_mat 的模运算路径

| 操作 | `nmod_mat`（Z/p） | `fmpz_mod_mat`（Z/n，n 可为大整数） |
| --- | --- | --- |
| mul | SIMD 内核分档：`n<=255 → u8`；`<=2^52` 且形状够 → `u52/u32/fp50/k52`；单线程 Strassen ≥768；BLAS 1-pass cutoff 256（`src/nmod_mat/mul.c:240-663`，`impl.h:131-166`，`flint-mparam.h:135-143`） | `fmpz_mat_mul` 后 `_fmpz_mod_mat_reduce`（`src/fmpz_mod_mat/mul.c:14-19`；`src/gr/fmpz_mod.c:1071-1082`）——**完全不走 nmod 快速内核** |
| lu | `n<=3 || (bits>28 && n<=7) → classical`；否则按 `lu_rec_cutoff(bits)`（96/192/64/48/128）选 delayed 或 recursive（`src/nmod_mat/lu.c:24-55`） | `gr_mat_lu_classical`（n<8）/`gr_mat_lu_recursive`（n≥8）（`src/gr/fmpz_mod.c:1084-1093`） |
| det | n≤4 显式 2×2/3×3/4×4 展开；n≤8 Berkowitz；否则素数模走 LU、非素数走 Howell（`src/nmod_mat/det.c:112-152`） | n≤4 cofactor；否则 `gr_mat_det_lu`，遇不可逆元回退 `gr_mat_det_berkowitz`（`src/gr/fmpz_mod.c:1095-1108`） |
| solve | `nmod_mat_solve` → LU + tril/triu（`src/nmod_mat/solve.c`） | `gr_mat_nonsingular_solve_lu`（`src/fmpz_mod_mat/solve.c:18-26`） |
| rref | `nmod_mat_lu_with_pivots` + 三角解回代（`src/nmod_mat/rref.c:17-85`） | 走 gr 通用实现 |
| nullspace | PLE 分解后由 `nmod_mat_ple_nullspace` 直接产出（`src/nmod_mat/nullspace.c:26-36`） | `gr_mat_nullspace_no_resize`（`src/fmpz_mod_mat/nullspace.c:18-25`） |
| charpoly | n>8 Danilevsky，否则 Berkowitz（`src/gr/nmod.c:1787-1796`） | n≥16 Danilevsky，否则 Berkowitz（`src/gr/fmpz_mod.c:1111-1119`） |

延迟归约是 `nmod_mat` 性能的核心：`lu_classical_delayed` 先用"未归约界 `(n-1)^2·min(m,n) < 2^32`"判断能否把中间值攒到半字/整字（`src/nmod_mat/lu_classical_delayed.c:26-38`），每列最后统一 `n_mod_lemire` 或 `n_mod_barrett` 一次（`:48-58`, `:86-95`）。

---

## 5. 无状态数据流图与 CPU/GPU 切分

### 5.1 通用模算法流水线（对 GCD 与矩阵求解同构）

```
                 ┌───────────────────────────────[CPU-控制]───────────────────────────────┐
                 │ 选算法：mpoly_gcd_info_t 代价模型 / n 与 bits 阈值表 / 素数生成策略      │
                 └───────────────────────────────┬─────────────────────────────────────────┘
                                                 v
   A,B ∈ Z[x]  ──[CPU-控制] 去 content / 归一化 / deflate / 选主变量 / 计算 bound ──> (A,B,bound)
                                                 │
                                                 v
                 ┌────────────────[传输] 一次性把 A,B 归约到全部素数（fmpz_comb 树）────┐
                 │  fmpz_mat_multi_mod_ui / fmpz_multi_mod_ui：每元素 O(#p) 乘加          │
                 └───────────────────────────────┬─────────────────────────────────────────┘
                                                 v
    ┌────────────────────[GPU-数据并行] 二维网格：prime × 行块 ─────────────────────┐
    │  对每个素数 p_j 独立：                                                       │
    │    nmod_mat_lu_with_pivots(A_j) / nmod_mat_solve / nmod_mat_mul              │
    │    nmod_mpolyn_gcd_brown_smprime(A_j,B_j) 或 Zippel 模像 + Vandermonde 解     │
    │  写出：X_j（解/residue 矩阵）、或多个因子 F_j[i]                               │
    └───────────────────────────────┬──────────────────────────────────────────────┘
                                    v
                 ┌──────────────[传输] 回传 X_j / 每素数的 residue 块 ───────────────┐
                 └───────────────────────────────┬──────────────────────────────────┘
                                                 v
       ┌────────────[CPU-控制] 跨模判据（每轮一次同步点）────────────┐
       │  Zippel: changed? coeffbits > bound? 支撑集外新项?          │
       │  Brown : deg(像) vs 当前界? 2·min(...) < modulus?           │
       │  矩阵   : 探针 s 是否可重构? 证书 n‖A‖·2^b + den‖B‖ < m?    │
       └───────────────┬──────────────────────────┬───────────────────┘
            未完成     │                          │ 完成/可验证
                       v                          v
     ┌────────[CPU-控制] 取下一个素数、改 betas/alpha ────┐   ┌─[CPU-SIMD] CRT 合并────────┐
     │  （Brown：度数变小则丢弃全部已 CRT 结果重来）      │   │ fmpz_multi_CRT_ui（comb 树）│
     └───────────────┬──────────────────────────────────┘   └───────────┬─────────────────┘
                     └──────────────> 回到 GPU 批 ──────────────────────┤
                                                                        v
                                            ┌──[CPU-控制] 去 content / 试除 / 有理重构 / 证书─┐
                                            │ 成功 -> 输出；失败 -> 回 "取下一个素数"        │
                                            └─────────────────────────────────────────────────┘
```

### 5.2 标签化：每一步该放哪

| 步骤 | 标签 | 源码证据 |
| --- | --- | --- |
| 去 content、deflate、选主变量、算 bound | `[CPU-控制]` | `gcd_brown.c:114-137`；`gcd_algo.c:1712-1739` |
| 代价模型选算法、perm 排序 | `[CPU-控制]` | `mpoly/gcd_info.c:235-660` |
| A、B 归约到 N 个素数 | `[传输]`+`[CPU-SIMD]`（`fmpz_multi_mod_ui`，`fmpz_comb`） | `fmpz_mat/multi_mod_ui.c:68-83` |
| 每素数 LU / 三角解 / 矩阵乘 | **`[GPU-数据并行]`**（最理想的一段） | `solve_multi_mod_den.c:104-109`，`nmod_mat/mul.c:495-600` |
| 每素数 nmod mpoly GCD 的**内层稠密算术**（乘法、除法、gcd 单变量） | `[GPU-数据并行]`，但受多项式结构影响，需先转 CSR | `nmod_mpoly/gcd.c:1642-1656`；`nmod_poly/gcd.c:62-74` |
| Zippel 逐段 Vandermonde 解 / 小 rref（l×(l+n)） | `[GPU-数据并行]`（批量小矩阵，天然适合） | `nmod_mpoly_factor/gcd_zippel.c:344-422`；`n_poly/zippel_helpers.c:273-330` |
| 插值收敛判据（changed / coeffbits / 度数比较） | **`[CPU-控制]`**（跨模标量状态，必须回 CPU） | `fmpz_mpoly_factor/interp.c:82-116`；`gcd_zippel.c:227-236` |
| CRT 合并 | `[CPU-SIMD]`（可向量化，但只在每轮一次） | `fmpz_mat/multi_CRT_ui.c:57-63` |
| 试除 / 有理重构 / 证书 | `[CPU-控制]`（大整数除法、连分数） | `fmpz_mpoly_factor/gcd_zippel.c:241-242`；`solve_dixon_den.c:296-390` |
| 探针 `s = u·x`、`den` 更新 | `[CPU-控制]`（标量、O(n·cols)） | `solve_multi_mod_den.c:196-205`, `354-360` |

### 5.3 GPU 化的第一刀

**切在 `nmod_mat` 的"批量素数 × 行块"层，而不是多变量 GCD 高层。** 理由与做法：

1. **数据已经是目标形态**：`nmod_mat` = 头 + `ulong` 行主序（§2.3），批量后就是 `(np, n, n)` 三维 buffer；每素数的 `nmod_t` 是 3 个标量，可放 constant buffer。
2. **可并行性在源码里已被确认**：`mm_solve_worker` 每素数一个任务、写自己的 `Xbatch[k]`（`solve_multi_mod_den.c:104-109`）；`dixon_mm_mul_worker` 同构（`solve_dixon_den.c:471-476`）；`_charpoly_mod_worker` 每素数一个 charpoly（`charpoly_modular.c:31-53`）。跨素数**没有任何数据依赖**。
3. **第一步只替换最内层 kernel**：`nmod_mat_mul`（批量小矩阵乘）与 `nmod_mat_lu_with_pivots`（批量行阶梯）。前者无分支、访存规则，是最容易 port 到 WGSL 的；后者有选主元分支，建议先保持 CPU，仅把 `eliminate` 的内层循环（`a(i,j) -= f·a(row,j) mod p`）搬到 GPU，主元选择留在 CPU（每列一次同步）。
4. **同步点 = 每轮一次**：所有判据（探针、changed、度数比较）都只需要 O(1)/O(#primes) 的标量，回传代价可忽略；因此可以设计成 "一次 dispatch 处理一批素数 → 一次小回传 → CPU 决定下一批"。**不要**试图在 GPU 上做整条多模求解循环，因为素数个数本身依赖 CPU 侧的证书判定（`solve_dixon_den.c:869-1027` 的策略树全是控制流）。
5. **瓶颈预判**：①`fmpz → ulong` 的归约（`fmpz_comb` 逐元素，`multi_mod_ui.c:68-83`）在输入很大时会成为主导，应在 GPU 上做"每素数一次取模"的并行归约（Karatsuba/Barrett 预计算）；②CRT 回合并（`fmpz_multi_CRT_ui`）在素数多、维度大时是纯 O(#p·n²) 大整数乘加，也是可 GPU 化的；③`nmod_mat_lu` 的选主元分支是 Amdahl 上限，功能上必须留 CPU 或做"无主元 + 事后证书"（FLINT 的 `rref_mul` 证书思路正好可复用，`fmpz_mat/rref_mul.c:65-98`）；④Zippel 的 `nmod_mat_rref` 规模是 `l×(l+n)`，l 通常只有几十，**batch size 太小**，更适合"一次 dispatch 处理多个 (s, prime)"。
6. **不能搬的部分**：`mpoly_gcd_info` 决策、`_set_estimates` 的随机单变量 GCD、Brown 的"度数不匹配则丢弃重来"、Hensel 的 `mu` 枚举、因式分解的 lcc/LLL，全部是控制流与其依赖的小整数状态，必须留 CPU。

---

## 6. 可复用常数、素数表与魔数

> 64 位平台：`FLINT_BITS = 64`，`SMALL_FMPZ_BITCOUNT_MAX = 62`，`NMOD_MAT_OPTIMAL_MODULUS_BITS = 59`，`UWORD_MAX_PRIME = 18446744073709551557`。

| 用途 | 值 | 位宽 | 来源 `path:line` | 备注 |
| --- | --- | --- | --- | --- |
| fmpz 小整数上限 | `2^62 − 1` | 62 | `src/flint.h.in:468, 471-472` | `COEFF_MAX`；超过即转 `mpz` |
| fmpz tag 判定 | `(x>>62)==1` | 2 | `src/flint.h.in:478` | `COEFF_IS_MPZ` |
| 模矩阵最优素数位宽 | `FLINT_BITS−5 = 59` | 59 | `src/nmod_mat.h:431` | `NMOD_MAT_OPTIMAL_MODULUS_BITS` |
| 模矩阵转置乘 cutoff | 20 | — | `src/nmod_mat.h:418` | `NMOD_MAT_MUL_TRANSPOSE_CUTOFF` |
| nmod_mat tiny 上限 | 3（实现内可到 8） | — | `src/nmod_mat/impl.h:238`；`mul.c:173` | `NMOD_MAT_MUL_TINY_MAX` |
| nmod_mat rows 路径上限 | 8（有 u52）/ 4（无） | — | `src/nmod_mat/impl.h:141-145` | `_nmod_mat_mul_rows_simd` |
| nmod_mat cols 路径上限 | 8（u52）/ 4（fp） | — | `src/nmod_mat/impl.h:131-138` | `_nmod_mat_mul_cols_simd` |
| SIMD 最小维度 | 8 | — | `src/mpn_extras/generic/flint-mparam.h:135` | `FLINT_NMOD_MAT_MUL_SIMD_MIN_DIM` |
| BLAS 单 pass cutoff | 256（1 线程与多线程） | — | `flint-mparam.h:136-137` | `..._BLAS_1PASS_CUTOFF(_MT)` |
| SIMD Strassen cutoff | 768 | — | `flint-mparam.h:138` | 仅单线程 |
| u52 最小位宽 / 最小 k | 31 / 12 | — | `flint-mparam.h:139, 151` | `U52_MIN_BITS`, `U52_MIN_K` |
| k52 最小位宽 | 33 | — | `flint-mparam.h:141` | |
| fp50 u32 区间 | k∈[1,3]（AVX2）/[1,1]（AVX512/NEON） | — | `flint-mparam.h:160-164` | |
| nmod_mat 乘法回退 cutoff | 400（mod<2048）/ 200 | — | `src/nmod_mat/mul.c:653-655` | classical vs Strassen |
| nmod_mat LU 递归 cutoff | 96/192/64/48/128（按 bits≤2/≤29/≤30/≤52/其它） | — | `src/nmod_mat/lu.c:24-37` | IFMA 与 NEON 各一套 |
| nmod_mat LU 微小 cutoff | n≤3，或 bits>28 时 n≤7 | — | `src/nmod_mat/lu.c:46` | classical |
| fmpz_mat det 阈值 | 5 / 25 / 60 | — | `src/fmpz_mat/det.c:24-38` | cofactor / Bareiss / modular |
| fmpz_mat det 稳定位宽 | 100 bit | 100 | `src/fmpz_mat/det_modular_given_divisor.c:113` | 未证明时提前返回 |
| fmpz_mat solve 阈值 | 3 / 15 / `2·cols ≥ n` | — | `src/fmpz_mat/solve.c:23-30` | Cramer / fflu / multi_mod / Dixon |
| fmpz_mat rref 阈值 | 3,2,20,100,80 | — | `src/fmpz_mat/rref.c:21` | fflu vs mul 的判据 |
| fmpz_mat rank 阈值 | 30 / 25 | — | `src/fmpz_mat/rank.c:28-33` | small / fflu / rref |
| fmpz_mat charpoly 阈值 | n≤8；或 n<bitcount(bits) | — | `src/fmpz_mat/charpoly.c:82-88` | Berkowitz vs modular |
| charpoly 模法素数位宽 | `FLINT_BITS−1 = 63` | 63 | `src/fmpz_mat/charpoly_modular.c:66` | `pbits` |
| rref_mul 素数 | `2^16` | 16 | `src/fmpz_mat/rref_mul.c:137` | 加证书 |
| 多模素数个数公式 | `1 + ceil((bits−63+58)/58)` | — | `src/fmpz_mat/mul_multi_mod.c:57` | `num_primes` |
| 多模首个满位素数 | `2^62`、`2^59` | 62/59 | `mul_multi_mod.c:53, 58, 65` | 依 bits 选 |
| Dixon 初始素数 | `2^30` | 30 | `src/fmpz_mat/solve_dixon_den.c:1458` | 长提升后换 2^59（`:1050-1057`） |
| Dixon kexp 门限 | bits<150 → k=1 | — | `solve_dixon_den.c:1417-1421` | `k=bits/(50+bits/150)` 或 `bits/58` |
| Dixon 探针域 | 权重 `<2^4`，margin 30 bit | 4/30 | `solve_dixon_den.c:824, 529` | 2^-30 假阳性 |
| Dixon 盲试 / 预热 | `ieff≤8` / `warmup=8` | — | `solve_dixon_den.c:1264, 742` | |
| Dixon 分母余量 | 16 bit，失败倍增 | 16 | `solve_dixon_den.c:725, 1286-1287` | |
| Dixon 二进制计数器层数 | 64 | — | `solve_dixon_den.c:716` | `DIXON_MAX_LEVELS` |
| Dixon 调参常数 | `0.8, 64, 2, 2, 2, 0.1, 8` | — | `solve_dixon_den.c:41-49` | mul_quad, mul_C, nmod_op, comb_op, switch_factor, probe_frac, blind_steps |
| Dixon 多模 matvec 门限 | `n≥24 && bits≤20000` 或 `n≥100` | — | `solve_dixon_den.c:1399-1403` | `_fmpz_mat_solve_dixon_use_mm` |
| 求解最小工作/线程 | `1,000,000` | — | `src/fmpz_mat.h:368` | `FMPZ_MAT_SOLVE_MIN_WORK_PER_THREAD` |
| CRT 最小工作/线程 | `1024` | — | `src/fmpz_mat.h:410` | `FMPZ_MAT_CRT_MIN_WORK_PER_THREAD` |
| 多模求解批大小 | 32（从 1 倍增） | — | `src/fmpz_mat/solve_multi_mod_den.c:135, 211, 327` | `MM_BATCH` |
| 多模求解探针间隔 | `max(i/16,1)` | — | `solve_multi_mod_den.c:238` | |
| 多模求解分母余量 | 16 bit | 16 | `solve_multi_mod_den.c:142, 282-283` | |
| 单变量因子的度数上限 | 100 | — | `src/fmpz_mpoly_factor/gcd_algo.c:793` | `UNIVAR_DIVISOR_MAX_DEG` |
| gcd 随机估计重试 | 10 | — | `gcd_algo.c:288` | |
| gcd 估计忽略阈值 | `len/4096`，下限 9999 | — | `gcd_algo.c:269-270` | |
| gcd PRS 主变量打分上限 | `2^24` | 24 | `gcd_algo.c:1058` | `best_score` |
| Brown 初始素数 | `2^63` | 63 | `src/fmpz_mpoly_factor/gcd_brown.c:149` | |
| Brown 高度界 | `2·γ·max‖·‖∞` | — | `gcd_brown.c:132-137` | |
| Zippel 初始素数 | `2^63` | 63 | `src/fmpz_mpoly_factor/gcd_zippel.c:112` | |
| Zippel 象数 | `1+min(deg_xvar)+deg γ` | — | `src/nmod_mpoly_factor/gcd_zippel.c:660` | |
| Zippel 重试计数 | 10 / 3 / 3 | — | `nmod_mpoly_factor/gcd_zippel.c:242-244` | betas / underdetermined / exceeded |
| Zippel 提升重试 | 3 | — | `nmod_mpoly_factor/mpoly_hlift_zippel.c:673` | `zip_fails_remaining` |
| Hensel alpha 位宽上限 | `FLINT_BITS/2 = 32` | 32 | `src/fmpz_mpoly_factor/gcd_hensel.c:106` | |
| Hensel mu 尝试数 | 10 | — | `gcd_hensel.c:250` | Calkin–Wilf |
| Hensel 因子数分档 | 2 / <20 / ≥20 | — | `mpoly_hlift.c:515-520` | quartic2 / quartic / quintic |
| 因式分解双变量稠密判据 | `(d0+1)(d1+1) ≤ 400` 或 `len ≥ 0.2(d0+1)(d1+1)` | — | `src/fmpz_mpoly_factor/factor.c:178-179` | |
| Z 分解 alpha 模数 | 从 5 起，>10 停止 | — | `factor.c:227, 236` | |
| Z 分解见证象数 | 3 | — | `factor.c:270` | |
| Z 分解密度门限 | 0.002 / 0.04 | — | `factor.c:319, 323` | Wang vs Zippel 排序 |
| Z/p 分解密度门限 | 0.005 / 0.001 | — | `src/nmod_mpoly_factor/factor.c:472, 503` | Wang/Zippel、smprime/lgprime |
| Zippel 因式分解 alpha 起始位宽 | 10（上限 `FLINT_BITS/2`） | 10 | `src/fmpz_mpoly_factor/irred_zippel.c:737, 747` | |
| 因式分解素数起始 | `2^62` | 62 | `irred_zippel.c:738` | 且偏好 `p ≡ 1 mod 4`（`:933-940`） |
| 因式分解指数安全界 | `bitcount(deg) < FLINT_BITS/3` | ~21 | `irred_zippel.c:866` | 超界返回 -1 |
| 因式分解高度界 | `2·bound+1` | — | `irred_zippel.c:879-880` | `facBound` |
| 提升素数幂次数 | `L = ceil(log_p(facBound))` | — | `irred_zippel.c:1021` | |
| lcc 重试 | 4 | — | `irred_zippel.c:671` | `kfails_left` |
| gcd 选择 Zippel2 的密度条件 | `mvars·(dA+dB) < 1` 或 `t2 < 0.01·tb` | — | `src/fmpz_mpoly_factor/gcd_algo.c:1944-1945` | |
| Brown 线程划分 | `min(deflate_deg)/8`，`(lenA+lenB)/1024` | — | `src/nmod_mpoly/gcd.c:1599-1600` | 只并行外层主变量 |
| Z/p 大素数 gcd 密度门限 | 0.08 / 0.05 / 0.001 / `len/64` | — | `src/fmpz_mod_mpoly_factor/gcd_algo.c:1624, 1646, 1654` | Brown/Hensel/Zippel2 排序 |
| NTT/Fourier 素数 | 未在模 GCD 路径使用 | — | — | `fft_small` 用于整数乘法（`src/fft_small/`），与本题无关 |
| Montgomery/Barrett 常数 | 每模数预计算 `ninv`, `norm`，另有 `n_barrett_precomp_preinv`, `n_lemire_precomp_preinv` | — | `src/nmod_mat/lu_classical_delayed.c:37-38`；`src/flint.h.in:442-448` | |
| 哈希常数 | `hash = (hash<<1) + (hash>>63)`（列分区用） | — | `src/fmpz_mat/col_partition.c:40-42` | 用于 van Hoeij 的列去重 |

**没有找到的常数**：NTT 长度上限、Montgomery R² 常数、monomial hash 种子、固定素数表——FLINT 的模算法**不预置素数表**，全部用 `n_nextprime(p, 0/1)` 现场生成（`src/ulong_extras.h:856`）。

---

## 7. 对 Zym 的可操作建议

### 7.1 可直接照搬的设计

```rust
/// 一次 batch 的素数集合 + 每素数模上下文（对应 nmod_t 数组）
pub struct PrimeBatch { pub primes: Vec<u64>, pub ninv: Vec<u64>, pub norm: Vec<u32> }

/// 与 nmod_mat_struct 完全同构的 SoA：批内所有矩阵拼成一块连续 buffer
pub struct ModMatBatch {
    pub data: Vec<u64>,      // layout: [prime][row][col], len = np*r*c
    pub np: usize, pub r: usize, pub c: usize, pub stride: usize,
}

/// 与 mpoly_ctx_struct 同构：指数打包 + LUT
pub struct MonomialCtx { pub nvars: u32, pub nfields: u32, pub ord: Ord, pub words_per_exp: [u8; 64] }

/// 与 fmpz_mpoly_struct 同构：系数/指数双数组；GPU 上传前断言 coeffs 全为 immediate
pub struct MpzPoly { pub coeffs: Vec<i64>, pub exps: Vec<u64>, pub bits: u32 }

/// Zippel / Brown 的代价模型（纯浮点，可直接移植）
pub struct GcdCost { pub te: f64, pub tg: f64, pub ta: f64, pub tb: f64, pub density_a: f64, pub density_b: f64 }

/// 每轮跨模判据：所有判据都是标量/小向量，一次回传即可
pub enum Continue { Yes, Reset, Done }
```

- **照抄 `mpoly_gcd_info_t` 的 SoA + 单 arena 布局**（§2.6）：一次分配，所有数组等长 `nvars`，对 Rust 就是 `Vec<u64>` + 若干 `Range<usize>` 视图。
- **照抄"marks"压缩**（`src/mpoly/fill_marks.c:14-65`）：按主变量把项分成连续段，之后所有求值/插值/块线性代数都在段上做。这是把稀疏多项式变成"CSR"的最小改动，直接在现有 `exps/coeffs` 数组上算 marks，**零拷贝**。
- **照抄同步点设计**：每轮 GPU dispatch 只产出"每素数小结果"，CPU 侧用 O(1) 判据决定是否继续（§5.1）。对应 Rust：`loop { dispatch_batch(); let c = reduce_probe(); match c { ... } }`。
- **照抄"探针 + 证书"**（`solve_dixon_den.c:296-390`）：Zym 的多模求解一定要有"提前终止"路径，否则素数个数按最坏界走，浪费 2× 以上。

### 7.2 必须避开的坑

1. **不要照抄 `fmpz` 的 per-coefficient 堆分配**。`fmpz` 数组一旦有元素超 62 bit 就退化（§2.1）。Zym 若在 CPU 侧用 `i64`/`SmallBig` 混合，务必保持"整块要么全 immediate、要么转成独立大整数 slab + 索引"，否则 GPU 传输会变成指针追逐。
2. **不要以为 `fmpz_mod_mat_mul` 是快速模乘**（`src/fmpz_mod_mat/mul.c:14-19`）。Zym 的 Z/n 矩阵若要性能，必须走 `nmod_mat` 的 SIMD 路径（模数 < 2^52）或自己做 `fmpz_mat_mul + reduce` 的两段式，不能期望 `fmpz_mod_mat` 给你好处。
3. **不要在不透明模数上调用 `nmod_mat_det`/`nmod_mat_lu`**：`nmod_mat_det` 对非素数模数改走 Howell 形式（`src/nmod_mat/det.c:145-149`），语义与性能都与素数情形不同；`nmod_poly_gcd` 在非素数模数下会 `flint_throw(FLINT_IMPINV)`（`src/nmod_poly/gcd.c:258-259`）。Zym 的"多模"必须显式维护"这批模数是素数"的类型状态。
4. **不要指望 CRT 增量成本可忽略**：`solve_multi_mod_den` 特意"只在重构时做一次全局 CRT"（`solve_multi_mod_den.c:111-119`），并把 residues 原样保留；若每加一个素数就 CRT 一次，成本是 O(#p²)。Zym 的 GPU 版必须同样设计成"residues 常驻 device，CRT 只做一次（或按树归并）"。
5. **Brown 的"度数不匹配即丢弃"不可省**：它保证 CRT 的对象始终是"已确认度数"的候选（`gcd_brown.c:198-215`）。GPU 批量化时如果允许多个候选度数并行推进，状态会爆炸；更稳妥的是"先跑一个探针素数定度数，再批量"。
6. **多变量 GCD 的 `Gmarks` 一旦固定，新增支撑项必须整组作废**（`nmod_mpoly_factor/gcd_zippel.c:309-310` → `goto next_betas`）。这条约束对 GPU 化意味着：**支撑集必须每轮从 CPU 广播下来**，不能在设备上自行扩张。

### 7.3 GPU 化第一步与瓶颈预判

- **第一步**：只替换 `nmod_mat_mul`（批量、无分支）+ `nmod_mat_lu` 的消除内层（`eliminate` 循环）+ `_nmod_zip_vand_solve`（每段一个小 Vandermonde，O(n²)）。这三处都有明确源码边界（`src/nmod_mat/mul.c:495-600`、`src/nmod_mat/lu_classical_delayed.c:97-140`、`src/n_poly/zippel_helpers.c:273-330`），且输出格式与 CPU 版逐字节兼容，便于 A/B 对比。
- **瓶颈预判（按影响排序）**：①`fmpz → ulong` 归约（`fmpz_multi_mod_ui` 逐元素、`fmpz_comb` 深度 log #p）——输入位数越大越主导；②CRT 回合并（`fmpz_multi_CRT_ui`）——素数多时 O(#p·n²) 大整数乘加；③`nmod_mat_lu` 的选主元分支——必须留 CPU，构成 Amdahl 上限，除非采用"无主元 + `F·D==0` 证书"（`src/fmpz_mat/rref_mul.c:77-98` 可复用）；④Zippel 的小 rref 批（l 通常几十）——单批太小，必须"多 (段, 素数)"打包才有占用率。
- **CPU 必须保留**：算法选择（`gcd_algo.c:1903-1965`）、Brown 度数判定、Hensel `mu` 枚举与 lcc/LLL、因式分解的 compression/perm 决策、所有 `n_nextprime` 素数生成。这些在源码里都是"读全局状态再分支"的形态，没有数据并行度。

---

## 8. 未解问题与源码缺口

1. **`nmod_mpolyl_gcd_zippel_smprime` 的完整调用链未逐行读完**（`src/nmod_mpoly/gcd.c:1238-1380` 的 `_try_zippel2`）。已确认它走 `nmod_mpolyl_gcd_zippel_smprime`（`:1355`），但其内部（`src/nmod_mpoly_factor/` 或其他 `nmod_mpoly` 目录）的实现细节未全部核对；`nmod_mpolyl_gcd_zippel_lgprime` 的分界条件（我推测是模数 < 2^32 与否）未在源码中确认。
2. **`n_polyu3_mod_hlift` / `n_bpoly_mod_pfrac` 的实现**（被 `nmod_mpoly_hlift_zippel` 与 Z 侧 pfrac 调用）未读，因此"多因子 Zippel 提升"的精确复杂度只有结构级结论（O(因子数 × 象数 × 段数)），没有常数。
3. **`fmpz_mpoly_factor_lcc_kaltofen` 的 LLL 参数与失败判定**只读了入口与 `_try_lift`（`src/fmpz_mpoly_factor/lcc_kaltofen.c:203-394`），未读完整的短向量格构造，因此"何时 lcc Wang 会失败"没有量化。
4. **`det_modular_given_divisor` 的 `_fmpz_mat_certify_singular_lu_mod_p`**（`src/fmpz_mat/solve_dixon.c:69` 附近引用）的具体证书构造未读——只知道它"用精确核向量证明奇异，成功当且仅当 mod p 秩等于真实秩"。
5. **`nmod_mat` SIMD 内核的实际吞吐**（u32/u52/fp50/k52 的每周期乘加数）需要跑基准才能确认；本报告只引用源码注释里的相对倍数（`src/nmod_mat/impl.h:147-196`、`src/nmod_mat/mul.c:422-600` 的注释），这些是作者在 Zen 4 / Ice Lake / Apple M4 上的测量，不是本机数据。
6. **Hensel 提升"提前终止"的完整条件**：`fmpz_mpoly_hlift` 的 quartic 族只有"tdeg 超界返回 0"和"最后 divides 验证"，没有"中途证明已完成"的路径；`_hlift_quintic` 有 `e==0` 提前退出。这是否意味着 quartic 族在所有成功用例上都要跑满 `degs[m]` 层，需要读 `mpoly_pfrac.c` 才能确认（未读）。
7. **`mpoly_compression` 的 `is_irred` 判据**（`src/mpoly/compression.c`）未读源码，只知道它在 `_factor_irred` 入口可用于跳过整个分解（`factor.c:473-479`）。
8. **Zym 侧未验证**：本报告没有在 Zym 仓库中搜索是否已有对应模块（`docs/research/` 目前只有 `BRIEF.md`），因此"哪些结论已被其他报告覆盖"未知。
