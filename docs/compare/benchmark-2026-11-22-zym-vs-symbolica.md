# zym vs Symbolica 性能对比 — 修复后同会话复测

> **日期**：2026-11-22（同会话：全量套件 + 隔离 best-of-5 + 内存/泄漏审计）
> **主机**：AMD Ryzen 7 8845H（16 逻辑核 / 8 物理核），16 GiB，WSL2 Linux 6.18.58.1
> **参考库**：Symbolica 3.0.2（本 harness 单线程）、FLINT 0.9.0、SymPy 1.14.0、SymEngine 0.15.0、NumPy 2.3.5、gmpy2 2.3.2
> **数据**：`benchmarks/compare/results-zv1/`、`results-zv1-isolated/`、`verification.md`、`scorecard.tsv`、`flags.tsv`、`zym_vs_symbolica.md`
> **校验和**：**792 条记录 / 171 组 / 0 mismatches / 0 unverified**（`verification.md`）

---

## 0. 一页结论

1. **复测全绿。** 18/18 门禁通过；校验和 0 不一致；30 条 managed 泄漏审计全部 `base_big_delta=0`；`cargo test` / `check`（0 warning）/ `fmt` / wasm32 / `p0_arena_intern` 零分配全部 PASS；136 个内核文件哈希无变化（本次测量没有改库代码）。
2. **公平对比（zym-1t vs Symbolica，单线程）**：61 个 (用例, 参数) 对中 **32 个 zym 更快**，几何平均 **0.772×**（即 zym 平均快 23%）。但两类工作负载方向相反：
   - **旧有 / Phase 4**：几何平均 **0.434×**（22/33 更快）。JIT 快 2.6–25×，一元乘法快 1.8–16×，线性求解快 9×，稀疏模乘快 2.3–6.7×。
   - **Phase 5A/5B 新代数负载**：几何平均 **1.522×**（仅 10/28 更快）。`solve_poly_higher` / `factor_fp` / 实根隔离领先，但 **Z 因式分解、结式、判别式、`apart`/`together`/`factor_expr` 落后 3–9.5×**。
3. **并行优势**：zym 16t vs Symbolica 几何平均 **0.605×**（36/61 更快）。主要来自 JIT（25×）、Fateman（25× @d=20）、稀疏乘法（6.7×）、线性求解（9×）。
4. **修复的代价（以 Symbolica 为标尺、消除主机漂移）**：90 个对照几何平均 **1.059×**。**`factor_z` / cyclotomic_24 退化 3.25×**（1.55× → 5.12×），`rules_together` 1.6×、`rules_apart` 1.3–1.5×、`rules_factor_expr` 1.5×、`factor_mpoly` 1.25–1.43×。**`isolate_real_roots` 反而快 1.7×**（0.57–0.61×），说明泄漏修复本身有效。
5. **内存**：`audit_algebra_leak` 进程峰值 **8.59 MB**（修复前 6,794 MB，约 1/790）；`fateman_zp` 峰值 **35.48 MB**（≤45 MB）；`det_z` 9.58 MB、`factor_mpoly` 6.44 MB、`factor_z` 5.88 MB。

**一句话**：修复把正确性、泄漏和门禁全部清零，代价集中在代数路径（尤其 `factor_z` cyclotomic 3.25×）；面向 Phase 5C，最该先补的是 **Z 因式分解 / 结式 / 判别式 / 有理函数变换** 这 3–9.5× 的差距，以及刚出现的 cyclotomic 退化。

> **§8 指针**：23 个滞后 (用例, 参数) 对的逐项归因（S1–S7）、可回收差距与修复排序见 **§8**；复核更正汇总于 §8.11。

---

## 1. 协议、主机漂移与读数方式

| 漂移探针 | 毫秒 | 时间（UTC） |
|---|---:|---|
| start | 5.251315 | 2026-11-22T12:23:35Z |
| mid | 4.582255 | 2026-11-22T12:30:50Z |
| end | 3.689393 | 2026-11-22T12:47:17Z |

- 固定单线程工作量：2000 万次 LCG + 100 万次 u128 乘加。**本次会话开始时主机明显更慢**（5.25 ms vs 11-21 会话的 2.945 ms，约 1.8×），随后逐步恢复（end/start = 0.703）。
- 因此：**绝对时间不能与 11-21 的数字直接比较**；门禁与 zym/Symbolica 对比使用同窗口、隔离进程的 best-of-5；第 5 节的“修复代价”用 **ratio-of-ratios**（以 Symbolica 为标尺）消除漂移。
- Symbolica 在本 harness 中受许可证限制只能单线程，因此 **zym-1t 是公平列**；zym 16t 展示并行收益，不是同核对比。
- 全量套件每腿 171 条记录；隔离套件 7 个 tag × 23 个族 × 5 次 = 805 个进程。

---

## 2. 修复验证（P0 → 0）

| 修复项 | 复测结果 | 证据 |
|---|---|---|
| `solve_poly_higher` / `quartic_irreducible` | **正确**：`n=4; r0=-1.827090915285; r1=-1.338261212718; r2=0.209056926535; r3=1.956295201468`，与 Symbolica/SymEngine/SymPy 完全一致 | `results-zv1/verification.md`；本报告表 3 |
| `BigArena` 泄漏（12 个审计 op） | **全部为 0**：30 条 managed 行 `base_big_delta=0`；含 `isolate_real_roots` / `resultant` / `factor_univariate_z` / `factor_expr` / `apart` | `results-zv1/memory/audit_*.jsonl`；`scorecard.tsv` LEAK 段 |
| 进程峰值（泄漏的后果） | `audit_algebra_leak` **8.59 MB**（修复前 **6,794.22 MB**） | `results-zv1/memory/audit_algebra_leak.time` |
| 格式与工作区 | `cargo fmt --all --check` PASS；test / check(0 warning) / wasm32 / p0 零分配 PASS | `results-zv1/workspace.md` |
| 内核完整性 | 136 行哈希清单，`KERNEL_EDITS: none` | `results-zv1/kernel-hashes-before.txt`；`workspace.md` |

**校验和对比修复前**：全量 85 条 mismatch leg（82 条为比较策略伪差、3 条为 quartic）→ **本次 0 条**；未验证组 10 → **0**。`SPEC_DEFECT`（deg20 `maxres` 阈值）仍按文档化校准保留，未改任何基准值。

---

## 3. zym vs Symbolica：Phase 5A/5B 工作负载

| 用例 | 参数 | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | 校验 |
|---|---|---:|---:|---:|---:|---:|---|
| solve_poly_higher | `{"p":0,"variant":"quartic_irreducible"}` | 31.2 µs | 30.7 µs | 718.9 µs | 0.04× | 0.04× | verified |
| solve_poly_higher | `{"p":0,"variant":"cubic"}` | 15.1 µs | 15.2 µs | 282.8 µs | 0.05× | 0.05× | verified |
| factor_fp | `{"p":998244353,"variant":"deg20_p998244353"}` | 209.0 µs | 209.3 µs | 771.4 µs | 0.27× | 0.27× | verified |
| solve_poly_higher | `{"p":0,"variant":"quartic_factorable"}` | 13.6 µs | 13.4 µs | 46.8 µs | 0.29× | 0.29× | verified |
| isolate_real_roots | `{"p":0,"variant":"quintic"}` | 4.709 µs | 4.859 µs | 16.5 µs | 0.29× | 0.29× | verified |
| factor_fp | `{"p":998244353,"variant":"deg40_p998244353"}` | 513.7 µs | 507.3 µs | 1.42 ms | 0.36× | 0.36× | verified |
| factor_fp | `{"p":65537,"variant":"deg20_p65537"}` | 79.2 µs | 79.7 µs | 172.0 µs | 0.46× | 0.46× | verified |
| factor_fp | `{"p":65537,"variant":"deg40_p65537"}` | 421.5 µs | 408.6 µs | 842.9 µs | 0.48× | 0.50× | verified |
| isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 22.5 µs | 22.9 µs | 42.0 µs | 0.55× | 0.54× | verified |
| rules_collect | `{"p":0,"variant":"three_var_50"}` | 87.4 µs | 87.2 µs | 120.5 µs | 0.72× | 0.73× | verified |
| numerical_roots | `{"p":0,"variant":"deg20"}` | 36.7 µs | 37.6 µs | 31.5 µs | 1.19× | 1.17× | verified |
| numerical_roots | `{"p":0,"variant":"deg10"}` | 7.534 µs | 7.685 µs | 6.052 µs | 1.27× | 1.24× | verified |
| isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 122.6 µs | 125.4 µs | 89.1 µs | 1.41× | 1.38× | verified |
| rules_apart | `{"p":0,"variant":"a2"}` | 132.2 µs | 133.5 µs | 57.8 µs | 2.31× | 2.29× | verified |
| resultant_z | `{"p":0,"variant":"univar_deg8"}` | 4.438 µs | 4.418 µs | 1.453 µs | 3.04× | 3.05× | verified |
| discriminant_z | `{"p":0,"variant":"deg6"}` | 2.074 µs | 2.014 µs | 0.581 µs | 3.47× | 3.57× | verified |
| discriminant_z | `{"p":0,"variant":"deg8"}` | 3.296 µs | 3.216 µs | 0.922 µs | 3.49× | 3.57× | verified |
| rules_together | `{"p":0,"variant":"four_terms"}` | 71.7 µs | 71.4 µs | 20.2 µs | 3.53× | 3.54× | verified |
| factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 138.4 µs | 135.3 µs | 35.9 µs | 3.77× | 3.85× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 170.7 µs | 169.3 µs | 37.1 µs | 4.56× | 4.60× | verified |
| factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 815.6 µs | 830.2 µs | 162.3 µs | 5.12× | 5.03× | verified |
| factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 1.43 ms | 1.40 ms | 272.6 µs | 5.12× | 5.24× | verified |
| rules_apart | `{"p":0,"variant":"a1"}` | 316.3 µs | 314.5 µs | 46.8 µs | 6.72× | 6.76× | verified |
| factor_z | `{"p":0,"variant":"non_monic_prod"}` | 161.1 µs | 162.5 µs | 23.6 µs | 6.87× | 6.81× | verified |
| rules_factor_expr | `{"p":0,"variant":"x12_minus_1"}` | 262.5 µs | 260.2 µs | 35.0 µs | 7.44× | 7.51× | verified |
| resultant_z | `{"p":0,"variant":"bivar_deg5"}` | 163.1 µs | 159.5 µs | 18.0 µs | 8.86× | 9.05× | verified |
| rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 89.5 µs | 91.7 µs | 9.888 µs | 9.27× | 9.05× | verified |
| factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 177.4 µs | 176.3 µs | 18.6 µs | 9.46× | 9.51× | verified |

### 3.1 zym 领先

- **`solve_poly_higher`**：cubic **0.05×**（20× 快）、quartic_irreducible **0.04×**（23× 快）、quartic_factorable 0.29×。Symbolica 的闭式解走通用多项式根路径，zym 的 Cardano/Ferrari 路径在这个规模上明显更轻。
- **`factor_fp`**：0.27–0.48×（2.1–3.7× 快），deg40 也一样。
- **`isolate_real_roots`**：quintic 0.29×、wilkinson_8 0.55×。
- **`rules_collect`**：0.72×。

### 3.2 zym 落后

- **`rules_factor_expr`**：7.4–9.3×；**`factor_z`**：4.56×（SD3）、5.12×（cyclotomic_24 / SD4）、6.87×（非首一乘积）；**`factor_mpoly`**：3.77×（bivar）、9.46×（trivar LCC）。这一组是当前最大的代数差距。
- **`resultant_z`**：3.04×（一元）、8.86×（二元）；**`discriminant_z`**：3.47–3.49×。
- **`rules_apart`**：2.31×（a2）、6.72×（a1）；**`rules_together`**：3.53×。
- **`numerical_roots`**：1.19×（deg20）、1.27×（deg10）——接近但仍落后。

### 3.3 读数注意

- `isolate_real_roots` 的 zym 计时**不含**把区间细化到 2^-24 的工作（note 明确写 "untimed"），而 Symbolica/FLINT 的 note 包含 exact bisection。因此 0.29–0.55× 的领先被高估；deg12_mixed 即使带着这个优势仍落后 1.41×（且区间中点相差 1.3e-8，在 1e-6 容差内）。
- `numerical_roots` 的 `maxres` 仍是 informational；deg20 的 1e-10 原始目标在 f64 下不可达，已按 `SPEC_DEFECT` 校准为 1e-8（numpy 1e-7），未改任何输出值。

---

## 4. zym vs Symbolica：旧有 / Phase 4 工作负载

