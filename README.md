# Zym

> **状态：开源（MIT License）** — 纯 Rust 编写、零 C/C++ FFI 核心依赖的高性能跨平台符号计算库（CAS），原生支持 Native 多核 SIMD、WebGPU (`wgpu`/WGSL) 与 `wasm32`。

Zym 的核心数学内核（Phase 1–6）已全部完工，覆盖表达式规范化、位打包多元多项式、因式分解、模 GCD、精确/符号/稀疏电路线性代数、符号微积分、Gröbner 基与 FGLM、规则重写、多层 JIT 数值求值、中缀/LaTeX 双向语法、电路并联化简及溢出安全的稳定算子。Phase 6 起提供三端统一 API：Rust 门面 `crates/zym`、Python 绑定 `zym-py`（`import zym`）与 WebAssembly 绑定 `zym-wasm`。

---

## 1. 核心架构特点

- **极致紧凑、热冷分离的扁平内存模型 (`zym-core`)**
  - **`Node8`（8 B POD，`repr(C)`）**：`payload: u32 + arity: u16 + flags: u8 + op: u8`，每条 64 B 缓存行精确装载 8 个节点；子节点存放于独立连续 `ChunkedVec<ExprId>` 数组，支持 $O(1)$ 随机访问与无锁并发读取。
  - **`NodeMeta`（16 B 冷 SoA）**：`hash64`、`feat_mask`、`n_trig`、`n_ops` 独立存储，避免遍历热路径污染缓存行，同时为规则引擎提供 $O(1)$ 门控与代价度量。
  - **`Coeff8`（8 B Tagged）**：直接内联 62-bit 有符号整数（±(2^62−1)）与 30/32-bit 小有理数；溢出时自动提升至基于纯 Rust `malachite-nz` 的 `BigArena`，运算结果回落范围后自动降级回内联表示。
  - **零分配规范化与确定性 Hash Consing**：`Add`/`Mul` 的展平、排序与合并在线程本地暂存区原地完成（缓存命中严格 0 次堆分配）；全局规范序由 `(op, hash64, structural_cmp)` 唯一决定，与构造/线程顺序无关。
  - **双区回收与零泄漏保证**：`BaseRegion` / `ScratchRegion` 隔离 + 线程本地可复用私有 Arena 池，在重写、代数、微积分与 Gröbner 管线结束后一键清空临时节点与大数槽位，确保托管调用 `base_big_delta == 0`。
- **统一 Rust 门面 (`crates/zym`)**：`Context`（隔离 Arena + 假设作用域 + 解析/Gröbner/批量化简/多输出编译）、`Expr`（四组合运算符 + `i32`/`i64` 标量、全套化简/电路折叠/微积分/AST 只读内省）、`Matrix`/`IntMatrix`（含 `eigenvals` 与 HNF/SNF/LLL）、lock-free `CompiledProgram` 与零分配 `RealSweepSession`/`ComplexSweepSession`/`ComplexSoaSweepSession`；`prelude` 一行导入，`raw` 直通 9 个引擎 crate，纯 Rust 零 C/C++ FFI。
- **可扩展语义侧表 (`Op::Ext`) 与三值假设系统**：不膨胀 8 B `Node8`，通过侧表承载 `Assumptions` / `ask` / `refine`（三值逻辑 `True` / `False` / `Unknown`）、区间/集合，以及严格诚实的惰性微积分节点（`Limit` / `Integral` / `Sum` / `Order`）。
- **异构算力与无痛跨平台**：核心数据结构均为定长 POD，零指针追逐；CPU 侧结合 AVX2/FMA 与持久工作池，GPU 侧基于 `wgpu`/WGSL 单 `CommandEncoder` 批提交与常驻显存池，13 个库 crate 中的 10 个支持 `wasm32-unknown-unknown --no-default-features` 零警告编译（`zym-gpu` 依赖原生 wgpu，`zym-py` 为原生 Python 扩展，`zym-wasm` 为独立的 `wasm-bindgen` 门禁，三者不在 10-crate 门禁之内；`zym` 门面默认不链接 `wgpu`）。

---

## 2. 工作区拓扑（13 个库 crate）