| 用例 | 参数 | zym 16t | zym 1t | Symbolica | 1t/Sym | 16t/Sym | 校验 |
|---|---|---:|---:|---:|---:|---:|---|
| ac_replace_sum | `{"hits":0,"rule":"pow","terms":1000}` | 0.030 µs | 0.030 µs | 126.4 µs | 0.00× | 0.00× | verified |
| jit_eval_large_dag | `{"phase":"compile","variant":"default"}` | 109.8 µs | 113.2 µs | 2.77 ms | 0.04× | 0.04× | verified |
| univar_mul_z | `{"len":2000}` | 68.3 µs | 68.2 µs | 1.09 ms | 0.06× | 0.06× | verified |
| ac_replace_sum | `{"hits":0,"rule":"pair","terms":1000}` | 520.1 µs | 530.6 µs | 6.59 ms | 0.08× | 0.08× | verified |
| jit_eval_medium | `{"phase":"compile","tier":"cpu"}` | 4.117 µs | 3.998 µs | 48.2 µs | 0.08× | 0.09× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"large","vars":16}` | 150.7 µs | 182.1 µs | 1.69 ms | 0.11× | 0.09× | verified |
| solve_lin_sys_16 | `{"component_size":8,"components":2,"regime":"small","vars":16}` | 151.4 µs | 155.5 µs | 1.44 ms | 0.11× | 0.10× | verified |
| univar_mul_z | `{"len":500}` | 16.9 µs | 16.9 µs | 75.8 µs | 0.22× | 0.22× | verified |
| ac_replace_sum | `{"hits":500,"rule":"pair","terms":1000}` | 739.9 µs | 730.1 µs | 3.26 ms | 0.22× | 0.23× | verified |
| fateman_zp | `{"d":20,"in_terms":10626,"p":998244353}` | 31.26 ms | 165.68 ms | 699.59 ms | 0.24× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 261.6 µs | 2.72 ms | 6.98 ms | 0.39× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.24 ms | 42.20 ms | 107.68 ms | 0.39× | 0.04× | verified |
| jit_eval_medium | `{"n_pts":1024,"phase":"eval","tier":"cpu"}` | 41.6 µs | 41.7 µs | 102.9 µs | 0.40× | 0.40× | verified |
| sparse_mul_zp | `{"p":998244353,"terms":1000,"vars":3}` | 16.91 ms | 49.30 ms | 114.44 ms | 0.43× | 0.15× | verified |
| univar_mul_z | `{"len":100}` | 3.196 µs | 3.206 µs | 5.720 µs | 0.56× | 0.56× | verified |
| solve_univar | `{"eq":"quad"}` | 26.6 µs | 18.3 µs | 30.1 µs | 0.61× | 0.88× | verified |
| ac_replace_sum | `{"hits":1000,"rule":"pow","terms":1000}` | 655.7 µs | 711.6 µs | 1.04 ms | 0.69× | 0.63× | verified |
| solve_univar | `{"eq":"factored5"}` | 57.2 µs | 54.8 µs | 78.5 µs | 0.70× | 0.73× | verified |
| rules_expand | `{"d":12,"vars":4}` | 171.0 µs | 172.3 µs | 236.9 µs | 0.73× | 0.72× | verified |
| jacobian_5var | `{"entries":25,"vars":5}` | 37.3 µs | 33.6 µs | 41.7 µs | 0.80× | 0.89× | verified |
| rules_expand | `{"d":8,"vars":4}` | 61.3 µs | 61.1 µs | 75.0 µs | 0.81× | 0.82× | verified |
| jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 450.4 µs | 4.09 ms | 4.92 ms | 0.83× | 0.09× | verified |
| diff_nested | `{"order":2,"var":"x"}` | 9.478 µs | 9.267 µs | 8.516 µs | 1.09× | 1.11× | verified |
| gcd_z | `{"a_terms":34,"b_terms":33,"size":"medium","vars":3}` | 49.7 µs | 48.3 µs | 43.0 µs | 1.12× | 1.16× | verified |
| diff_nested | `{"order":1,"var":"x"}` | 2.745 µs | 2.685 µs | 2.314 µs | 1.16× | 1.19× | verified |
| fateman_z | `{"d":14,"in_terms":3060}` | 1.57 ms | 6.47 ms | 3.99 ms | 1.62× | 0.39× | verified |
| fateman_z | `{"d":12,"in_terms":1820}` | 832.3 µs | 2.69 ms | 1.60 ms | 1.68× | 0.52× | verified |
| gcd_zp | `{"a_terms":34,"b_terms":33,"p":998244353,"size":"medium","vars":3}` | 54.8 µs | 52.4 µs | 29.2 µs | 1.79× | 1.87× | verified |
| fateman_z | `{"d":10,"in_terms":1001}` | 365.8 µs | 950.3 µs | 445.1 µs | 2.14× | 0.82× | verified |
| fateman_zp | `{"d":15,"in_terms":3876,"p":998244353}` | 5.70 ms | 25.12 ms | 11.28 ms | 2.23× | 0.50× | verified |
| fateman_zp | `{"d":10,"in_terms":1001,"p":998244353}` | 1.22 ms | 1.89 ms | 791.9 µs | 2.39× | 1.54× | verified |
| fateman_z | `{"d":8,"in_terms":495}` | 148.6 µs | 341.4 µs | 135.2 µs | 2.52× | 1.10× | verified |
| rules_cancel | `{"deg":6,"vars":3}` | 129.3 µs | 72.7 µs | 12.6 µs | 5.78× | 10.28× | verified |

### 4.1 zym 领先

- **JIT**：65k 16t **0.04×**（25×）、1M 16t **0.04×**（25×）、65k 1t 0.39×（2.6×）、large-DAG 1t **0.83×**。
- **多项式乘法**：`univar_mul_z` 0.06–0.56×（len=2000 时 **16×**）；`sparse_mul_zp` 0.15×（16t）/ 0.43×（1t）。
- **线性求解**：`solve_lin_sys_16` 0.09–0.11×（约 9–11×）。
- **Fateman**：`fateman_zp` d=20 16t **0.04×**（25×）、1t 0.24×；`fateman_z` d≥12 16t 0.39–0.52×。
- `ac_replace_sum` 的无命中行 0.03 µs 是因为 zym 在 `hits=0` 时不做重写（直接返回输入），**不应作为性能胜利解读**。

### 4.2 zym 落后

- **`rules_cancel`**：1t 5.78×、**16t 10.28×**——并行反而更慢（129.3 µs vs 72.7 µs），是本表最值得看的异常。
- **`gcd_zp`**（medium）：1.79–1.87×；`gcd_z` 1.12×。
- **Fateman 小度数**：d=8 1t 2.52×（16t 1.10×）、d=10 1t 2.14×（16t 0.82×）；`fateman_zp` d=10 1t 2.39×（16t 1.54×）。小度数下单线程落后，16t 才追平/反超。
- **`diff_nested`**：1.09×（order 2）、1.16×（order 1），基本持平。

---

## 5. 修复的代价（漂移归一化）

| lib | case | params | pre zym/Sym | post zym/Sym | ratio-of-ratios |
|---|---|---|---:|---:|---:|
| zym-1t | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 1.57× | 5.12× | 3.26× |
| zym | factor_z | `{"p":0,"variant":"cyclotomic_24"}` | 1.55× | 5.03× | 3.25× |
| zym | isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.94× | 0.54× | 0.57× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"wilkinson_8"}` | 0.94× | 0.55× | 0.58× |
| zym | isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.48× | 0.29× | 0.59× |
| zym | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 2.30× | 1.38× | 0.60× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"deg12_mixed"}` | 2.33× | 1.41× | 0.60× |
| zym-1t | isolate_real_roots | `{"p":0,"variant":"quintic"}` | 0.48× | 0.29× | 0.61× |
| zym-1t | rules_together | `{"p":0,"variant":"four_terms"}` | 2.19× | 3.53× | 1.61× |
| zym | rules_together | `{"p":0,"variant":"four_terms"}` | 2.24× | 3.54× | 1.58× |
| zym | rules_apart | `{"p":0,"variant":"a2"}` | 1.52× | 2.29× | 1.51× |
| zym-1t | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 6.15× | 9.27× | 1.51× |
| zym-1t | rules_apart | `{"p":0,"variant":"a2"}` | 1.56× | 2.31× | 1.48× |
| zym | rules_factor_expr | `{"p":0,"variant":"xy_squared_diff"}` | 6.20× | 9.05× | 1.46× |
| zym | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 2.70× | 3.85× | 1.43× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"bivar_deg6"}` | 2.70× | 3.77× | 1.40× |
| zym-1t | rules_apart | `{"p":0,"variant":"a1"}` | 4.88× | 6.72× | 1.38× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.91× | 5.24× | 1.34× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s4"}` | 3.93× | 5.12× | 1.30× |
| zym | rules_apart | `{"p":0,"variant":"a1"}` | 5.21× | 6.76× | 1.30× |
| zym | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 3.62× | 4.60× | 1.27× |
| zym-1t | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 7.44× | 9.46× | 1.27× |
| zym | factor_mpoly | `{"p":0,"variant":"trivar_lcc"}` | 7.62× | 9.51× | 1.25× |
| zym-1t | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 1.02× | 0.83× | 0.82× |
| zym-1t | factor_z | `{"p":0,"variant":"swinnerton_dyer_s3"}` | 3.76× | 4.56× | 1.21× |

- **整体**：90 个对照几何平均 **1.059×**，即修复相对 Symbolica 平均多花 5.9%；19 个对照 >1.15×（去重后约 10 个用例），8 个 <0.87×。
- **最大退化**：`factor_z / cyclotomic_24` **3.25×**（pre 1.55× → post 5.12×；绝对时间约 252 µs → 830 µs）。这是本次修复在代数热路径上最明显的代价，也是 5B 里目前最差的 Z 因式分解行。
- **代数路径普遍 +20–60%**：`rules_together` 1.58–1.61×、`rules_apart` 1.30–1.51×、`rules_factor_expr` 1.46–1.51×、`factor_mpoly` 1.25–1.43×、`factor_z` SD3/SD4 1.21–1.34×。
- **收益**：`isolate_real_roots` 0.57–0.61×（快 1.6–1.75×）——去掉 1934 万次 BigArena append 后，隔离本身也更快；`jit_eval_large_dag` 1t 0.82×。
- **解读**：泄漏修复把临时大整数移进了 scratch 作用域，代价是代数路径的作用域进入/提升开销；cyclotomic_24 的 3.25× 远超其他行，像是该路径上的一次性/重复分配模式问题，值得单独看。

---

## 6. 18 项门禁与回归

| 门禁 | 用例 | 参数 | zym ms | 参考 | 参考 ms | 比值 | 目标 | 结果 |
|---|---|---|---:|---|---:|---:|---|---|
| G01 | det_z | `{"n":8}` | 0.002304 | flint | 0.001483 | 1.5536 | <=2x | pass |
| G02 | det_z | `{"n":16}` | 0.038852 | flint | 0.023885 | 1.6266 | <=2x | pass |
| G03 | det_z | `{"n":32}` | 0.163755 | flint | 0.122128 | 1.3408 | <=1.5x | pass |
| G04 | det_z | `{"n":48}` | 0.408520 | flint | 0.456810 | 0.8943 | <=1.5x | pass |
| G05 | solve_q | `{"n":8,"rhs_cols":1}` | 0.005230 | flint | 0.004909 | 1.0654 | <=1.2x | pass |
| G06 | fateman_z | `{"d":8,"in_terms":495}` | 0.148596 | flint | 0.112369 | 1.3224 | <=1.5x | pass |
| G07 | fateman_z | `{"d":10,"in_terms":1001}` | 0.365810 | flint | 0.422236 | 0.8664 | <=1.5x | pass |
| G08 | rules_expand | `{"d":8,"vars":4}` | 0.061294 | symengine | 0.066263 | 0.9250 | <=1.3x | pass |
| G09 | rules_expand | `{"d":12,"vars":4}` | 0.170988 | symengine | 0.173192 | 0.9873 | <=1.3x | pass |
| G10 | diff_nested | `{"order":2,"var":"x"}` | 0.009478 | symbolica | 0.008516 | 1.1130 | <=1.5x | pass |
| G11 | diff_nested | `{"order":1,"var":"x"}` | 0.002685 | none | n/a | n/a | <=0.0045ms | pass |
| G12 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 0.261647 | numpy | 2.597311 | 0.1007 | <=1ms | pass |
| G13 | jit_eval_medium | `{"n_pts":1000000,"phase":"eval","tier":"cpu"}` | 4.239005 | numpy | 61.250300 | 0.0692 | <=6.5ms | pass |
| G14 | jit_eval_medium | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 2.722595 | numpy | 2.597311 | 1.0482 | <=3.8ms | pass |
| G15 | jit_eval_large_dag | `{"n_pts":65536,"phase":"eval","tier":"cpu"}` | 4.094167 | symbolica | 4.916867 | 0.8327 | <=8ms | pass |
| G16 | univar_mul_z | `{"len":500}` | 0.016941 | flint | 0.014237 | 1.1899 | <=1.3x | pass |
| G17 | univar_mul_z | `{"len":2000}` | 0.068347 | flint | 0.082383 | 0.8296 | <=1.3x | pass |
| G18 | bigint_mul | `{"bits":131072}` | 0.232603 | flint | 0.184072 | 1.2637 | <=1.5x | pass |

- **18/18 通过**，无缺失。G03 从上次受扰窗口的 1.7191× 回到 **1.3408×**（目标 ≤1.5×）。
- 两个 flag：G06（当前比值 1.3224 vs p42 1.1334）与 G07（0.8664 vs 0.7516），都是 **ratio-of-ratios** 超过 15%，但**门禁本身仍通过**。它们混用了 p42 的隔离 zym 与 p42 全量参考，且本次主机在套件窗口内漂移 1.4×，因此只作为提示，不作为回归结论。
- 绝对门禁即使在更慢的主机上仍全部通过：G11 2.685 µs（≤4.5）、G12 0.262 ms（≤1.0）、G13 4.239 ms（≤6.5）、G14 2.723 ms（≤3.8）、G15 4.094 ms（≤8）。

---

## 7. 结论与下一步（Phase 5C 之前）

1. **P1 — 先处理 cyclotomic_24 的 3.25× 退化。** 它同时是 `factor_z` 最差的一行（5.12× 落后 Symbolica）。优先确认 scratch 作用域能否对同形状重复调用复用，而不是每次进入/提升。
2. **P1 — 缩小 5B 代数差距**：`factor_z` 4.6–6.9×、`factor_mpoly` 3.8–9.5×、`resultant_z` 3.0–8.9×、`discriminant_z` 3.5×、`rules_apart`/`together`/`factor_expr` 2.3–9.3×。这些会直接决定 Phase 5C 里符号积分/化简的上层成本。
3. **P2 — `rules_cancel` 的并行反向**：16t 比 1t 慢 1.8×、比 Symbolica 慢 10.3×。并行阈值或任务粒度需要复核。
4. **P2 — 小度数 Fateman 的单线程劣势**（1.6–2.5×）在 16t 下被并行掩盖；如果 Phase 5C 会在单线程/小输入上跑，需要单独优化。
5. **保持优势面**：`solve_poly_higher`、`factor_fp`、实根隔离、JIT、稠密线代、一元乘法目前都领先；不要在重构中把这些路径的快速分支拆掉。

### 未覆盖 / 限制

- Symbolica 只能单线程（许可证），因此 16t 列是并行收益，不是同核效率。
- `isolate_real_roots` 的 zym 计时不含区间细化（见 §3.3）。
- 本次没有新增 GPU 负载；F32 只通过既有 `jit_eval_medium` / `jit_eval_large_dag` 的 gpu-f32 case 覆盖。
- 主机在会话内从 5.25 ms 恢复到 3.69 ms，绝对时间与 11-21 的数字不可直接比较。
- 两个 gate-regression flag 仍为“通过但比值移动”，未做进一步归因。

---

*数据文件*：`results-zv1/zym_vs_symbolica.md`（逐项表）、`results-zv1/scorecard.tsv`（门禁/回归/泄漏/内存）、`results-zv1/verification.md`（171 组校验和）、`results-zv1/workspace.md`（工作区门禁）。

---

## 8. 滞后项归因：zym-1t 比 Symbolica 慢 1.5× 以上的功能

> 本章只做归因与排序，不改动 §1–§7 的任何段落、表格、编号与数字。全部结论来自 S1–S7 的源码阅读与独立复测；复核有更正的，正文采用更正后的说法，并在 §8.11 汇总更正清单。

### 8.1 范围与方法

- **判据**：§3/§4 中 zym-1t/Symbolica ≥ 1.5× 的 (用例, 参数) 对，共 **23 个**。计时优先取 `results-zv1-isolated/` 的隔离 best-of-5（表中 `iso`）；`rules_cancel`、`fateman_zp`、`gcd_zp` 不在隔离套件中，取 `results-zv1/` 全量套件的记录值（表中 `full`）。本会话没有重测墙钟。
- **归并**：按被测功能归为 7 个子系统——S1 一元 Z 因式分解（`factor_z`）、S2 多元 Z 因式分解与 `factor_expr`（`factor_mpoly` / `rules_factor_expr`）、S3 结式与判别式（`resultant_z` / `discriminant_z`）、S4 有理函数变换（`rules_apart` / `rules_together`）、S5 有理式约分（`rules_cancel`）、S6 Fateman 多元乘法（`fateman_z` / `fateman_zp`）、S7 模 GCD（`gcd_zp`）。
- **证据类型**：源码 `path:line`（zym 与 `/home/todd/Code/symbolica` 的 Symbolica 3.0.2）；retired instructions（`perf stat` 按 reps-scale 斜率/差分，扣除启动基线；callgrind 的 inclusive 成本与调用计数）；计数实验（gdb 断点命中、确定性 flint/sympy 复算、按调用数建模）；已记录计时文件（`results-zv1*/*.jsonl`）。
- **主口径**：指令数（callgrind 两次复跑差 0.001%–0.005%）；本机 `cycles` 在并发负载下波动 4%–20%，只用作次要证据或采样剖面份额。Symbolica 受许可证限制为单线程；`zym-1t` 是公平列。
- **未修改任何源码**：未运行 `cargo build` / `cargo test`，全部测量使用既有 release 二进制；写入前的校验为 `SOURCE_INTEGRITY ok=164 changed=0`（见 §8.11）。

### 8.2 总表

| 子系统 | 用例 | 参数 | zym-1t | Symbolica | 1t/Sym | 计时来源 | 主导原因 | 复核 |
|---|---|---|---:|---:|---:|---|---|---|
| S2 | factor_mpoly | {"p": 0, "variant": "trivar_lcc"} | 176.3 µs | 18.6 µs | 9.46× | iso | GCD 前端（占该用例 49.7%）+ Wang LCC 两次完整提升 | verified；前端净额 2.0M（26%），非 2.6M |
| S2 | rules_factor_expr | {"p": 0, "variant": "xy_squared_diff"} | 91.7 µs | 9.9 µs | 9.27× | iso | `factor_expr` 的 expand/from_dag + 两次私有 Arena（约占该用例 39%） | verified；arena 子项未单独复测 |
| S3 | resultant_z | {"p": 0, "variant": "bivar_deg5"} | 159.5 µs | 18.0 µs | 8.86× | iso | 41 点精确求值 + Newton 插值（205 次一元 PRS/次）对 1 个 ~30-bit 模像 Ducos | verified；指令比 7.05×，占 S3 绝对差 95.5% |
| S2 | rules_factor_expr | {"p": 0, "variant": "x12_minus_1"} | 260.2 µs | 35.0 µs | 7.44× | iso | 10 素数各做完整 CZ（9 次 `factor_dense` = 1.93M/调用） | verified；可避免量 1.5–1.9M |
| S1 | factor_z | {"p": 0, "variant": "non_monic_prod"} | 162.5 µs | 23.6 µs | 6.87× | iso | `lc^(n-1)` 首一化 → Hensel 模数 2^25→2^61、digits 8→18 | verified |
| S4 | rules_apart | {"p": 0, "variant": "a1"} | 314.5 µs | 46.8 µs | 6.72× | iso | `together` 前置对每个展开项各分解分母 + 分母抬到 deg14/deg16 | verified；a1/a2 拆分未独立复现 |
| S5 | rules_cancel | {"deg": 6, "vars": 3} | 72.7 µs | 12.6 µs | 5.78× | full | 先展开 P·G/Q·G（12/11 项）再多元 GCD；Symbolica 解析期指数相消 | verified；结构项 73–81%，非 86% |
| S1 | factor_z | {"p": 0, "variant": "swinnerton_dyer_s4"} | 1396.2 µs | 272.6 µs | 5.12× | iso | Zassenhaus 每候选重建未选中因子的补乘积 | verified；s4 重组 11.81M vs 1.60M（7.4×） |
| S1 | factor_z | {"p": 0, "variant": "cyclotomic_24"} | 830.2 µs | 162.3 µs | 5.12× | iso | 10 素数筛（modular 6.67M/58.2%）；5.12× 中约 3× 是基线双峰 | verified；指令比 1.6–1.7× |
| S1 | factor_z | {"p": 0, "variant": "swinnerton_dyer_s3"} | 169.3 µs | 37.1 µs | 4.56× | iso | 10 素数筛（modular 1.64M/62.7%） | verified |
| S2 | factor_mpoly | {"p": 0, "variant": "bivar_deg6"} | 135.3 µs | 35.9 µs | 3.77× | iso | GCD 前端 43.6% + 总次数 ZMap 提升（489k vs 132k）+ RecSearch | verified；前端净额占 26%（非 33%） |
| S4 | rules_together | {"p": 0, "variant": "four_terms"} | 71.4 µs | 20.2 µs | 3.53× | iso | 4 个分母各 factor 一次，单次贵约 25×（私有 Arena 61%） | verified；Symbolica 也分解 4 次（30.5k），非 0 |
| S3 | discriminant_z | {"p": 0, "variant": "deg8"} | 3.2 µs | 0.9 µs | 3.49× | iso | 一元 PRS 每层 2 轮伪除 + content gcd + zpow（常数因子 3.0×） | verified；"base=1 纯浪费"已纠正 |
| S3 | discriminant_z | {"p": 0, "variant": "deg6"} | 2.0 µs | 0.6 µs | 3.47× | iso | 同一元 PRS 常数因子 | verified；同上 |
| S3 | resultant_z | {"p": 0, "variant": "univar_deg8"} | 4.4 µs | 1.5 µs | 3.04× | iso | 同一元 PRS 常数因子 | verified；合计算 3.00× |
| S6 | fateman_z | {"d": 8, "in_terms": 495} | 341.4 µs | 135.2 µs | 2.52× | iso | exact 输出路径（非内联 emit/pack）+ 稠密内核常数 | verified；每 d 拆分未直接测 |
| S6 | fateman_zp | {"d": 10, "in_terms": 1001, "p": 998244353} | 1889.8 µs | 791.9 µs | 2.39× | full | modular 内层 23.4 vs 9.2 Ir/pair（u128 扩宽 + 边界分支） | verified |
| S4 | rules_apart | {"p": 0, "variant": "a2"} | 133.5 µs | 57.8 µs | 2.31× | iso | 同 a1，但只有 1 个展开项；num_den 的放大被 dgcd 除掉 | verified（pair 总量）；拆分未复现 |
| S6 | fateman_zp | {"d": 15, "in_terms": 3876, "p": 998244353} | 25116.2 µs | 11281.5 µs | 2.23× | full | 同 d10 | verified |
| S6 | fateman_z | {"d": 10, "in_terms": 1001} | 950.3 µs | 445.1 µs | 2.14× | iso | 同 d8 | verified |
| S7 | gcd_zp | {"a_terms": 34, "b_terms": 33, "p": 998244353, "size": "medium", "vars": 3} | 52.4 µs | 29.2 µs | 1.79× | full | 逐点 eval_dims/eval_to_dense2/max_per_var 重扫描 + 精确试除认证 | verified；认证 206k 与 eval 块相当 |
| S6 | fateman_z | {"d": 12, "in_terms": 1820} | 2693.1 µs | 1599.8 µs | 1.68× | iso | 同 d8 | verified |
| S6 | fateman_z | {"d": 14, "in_terms": 3060} | 6468.9 µs | 3989.1 µs | 1.62× | iso | 同 d8 | verified |

### 8.3 S1：一元 Z 因式分解（`factor_z`）

**zym 的做法。** `crates/zym-factor/src/factor_z.rs:592-628` 从 p=3 起最多试 10 个素数：每个先 `is_squarefree_dense`（:600），只有平方自由像才调用完整 `factor_dense`（:604；`factor_fp.rs:430-451` = Yun 无平方 + DDF + Cantor–Zassenhaus EDF），目的只是数不可约因子个数；取个数最少者（并列取最小 p），`facs.len()==1` 时直接判不可约（:609）。随后做单次 `hensel_lift_univariate_dense`（:637-649）；r>12 时先走 LLL 提案（:652-696），否则/兜底走 `Search::dfs` 子集枚举（:437-509），每个候选在 :479-484 重建「所有未选中提升因子」的补乘积。目标模数由 `digits_for`（:1060-1076）给出；非首一输入先经 `lc^(n-1)·f(x/lc)` 首一化（:1190-1220）。

**Symbolica 的做法。** `src/poly/factor.rs:10187-10234`：d<32 时 `prime_trials=1`；`screen_univariate_mod_prime` 只做 DDF 数因子（:9625-9695，EDF 明确推迟），`factor_count==1` 即不可约证书（:10218）；选中后才做唯一一次 `complete_equal_degree_factorization`（:10580）。复核更正：8≤d≤31 且任一系数超过 32 bit 时还会最多 8 个 DDF-only scout（:10259-10300），本组四例未触发；screen 实际对每例 2–4 个候选素数调用，只有 1 个被接受做 DDF。提升的目标模数由 Gelfond 界乘 |lc| 算出（:11099-11121），因此不需要 `lc^(n-1)`；线性提升用 `error_quotient` 递推（:8855-8880）；因子数 >4 时用子树提升（:9571-9620）；重组 >10 因子用 van Hoeij 型 LLL（:9895-10050），否则子集枚举只乘被选因子并用 rest 商（:10053-10143）。

**原因 1：为「选素数」做完整分解（按阶段口径最大单项）。** 证据：gdb 计数 `factor_dense` 87 次 / 12 次 `factor_univariate_z` = 每轮 9/5/8/7（共 29 次）；独立 flint 复算四例平方自由像恰为 9/5/8/7，选中 p=11/11/7/11，因子数 13/5/4/8，与 gdb 的 lifted_len 及最小 p 的 tie-break 完全吻合。callgrind：`factor_dense` inclusive 13.473M，占四例总指令 35.126M 的 38.4%；其中 EDF 11.234M（modular 的 83.4%）。选中素数自身的 EDF 为 0.857/0.050/0.092/0.355M，合计 1.353M（:619-620 会保留这些因子用于 Hensel），真正可避免的计数 EDF 为 **9.881M**，占总差距 23.24M 的 **42.5%**。Symbolica 同输入 screen 39 次（每轮 13 次），每例只接受 1 次 DDF；其 modular 残留（总指令减 `factor_hensel_subtree`）合计仅约 0.96M。把「29 次完整分解 vs 4 次 DDF」当成本比不成立：按模像尝试数是 29 vs 13，真正的成本差在 EDF。口径说明：完整 modular 阶段差距约 12.5M（53.8%）是最大单项；扣掉选中素数的必要 EDF 后，可避免量 9.881M（42.5%）与重组差距 9.70M（41.8%）几乎并列。

**原因 2：重组每个候选重建补乘积。** 证据：`factor_z.rs:479-484` 对每个候选 `comp = int_mul_reduced(&comp, l, self.m)` 遍历所有未选中因子。复核计数：s4 每次 `factor_univariate_z` 约 162 个候选、1680 次 dfs→`poly_mul_int`，约 **10 次/候选**；Symbolica s4 每次约 183 次 `mul_dense`、16 次 quot_rem。调查原写的「31.4 次/候选、约 12×」是把 12 次调用的全程 5838 次乘与 186 次 `int_divrem` 当成单次口径，已更正；可复现的是 s4 重组 **11.81M vs 1.60M（7.4×）**、占 zym s4 的 62.5%、四例重组差距 **9.70M（41.8%）**。

**原因 3：非首一输入的 `lc^(n-1)` 膨胀。** 证据：`:1199-1208` 的 F 把 max|coef| 从 459 抬到 6.09e15；`digits_for` 的界 `(Σ|c|+1)·2^n·2` 给出 1.6e18，p=11 时 digits=18（模 2^61）；Symbolica 的界只用原系数乘 |lc| 得 2.5e7，digits=8（2^25 量级）。gdb 在 `hensel::lifting_modulus` 读到的 (p,digits) = (11,8)/(11,18)/(7,8)/(11,13) 与复算一致。non_monic 的 Hensel 1.10M vs 0.18M（6.1×），占该用例总差距 1.82M 的 51%；其余三例首一，两边界只差 0.5–1.5 dB。

**原因 4：cyclotomic_24 的计时基线双峰。** 证据：`results-zv1-isolated/symbolica.factor_z.run{1..5}.jsonl` 的 cyclo min = 0.466558 / 0.467530 / 0.197307 / 0.162262 / 0.514266 ms，median = 0.524957 / 0.482427 / 0.487276 / 0.461909 / 0.568307；报告的 162.3 µs 正是 run4 的 min，而该次中位数是 0.462 ms（2.85×），说明 3 次计时里只有 1 次走了明显更快的一条路径。zym-1t 五次 min = 0.830–0.848 ms，稳定。callgrind 指令比 11.45M vs 6.63–6.99M = **1.6–1.7×**（Symbolica 每次调用因 EDF 随机采样波动 6.08–7.88M），远低于 5.12×，所以该行的大部分差距来自基线取到非代表性最小值，不是 zym 慢了 5×。

**原因 5：Hensel 的常数/表示（次要）。** 指令数 6.37M vs 6.62M（**−3.8%**；调查原写的「−1%」是它在总差距中的占比，已更正）。perf 周期剖面里 poly_mul_int 7.0%、sym_mod 5.0%、poly_divrem_monic_mod 3.7%、imod 3.2%，加 malachite add/sub/rem/mul/cmp 约 20%，合计约 40–50% 的周期；周期数在并发主机上不稳定，只作次要证据。

**可回收差距。** 素数筛约 9.9M（42.5% of 23.24M）；重组约 9.7M（41.8%）；非首一约 0.9M（non_monic 的 Hensel 1.10M→约 0.2M）；LLL 阈值可覆盖 s4 的 11.8M 子集枚举。素数筛与重组分属 modular / 重组两个阶段，互不重叠，合计上限约 19.6M（84% of 23.24M）；两者都实现后其余项才成为主项。

**优化建议。**
1. `factor_z.rs:595-625`：新增 `pub(crate) fn factor_count_dense`（复用 `factor_fp.rs:305-334` 的 DDF，返回 Σdeg(block)/d），筛素数循环只数因子个数；只在唯一选中的素数上调用一次 `factor_dense` 做 EDF。次数 <32 时把试探素数降到 1（对齐 Symbolica `factor.rs:10190-10196`），保留 `:609` 的不可约早退。按可避免量，modular 13.47M → 约 3.6M。
2. `factor_z.rs:479-484`：删掉补乘积重建，直接用 `:454-457` 已增量维护的候选乘积做精确除法；常数项预筛改成必要条件 `self.h[0] % cand[0] == 0`（h=cand·rest 必然成立，不需要 comp）；`int_divrem`（:385-413）在第一个非整除系数即返回，失败候选代价可控。
3. `factor_z.rs:652`：P2 之后把 LLL 阈值从 r>12 降到 r>6（或按 Symbolica 的 r>10，`factor.rs:9905`）。s4 是 r=8、纯子集枚举花 11.81M；cyclo 的 r=13 LLL 提案（含 216 次迹乘）实测约 0.4M。
4. `factor_z.rs:1190-1220` 与 `:1060-1076`：非首一输入不首一化，按 `factor.rs:8705-8718` 把 lc 作为增益带进提升（u=monic(g)·γ、w=monic(h)·lc），digits 由原系数的 Gelfond 界算出；若接口重写代价太大，至少先把界换成 `2^n·‖c‖₂`（Mignotte），省 1–2 位——只有去掉 `lc^(n-1)` 才能把 non_monic 的 2^61 拉回 2^25。
5. `hensel.rs:697-757`：`lift_tree_node` 每轮重乘子树乘积并做模 m² 除法，改成 `error_quotient` 递推（`factor.rs:8855-8880`）；把逐系数 `sym_mod`/`imod`（`hensel.rs:197-207`、`:502-509`、`poly_lift_linear:536-551`）改成先加减、最后一次性归约，模数适配 u64 时走 u128 卷积。这一条只改善 IPC，不改指令数。