```text
                    ┌──────────────────┐   ┌──────────────────┐
                    │   zym-calculus   │   │   zym-groebner   │
                    │ 级数/极限/积分/和 │   │ Buchberger/F4/FGLM│
                    └────────┬─────────┘   └────────┬─────────┘
                             │                      │
             ┌───────────────┴──────────┬───────────┴──────────┐
             ▼                          ▼                      ▼
     ┌───────────────┐          ┌───────────────┐      ┌───────────────┐
     │   zym-rules   │          │  zym-linalg   │      │    zym-jit    │
     │ AC/Fu/化简/求导│          │ 稠密/稀疏MNA/  │      │ 扁平SSA/SIMD/ │
     └───────┬───────┘          │ 符号矩阵/HNF  │      │ WGSL 求值后端 │
             │                  └───────┬───────┘      └───────┬───────┘
             ▼                          │                      │
     ┌───────────────┐                  │                      │
     │  zym-factor   │◄─────────────────┘                      │
     │ 因式分解/模GCD │                                        │
     └───────┬───────┘                                         │
             ▼                                                 │
     ┌───────────────┐          ┌───────────────┐              │
     │   zym-poly    │─────────►│    zym-gpu    │◄─────────────┘
     │ 位打包多变多项式│          │ wgpu/WGSL 内核 │
     └───────┬───────┘          └───────┬───────┘
             └──────────────┬───────────┘
                            ▼
                    ┌───────────────┐   ┌───────────────┐
                    │   zym-core    │◄──│  zym-syntax   │
                    │ Arena/Coeff8  │   │ 中缀/LaTeX 双向 │
                    └───────────────┘   └───────────────┘
```

| Crate | 核心职责 | `wasm32` (`--no-default-features`) |
| --- | --- | --- |
| `zym-core` | `Node8`/`NodeMeta`/`ExprId`/`Coeff8`/`BigArena`、分块无锁读 Arena、分片 Hash Consing、双区 `Base`/`Scratch`、持久工作池、`Op::Ext`（含 `ExtKind::Parallel` + `HAS_PARALLEL` 特征位）与 `Assumptions`；零分配规范 `Arena::parallel`（展平/排序/谐波合并） | PASS |
| `zym-poly` | FLINT 式位打包 `MPoly`/`NmodMPoly`、Johnson 堆/稠密数组/Kronecker/NTT 乘法、精确除法、子结果式/结式/判别式、Sturm 实根隔离、Aberth–Ehrlich 复数求根 | PASS |
| `zym-factor` | 一元 $\mathbb{F}_p[x]$ 与 $\mathbb{Z}[x]$（`u64` 平衡 Hensel 树 + van Hoeij 迹格 LLL）因式分解、多元 $\mathbb{Z}$ 分解（模无平方证书 + 30-bit 单素数模路径 + Wang LCC）、Brown/Zippel/稠密二元 GCD | PASS |
| `zym-linalg` | 精确稠密 `det`/`solve`（Bareiss / 多模并行波 / Dixon）、稀疏电路 MNA 静态消元计划与传递函数求解、一般符号矩阵 `SymMatrix`（`det`/`rref`/`solve`/`inv`/`charpoly`）、整数矩阵 `HNF`/`SNF`/`LLL` | PASS |
| `zym-gpu` | `wgpu` 上下文与常驻显存池、单 `CommandEncoder` 融合 Stockham NTT、GPU 基数排序稀疏多项式乘、常驻批量模 LU 与 WGSL 批量求值（含无头 CPU 回退） | Native / WebGPU |
| `zym-jit` | `Instr8`（8 B）扁平 SSA 指令流、拓扑 CSE / CPE / 线性扫描槽位复用、骨架哈希缓存、Tier 0–2（标量 / SIMD 解释器 / WGSL；Cranelift 后端为可选 stub，未接线）与复数 Bode 扫频；`ExtKind::Parallel` 原生 SSA 降级；溢出/下溢安全的 `Hypot2` / `LogSumExp2` 稳定算子（标量、`f64x4`、AVX2+FMA、复数 SoA、WGSL） | PASS |
| `zym-rules` | 特征位门控判别网、迭代式 AC 匹配器、严格零膨胀 `simplify_fast` 与多线程批量化简 `simplify_fast_batch`、Fu 三角化简策略 DAG、`expand`/`cancel`/`apart`/`together`/`factor_expr`/`diff`/`solve`；电路并联 `expand_parallel`/`fold_parallel`（导纳域分组、防误折叠守卫）与 SymPy 级 `powsimp`/`powdenest`/`logcombine`/`expand_log`/`radsimp`/`sqrtdenest`/`nsimplify` | PASS |
| `zym-syntax` | 中缀与 LaTeX 双向解析/打印（无损 round-trip、`||`/`\parallel` 电路并联、`parallel(...)` 结构逃逸、深度/栈预算守卫）、完整 `Op::Ext` 覆盖与 `Pretty`/`Canonical` 显示序 | PASS |
| `zym-calculus` | 脱离 Arena 的 $O(n^2)$ 递推 Taylor/Laurent/Puiseux 幂级数、记忆化 Gruntz 极限、阶梯式积分（表/$u$-代换/Hermite/Rothstein–Trager/分部/带奇点守卫定积分）、Faulhaber 与 Gosper 求和 | PASS |
| `zym-groebner` | `Lex`/`GrLex`/`GRevLex`/`Block` 单项式序、Gebauer–Möller 约化 Buchberger、AVX2 Montgomery A/B/C/D 分块 F4（$\mathbb{F}_p$ 与打包原语整数 $\mathbb{Q}$）、FGLM 零维转换与多项式方程组求解 | PASS |
| `zym` | 统一 Rust 门面（零样板 API）：`Context`（隔离 Arena、假设作用域、解析/Gröbner/批量化简/编译、`stats` 与 `with_arena*` 逃逸口）、`Expr`（四组合运算符 + `i32`/`i64` 标量、全套化简/电路折叠/微积分/AST 只读内省/`evalf`）、`Matrix`（符号矩阵 + `eigenvals`）与 `IntMatrix`（HNF/SNF/LLL）、lock-free `CompiledProgram` 与零分配 `RealSweepSession`/`ComplexSweepSession`/`ComplexSoaSweepSession`、`prelude` 与 `raw`；纯 Rust、默认零 `wgpu` | PASS |
| `zym-py` | PyO3 Python 绑定（`import zym`）：默认/隔离 `Context`、`Expr` 运算符与 `_repr_latex_`、SymPy 级化简/微积分/Gröbner/矩阵、`compile` / `compile_batch` 多输出 `CompiledProgram` 与 Buffer Protocol 零拷贝 `eval_into`/`eval_complex_into`/`eval_complex_soa_into`、`SweepSession` 固定缓冲参数扫描；`pyo3/extension-module` 仅由 `pyproject.toml` 开启 | Native only（不参与 `wasm32` 门禁） |