### 8.4 S2：多元 Z 因式分解与 `factor_expr`

**zym 的做法。** `factor_multivariate_z` 先建私有 Arena 并拷贝多项式（`factor_mpoly.rs:957-981`）；做标量 content/单项式提取、Yun 无平方（`factor.rs:92-164`：`g = gcd(f, ∂f/∂x_1, …, ∂f/∂x_n)`，每个 gcd 走 `gcd_dispatch.rs:62-259` 的 deflate→Char–Geddes–Gonnet 启发式，候选每层用两次 `MPoly::divides` 认证，`heuristic.rs:123-140`）；主变量取「最低正次数、并列取最小下标」（`factor_mpoly.rs:889-893`）。lc 非常数时走 Wang LCC（:788-868）：最多 4096 个 alpha 点，每点先做一次一元 Z 分解，再把 lc 的不可约因子分配给一元因子（`assign_lcc_targets` :567-715，含 i128 十进制字符串往返与试除），每个可行赋值都跑一次完整 `hensel_lift_multivariate` + `recombine_subsets`；否则用单项式变换 `F(x)=a^(d-1)f(x/a)` 走 monic 路径。提升是「总次数截断」的 Q[[z]] 方案（`hensel.rs:1157-1316`）：对 k=1..=max_deg 每阶重算全部因子的 zmap_product，shift 用逐项二项式展开 + MPoly 乘法。重组是子集枚举 + `mul_johnson` + `divides`。`factor_expr` 另加私有 Arena、`copy_expr_from`、expand、`MPoly::from_dag`，最后 `factorization_to_expr` 再拷回调用者 Arena（`algebra.rs:543-590`）。

**Symbolica 的做法。** `Atom::factor` 直接 `try_to_rational_polynomial` 一次（`collect.rs:838-879`），随后 `MultivariatePolynomial<Z>::factor`：content + remove_common_monomial，`factor_separable` 逐变量提取 content（`factor.rs:3054-3094`；它同样做逐变量 gcd，并非「省掉」），再对每个 squarefree 分量做 Yun——但只用最低次数变量的一个偏导并调用 `gcd_with_cofactors`（`factor.rs:3104-3149`；`gcd.rs:4091-4107`，cofactor 同趟得到）。按活跃变量数派发（:4937-5035）：2 变量走 Bernardin 二元 Hensel + Padé 前导系数重建（:5955-6104）；≥3 变量先试精确二次判别式分裂（:4794-4830、:4949-4961），再做单变量特化侦察（:4724-4787），之后进入多元路径：变量序按「前导系数项数最少、次数最高」（:4963-4993），最多 512 个采样点（:12107-12279），true lcoeff 由单变量样本的赋值一次算出（:12256），提升按变量逐个进行（:8336-8454）。单变量 Z 分解对小次数只试 1 个素数（:10187-10239），每个素数只做有界 DDF 筛（:9630-9688、:905-1010）。

**原因 1：GCD 归一化前端（最大单项）。** 证据：callgrind（bivar-only 剖面 137.87M；全量 310.51M 差分得 trivar 172.64M）——bivar `factor_squarefree` inclusive 60.14M = **43.6%**，`gcd_impl` 42.69M / 249 次 = 171k/次，`heuristic_gcd` 21.12M / 63 次；trivar `factor_squarefree` 85.85M = **49.7%**，`gcd_impl` 80.05M + clone 5.94M / 557 次 ≈ 154k/次，`content_var` 24.86M（401k/次）。Symbolica 同路径 `square_free_factorization` 187k（bivar）/163k（trivar）、`gcd_impl` 32.0k / 18.7k 每次。未经扣除的 zym 前端整块是 43.6%/49.7%，但差距要用净额：`(0.970−0.187) + (1.385−0.163) = 2.005M`，占四例总差距 7.76M 的 **26%**，仍是最大单项，但与 x12 的 1.5–1.9M 接近。复核更正：并不是「每个 gcd 都走启发式」——bivar 的 `gcd_heuristic_z` 只被调用 63 次（约 1 次/分解，而 `gcd_impl` 249 次），trivar 247 次（约 4 次/分解）；启发式自身为 341k/787k，占 15%/28%，44%/50% 还包含 `content_and_pp`（130k）、`gcd_impl` 的直接 divides 检查（175k）、primitive/deflate 等。`divides` 与哈希也被夸大：bivar inclusive 755k/次（非 938k）、哈希 self 274.6k/次（非 627k）；trivar 约 872k / 299k。原「2.6M（33%）」为未扣 Symbolica 同阶段的整块口径，已更正为 2.0M（26%）。

**原因 2：x12 的单变量 10 素数全分解。** 证据：`factor_z.rs:1145-1155` 的 `while tried < 10` 对每个素数先 `is_squarefree_dense` 再完整 `factor_dense`；callgrind 中 x12 每次 9.0 次 `factor_dense`、inclusive 1.926M，占 zym x12 3.38M 的 57%；Symbolica x12 为 516k（6.55×）。这部分是 S1 同一缺陷在整数路径上的复制，可避免量按复核为 **1.5–1.9M**（原估 1.84M 在区间内）。

**原因 3：`factor_expr` 的表达式转换与私有 Arena。** 证据（调查，复核未单独复测）：每次 `factor_expr` 新建两个 Arena（`factor_expr` 与 `factor_multivariate_z` 各一个），每个 `Arena::new` 预分配 5 个 ChunkedVec、每个分配 1024 个 OnceLock（`arena.rs:26`、`:52-56`、`:272-281`）；加 `copy_expr_from`、`expand`、`from_dag`、`factorization_to_expr`，合计约 0.43–0.47M 指令/调用。xy 单独自成本中 arena 机制约占 39%（`drop Box<[OnceLock<…>]>` 148.6k/调用等）。Symbolica 的 `try_to_rational_polynomial` 33k + to_expression/normalize 约 34k（xy 全程 0.10–0.12M）。

**原因 4：trivar 的 Wang LCC。** 证据：`try_lcc_factorization` inclusive 2.456M / 3 = 815k/调用（占 trivar 2.71M 的 30%），其中 `hensel_lift_multivariate` 460k（9 次提升中 6 次在 try_lcc 内 = 2 次/调用）；每调用在 2 个 alpha 点各做一次一元分解。Symbolica 在 trivar 相只有 `factor_quadratic` 49k + `reconstruct_quadratic_split` 25k + `univariate_specialization_factorization` 54k（含 `factor_reconstruct` 43k），完全没有 LCC 与多元 lift 符号。差距贡献约 0.71M（9%）。

**原因 5：bivar 的多元 Hensel 提升常数。** 证据：bivar `hensel_lift_multivariate` 489k/调用（bivar 的 21%），`shift_nonmain` 275k/调用（51 次 / 6 次分解）；`hensel.rs:1286-1307` 每阶重算整个乘积，`:958-1039` 的 shift 对每个单项式做二项式展开 + `mul_johnson`。Symbolica `bivariate_hensel_lift_bernardin` 132k，结合 iter=d+lc_d+1 的线性提升（`factor.rs:6025-6042`）。差距约 0.36M（4.5%）。

**原因 6：bivar 重组。** 证据：`RecSearch::dfs + dfs'2` 472k/调用（bivar 的 22%）；`RecSearch` 434 次 `divides` / 63 = 7 次/调用，每次 include 都 `mul_johnson`，命中再 `divides`。Symbolica `try_div` 4 次/分解、`heap_division_packed_exp` 13.4k/次（`factor.rs:6044-6094`）。差距约 0.35M（4.4%）。

**原因 7：x12 的 Hensel 位数界过松。** 证据：`factor_z.rs:1060-1076` / `:235-254` 用 `(Σ|c_i|+1)·2^n·2`，Symbolica/Landau–Mignotte 用 `2^n·‖c‖₂`；对脱根后的 `x^10+…+1` 界是 24576 vs 约 3396，模数 3^10 vs 3^8，多一轮倍增。`hensel_lift_univariate_dense` 636k/调用 vs Symbolica 约 295k。差距约 0.34M（4.3%）。

**可回收差距。** 前端净额 2.005M（26%）；x12 1.5–1.9M；`factor_expr` arena 约 0.80M（10%，调查估计）；trivar LCC 0.71M（9%）；bivar 提升 0.36M；bivar 重组 0.35M；位数界 0.34M。各项分属不同调用路径，不能简单相加（例如 x12 与 S1 重叠、arena 在每次 `factor_mpoly` 内叠加）；可独立实现的最大两块是前端与 x12。

**优化建议。**
1. `factor.rs:122-138`：把「对所有偏导数求 gcd」改成只对最低次数变量求一次偏导 gcd，并用一次精确除法取余因子（`factor.rs:3113-3140`）。注意复核更正：对本用例的 squarefree 输入，全偏导循环本来就在第一个偏导后因 g 为常数而退出；真正贵的是那一次启发式 gcd 与大量 `divides`，所以这条的收益主要来自把 cofactor 同趟取出，而不是减少偏导个数。
2. `heuristic.rs:123-140`：只在最外层做 `divides` 认证（内层用 content/次数检查）；`div.rs:52-133` 的 HashMap+BinaryHeap 换成小规模（<64 项）有序归并长除法 + 复用 scratch，去掉每次分配。
3. `mpoly.rs:238-248` 与 `:577-587`：`max_per_var` 写入调用者 buffer，去掉每次两个 Vec 分配（6 次分解中被调 1416 次）；`div.rs:74-75` 两处调用可合并。
4. `factor_z.rs:1142-1175`（和 `:591-625` 的 Coeff8 版本）：素数选择改为「有界 DDF 筛 + 当前最优因子数上限」，d<32 只试 1 个素数（`factor.rs:10190-10239`、`:9630-9688`、`:905-1010`）；与 S1 的第 1 条是同一处修复。
5. `factor_z.rs:1060-1076` 与 `:235-254`：界换成 Landau–Mignotte `2^n·‖c‖₂`，x12 少一轮倍增。
6. `hensel.rs:209-223`（`int_mod_u64` 把 Integer 转十进制字符串再逐位取模）与 `factor_mpoly.rs:585/614/699` 的 `to_string().parse::<i128>()`：改用 malachite 的 u64 取模/div_mod 原语。
7. `factor_mpoly.rs:788-868`：Wang LCC 之前加精确二次判别式分裂（`factor.rs:4794-4830`/`:4949-4961`；zym-poly 已有 discriminant/resultant 基础设施）。
8. `factor_mpoly.rs:842-865`：`assign_lcc_targets` 返回多个解时先用特化值/精确除法在校验阶段排除，避免对每个解都跑完整提升 + 重组。
9. `factor_mpoly.rs:957-961` 与 `algebra.rs:543-552`：不要每次新建 Arena；池化 Arena，或让 `arena.rs:52-56` 的 chunks 表按 shards 惰性分配（`RegionStorage::new` 已接收 shards 参数，但 ChunkedVec 仍固定 `MAX_CHUNKS=1024`）。
10. `hensel.rs:1286-1307`、`:958-1039`：改成逐变量提升（`factor.rs:8336-8454`，每变量一个 stage），shift 直接在系数表示上替换。
11. `factor_mpoly.rs:250-283`：RecSearch 缓存子集乘积（前缀树），每个候选只做一次 `divides`；或改用商检查 + Padé 前导系数重建（`factor.rs:6044-6094`）。

### 8.5 S3：结式与判别式

**zym 的做法。** 一元/判别式（`resultant.rs:770-773`、`:865-876`）：`dense_univar_int` 建 `Vec<Integer>`，再走 `zresultant_univariate`（:434-482）——它是 **primitive** 子结式 PRS：每层 `zpseudo_rem_count`（:387-403 的 `while r.len() > nb` 在次数只降 1 时会做 2 轮伪除），再对所有系数求 content gcd（:414-428）并逐系数除（:456-461），再用 `zpow_int` 重建 `lc_b^p`（:466-476）。二元（:774-788，阈值 `bound <= 256` 在 :784）：精确求值/插值——`width = bound + 1`（:583）个整数点，每点一次一元结式（:596-601），再在 Z 上 Newton 插值（:602、:607-650，O(width²) 大整数减法 + 每次差商一次精确除法）。

**Symbolica 的做法。** 一元/判别式：`fu.resultant(&gu)`（`main.rs:1411`/`:1464`；discriminant 的 `timed` 块为 :1458-1464）→ `resultant_small` 未命中 → `prefer_brown_resultant` 为 false（要求系数 ≥8192 bit）→ Lazard–Ducos（`resultant.rs:177-221`）。整个计算只做 **一次** 初始伪除（:191），然后迭代 `ducos_next_subresultant_adjacent`（:212-216、:317-381），每步直接形成系数并对每个输出系数做精确除法（:350、:373）；没有 content 去除、没有 `lc^p` 幂。二元：harness 调 `fu.resultant_crt(&gu)`（`main.rs:1432`）：在 [2^30, 1.5·2^30) 取一个随机素数，在 F_p[y] 上跑 Ducos（:753-795），CRT 重建（:660-733）。确定性模数 `2·‖f‖_1^deg(g)·‖g‖_1^deg(f)`（:737-741）为 `2·10^4·8^5 = 655,360,000 < 2^30`，第一个素数就超过它，函数在 **一个模像** 后返回（:695-697）。

**原因 1（主导）：二元结式用 41 点精确求值 + 插值。** 证据：`resultant.rs:774-788` 因 `bound = 5·4 + 4·5 = 40 ≤ 256` 进入插值分支，`width = 41`（:583），`zresultant_bivariate` 每点调一次 `zresultant_univariate`（:596-601）。gdb 计数：`resultant_z` 每次运行 3 次 `zresultant_bivariate`、642 次 `zresultant_univariate`；642 − 3×9（一元 8/8 链）= 615 = 3×41×5，即每个二元结式 41 个求值点 × 5 层 PRS。Symbolica gdb：`next_ducos_modular_image` 3 次 / 3 个二元调用 = 每个恰好 1 个模像；该模像是 F_p[y] 上的 3 步 Ducos（9 次 adjacent-step / 3 调用）。指令：`resultant_z` 每 rep 2,408,221 vs 341,450 = **7.05×**（墙钟 8.86×）；二元路径约 2.36M vs 0.33M。该用例占 S3 四例绝对差 148.3 µs 的 **95.5%**（141.5 µs）。校验和与 lib 一致（bivar deg=25、bits=12、n_terms=26）。