---

## 3. 性能实测概览

测试环境：AMD Ryzen 7 8845H（8C/16T），WSL2 Linux，rustc 1.100.0（`opt-level = 3, lto = "thin", codegen-units = 1`）。所有跨库数据均采用**隔离新进程 Best-of-5** 与统一规范校验和验证（**0 失配**）。

### 3.1 11 库全景横评汇总（7 大领域，37 测试族，820 对）

详细数据见 `docs/compare/benchmark-2026-11-25-full-landscape.md`（比值 = `zym / ref`，`< 1.0` 表示 Zym 更快；参考库均为单线程运行，`zym-1t` 为公平单核对比；gmpy2 行已按 2026-11-27 的 malachite-nz 0.15 升级重新测量）：

| 参考库 | 交集对数 | `zym-1t` 几何平均 | `zym-16t` 几何平均 | `1t` 胜场 | 备注 |
| --- | --- | --- | --- | --- | --- |
| FLINT 3.6 (`python-flint`) | 52 | **0.962×** | **0.719×** | 21/52 | Domain B 0.465×；Domain D 见下方 `p5d3`/`p5d4` 更新 |
| Symbolica 3.0.2 | 73 | **0.400×** | **0.321×** | 50/73 | 含新增 `katsura5_fp` 与多项式求解；微积分级数 6/6 全胜（0.020×） |
| Alkahest 3.14.0 | 20 | **0.327×** | **0.237×** | 19/20 | 共享 DAG 批量求值 1t 快 10.3×、16t 快 83.6× |
| Giac 2.1.0 | 83 | **0.249×** | **0.207×** | 65/83 | 微积分 19/19 全胜（0.086×）、Gröbner 8/8 全胜（0.064×） |
| NumPy 2.3.5 | 6 | **0.109×** | **0.036×** | 5/6 | 百万点 JIT 求值 16t 仅 4.39 ms（快 15.5×） |
| SymEngine 0.15.0 | 35 | **0.085×** | **0.064×** | 30/35 | 规则重写与级数全面领先 |
| SimpliPy 0.15.0.dev2 | 1 | **0.078×** | **0.077×** | 1/1 | 1 万条语料化简（见下方 `p5d4` 16t 更新至 5.81 ms） |
| GinacSym 1.0.7 | 42 | **0.060×** | **0.047×** | 39/42 | 跨领域领先约 16× |
| msolve 0.11.0 | 8 | **0.026×** (净 **0.054×**) | **0.026×** | 7/8 | 扣除 1.72 ms CLI 启动地板后仍大幅领先 |
| SymPy 1.14.0 | 96 | **0.012×** | **0.011×** | 89/96 | 跨领域领先约 83×；覆盖最广，兼作主要语义对照 |
| gmpy2 2.3.2 | 3 | **0.913×** | **0.908×** | 1/3 | malachite 0.15 SIMD FFT；131 Kbit 0.54×，16 Kbit 1.29×（见 `docs/compare/benchmark-2026-11-27-malachite-015.md`） |