**原因 2：一元路径每层做的结构化工作更多。** 证据：每层 2 轮伪除（:387-403）+ 全系数 content gcd/除法（:414-428、:456-461）+ `zpow_int` 二进制幂（:466-476），对 `content` 和 `lc_b` 都调用；Ducos 只有一次初始伪除、之后每输出系数一次精确除法、无 content 去除、无幂运算。计数（每个 deg-8/deg-6 判别式对）：zym 42 次 `zresultant_univariate`、93 次 `zpow_int`（deg8 18 次、deg6 13 次）、699 次 `Natural::mul`、36 次 `zdiv_exact_scalar`；Symbolica 6 次 `resultant_ducos`、6 次 `pseudo_remainder`、30 次 adjacent step、315 次 `IntegerRing::mul`、165 次 `exact_div_owned`。指令比 **3.00×**（75,417 vs 25,185/rep），与墙钟 3.04–3.49× 几乎一致，是纯常数因子。复核更正：调查原写「这些输入里每个 base 都是 1，`zpow_int` 纯浪费」不成立——逐行镜像复算显示 deg-8 判别式的 18 次调用中 7 次 content、7 次 lc 的底数都 |base|>1（如 5.96e24、1.57e7、66、176、12、8），只有一次 prem-scale 的底数为 1；deg-6 的 13 次同样只有一次 prem-scale 底数为 −1。第 4 条微优化因此只能省少数几次，不是「大部分 15.5 次」。另：15.5 是 deg8(18) 与 deg6(13) 的平均，不是 deg-8 单值；Ducos 的 adjacent step 对每个输出系数做 **两次** 精确除法（:350 与 :373），不是一次。

**原因 3：表示与分配（常数因子）。** 证据：Symbolica 的 `Integer = Single(i64)/Double(i128)/Large`（`integer.rs:90-96`），本组所有结果 ≤43 bit、样本值 ≤约 120 bit，全程不分配；zym 用堆分配 malachite，profile 中 `malloc`+`cfree` 占 discriminant_z 4.9%、resultant_z 10.2%。callgrind 对 discriminant_z 计到 1376 次 malloc + 1445 次 free（约 229 次/deg-8 判别式）。这条与原因 2 共同构成 3.00×，但复核只测到乘积，未把两者分离。

**原因 4：固定小开销。** `coeff_from_integer` 的 `to_string().parse::<i128>()`（:484-492）在 resultant_z 中 81 次调用、111,519 Ir（约 1.4k/次）；`dense_univar_int` 的 `to_bigval` + `MPolyCtx::unpack` 在 discriminant_z 剖面中占 1.83% + 1.52%。仅占两个最小用例的百分之几。

**可回收差距。** 二元路径的 7.05× 是主体：若改成单模像（约 30-bit）Ducos，按调查的算术估计指令可落到约 0.34M 量级（这是「41×~6k + ~15k」的估算，未构建验证），对应 S3 绝对差的 95.5%。一元/判别式合计只占 6.6 µs；3.00× 中原因 2 与原因 3 未分离。

**优化建议。**
1. `resultant.rs:774-788`：为 `bound <= 256` 的插值分支加模路径——把两个 `Vec<Vec<Integer>>` 模一个 ~2^30 素数映射到 u64，跑 u64 版 `zresultant_univariate`（域上不需要 content 去除，prem 缩放是 mulmod），在 F_p 上 Newton 插值，再用认证界 `2·‖f‖_1^deg g·‖g‖_1^deg f` CRT 提升；本输入界 655,360,000 < 2^30，一个素数足够。zym-poly 不能依赖 zym-linalg（后者已依赖前者），需要本地 ~30 行 CRT/对称约简，或把 `crt_combine` 移到 zym-core。
2. 同一处：插值前先用一个模探针图确认真实 y 次数；本输入 bound=40 但结果 deg=25（`cross_bench.rs:3327` 的校验和），按 deg+1=26 点插值可少 37% 求值。不要只降低 `:784` 的阈值而不测 MPoly 路径。
3. `zresultant_univariate`（:434-482）：换成 Ducos/Lazard 递推——一次初始伪除后，用 fused adjacent-degree 公式形成下一子结式并对每个系数做一次精确除法；次数差 >1 时才用二分缩放（Symbolica :284-303）；去掉 content pass 与 `zpow_int`。加一个 `div_exact` helper（:281-290 旁）。
4. `zpow_int`（:266-279）：短路 base==0/1、exp==0；content==1 时跳过 `zpow_int(&content, n)`（:470），lc_b==1 时跳过 `zpow_int(&lc_b, p)`。按复核，本组只有少数 prem-scale 调用能省，收益小于调查原估。
5. 稠密内核加 inline 小整数快路径 `enum { S(i128), B(Integer) }`，镜像 Symbolica 的 Single/Double/Large；本组操作数远低于 128 bit。
6. `coeff_from_integer`（:484-492）改直接 `to_i128()`/BigVal；`dense_univar_int` 直接读 packed exponent。

### 8.6 S4：有理函数变换（`apart` / `together`）

**zym 的做法。** `apart` 先做 `together(expr)`（`algebra.rs:976`）。`together` 先 expand（:717），把每个分数拆成「分子项 × d^-1」的若干项（a1 为 3 项、a2 为 1 项），对每项 `num_den` 得 (n_i, d)；然后对 **每一项** 调用 `MPoly::from_dag(d)` 两次（:738 与 :749，无记忆化）和一次 `p.factor(arena)`（:753，无按 d 去重，a1 同一四次式被分解 3 次）。`MPoly::factor` = `factor_multivariate_z`，每次新建私有 `Arena::new(1)` 并把多项式拷进拷出（`factor_mpoly.rs:957-962`），内部再做一次 MPoly 级平方自由分解（:1071），单变量时下发 `factor_univariate_z`（:881-887），后者再做整数级 Yun（`factor_z.rs:1279`）。`together` 用因式基构造 LCM `d_expr`，把结果写成 `(Σ n_i·d_expr·d_i^-1)·d_expr^-1`（:777-787），分子并未通分。`apart` 再对该复合分式 `num_den`（:978），Add 规则（:274-296）给出 N=Σn_i·d_expr·d^(k-1)、D=d^k（a1 即 deg14/deg16）；随后 `MPoly::from_dag`（:984-995）、`dgcd`（:1000）、`ddivrem`、Monic 化、多项式部分，然后 **再** 调 `factor_univariate_z` 对派生分母做第二次因式分解（:1035），对每个因子 `dpow`/`ddivrem`/`egcd_dense`（:1048-1064），最后 `ddivrem` 循环拆 a_i/p^m（:1070-1088）。整个 `apart` 还跑在私有 Arena 里，输入/输出各 copy 一次（:961-972）。

**Symbolica 的做法。** `Atom::apart`（`collect.rs:502-520`）先 `try_to_rational_polynomial`（`poly.rs:1704-1737`；快路径 `from_num_den(..., false)` 不做因式分解），再走 `RationalPolynomial::apart_factored_denominators`（`rational_polynomial.rs:1376`）：先做一次多项式部分 quot_rem（:1389-1401），对分母 **只做一次** `.factor()`（:1403-1408，实测 53k 指令/调用），用这些不可约因子构建 expanded（:1426-1429），用一次 `UnivariatePolynomial::diophantine`（:1432-1436；`univariate.rs:2308-2333`）解出各因子对应的分子，再用 `p_adic_expansion` 拆 d/p^m（:1446-1459）。`Atom::together`（`collect.rs:265-346`）走 `to_factorized_rational_polynomial`（`poly.rs:1968-2000`），把每个分母按其已有结构保留为块、分子乘上缺失的分母。复核更正：Symbolica 的 `together` **并非一次都不分解**——`poly.rs:2075` 的负指数分支 `b.inv()` 进入 `FactorizedRationalPolynomial::inv`，其中 `self.numerator.factor()`（`factorized_rational_polynomial.rs:729`）对四个原始分母各调用一次 `Factorize::factor`；callgrind 为 12 次 / 3 次 together（4 次/调用），inclusive 91,355 Ir = **30,452/调用**（占 235k 的 13%）。

**原因 1（主导）：分母因式分解被重复且单次极贵。** 证据：`algebra.rs:743-761` 对每个 (n_i,d_i) 调 `p.factor`，无 ExprId/MPoly 去重；`lcm_factors`（:755）只合并已算出的因子。gdb 断点序列 `APART TOG FMZ FMZ FMZ | APART TOG FMZ`（a1×3、a2×1），rules_together 为 `(TOG, FMZ×4)×3`，与 callgrind 的 `factor_multivariate_z (12x)` 一致。callgrind：`factor_multivariate_z` 2,242,439 / 12 = **186,870/次**，其中 `Arena::new` 256,204 + `drop_glue::<Arena>` 1,114,892 = 1,371,096（**114,258/次 = 61.1%**）。对照直接调 `factor_univariate_z`（无私有 arena）在 apart 里对同一四次式只需 47,015/次。Symbolica 四个分母的因子分解为 4×7,613 = 30.5k/次调用。净因式分解差 = 747.5k − 30.5k = **717k**，占 `rules_together` 每次 perf 差 822k 的 **87%**（占 callgrind together 差 863k 的 83%），不是调查原写的 91%（原把 Symbolica 侧当 0）。

**原因 2：together 输出的复合分式把 a1 的分母抬到 d^k。** 证据：`algebra.rs:777-787` 给每个分子项挂 `d^-1`，`num_den` 的 Add 规则（:274-296）对 k 个共享同一 d 的项给出 N=Σn_i·Π_{j≠i}d_j、D=Πd_j；a1（k=3、d deg4）得 N=deg14、D=deg16。复核更正：a2 也并非「不放大」——`together(a2)=L·E^-1·L^-1` 不抵消，`num_den` 给出 N=L(deg4)/D=E·L(deg8)，随后 `dgcd` 把 L 除掉；因此 a2 的最终次数仍为 deg4/deg4。a1 的 deg14/deg16 推导本身正确。调查的 a1/a2 逐 variant 拆分（3.391M/1.120M、0.656M/0.732M）未被独立复现（见 §8.11）；可复现的是 pair 总量 4.528M vs 1.387M（3.27×）与 together 单调用 1.066M vs 0.244M（4.37×）。

**原因 3：每次 `MPoly::factor` 新建/销毁私有 Arena。** 证据：`factor_mpoly.rs:957-962` `Arena::new(1)` + `copy_mpoly_between`，结果再 export。callgrind（rules_together）：Arena new+drop 1,371,096 / 12 = 114,258，占单次 factor 的 61.1%；真正 inner 仅 69.5k/次。这也解释了为什么 `factor_multivariate_z`（186.9k）比裸 `factor_univariate_z`（47.0k）贵约 4×。

**原因 4：apart 自身的私有 Arena 与第二次分解。** 证据：`algebra.rs:961-972` `Arena::new(1)` + 两次 `copy_expr_from` + drop；callgrind（rules_apart）：drop 565,919（4.1%）+ copy 383,564（2.8%）+ new 128,971（0.94%）= 1.078M / 6 = 180k/次，约单次 apart 的 8.5%。`algebra.rs:1035` 之后又走 `factor_univariate_z`。复核更正：12 次 `factor_squarefree` 全部来自 12 次 `factor_multivariate_z`，apart_impl 的 6 次 `factor_univariate_z` 在整数输入上走 Yun（`factor_z.rs:1279`），不是 `factor_squarefree`。

**原因 5：内存局部性（次要）。** `perf stat`（rules_apart, scale=100）：zym 2,322,153,760 指令 / 40,148,307 L1 miss / 10,366,610 LLC miss；Symbolica 705,284,342 / 1,927,557 / 578,559 → 每千指令 LLC miss **4.46 vs 0.82（5.4×）**。`dgcd/ddivrem` 每步用 `Coeff8::div`（`coeff/mod.rs:447`）产生大有理数再 demote，是膨胀来源。注意该常数因子对 together 方向相反（指令比 4.37× > 墙钟比 3.53×），单独解释不了任何一个 case。

**可回收差距。** `rules_together` 的 822k 差距中 717k（87%）是分母分解；`apart` 的 a1 差距主要经 together 前置段进入（a1/a2 拆分未复现，故只给机制与上界，不给精确份额）。因果链上，去掉重复分解与 private arena 后，together 单调用可从 1.066M 降到约 0.35M 量级（调查估计，未实现）。

**优化建议。**
1. `algebra.rs:976`：删掉 `apart_impl` 里的 `together(arena, expr)` 前置，直接对原始表达式 `num_den` + `MPoly::from_dag`（:984-995 已在做）；a1 的分母保持 deg4、分子 deg2，把唯一一次分母分解留到 :1035 之后。
2. `algebra.rs:743-761`：若保留 together 的 LCM 路径，先按 d（ExprId 或 MPoly 哈希）去重再 `p.factor`，并把 :738 只用于判 `is_err()` 的 `MPoly::from_dag(d)` 结果缓存给 :749。
3. `algebra.rs:777-787`：不要给每个分子项挂 `d^-1`；通分后的分子构造成 `Σ n_i·(L/d_i)` 的多项式，只返回一次 `Pow(L,-1)`，避免下游 `num_den` 再乘出 d^k。
4. `factor_mpoly.rs:957-962`：加「无需私有 arena」快路径——`active_vars<=1` 时在 `Arena::new(1)` 之前直接 `factor_univariate_z(f, var, arena)`（`factor_z.rs:1313`），或提供 `factor_with_arena(&self, scratch: &Arena)`。每调用省约 114k（该调用的 61%）。
5. `algebra.rs:961-972`：apart 的私有 Arena 改为 `ScratchScope` + scratch region（`apart_impl` 结尾已 `promote_to_base`），省 new+drop 与两次 copy（约 180k/次）。
6. `algebra.rs:1035`：不要在 gcd 之后再对派生分母做一次 `factor_univariate_z`；复用 together/LCM 阶段已算好的 `(f, mult)`，或在 :1000 之前对原始分母分解一次并把因子传下来。
7. `algebra.rs:850-892`：`dgcd/ddivrem` 的每个 Euclid 步用 `Coeff8::div`；改为 fraction-free/subresultant 消元，整系数情形用 `div_exact`（`coeff/mod.rs:471`）。

### 8.7 S5：有理式约分（`rules_cancel`）

**zym 的做法。** `cancel`（`algebra.rs:345`）先用 `num_den`（:244，未展开遍历）拆成 (num, den)；den 非 1 时用 Lex 序把 num/den 各喂给 `MPoly::from_dag`（`mpoly.rs:254`），后者对整棵 DAG 做 post-order，用 `HashMap<ExprId, MPoly>` 记忆化每个子节点，Mul 节点走乘法 router，Pow 节点走 `pow_poly`——于是 P·G 与 Q·G 各自被展开成 12 项 / 11 项、deg-6 多项式（:358-363）。然后 `zym_factor::gcd`（`gcd_dispatch.rs:62`）跑 6 级过滤（试除 :137/:144、monomial cofactor、disjoint support、deflate、missing variable），再跑 Char–Geddes–Gonnet 整数启发式（`heuristic.rs:35`：选公共变量→以 xi=2·max|coeff|+2 求值→递归到一元→base-xi 平衡数字插值→用 2 次全多项式 `divides` 认证 :135），本用例启发式即成功，Brown/Zippel 从未运行；随后再做 2 次 `divides` 求商（:371-376），`to_dag` 重建并 `promote_to_base`。

**Symbolica 的做法。** `Atom::cancel` → `cancel_with_ws_into`（`collect.rs:680`）遍历 Mul 视图的因子列表，把正指数因子与 Pow(base,-1) 因子分别 `to_polynomial`（:698-728），按（分母因子 × 分子因子）逐个求 `n.gcd(d)`（:739），只有 changed 时才重建表达式（:750）。gcd 入口 `gcd_impl`（`gcd.rs:4098`）先 `simple_gcd`，再 `gcd_nontrivial`（:4111）：metadata scan、去 monomial shift、base-degree 检测、`heuristic_gcd`（:4247；但对 `AlgebraicExtension<RationalField>` 在 :9311-9319 硬编码返回 `None`）、相等/缺变量/界筛选、2 次试除（:4320-4330）、linear-variable 取 univariate content（:4342），最后才是 Zippel 式模 gcd。关键机制在解析归一化：`normalize.rs:1008-1020` 做 `(x*y)^n→x^n*y^n`，`:322-420` 的 `merge_factors` 对同底指数相加、和为 0 时化为 1，`parser.rs:675` 在 parse 后立即 normalize——G 与 G^-1 在进入 cancel 前已抵消。

**原因 1（主导）：cancel 把 P·G、Q·G 整体展开后再做多元 GCD。** 证据：callgrind（52 次 cancel）——`cancel` inclusive 41,270,384 = **793.7k/次**，`gcd_impl` 17,799,914 = 342.3k，`from_dag` 12,586,806 = 242.1k（104 次 = 2/次），`num_den` 5,379,364 = 103.4k，`divides` 9,620,953 = 185.0k，`mul::mul` 1664 次 = 32/次，`Arena::mul/add` 1092/156 = 21/3 次/调用。Symbolica：`cancel` 41.9k/rep（3 次样本含首次 workspace 初始化，略低于报告的 45.8k），`gcd` 21.0k，`try_to_polynomial` 12.8k；每 rep 2 次 `to_polynomial`、1 次 gcd、1 次 pow，重建分支（`to_expression_into`/`map_coeff`/`MulView::extend`）出现 **0** 次。perf（2002 次调用，扣空跑基线）：zym **786.9k** vs Symbolica **111.5k** Ir = **7.06×**；墙钟 47.158 vs 8.606 µs = 5.48×。结构项（gcd + 转换）差值 550.6k = cancel 差值的 **73%**、整程序差值的 **81%**（调查原写的「约 86%」是 cycles 口径的近似，见 §8.11）。独立数学核对（sympy 1.14）：P·G 12 项/deg6，Q·G **11 项**/deg6（z³·1 与 5·z³ 合并为 6z³），gcd(P,Q)=1；调查原写的「两份 12 项」有 1 项误差，`from_dag` 摊到 23 项约 10.5k Ir/项。

**原因 2：`from_dag` 每次转换都贵。** 证据：`mpoly.rs:269` 的 `HashMap<ExprId, MPoly>` 记忆化、:309 每个 Mul 节点走 `crate::mul::mul`、:331 `memo.insert`；callgrind `from_dag` 242.1k/次（2 次各约 121k），其中 `mul::mul` 115.3k、`free()` 407 次/cancel、`MPolyCtx::clone` 47k、HashMap rehash 分摊；Symbolica `try_to_polynomial` 12.8k/rep（两个多项式合计）。

**原因 3：`num_den` 的空通分。** 证据：`algebra.rs:244-320` 的 Add 分支（:281-295）对每个 i 构造 `n_i·Π_{j≠i}d_j`，Mul 分支（:297-308）；callgrind `num_den` 103.4k/次、`Arena::mul` 21 次/次、`Arena::add` 3 次/次；Symbolica 只做 `for a in m` + `to_polynomial`。

**原因 4：有理系数上跑 CGG 整数启发式。** 证据：`heuristic.rs:35→:54→:118→:130→:133→:135`，`gcd_dispatch.rs:222-230` 在 Brown/Zippel 之前无条件先试；Symbolica 的 `heuristic_gcd` 对 `AlgebraicExtension<RationalField>`（cancel 使用的域）返回 `None`（`gcd.rs:9311-9319`），对 `RationalField` 也返回 `None`（:9030-9038）；`nm -C` 中 `heuristic_gcd` 只对 `IntegerRing` 单态化。callgrind：`gcd_heuristic_z` 258.9k，`divides` 总计 185.2k（cancel 自身 54.8k、`gcd_impl` 8.3k，其余约 122k 在启发式认证内）。

**原因 5：过滤器全跑（次要）。** `gcd_dispatch.rs:137-218` 的 6 级过滤在本输入上全部不成立却仍执行；每 cancel：`deflate_mpoly` 25.3k、`primitive_positive` 14.1k、`divide_monomial` 11.3k、`support_vars` 8.5k、`essential_vars` 4.1k、`joint_monomial` 3.8k、2 次试除 8.3k，合计约 67k（8.5%）。

**原因 6：`divides` 的数据结构（次要）。** `div.rs:91-96` 每次新建 `HashMap<ExpVec, Coeff8>`（默认 SipHash13）+ `BinaryHeap`，:108-126 每项 insert/remove + push_heap + `SmallVec` clone；哈希+插入占 `divides` 的 32%（3.07M / 9.63M），约 167 次哈希/次 divides。

**可回收差距。** 结构项 550.6k / 751.7k cancel 差 = 73%（整程序口径 81%）；按指令差比例折算，5.48× 的超额部分（4.48×）中约 73% 可归到「展开 + 12/11 项 GCD」这条 Symbolica 没有的路径（仅作量级）。16t 问题不存在：同一进程 2000 reps 下 1t vs 16t 指令 1,577,765,644 vs 1,578,536,789（差 **0.049%**），cycles 与 min/median 同样一致；§4.2 的 16t 10.28× 来自全量套件单次采样，不是并行回归。

**优化建议。**
1. `algebra.rs:345-357`：在入口加结构化预约分——不做 `num_den`/`from_dag`，先看顶层 Mul，按「正指数因子 / Pow(·,-1) 因子」分组，用 arena 的 hash-consing（ExprId 相等即结构相等）抵消相同 base 的指数，再把剩余部分交给 `num_den`；本用例可在约 1k Ir 内消掉 G，替代 550k Ir 的展开+GCD。
2. `mpoly.rs:254-335`：`HashMap<ExprId, MPoly>` 换成按 post-order 序号的 `Vec<Option<MPoly>>`；`MPolyCtx` 只构造一次并以 `&ctx` 传给 mul；`Pow(base,e)` 在 base 为单项式时直接乘指数。
3. `algebra.rs:274-296`：Add 分支先检查所有子分母是否为 `ExprId::ONE`，是则直接 `(arena.add(...), ONE)`；Mul 分支同理，省掉 21 次 `arena.mul`。
4. `gcd_dispatch.rs:184-190`：把 `deflate_mpoly` 放到 `support_a.len()==1 && support_b.len()==1` 之后（support 在 :105-112 已算出）；:137/:144 的两次试除移到启发式之后或先用次数界排除。
5. `heuristic.rs:135`：认证改为只对较小一侧做一次 `divides` 再用商核对另一侧，或用 `estimate_eval_bits`（:187）的次数界判定候选已达上界。
6. `div.rs:91`：`HashMap` 换 foldhash（zym-core 已在用），或在 words_per_exp==1 且 nvars≤3 时用 packed u64 作为 key。
7. 给 MPoly 缓存 `max_per_var`（被 divides、mul_johnson、support_vars、deflate 反复重算，本用例分摊约 85.4k/次，11%）。
8. 16t 无需改动：cancel 路径没有 rayon/par_iter 决策（`mul/mod.rs:113` 的 threaded Johnson 需要 min≥512；`zym_core::parallel::map` 只在大整数乘法里）。

### 8.8 S6：Fateman 多元乘法（精确与模）

**zym 的做法。** Fateman 是 4 变量 DegRevLex 的 `f*(f+1)`（f=(1+x+y+z+t)^d），输出稠密。路由（`mul/mod.rs:97-114/137-158`）把两个族都送到 degree-sliced 稠密 scatter-add，从不走 Johnson：DegRevLex 用总次数消去 x0（`array.rs:458-523`），每个输出总次数分配一个 `(2d+1)^3` cell 的累加器（`MAX_DEGREE_SLICE_CELLS=2^20`，:426），每个 (i,j) 对只扫一次；exact 用 i64 累加器 + unchecked 指针（:953-996），modular 用 u128 累加、每个输出一次 `%p`（:710-846）。输出单名通过未内联的 emit 闭包逐 cell 调用（:998-1045 / :784-833）恢复：每个非零 cell 每个剩余变量做两次除法（:1006-1007），再调未内联的 `ctx.pack_into`（`ctx.rs:211-247`，内部 5 次运行时除法 + 一次 memset）和 `Coeff8::from_i128`。d<=15 时 8-bit 字段仍是一个 exponent word；d=20 时 `required_bits_for_sums`（`ctx.rs:324-333`）用每变量最大指数之和 4×40=160>128，于是 `mul_array_nmod`（:1369-1372）重打包到 16-bit/2-word exponent。1t 时 `chunk_count=1`（:691-701），但 modular 路径仍经过 Rayon `into_par_iter`（:719-720）。

**Symbolica 的做法。** 多项式默认 `LexOrder`（`polynomial.rs:774`）；`mul_dense`（:4330-4559）为整个 `(2d+1)^4` mixed-radix box 分配累加器，先把所有项转成 u32 univariate index，再调 ring 的稠密内核。整数路径 `DenseIntegerMul::try_i64`（`integer/polynomial_kernels.rs:719-788`）用 32 项分块的 i64 scatter-add 扫全 box（fateman d≤14 的系数界最大 3.46e18 < i64::MAX，全走 i64），扫描是内联 filter_map，只有非零位置用 `advance_uni_var` 转回指数。模路径 `DenseZpMul` 因 `(p-1)^2·min_len > 2^64` 拒绝 u64 模式（`finite_field/polynomial_kernels.rs:238-266`），d10/d15 使用 `multiply_direct_u128`（:551-620）：系数保持 u32，内层是展开的 u32×u32→u64 乘法 + add/adc 进 u128 box，全部 unchecked，每个输出一次 `%p`+Montgomery。该内核有 `output_len <= 2^20` cell 的硬上限（:22-43）：d=15 的 31^4=923,521 通过，d=20 的 41^4=2,825,761 被拒；d=20 落入 `mul_dense` 通用路径（:4519-4557）：thread-local 的 2,825,761 项（10.8 MiB）u32 coeff_index 随机索引 + 每对一次 Montgomery `ring().mul/add_mul_assign`。

**原因 1（主导）：稠密内核的常数因子。** 证据：`RAYON_NUM_THREADS=1` 下 perf（同族两次 self 差分）：exact s0.6→1.0 为 192.58M vs 120.66M = **1.596×**；zp d10+d15 为 434.35M vs 153.78M = **2.824×**；d20 为 2.7716G vs 4.9978G = **0.5546×**。callgrind：exact 195.03M vs 118.88M（d12+d14 149.48 vs 93.92 = 1.59×）；emit 43.16M / 1,146,520 次调用（37.6/次），`pack_into` 12.06M / 87,377（138/次），`unpack` 4.99M / 41,248（121/次），`max_per_var` 1.71M / 16，`memcpy` 2.55M、`memset` 1.91M、`from_i128` 1.75M；emit 调用数由组合模型精确预测（d8 54,169、d10 129,864、d12 265,955、d14 512,499；2×54,169+2×129,864+265,955+512,499 = 1,146,520，与 callgrind 完全一致）。objdump：nmod 内层 0x7d1700-0x7d1767 含 3 条 cmp/jbe panic 分支 + `mulq` + add/adc（因先把 u64 系数拓宽成 u128），每 pair 约 20 条；Symbolica 0x4b8a10 每对 9 条、无 bounds 检查（64-bit `mul`，操作数为零扩展 u32）。emit 闭包 0x7dd8e0/0x7dde20 未内联，入口即零值检查、每个剩余变量两次 `div`；`pack_into` 0x7ec980 有 memset@plt + 4 个 slot div + 1 个 degree div。zp：zym pair+scan task 375.27M（**23.42/pair**）vs Symbolica `multiply_direct_u128` 147.59M（**9.21/pair**），差 227.68M = 总差 278.94M 的 **81.6%**。exact 的净输出/内存差约 45M（zym 输出路径 61.4M vs Symbolica 约 16M），占 76M 总差的 **59%**；同时 zym 的内核 task self 123.88M 也比 Symbolica 的 `DenseIntegerMul::run` 104.68M 高 18%。

**原因 2：派发层重复计算。** 证据：exact 6 次乘法差分中 16 次 `MPoly::max_per_var`（1.71M Ir）和 41,248 次 `MPolyCtx::unpack`（4.99M）；16 = `mul_array` 每乘 2 次（`array.rs:1183-1184`）+ d12/d14 在 `array_eligible` 再加 2 次（`mod.rs:104-110`、`array.rs:1113-1117`）。但这些 unpack 并不全归 `max_per_var`：25,504 来自 max_per_var，15,744 来自 `DegreeSlicePlan::build` 的 slice_unpack（后者是计划构建必需）。复核更正：modular 下 `max_per_var` 实测 **9 次/乘**（d10+d15 差分 18 次：hash_preferred 2、array_eligible_nmod 4、mul_array_nmod 8、degree-sliced 4），不是 2–4 次；d20 才是 10 次。

**原因 3：d>=16 的 exponent 字段宽度判断过保守（次要）。** 证据：`ctx.rs:300-333` 用 `sum_k(max_a[k]+max_b[k])` 作为 degree 界，d=20 时 4×40=160>2^7，于是 `array.rs:1369-1372` 重打包两个操作数；但真实最大输出总次数只是 deg(a)+deg(b)=40，8-bit 字段足够。d20 的 2772.4M Ir 中派生 2 次 `NmodMPoly::repack`、21,252 次 `MPolyCtx::pack`（4.21M）；把 `max_per_var` 7.12M、unpack 18.00M、pack 4.21M、repack 1.40M 合计约 30.7M，占 2.77G 的 1.1%，不是 d<=15 差距的原因。