### 3.2 最新优化与多核扩展亮点（`p5d3` & `p5d4`）

全景横评后的三轮定向优化（`docs/compare/benchmark-2026-11-25-p5d3.md`、`docs/compare/benchmark-2026-11-26-p5d4.md`、`docs/compare/benchmark-2026-11-27-malachite-015.md`）：

* **大整数乘法 (`bigint_mul`)**：`malachite-nz` 0.4.22 → 0.15.0（`wide` SIMD + lazy reduction），1t 131 Kbit **`0.095 ms`**（gmpy2 `0.177 ms` 的 **`0.54×`**，反超 1.86×）；1t 三项几何均值 **`1.699× → 0.913×`**，16 Kbit 也压到 **`1.29×`**。

* **批量符号化简 (`simplify_fast_10k`)**：1t `28.17 ms` → 16t **`5.81 ms`**（4.85× 多核加速，对比 Symbolica `0.061×`、Alkahest `0.084×`）。
* **大矩阵精确行列式 (`det_z`)**：16t 在 `n = 48 / 64 / 96 / 128` 全面反超 FLINT；`n = 128` 达 **`3.03 ms`**（7.07× 多核加速，对比 FLINT `0.612×`、GIAC `0.602×`）。
* **F4 Gröbner 基 (`groebner_fp`)**：`cyclic4_fp` **`9.9 µs`**、`katsura4_fp` **`~100 µs`**（`0.54×` Symbolica）、`katsura5_fp` **`1.08 ms`**（反超 msolve 净耗时 `0.79×`）、`katsura6_fp` 16t **`14.72 ms`**。
* **三角化简 (`trig_morrie/trigsimp`)**：`343.5 µs` → **`6.59 µs`**（52.1× 提速）。
* **内存与零泄漏**：全部 4 套托管泄漏审计（`algebra` / `rules` / `calculus` / `groebner_linalg`）均保持 `base_big_delta == 0`，峰值 RSS 在 **6–32 MB** 区间。

### 3.3 Phase 6A 新增能力

* **`zym-syntax` 双向语法层**：中缀与 LaTeX 无损 round-trip；默认以 `parallel(a, b, ...)` 表示并联，电路预设下 `||` 与 `\parallel` 直接读写 `ExtKind::Parallel`；`||` 优先级严格位于 `+` 与 `*` 之间（`R1 + R2 || R3 == R1 + (R2 || R3)`），分数与加法支路自动加括号。
* **`ExtKind::Parallel` 与电路并联化简**：`zym-core` 提供零分配规范构造 `Arena::parallel`（嵌套展平、`NaN`/`0`/`oo` 语义、确定性排序、同支路谐波合并）；`zym-jit` 将其直接降级为 `k` 个 `Recip` + `k-1` 个 `Add` + 末尾 `Recip`；`zym-rules::circuit` 的 `fold_parallel` 在导纳域把 `R1*R2/(R1+R2)`、`R/(1+s*R*C)`、`R1*(R2+s*L)/(R1+R2+s*L)` 等折回 `R1 || R2` / `R || (1/(s*C))` / `R1 || (R2 + s*L)`，并用符号出现次数与数值分支守卫拒绝 `1/(R1+R2)`、分压器等误折叠。
* **`Hypot2` / `LogSumExp2` 稳定算子**：`zym-jit` 识别单位系数结构 `sqrt(Σ x_i^2)` 与 `log(Σ exp(x_i))`，降级为平衡二叉 `Hypot2`/`LogSumExp2` 指令；标量、`f64x4`、AVX2+FMA、复数 SoA（wide4/AVX2）与 WGSL（F32/F64，按需内联 `zym_hypot2`/`zym_lse2`）语义一致；`hypot(3e200, 4e200) = 5e200`、`log(exp(1000)+exp(1000)) = 1000 + ln 2` 均无溢出，`sqrt((1e200)^2 + (1e200 i)^2) = 0`；非单位系数 `c*x^2` 不触发折叠，保护 `SkeletonCache` 常量槽位替换。

### 3.4 Phase 6D 新增能力：零拷贝 Wasm + WebGPU 绑定 (`zym-wasm`)

* **完整 JS/TS 符号 API**：`ZymContext` / `ZymExpr` / `ZymMatrix` / `ZymIntMatrix` 与 `zym-py` 等价（camelCase），所有二元运算均为 `&self` + `&ZymExpr` 借用，JS 侧操作数不会被移动或置空；跨 `ZymContext` 混用抛出明确 `JsError`。
* **零拷贝数值扫描**：`ZymProgram.createRealSession/createComplexSession/createComplexSoaSession` 在创建时一次性分配 Wasm 线性内存中的输入/输出平面，`runParams` 原地调用 Phase 6C.1 的 `eval_multi_*_into` 内核（0 次堆分配）；`varView(i)`/`outView()` 每次返回基于**当前** `memory.buffer` 的新 `Float64Array`，1,000 次参数更新不触发任何 `memory.grow()`，`close()` 前的视图永不失效。
* **`wasm32` `simd128` 复数内核**：`wide::f64x4` 无 `simd128` 后端，`zym-jit` 新增 `#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]` 的双通道 `f64x2` 复数内核（100k 点三输出 Bode 扫描 **1.33×**，SoA **1.34×**）；实数路径经 A/B 验证 2-lane 反而更慢，保持原 4-lane 内核，原生与无 `simd128` 的 `wasm32` 构建完全不变。
* **零回读 WebGPU**：`emitWgsl(precision?)` / `wgslDescriptor(precision?)` 输出 `@binding(0/1/2/3)` 直写式着色器与结构化描述符，`crates/zym-wasm/js/webgpu_bode.mjs` 演示常驻 `GPUBuffer` + 每帧仅更新参数缓冲的浏览器渲染路径（Wasm 内不链接 `wgpu`）。

---

## 4. 构建、测试与验证命令

### 基础开发门禁（提交前必跑）

```bash
# 1. 格式与零警告检查
cargo fmt --all --check
cargo check --workspace --all-targets

# 2. 全工作区测试（Debug + Release）
cargo test --workspace
cargo test --workspace --release

# 3. 10-Crate WebAssembly 编译检查（必须 0 警告；zym-gpu / zym-py / zym-wasm 不参与）
cargo check --target wasm32-unknown-unknown \
  -p zym-core -p zym-poly -p zym-factor -p zym-linalg \
  -p zym-jit -p zym-rules -p zym-calculus -p zym-groebner \
  -p zym-syntax -p zym --no-default-features
# `zym` 门面默认（--no-default-features）不得把 wgpu 带入 wasm32 依赖树
cargo tree --target wasm32-unknown-unknown -p zym --no-default-features | grep -c wgpu  # 0

# 3b. Rust 门面门禁：doc-test + 100k 点 Bode 示例
cargo test --doc -p zym
cargo run --release -p zym --example circuit_bode

# 4. zym-wasm 门禁：Go 包 + Node 端到端测试（需 wasm-bindgen CLI 0.2.130 与 Node.js）
cargo check --target wasm32-unknown-unknown -p zym-wasm
RUSTFLAGS="-C target-feature=+simd128" \
  cargo check --target wasm32-unknown-unknown -p zym-wasm
cargo build --target wasm32-unknown-unknown --release -p zym-wasm
wasm-bindgen --target nodejs --out-dir crates/zym-wasm/pkg \
  target/wasm32-unknown-unknown/release/zym_wasm.wasm
node crates/zym-wasm/tests/node_suite.mjs   # 150 checks + 基准

# 5. 热路径零分配红线校验（发生非零分配会 panic）
cargo bench --bench arena_intern
```