**原因 4：16t 的分块粒度（次要，只解释并行列）。** `chunk_count = total_pairs / SLICE_PAIRS_PER_CHUNK`（:431、:691-701）：d8 只有 245,025/30,000=8 个 chunk，d10 受 out_slices=21 与 threads=16 限制为 16 个；d12/d14 能跑满 16 线程。报告 16t：fateman_z d8 341.4→148.6 µs（2.3×，仍 1.10× 慢）、d10 950.3→365.8（2.6×）、d12 2693→832（3.2×）、d14 6469→1565（4.1×）；fateman_zp d10 1.89→1.22 ms（1.55×，仍 1.54× 慢）、d15 25.1→5.70（4.4×）、d20 165.7→31.3（5.3×）。1t 差距与此无关（1t 只有 1 个 chunk）。

**可回收差距。** modular 内层 227.7M（zp d10+d15 差距的 81.6%；提案 3 估约 180M 可省）。exact 输出/内存净差约 45M（76M 的 59%），内核常数另占约 18%。d20 已经领先 4.2× 墙钟/0.555× 指令，不应改回全盒方案。

**优化建议。**
1. `array.rs:998-1045` 与 `:784-833`：emit 闭包改为 `#[inline(always)]` 局部函数，零值判断留在扫描循环内，只有非零 cell 才调用 `#[cold]` 的指数/系数转换；exact d12+d14 的 1.15M 次 emit 可降到 87k 次，按 37.6→约 10 Ir/次省约 30M。
2. `ctx.rs:211-247` 与 `:280-291`：在 `MPolyCtx` 构造时预计算 var_word/var_shift/deg_word/deg_shift，`pack_into` 去掉 5 条运行时 div 和 `out.fill(0)` 的 memset（words_per_exp==1 时直接写单 word），`unpack` 去掉 4 条 div；按 138→约 30、121→约 30 Ir/次估计，exact 6 次乘法省约 15M。
3. `array.rs:753-782`：modular 内层改成与 exact 宏（:957-990）相同的 unchecked 形式；`m.n <= u32::MAX` 时用专门例程先做 u64 乘积再拓宽，消掉 `mulq` 与 3 条 bounds 分支；按 23.42→约 12 Ir/pair 估计，d10+d15 省约 180M（差距的 65%）。
4. `array.rs:1183-1188`、`:1369-1372` 与 `mod.rs:104-110`：`max_per_var` 只算一次并作为 `&[u64]` 传进 `array_eligible`/`mul_array`/degree-sliced 内核（或存进 `DegreeSlicePlan`），消除 exact 每乘 2–4 次、modular 每乘 9 次重复；可省约 3.1M（25,504 次 unpack），不是全部 4.99M。
5. `ctx.rs:300-333`：degree 界改为 `max(deg(a)+deg(b), max_k(max_a[k]+max_b[k]))`，d>=16 不再误触发 16-bit repack（d20 省约 6–8M 和 2 次 repack）。
6. `array.rs:740,933`：sparse 判定改用期望输出密度（每个 degree slice 只有 C(s+3,3) 个非零），而不是 `pair_count*4`；在完成第 1 条后用 A/B 验证 bitmap 的每对额外 store 是否小于省下的扫描。
7. 不要改动 degree-sliced 的 `(2d+1)^3` 每片缓冲与 `MAX_DEGREE_SLICE_CELLS=2^20`：d20 时 1.05 MiB 工作集正是 zym 0.24× 的来源，退回 `(2d+1)^4` 全盒会毁掉这个优势。

### 8.9 S7：模 GCD（`gcd_zp`）

**zym 的做法。** `gcd_nmod`（`gcd_dispatch.rs:266`）先估密度 `(|a|+|b|)/(2·Π(1+max(deg_a,deg_b))) = 67/(2·125) = 0.268`，因 0.268 不小于 0.25 而走 Brown，从不 Zippel（整个 benchmark 的 callgrind 剖面没有任何 `zym_factor::zippel` 符号）。`gcd_brown_nmod`（`brown.rs:59`）确认 3 变量、无单支撑变量、`eval_permutation` 为恒等，然后 `gcd_rec(0,2)` 抽 z-content，算 `gamma = gcd(lc_z a, lc_z b) = x`，插值点数 `need = deg_0(gamma) + min(deg_0 a, deg_0 b) + 1 = 1+3+1 = 5`（:311-317；实测 15 次 `eval_to_dense2` = 5×3）。每个求值点跑一次完整二元 Brown gcd（`dense_mod.rs:859-884`→`gcd_dense2`），后者又做自己的稠密 Newton 插值（:598-609），于是每顶层 gcd 有 6 次 `gcd_dense2`、47 次 `gcd_univar_raw`、50 次 `eval_lo`、21 次 `interpolate`。每个插值候选再用精确试除认证：`brown.rs:369-381` 的 content_var + `h.divides` + `a.divides` + `b.divides`、`dense_mod.rs:654-661` 的两次 `divide_dense2`，5 次 `NmodMPoly::divides` 用 `HashMap<SmallVec<[u64;4]>,u64>`（SipHash）+ `BinaryHeap`（`div.rs:147-220`、`:496-505`）。

**Symbolica 的做法。** Zp 下 `gcd_nontrivial`→`PolynomialGCD::gcd` 派发到 GaloisField 实现（`gcd.rs:9117`），调 `gcd_shape_modular`（:3410）：用随机求值的一元 gcd 次数得到每个变量的紧界（`get_gcd_var_bound`，:2184；本 fixture 是真 gcd 次数 2，而不是输入次数 3–4）；按界+项数排序变量；一个随机图锁定 gcd 的 **shape**（支撑集）；在几何序列 r^1,r^2,… 上采样，解 shifted transposed Vandermonde 系统（:2455-2560，每个系统一次批量求逆，有几何快速路径）恢复系数，`samples_needed` 由 shape 的最大项数决定；最后一变量 Newton 插值，图数 `tight_bounds[last] + gamma.ldegree_max() + 1 ≈ 4`（:3454-3456、:3596-3604）；用单个随机求值点 + 一元 `try_div` 验证（:3682-3716），不做精确多元除法。求值复用 `LastVariableEvaluationContext` 的缓存行元数据（:1769-1826），指数是内联 `SmallVec<[u16;6]>`，没有 packed-exponent unpack。

**原因 1（最大块之一）：逐点重建求值结构 + unpack。** 证据：每 medium gcd 1,214 次 `MPolyCtx::unpack`，其中 408 来自 `eval_dims`、340 来自 `eval_to_dense2`、306 来自 `max_per_var`（86.8%）；18 次 `eval_dims`、15 次 `eval_to_dense2`、20 次 `max_per_var`、96 次 `pack`、151 次 `DensePolyMod::column()` 堆分配。六项 self 成本 122,614（unpack）+ 35,065（eval_to_dense2）+ 25,440（eval_dims）+ 17,326（pack）+ 16,512（column）+ 19,861（max_per_var）= **236,818 Ir**，占 0.92–0.96M 的约 25%；unpack 的 122.6k 是全 profile 最大自耗函数。Symbolica 侧的构造/marshalling 为 `to_multivariate_polynomial_list` 23,810 + `append_monomial*` 20,696 + ahash 6,327 + add/mul_coeff 10,761 = **61,594**；但 like-for-like 还应算 `LastVariableEvaluationContext::evaluate` 25.6k + `new` 3.2k，故 eval 块的净超出约 **146k**，不是 174k。严格只算 eval 专用部分（eval_dims 25.4k + eval_to_dense2 35.1k + 对应 unpack 约 76k + max_per_var 中非 divides 部分）约 **152k**。

**原因 2（与原因 1 相当的最大块）：每窗口的精确试除认证。** 证据：每 medium gcd 5 次 `NmodMPoly::divides`（self 59,214，约 11.9k/次 ≈ 12 Ir/（商项×除子项）哈希+堆步）、313 次 SipHash `hash_one`（33,491）+ 626 次 `DefaultHasher::write`（34,430）、90 次 `push_heap`/`masked_key`（10,144 + 6,390）、8,527 次 `HashMap::insert`、6,765 次 `SmallVec::clone`、10 次 `divide_dense2`（35,489）、47 次 `univar_div_exact_pre`（11,671），合计 **206,121 Ir**，占该调用的约 21%；Symbolica 的 `heap_division_packed_exp` 16.3k + `try_div` 2.1k = **18.4k**（单随机点 + 一元 try_div）。扣掉 Symbolica 后净超出约 **188k**，与原因 1 的 146k 相当甚至更大；调查原把 165.4k/36% 排在 174k/43% 之后，是把 8 项相加漏了约 40k 并使用了不可加的 category 口径，已更正。注意 unpack/column 的 self 成本被 divides/divide_dense2 共享（20 次 max_per_var 中 10 次在 divides 内，70/151 次 column 在 divide_dense2 内），两类不能相加。

**原因 3：插值每个差商一次 i128 模逆。** 证据：每 medium gcd 378/393 次 `__divti3` 和 210/225 次 `__modti3` 来自 `nmod_ops::interpolate`，加 `interpolate` 自身 44.9k + `interpolate_images` 5.8k + `pack_terms` 1k，再加上其中 div 的约 37.8k，合计约 89.7k（9.3%）；Symbolica `solve_shifted_transposed_vandermonde`/`solve_vandermonde` 13.7k + 28 次域逆 ≈ 18–30k。`Nmod::inv` 是 i128 扩展欧几里得（`nmod.rs:159-183`），尽管 `dense_mod.rs:191-218` 已有 u64 `fast_inv`。

**原因 4：求值网格偏大。** 证据：`brown.rs:311-317` 用 `min(输入次数)` 而不是 gcd 次数界，`need=5`；稠密内层（`dense_mod.rs:598-609`）同样用 min 输入次数，复核按代码与 fixture 算得 `need2=5`（不是调查原写的约 7）：每点 `a.column(4)=[α,0,0,0,0]`、`b.column(4)=[0,α,0,0,0]`，gamma 列为常数（gamma_deg=0）、d=4，故 5；50 次 `eval_lo` = 2×5 点×5 个 `gcd_dense2` 与 21 次 interpolate 也吻合。实测 47 次 `gcd_univar_raw` vs Symbolica 18 次（2.6×）。按每次基例约 1.5k Ir 计，29 个额外基例只约 0.04M（差距的 10%），但它们会放大原因 1–2，合计约 10–22%。

**原因 5：Zippel/Brown 选择不是原因。** 证据：`gcd_dispatch.rs:277-287` 密度 0.268→Brown，small fixture 恰为 0.250 也走 Brown；`zippel.rs:189-190` 对本输入 `need=2d+2=8`，大于 Brown 的 5，翻门只会更慢；`GcdInfo::prefer_zippel` 只被 Q 路径使用（`gcd_dispatch.rs:231-242`），`gcd_nmod` 从不使用。

**可回收差距。** 原因 1 的 eval 专用净超出约 146–152k；原因 2 的净超出约 188k；两者合计约 334–340k，是 0.405M 差距的约 83%。原因 3 约 15%；原因 4 的网格约 10–22% 但与前两项重叠。per-call 比率复核为 **1.6–1.7×**（C_med 0.92–0.94M vs Symbolica 0.55–0.57M），不是 1.73× 的精确值；墙钟 1.79× 未重测。

**优化建议。**
1. `dense_mod.rs:788-823`：`eval_to_dense2` 现在先调 `eval_dims`（:752-770）再全量扫描每个项；把 rows/cols、`(e,i,j,c)` gather 列表、`max_eval` 按（多项式，窗口）在 `gcd_primitive`（`brown.rs:331-350`）里算一次，通过 `BrownScratch`（:734-748）传入，去掉 15 次 `eval_dims` 重扫与约 750/1,214 次 unpack。
2. `ctx.rs:280-290`：加 `words_per_exp==1` 特化，用 shift/mask 解三个指数，两个 `assert_eq!` 降为 `debug_assert_eq!`（每 gcd 1,214 次）。
3. `dense_mod.rs:77-84`：`column` 改为填调用者提供的 `&mut Vec<u64>`；当前每调用 151 次分配（content_hi 33、divide_columns 28、divide_dense2 70 等）。
4. `brown.rs:59-94`：`max_per_var` 每多项式算一次并向下传（当前 20 次/gcd、其中 10 次在 divides 内，每次两个 Vec）；`divides` 用 packed-word 最大值而不是 unpack。
5. `div.rs:147-220`：加便宜的 degree/shape 预筛（仿 `gcd.rs:3728-3800`），nvars≤3 时用 packed monomial 索引的 flat `Vec<u64>` 或对 ≤8 个除子项线性扫描，替掉 HashMap+BinaryHeap+SipHash（:496-505）。
6. `brown.rs:369-381`：`has_unit_coefficient_in(h,hi)`（:258-287 已有）时跳过 `content_var` + `h.divides`；`dense_mod.rs:654-661` 的两次 `divide_dense2` 用其已计算的 degree/leading-column 预筛（:434-457）门控。
7. `nmod_ops.rs:168-198`：批量 Newton 分母（前缀/后缀积，一次求逆），改用 `dense_mod::fast_inv`（:191-218）；点列是连续整数（`brown.rs:319-331`），可用 transposed-Vandermonde 解（`gcd.rs:2455-2560`）每系统一次求逆。
8. `brown.rs:311-317` 与 `dense_mod.rs:603-605`：用 1–2 个随机一元图采样的 gcd 次数界替代 `min(dlo_a,dlo_b)`（仿 `get_gcd_var_bound`，`gcd.rs:2184-2290`），失败再回退 min 并依赖既有滑动窗口重试（`brown.rs:358-382`）；本 fixture 使 need 5→4、need2 5→4，47 个基例减约 27 个。再把 `zippel.rs:189-190` 的 `2d+2` 改成 `gamma_deg+d+1`，并把 `gcd_dispatch.rs:284-287` 的 0.25 密度门换成点数比较（或复用 `GcdInfo::prefer_zippel`）。

### 8.10 优先级

按「可回收差距 × 实现成本」排序；只写与 §7 的增量关系，不重复 §7 的 P1/P2 全文。