### 微基准与跨库对拍

```bash
# 各领域微基准（`cargo bench` 不带参数可全跑；详见 benchmarks/README.md）
cargo bench --bench mpoly_mul
cargo bench --bench gpu_ntt_radix
cargo bench --bench modular_gcd_linalg
cargo bench --bench jit_eval
cargo bench --bench rules_simplify
cargo bench --bench circuit_mna
cargo bench --bench calculus
cargo bench --bench groebner_linalg
cargo bench --bench syntax
cargo bench --bench circuit_simp
cargo bench --bench nonlinear_dc
cargo bench --bench nonlinear_transient

# 单项快速运行 cross_bench（示例）
cargo run --release --example cross_bench -- --only-case calc_series,groebner_fp

# 校验与门禁评分
python3 benchmarks/compare/verify_p5ab.py <results_dir>
python3 benchmarks/compare/score_p5ab.py <full_results_dir> <isolated_results_dir>
```

---

## 5. AI Agent 协作指南与不可违背红线

任何接手本仓库的开发者或 AI Agent，在修改代码前必须先了解以下约束：

### 必读上下文文档

1. `docs/design.md` — 总体设计说明与勘误。
2. `docs/research/00-synthesis.md` — 竞品源码调研综合结论、内存布局 ADR 与反模式清单。
3. 最新基准基线：`docs/compare/benchmark-2026-11-25-full-landscape.md` 与 `docs/compare/benchmark-2026-11-26-p5d4.md`。

### 架构与工程硬红线

1. **核心布局不可破坏（编译期 `const assert` 锁定）**：
* `size_of::<Node8>() == 8`、`size_of::<ExprId>() == 4`、`size_of::<Coeff8>() == 8`、`size_of::<NodeMeta>() == 16`、`size_of::<Slot8>() == 8`、`size_of::<Nmod>() == 56`、`size_of::<FourierPrime>() == 24`、`align_of::<Shard>() == 128`。
* 严禁修改 `crates/zym-core/` 的核心节点布局；若非修复明确 Bug，不要改动 `zym-core`。


2. **纯 Rust 与来源合规**：
* 核心 crate 严禁引入 C/C++ FFI（如 `gmp-sys`/`flint-sys`）。
* 不得复制或移植 copyleft / source-available 参考库源码（FLINT LGPL-3.0、GiNaC/GinacSym GPL-3.0、Giac GPL、msolve GPL、CUMODP GPL、Symbolica Source-Available）。
* 仅允许从 permissive 许可来源移植少量规则/测试表并保留版权与许可声明（当前仅 SymPy BSD-3-Clause 的 `trigsimp`/Fu 规则表）；其余算法必须基于公开数学文献独立实现。

3. **显式栈与确定性**：
* 所有 DAG 遍历必须使用显式堆栈（`Vec<Frame>`），禁止无界递归。
* 规范序必须基于内容哈希与结构比较，严禁按 `ExprId` 分配顺序排序；所有并行路径在 `RAYON_NUM_THREADS=1` 与 `16` 下必须产出规范等价结果。

4. **零泄漏与诚实数学语义**：
* 所有高层入口必须在私有 Arena / `ScratchScope` 中完成中间计算，确保托管泄漏测试 `base_big_delta == 0`、`scratch_*_delta == 0`。
* 遇到不可判定符号（`Tri::Unknown`）、内部极点或非初等积分/求和时，必须返回规范惰性 `Op::Ext` 节点，严禁猜测闭式解。

5. **性能变更必须 A/B 举证**：
* 优化需使用 `perf stat -e instructions`（抗主机负载漂移）+ 交错新进程 Best-of-5 验证，并保留原始日志；负收益实验一律回滚。
* 涉及多核并行的代码与 `Cargo.toml` 依赖必须妥善处理 `wasm32` 条件编译。

---

## 6. 目录结构速览