| 序 | 增量动作 | 可回收差距 | 实现成本 | 与 §7 的关系 |
|---|---|---|---:|---|---|
| 1 | S1/S2 素数筛改为 DDF-only 计数、唯一素数做一次 EDF（S1 第 1 条、S2 第 4 条） | 9.88M（S1 差距 42.5%）+ 1.5–1.9M（x12） | 低 | §7 P1「cyclotomic 3.25×」应据此重新定级 |
| 2 | S6 modular 内层 unchecked + exact emit/pack 内联（S6 第 1–3 条） | 227.7M（zp 81.6%）+ 约 45M（exact 59%） | 低 | §7 P2「小度数 Fateman」并入此项，不再单列 |
| 3 | S4 `together` 按 d 去重 + `factor_multivariate_z` 单变量快路径（S4 第 2、4 条） | 717k/822k（87%） | 低–中 | §7 P1「5B 代数差距」的最高性价比入口 |
| 4 | S1 重组删补乘积重建（S1 第 2 条） | 9.70M（S1 差距 41.8%） | 低 | §7 P1 5B |
| 5 | S5 cancel 入口结构化预约分（S5 第 1 条） | 550.6k/751.7k（73–81%） | 中 | §7 P2「rules_cancel 16t」应撤回并行假设 |
| 6 | S3 二元结式模路径（S3 第 1 条） | S3 绝对差 95.5%（141.5 µs） | 中 | §7 P1 5B |
| 7 | S2 前端 gcd/divides + `factor_expr` Arena（S2 第 1–3、9 条） | 2.0M（26%）+ 0.80M | 中–高 | §7 P1 5B |
| 8 | S7 求值结构外提 + 认证预筛（S7 第 1、5 条） | 约 83% of gcd_zp 差距 | 低–中 | 新条目；绝对值小（23 µs） |
| 9 | S1 非首一去 `lc^(n-1)`（S1 第 4 条） | non_monic 1.82M | 中–高 | §7 P1 5B |
| 10 | S1 LLL 阈值 r>6（S1 第 3 条） | s4 的 11.8M 子集枚举 | 简单 | 依赖第 4 项先落地 |

- **§7 P1（cyclotomic_24 的 3.25× 退化）**：复核显示 5.12× 的基线取自 run4 的 min（0.162 ms），而同次中位数 0.462 ms；指令口径只有 1.6–1.7×。因此「3.25× 退化」的 ratio-of-ratios 也继承了同一次非代表性 min，应先按第 1 项验证素数筛收益，再判断是否还需要 scratch 作用域复用。S1 的复核没有发现 scratch 相关的直接证据，也没有验证它。
- **§7 P1（5B 代数差距）**：本章把它拆成上表 1/3/4/6/7/9 六项；其中第 1 项同时覆盖 `factor_z` 与 `rules_factor_expr/x12`，是唯一一处「一改两个子系统」的修复。
- **§7 P2（rules_cancel 16t 比 1t 慢 1.8×、比 Symbolica 慢 10.3×）**：不成立。同一进程 2000 reps 下 1t/16t 指令差 0.049%，min 47.2 vs 48.1 µs、median 50.0 vs 50.5 µs；§4.2 的 129.3 µs 是全量套件单次采样。该 P2 应从「并行反向」改为「1t 结构问题」，即上表第 5 项。
- **§7 P2（小度数 Fateman 单线程劣势）**：这不是独立的「小度数」问题，而是 S6 稠密内核的常数因子；d8–d14 的 exact 与 d10/d15 的 zp 都走同一内核缺陷，随上表第 2 项一起消失，不需要单独分支。

### 8.11 证据与限制

**复核状态。** S1–S7 七个子系统全部 `verified=true`，没有 `verified=false` 的子系统；以下列出被更正的结论、无法量化的部分，以及本章没有采用的说法。

**已纠正的结论（正文已按更正后的说法）。**
- S1：①「对前 10 个素数每个都跑完整 DDF+CZ」不准确——`factor_z.rs:600` 先用 `is_squarefree_dense` 筛掉非平方自由像，实际每轮 9/5/8/7 次（共 29），不是 40。②「83% 是纯粹为计数而跑的 EDF」把口径混在一起——83.4% 是 EDF 占 modular 的比例；选中素数的 EDF 1.353M 会被保留，真正可避免的是 9.881M（modular 的 73.4%、EDF 的 88.0%）。③「Symbolica 对 d<32 只试到第一个合适素数」过宽——8≤d≤31 且任一系数 >32 bit 时还有最多 8 个 DDF-only scout（:10259-10300），本组四例未触发；screen 每例实际尝试 2–4 个素数，只有 1 个被接受做 DDF。④「7 倍于必要的因子分解」是 29 次完整分解 vs 4 次 DDF 的计数比；按模像尝试是 29 vs 13，成本差在 EDF。⑤ Hensel 的「−1%」应为 −3.8%（−1% 是它在总差距中的占比）。⑥ 重组「31.4 次多项式乘/候选、约 12×」是口径错误（把 12 次调用的全程 5838 次乘 / 186 次除当成单次）；s4 约 162 个候选、1680 次乘≈10 次/候选，Symbolica 约 183 次 `mul_dense`/16 次 quot_rem；可复现的是 11.81M vs 1.60M（7.4×）与 62.5%。⑦「dominant」的强度：按完整 modular 阶段差距 12.5M/23.24M=53.8% 是最大单项；按可避免量 9.881M=42.5% 与重组 9.70M=41.8% 几乎并列，不能理解为它单独解释近一半差距。⑧ cyclo 的「快路径 = LLL 成功 vs 回退」仍是未验证推断（见下）。
- S2：① `divides`/哈希子项被夸大——bivar inclusive 755k/次、哈希 self 274.6k/次（原 938k/627k）；trivar 约 872k/299k（原 1.08M/690k）。②「每个 gcd 走启发式」不成立——bivar `gcd_heuristic_z` 63 次（≈1/分解，`gcd_impl` 249 次），trivar 247 次（≈4/分解）；启发式自身 341k/787k，占 15%/28%，44%/50% 还含 `content_and_pp`、`gcd_impl` 的直接 divides、primitive/deflate。③「解释 7.9M 中的 2.6M（33%）」偏高——按净额是 2.005M（26%），计入 content_var/factor_separable 后 2.29M（29%）。④「Symbolica 省掉 content_var 递归」不成立——`factor_separable`（:3054-3094）同样逐变量做 content gcd（119k/次），两边 gcd_impl 次数同量级（373/63、309/62），差别是单次成本 5–8×。⑤ perf 在本机对并发敏感（同一确定性负载 157M–212M），报告用的 144M/39.45M 在低端；分项以 callgrind 为准，`/62` 与 `/63` 会带来约 1.5% 抖动。
- S3：①「这些输入里每个 base 都是 1，`zpow_int` 纯浪费」不成立——镜像复算显示 content/lc 的底数大多 |base|>1，`zpow_int` 主要在真做幂；第 4 条微优化只能省少数几次。②「15.5 次/deg-8 判别式」是 deg8(18) 与 deg6(13) 的平均。③ Ducos 的 adjacent step 对每个输出系数做两次精确除法（:350、:373），不是一次；`zdiv_exact_scalar` 只在 p<0 分支运行，36 = 30 在 PRS 内 + 6 次判别式收尾。④ 引用细节：159.5 µs 是 zym-1t 文件的值（zym 文件的 min-of-mins 是 163.1 µs，两者给出约 95.5% 的二元份额）；`main.rs:1464` 是 discriminant 调用；`cross_bench.rs` 的 resultant_z 段到 3338。⑤ 7.05× 是「41× 求值次数」与「每次求值更重的大整数 PRS」的乘积；同一常数因子也作用于 205 次二元求值内部，所以「一个算法选择」是主导结构原因，不是唯一原因。
- S4：①「Symbolica 的 together 一次都不分解」不成立——`poly.rs:2075` 的 `b.inv()`→`FactorizedRationalPolynomial::inv`→`self.numerator.factor()`（`factorized_rational_polynomial.rs:729`）对四个原始分母各分解一次；callgrind 12 次/3 次 together（4 次/调用）、30,452 Ir/调用（235k 的 13%）。② 因此「0.746M（91%）来自因式分解」是净差的上界——净因式分解差 747.5k−30.5k=717k，占 perf 差 822k 的 87%（占 callgrind together 差 863k 的 83%）。③ a1/a2 的逐 variant 拆分（3.391M/1.120M、0.656M/0.732M）未独立复现：所述「在第一个 JSON 行处 disable」在本 harness 里因 Rust stdout 块缓冲而无法按相位生效，只有 pair 总量与两者之和吻合。④ 引用/细节：apart 走的是 `poly.rs:1704-1737` 的 `try_to_rational_polynomial`，不是 1968-2000 的 factorized 版本；12 次 `factor_squarefree` 全部来自 12 次 FMZ，apart_impl 的 6 次 `factor_univariate_z` 走 Yun 而不是 `factor_squarefree`；a2 并非「不放大」——`together(a2)=L·E^-1·L^-1` 不抵消，`num_den` 给出 deg4/deg8，随后 `dgcd` 除掉 L。⑤ 墙钟比值直接取自任务材料，本会话未重测。
- S5：① Q·G 实为 11 项（z³·1 与 5·z³ 合并为 6z³），不是「两份 12 项」；`from_dag` 摊到 23 项约 10.5k Ir/项（原 10.2k）。②「约 86%」是 cycles 口径估计（依赖约 3 Ir/cycle，且本机 cycles 抖动大）；确定性指令口径是 550.6k/751.7k=73%（cancel-vs-cancel）或 550.6k/676.1k=81%（整程序）。③ Symbolica cancel 本体实测 41.9k Ir/rep（gcd 21.0k），略低于原 45.8k/22.0k；3 次样本含首次 workspace 初始化。④ 未消约的 4 因子 Mul 应产生 4 次 `to_polynomial`，不是「至少 3 次」。
- S6：① d≤14 的系数界不是「最大 5.4e16」——d14 的界是 3.46e18（仍 < i64::MAX），d12 是 5.0e15；「全走 i64」的结论不变。②「`max_per_var` 每乘 2–4 次」只对 exact 成立；modular d10/d15 实测 9 次/乘，d20 才是 10 次。③ 41,248 次 unpack 的拆分是 max_per_var 25,504 + `DegreeSlicePlan::build` 15,744；第 4 条只能省约 3.1M，不是全部 4.99M。④ exact 差距并非全部来自输出路径——内核 task self 也高 18%（123.88M vs 104.68M），输出/内存净差约 45M 占 76M 的 59%。⑤ Symbolica 0x4b8a10 是 64-bit `mul`（操作数为零扩展 u32），不是 32-bit 指令。
- S7：① cause 2 的 8 项按原数字相加约 205.5k，不是 165.4k；独立复测 206,121，扣掉 Symbolica 的 18.4k 后净超出约 188k，与原因 1 的 146k 相当甚至更大，所以「43% vs 36%」的排序不成立，应表述为「两个相当的最大块」。② 0.960M 的 ±0.5% 是拟合残差，不是参数误差——只有 `C_med+4·C_small≈2.47M` 被约束住，C_small 独立测为 0.383–0.390M 时 C_med 为 0.92–0.94M；比率是 1.6–1.7×，不是 1.73×。③ cause 4 的 need2 不是约 7：按代码与 fixture 得 gamma 列为常数、d=4，need2=5；proposal 的「7→4」应为「5→4」。④ Symbolica `solve_vandermonde` 每调用 3 次，不是 10 次；`solve_shifted` 9 次正确。⑤ 63.1k 的对照没算 `LastVariableEvaluationContext::evaluate` 25.6k + `new` 3.2k；like-for-like 的 eval 净超出约 146k，不是 174k。⑥ cause 3 的「44.9k+5.8k+1k≈89.7k」三项只有 51.7k，需再加 `__divti3`/`__modti3`/u128_div_rem 约 37.8k 才成立；定性不变。

**无法量化或未验证的部分。**
- S1：cyclotomic_24 的 Symbolica 快路径为何快 2.9×（LLL 成功 vs 回退子集枚举）是调查的推断，没有独立证据；本会话只验证了计时文件的 min/median 双峰本身。
- S1：`factor_z` 的 Hensel 周期份额来自 perf 采样，主机并发下不稳定，只作次要证据；未单独测量 sym_mod/imod 的周期成本。
- S2：`factor_expr` 的 Arena 0.43–0.47M/调用与 xy 的 39% 来自调查的 callgrind，复核未单独复测；perf 绝对指令数不可复现，只采用 callgrind 的分项与比值。
- S3：二元路径「约 0.33M 指令」的模像估计是算术外推（41×约 6k + 约 15k），没有构建或运行；Symbolica 的默认（非 CRT）二元路径未测，结论来自源码推断。
- S4：a1/a2 的逐 variant 指令拆分未独立复现；「a1 的 together 前置段约 1.94M、占 a1 差距约 70%」是按展开项数 3:1 分配的估计，不是单独测量值。
- S5：Symbolica「解析期已消掉 G」是推断——release 二进制无 DWARF，无法在 gdb 打印 MulView 子节点数；依据是调用计数（2 次 `try_to_polynomial`/1 次 gcd/1 次 pow）、canonical Mul 是扁平列表、`univariate_content` 只在 P 对 y 线性时触发。若实际是 12 项对 12 项的 gcd，则 gcd 对比在相同输入上为 22.0k vs 342.9k（15.6×），dominant 的量化与排序不变，措辞应改为「gcd 常数因子」。Symbolica `gcd_nontrivial` 内部命中哪一支（linear-variable 分支最吻合，但应产生第 3 次 `try_div` 而实测只有 2 次）只有中等置信度。
- S6：exact 的每 d 指令数不能直接分离（d8/d10 共享 base reps=5、d12/d14 共享 2），正文只报 d8+d10 与 d12+d14 的和；每 d 拆分是按 pair/term 比例的推断。d20 exact 不在 benchmark 中。16t 数据全部引用报告，未重测。
- S7：未构建，zym 的 Zippel 未在本 fixture 实跑，「8 个图 vs Brown 5 个」由 `zippel.rs:189-190` 推导；Symbolica 的顶层图数与变量序由 `gcd.rs:3454-3456` 与实测 18 次 `univariate_gcd`/16 次 evaluate 推断；墙钟 52.4/29.2 µs 未重测。profile 中出现的 `HashMap<SmallVec<[u64;4]>, Coeff8>`/`push_heap::<Coeff8>` 调用（90 次/medium gcd）疑似链接折叠/归属伪影，已从数字中排除。

**方法与限制。**
- 墙钟全部引用 `results-zv1` / `results-zv1-isolated` 的已记录值，本会话没有重测隔离墙钟（避免并发污染）；指令数在 callgrind 下确定性复跑，`perf` 只用斜率/差分与方向性确认。
- Symbolica 受许可证限制只能单线程，因此 `zym-1t` 是公平列；16t 列不是同核对比。
- 未运行 `cargo build` / `cargo test`，未修改任何源码；全部测量使用既有 release 二进制（其 mtime 晚于相关源码）。
- S2 与 S5 的 perf 绝对值在本机不可复现（S2 同一负载 157M–212M；S5 cycles 两次 502.7M vs 657.4M），正文的分项与比值以 callgrind 为准。

**源码完整性。** 写入前 `/tmp/zym-p5ab-investigation/verify-source.sh` 的输出为：

```
SOURCE_INTEGRITY ok=164 changed=0
SCRATCH_FILE_COUNT=858
```

即 164 个受检源文件全部未改动（`changed=0`），临时工作区共 858 个文件。该临时工作区 `/tmp/zym-p5ab-investigation` 在本章写入时**仍存在**（`ls -ld` 显示 **14 个子目录**；`ls -la` 的 16 个目录项含 `.` 与 `..`），本子代理没有删除它，因此当时不能写作「已删除」；该工作区将在全部子代理结束后由运行该调查的会话删除。