```text
zym/
├── Cargo.toml                 # Workspace 配置与 release profile
├── crates/                    # 13 个库 crate（10 个 Rust 引擎 crate + 统一门面 + Python/Wasm 绑定）
│   ├── zym-core/
│   ├── zym-poly/
│   ├── zym-gpu/
│   ├── zym-factor/
│   ├── zym-linalg/
│   ├── zym-jit/
│   ├── zym-rules/
│   ├── zym-calculus/
│   ├── zym-groebner/
│   ├── zym-syntax/
│   ├── zym/                   # 统一 Rust 门面（examples/circuit_bode.rs、tests/facade_suite.rs）
│   ├── zym-py/                # PyO3 Python 绑定（maturin）
│   └── zym-wasm/              # wasm-bindgen WebAssembly 绑定（Float64Array / WebGPU）
├── benches/                   # Criterion 微基准（按领域命名，登记于根 Cargo.toml）
├── examples/                  # 可运行示例
│   ├── cross_bench.rs         # 统一跨库对拍入口（Rust）
│   └── python/                # uv 项目：`uv sync` 自动构建 zym 并安装 numpy/sympy
│       ├── zym_python_demo.py # `import zym` 端到端示例：符号/电路/零拷贝求值/参数扫描
│       └── zym_vs_sympy_demo.py # `sympy_compat` 与 SymPy 同进程并排对比：输出/等价性/耗时
├── benchmarks/                # 跨库 harness / 脚本 / 历史结果（详见 benchmarks/README.md）
└── docs/
    ├── design.md
    ├── research/              # 8 份竞品源码调研报告
    └── compare/               # 各里程碑性能报告与 11 库全景报告
```

---

## 7. 当前进度与下一阶段（Phase 6）

* [x] **Phase 1–2**：`zym-core`、`zym-poly`、CPU NTT 与 `zym-gpu`（WGSL 计算管线）
* [x] **Phase 3–4**：`zym-factor`、`zym-linalg`（稠密 + 稀疏 MNA）、`zym-rules`、`zym-jit`
* [x] **Phase 5A–5B**：`Op::Ext`、三值假设系统、完整因式分解/求根/有理函数变换与热路径压榨
* [x] **Phase 5C**：`zym-calculus`（幂级数、Gruntz 极限、阶梯积分、Gosper 求和）及跨库对拍
* [x] **Phase 5D**：`zym-groebner`（Buchberger/F4/FGLM）、`SymMatrix`、`HNF`/`SNF`/`LLL`、11 库全景横评与多核并行路径
* [x] **Phase 6A.1**：`zym-syntax` 中缀/LaTeX 双向语法层（无损 round-trip、`||`/`\parallel`、电路 `parallel` 预设）；`ExtKind::Parallel` 一等公民与 `expand_parallel`/`fold_parallel` 电路化简；SymPy 级 `powsimp`/`powdenest`/`logcombine`/`expand_log`/`radsimp`/`sqrtdenest`/`nsimplify`
* [x] **Phase 6A.2**：`zym-jit` 溢出/下溢安全的 `Hypot2` / `LogSumExp2` 降级与全后端求值（标量 / `f64x4` / AVX2+FMA / 复数 SoA / WGSL），并保持 `SkeletonCache` 常量槽位替换的符号安全
* [x] **Phase 6C**：`zym-jit` 多输出融合、标量参数、L1 分块 `complex128` 与自旋池（6C.1）；lock-free `CompiledProgram` 与零分配 `SweepSession` 绑定层（6C.2）；`Matrix::eigenvals` 的 `charpoly → factor → solve` 精确特征值管线（6C.3）
* [x] **Phase 6B**：`crates/zym` 统一 Rust 门面（`Context`/`Expr`/`Matrix`/`IntMatrix`/`CompiledProgram`/零分配 `SweepSession`、`prelude` 与 `raw`），9 个引擎 crate + Python + Wasm 三端 API 至此闭合
* [x] **Phase 6D**：Python（`zym-py`：PyO3 + Buffer Protocol 零拷贝 + `SweepSession`）与 Web（`zym-wasm`：`Float64Array` 零拷贝 + `emitWgsl`/`wgslDescriptor` WebGPU 描述符）绑定

**Phase 6 已完成：Rust（`crates/zym` 门面）、Python（`import zym`）与 WebAssembly（`zym-wasm`）三端统一 API 均已交付。**

---

## 8. 许可证

本项目采用 [MIT License](LICENSE) 发布，Copyright (c) 2026 ToddZZF。

