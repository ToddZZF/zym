# Zym 功能缺口分析与后续开发路线（2026-11-21）

> **文档定位**：对比 `~/Code` 下的符号 / 数值计算库，回答一个问题——**zym 现在缺什么功能，下一步先做什么**。本文只讨论功能面；性能对拍、逐行实现差异见 [`docs/compare/README.md`](compare/README.md)。
>
> **对比对象**：SymPy、Symbolica、SymEngine、GiNaC/GinacSym、alkahest、FLINT、simplipy、gmpy2、CUMODP。
>
> **当前基线（本机实测）**：
> - `cargo check --workspace --all-targets`：通过。
> - `cargo test --workspace`：**297 passed / 0 failed / 8 ignored**（46 个 test binary）。
> - 源码规模：7 个 crate、约 305 个 `#[test]` 测试属性。
>
> **状态记号**：`✅` 完整或可直接使用；`🟡` 部分实现 / 范围受限 / 仅特定路径；`❌` 缺失；`—` 不适用或不属于该库定位。所有判断按本地源码和文档静态审计得出，不是性能评价；标 `🟡` 不代表慢，只代表能力不完整。

---

## 0. 一页结论

**一句话：zym 已经是一个很强的“代数内核”，但还不是一个“可用的 CAS”。**

### 0.1 已经很强的部分

1. **内存与规范化底座**：8 B `Node8`、全局内容寻址 Hash Consing、`(op, hash64, structural)` 确定性规范序、Base/Scratch 双 Region、显式栈遍历。这部分在 9 个参考库里是独一档的。
2. **精确系数与多项式内核**：`Coeff8`（62-bit 内联整数 + 内联小有理数 + 大数侧表）、位打包 `MPoly`/`NmodMPoly`、Johnson / Array / Hash / Kronecker-NTT 乘法、30-bit NTT、多元 GCD（Brown + Zippel）、Yun 无平方分解。
3. **线代与电路求解**：精确稠密线代（Cofactor / Bareiss / 多模 LU + CRT / Dixon）、CSR + Markowitz/最小度排序 + 静态消元槽位 + 电路 MNA 传递函数求解器——FLINT 没有稀疏矩阵和 AMD，这一块是 zym 的差异化资产。
4. **规则与 JIT**：59 条通用化简表规则 + 45 条 `trigsimp` 快速模式 + Fu `TR1..TR22`、显式栈重写引擎、符号求导、有限求解器；JIT 有标量 / SIMD / Complex / Fp30 / WGSL 五条路径，GPU 侧有批量 NTT、稀疏多项式乘法、批量模线代。
5. **工程质量**：297 个测试通过；关键布局有编译期 `size_of` 断言；CPU 仿真 GPU 后端让无 GPU 的 CI 也能跑等价性测试。

### 0.2 最大的六类缺口

| 编号 | 缺口 | 具体表现 |
|---|---|---|
| **G1** | **没有输入 / 输出 / 绑定** | 没有 parser、printer、LaTeX/MathML、序列化、Python/WASM/C API、统一 facade crate。用户无法把表达式交给 zym，也无法把结果拿出去。 |
| **G2** | **表达式语义太窄** | 只有 `Zero/Int/Rat/Sym/Add/Mul/Pow/Fun` 八类节点；没有精确复数、浮点/任意精度实数、`π/e/i/∞/NaN` 常量、关系/逻辑/集合/Piecewise、假设系统、15 个内置函数之外的特殊函数。 |
| **G3** | **代数塔断层** | 有 GCD + 无平方分解，但**没有不可约因式分解、结式/判别式、Gröbner 基、多项式根/实根隔离、`collect`/`apart`**。`factor_squarefree` 只到“把重复因子拆开”，不继续分解。 |
| **G4** | **微积分与求解几乎空白** | 没有积分、极限、级数、求和/乘积、Laplace/Fourier、ODE/PDE、非线性/多项式方程组、不等式、丢番图、递推。现有 `solve_expr` 只覆盖线性/二次/有理根 + 少量超越反解。 |
| **G5** | **符号线代 / 数论 / 特殊函数不足** | `DenseMatrix` 只存 `Coeff8`，没有一般符号矩阵；没有特征值/特征多项式/Jordan/SVD/QR/Cholesky/HNF/SNF/LLL。数论只有素性、前后素数、原根；没有整数分解、欧拉函数、模平方根、离散对数等。特殊函数只有 15 个初等函数。 |
| **G6** | **化简规则规模与生态** | 59 条表规则 + 45 条 trig 模式，和 SymPy/simplipy 的规则规模差 2–4 个数量级；没有假设感知化简、`powsimp/radsimp/ratsimp/combsimp/gammasimp/sqrtdenest/nsimplify`；没有根 README/教程/示例集。 |

### 0.3 与各库的定位判断

| 参考库 | 它的强项 | zym 相对它的位置 |
|---|---|---|
| **SymPy** | 功能广度天花板：假设、多项式域、Gröbner、积分/极限/级数/变换/ODE/PDE、求解、矩阵、特殊函数、数论、物理/统计/几何/绘图 | zym 缺的是“广度”，不是“深度”。SymPy 适合当**语义 oracle / 测试对照**，不适合当性能或架构模板。 |
| **Symbolica** | 现代高性能 CAS 的**最接近同侪**：因式分解、结式、Gröbner、根隔离、级数、求解、矩阵、打印/解析、Python/C/WASM、JIT/dual/CUDA | zym 在**核心内存模型、GPU 稀疏乘法、MNA** 上领先；在**代数塔、级数、求解、I/O、绑定**上明显落后。 |
| **alkahest** | 功能最完整的现代 CAS：e-graph、域假设、因式分解、结式、F4/F5、CAD/SOS、Risch 积分、极限、级数、ODE/DAE、求和/Zeilberger、数论、概率、球算术、JIT/MLIR/CUDA、Python/Lean | zym 在 **8 B 节点 / 全局 hash-consing / GPU 稀疏乘 / MNA** 上领先；在**几乎全部高层功能**上落后。alkahest 是“功能路线图”的最佳参照。 |
| **SymEngine** | 轻量 C++ CAS：假设/refine、特殊函数、级数、数论、集合/逻辑、矩阵、LLVM、parser/printers、C API | zym 缺 **特殊函数、级数、假设、集合/逻辑、数论、I/O、LLVM**；SymEngine 是 zym 第一阶段的**合理功能边界**。 |
| **GiNaC/GinacSym** | 经典 C++ CAS：积分、极限、级数、特殊函数、多项式求解、矩阵、color/Clifford/tensor、parser/archive | zym 缺 **积分/极限/级数/特殊函数/张量/解析/打印**；GiNaC 是“没有 ODE 的经典 CAS”模板。 |
| **FLINT** | 数论/多项式/矩阵**算法内核**：不可约分解、结式、charpoly/minpoly、HNF/SNF/LLL、数论、Arb/Acb、有限域、p-adic、qqbar | zym 的代数/线代是 FLINT 的**子集**；FLINT 是算法和差分测试的最佳 oracle。 |
| **simplipy** | 化简专用：13.8 万条规则、AC bag、代价/终止性、规则挖掘与认证、Rust 核心 | zym 的化简规则规模远小；simplipy 是**规则挖掘/认证流水线**的参照。 |
| **gmpy2** | 任意精度整数/有理/实数/复数原语、context/舍入/trap、数论原语 | zym 缺**浮点/复数/任意精度实数与 context 语义**；gmpy2 是数值塔的参照。 |
| **CUMODP** | CUDA 30-bit NTT / 批量 Stockham / 子结果式链 | zym 的 GPU 批处理、单 Command Encoder、CPU fallback 已领先；只差 **GPU MNA 回放 / GPU 子结果式求值**。 |

### 0.4 建议路线（详见 §5–§8）

1. **先做“能用”**：`zym` facade + parser/printer/LaTeX + 序列化 + Python 绑定 + 复数/浮点/常量 + 假设/关系的最小闭环。
2. **再做“代数完整”**：不可约因式分解（一元/多元）、结式/判别式、三次/四次公式 + 实根隔离、`collect`/`apart`。
3. **再做“微积分”**：级数 → 极限 → 积分（有理函数 Hermite/Rothstein–Trager → 初等表/分部 → Risch 子集）→ 求和/Laplace。
4. **再做“高级代数”**：Gröbner 基 → 多项式方程组 → 符号矩阵/特征值/特征多项式。
5. **长期差异化**：GPU MNA 回放、GPU F4、JIT/AD/LLVM、球算术、Lean 证书。

### 0.5 近期不要做

- SymPy 的 `physics/`（量子、力学、单位）、`stats/`、`plotting/`、`geometry/`、`categories/`、SAT：这些是**领域应用层**，不是 zym 当前瓶颈。
- 完整 PDE、CAD/SOS/量词消去、Lean 证明导出：研究型功能，放到 P2/P3。
- 不要为了“功能数”去复制 Symbolica/FLINT 的代码：许可证不允许（见 §9.2）。

---

## 1. 对比对象、方法与边界

### 1.1 对象清单

| 库 | 类型 | 本地路径 | 版本 / 快照 | 对 zym 的价值 |
|---|---|---|---|---|
| **SymPy** | Python 通用 CAS | `~/Code/sympy` | 本地 HEAD（2026-11 快照） | 语义 oracle、功能清单、测试用例来源 |
| **Symbolica** | Rust/Python 高性能 CAS | `~/Code/symbolica` | v3.0.2（design.md 记录） | 最接近的同侪；代数/级数/求解/打印参照 |
| **SymEngine** | C++ 轻量 CAS | `~/Code/symengine` | v0.15.0 | 第一阶段功能边界；特殊函数/级数/数论参照 |
| **GiNaC / GinacSym** | C++ 经典 CAS | `~/Code/ginacsym` | v1.0.7 | 积分/极限/级数/特殊函数/张量参照 |
| **alkahest** | Rust + Python 现代 CAS | `~/Code/alkahest` | v3.14.0 | 功能最完整的现代 CAS；路线图参照 |
| **FLINT** | C 数论/代数内核 | `~/Code/flint` | v3.7.0-dev | 因式分解/结式/矩阵/数论/球算术算法 oracle |
| **simplipy** | Python/Rust 化简器 | `~/Code/simplipy` | v0.15.0-dev | 规则挖掘、认证、代价/终止性参照 |
| **gmpy2** | Python GMP/MPFR/MPC 绑定 | `~/Code/gmpy2` | v2.4.0 | 任意精度数值塔、context/舍入参照 |
| **CUMODP** | CUDA GPU NTT 库 | `~/Code/cumodp-2.0` | CUMODP 2.0（2017） | GPU NTT / 批量 Stockham 参照；zym 已领先 |

> `~/Code/cumodp-latest.tar.gz` 是同版本的源码归档，本文以解压后的 `cumodp-2.0/` 为准。

### 1.2 方法

- 对 zym：读取每个 crate 的 `lib.rs`、公开 `pub fn` / `pub enum` / `pub struct`、模块文档和测试；用 `cargo check --workspace --all-targets` 与 `cargo test --workspace` 确认当前状态。
- 对参考库：读取 `README` / `RUSTDOC` / 公开头文件 / Python stub / `docs/`，用 `rg` 定位具体实现路径；不运行参考库的构建（除 zym 自身）。
- 对“有 / 没有”的判断：以**公开可调用 API** 为准，不以内部死代码或注释里的 TODO 为准；对只在实验分支/feature 后才可用的功能标 `🟡`。

### 1.3 边界与限制

- 本文不做性能结论；性能数据以 `docs/compare/` 与 `docs/benchmark-*` 为准。`docs/compare/README.md` 的性能对拍仍有效，但其“已规划/未实现模块”清单是 2026-11-19 左右的快照，已被当前源码部分超越；本文以当前源码为准。
- 参考库的版本会继续演进；本文的库侧判断是 2026-11-21 的快照。
- 某些库的功能数量是“模块级”统计（例如 SymPy 的 1570 个 `.py` 文件、FLINT 的 152 个模块目录），不代表每个 API 都完整。
- 许可证决定“能不能抄代码”，见 §9.2。**算法可以学，GPL/LGPL/源可用代码不能直接搬进 MIT/Apache 项目。**

---

## 2. zym 当前能力快照

### 2.1 Crate 拓扑与职责

| Crate | 关键模块 | 已实现的核心能力 | 主要公开入口 |
|---|---|---|---|
| `zym-core` | `arena`、`canonical`、`coeff`、`intern`、`node`、`primes`、`symbol`、`visitor` | 8 B 节点、Base/Scratch Region、分片 Hash Consing、`Coeff8`、`BigArena`、`Nmod`/`Fp30`、确定性素性测试、符号表、显式栈遍历 | `Arena::{add,mul,pow,fun,int,rat,sym}`、`Coeff8`、`Nmod`、`FourierPrime`、`is_prime_u64` |
| `zym-poly` | `ctx`、`monomial`、`mpoly`、`div`、`mul/{johnson,array,hash,univar_ks}`、`fft/{ntt30,sd_ntt,primes}` | 位打包多元多项式、Johnson/Array/Hash/Kronecker-NTT 乘法、精确整除、一元模 GCD、30-bit NTT、50-bit 浮点 NTT | `MPoly`、`NmodMPoly`、`mul`、`mul_array`、`divides`、`univariate_gcd` |
| `zym-factor` | `brown`、`zippel`、`hensel`、`factor`、`gcd_dispatch`、`gcd_info`、`zpoly`、`nmod_ops` | Brown/Zippel 多元 GCD、6 级快路径、Yun 无平方分解、一元两因子 Hensel 提升 | `gcd`、`gcd_brown`、`gcd_zippel`、`factor_squarefree`、`hlift_quartic2` |
| `zym-linalg` | `crt`、`dense/{det,solve,rref,matrix}`、`sparse/{csr,ordering,etree,mna_solver,spoly}` | 精确行列式/求解/RREF/逆/秩/零空间、多模 + CRT + 有理重构、Dixon、CSR、Markowitz/最小度排序、静态消元槽位、MNA 传递函数 | `det`、`solve`、`rref_fflu`、`rank`、`inv`、`nullspace`、`solve_transfer_function` |
| `zym-rules` | `ac_matcher`、`algebra`、`diff`、`engine`、`rules_table`、`solve`、`trig/{fu,trigsimp}`、`cost`、`discr_net` | AC 模式匹配、策略 DAG 重写、59 条通用规则、45 条 trigsimp 模式、Fu TR1..TR22、符号求导、`expand`、`cancel`、平方自由分解、有限求解 | `simplify_fast`、`trigsimp`、`fu`、`diff`、`expand`、`cancel`、`solve_expr`、`solve_linear_system` |
| `zym-jit` | `ir`、`cpe`、`interp`、`simd_eval`、`wgsl_codegen`、`bridge`、`skeleton` | 扁平 SSA、全局 CSE、CPE、活跃区间槽位复用、标量/SIMD/Complex/Fp30 求值、WGSL 代码生成、GPU 求值（feature）、Cranelift 接口（stub） | `compile`、`FlatProgram`、`CompiledExpr`、`eval_batch`、`eval_fp30`、`emit_wgsl` |
| `zym-gpu` | `context`、`buffer_pool`、`batch_ntt`、`poly_mul`、`mat_mod`、`simd_lu` | wgpu 设备池、常驻显存池、批量 NTT（单 Command Encoder）、GPU 稀疏多项式乘法、批量模 GEMM/LU、SIMD LU | `batch_ntt`、`sparse_mul`、`batched_lu`、`batched_matmul` |

### 2.2 数据模型与“扩展天花板”

当前 `Node8` 是 8 B POD：

```text
bit 63..56   55..48     47..32       31..0
+-----------+-----------+-----------+---------------------------+
| op: u8    | flags: u8 | arity: u16| payload: u32              |
+-----------+-----------+-----------+---------------------------+
```

这带来 5 个硬约束，**几乎所有高层功能都先要在这里做扩展**：

1. **`Op` 只有 8 个有效值**（`Op::from_u8` 用 `v & 7`），8 个值全部用完（`Zero/Int/Rat/Sym/Add/Mul/Pow/Fun`）。要加关系、逻辑、集合、Piecewise、Integral、Limit、Sum、RootOf 等，**必须增加扩展机制**，否则只能把一切塞进 `Op::Fun` 的自定义函数逃逸路径。
2. **`FunKind` 只有 4 bit**：高 4 位存 `FunKind`（0..14），`0xF` 是自定义函数逃逸码。内置初等函数已经占满 15 个；加 Gamma/Zeta/Erf/Bessel/LambertW 等特殊函数必须用逃逸码或新的 `Ext` 机制。
3. **`Coeff8` 的大数 subtype 只用 2 个值**：`10` tag 下 `0 = BigInt`、`1 = BigRat`，`2/3` 空闲。加 `BigFloat` / `BigComplex` 有编码空间，但 `BigArena` 目前只存 `num/den` 有理数，`BigVal` 需要扩展。
4. **`SymbolAttributes` 只有 5 个 bit**：`LINEAR / SYMMETRIC / ANTISYMMETRIC / CYCLESYMMETRIC / SCALAR`——这是**函数对称性/线性属性**，不是数学假设。没有 `real/positive/integer/nonzero` 等域假设位。
5. **`NodeMeta.feat_mask` 只有 32 bit，已用 22 bit**（`HAS_SIN..HAS_CUSTOM_FUN`）：加假设相关的保守属性（`IS_REAL`、`IS_POSITIVE`、`IS_NONZERO` 等）需要重新分配位或用侧表。

> **结论**：G2（表达式语义）不是“加几个 match 分支”那么简单，必须先设计 `Op::Ext` / 自定义函数 / 侧表的统一扩展协议。§6.1 给出具体方案。

### 2.3 已实现的用户级能力（按领域）

| 领域 | zym 现在能做什么 | 明确不能做什么 |
|---|---|---|
| **表达式** | 整数、有理数、符号、`Add/Mul/Pow`、15 个内置函数、自定义函数节点、确定性规范化、内容哈希、底层 AC matcher/`replace_all`、Region 回收 | 精确复数、浮点/任意精度实数、`π/e/i/∞/NaN`、关系/逻辑/集合、Piecewise、假设查询、用户级 `P()/T()` 模式 DSL/条件/迭代器 |
| **代数** | `expand`（多项式分配 + 非负整数幂）、`cancel`（有理式约分）、`factor_squarefree_expr`（Yun 无平方）、多元 GCD（Brown/Zippel）、精确整除 | 不可约因式分解、结式/判别式/子结式、`collect`、`apart`、Gröbner、多项式根/实根隔离、代数数域 |
| **微积分** | `diff`（15 个内置函数 + 幂 + 链式法则）、`jacobian` | 积分、极限、级数、求和/乘积、Laplace/Fourier、ODE/PDE、留数 |
| **求解** | `solve_expr`（线性、二次、任意次有理根；`exp/log/sqrt/sin/cos/tan` 反解）、`solve_linear_system`（线性方程组） | 三次/四次公式、实根隔离、非线性/多项式方程组、不等式、丢番图、递推、Lambert W |
| **线代** | 稠密 `Coeff8` 矩阵：`det`、`solve`、`rref`、`rank`、`inv`、`nullspace`；稀疏 CSR + 排序 + MNA 求解 | 一般符号矩阵、特征值/特征向量、charpoly/minpoly、Jordan/SVD/QR/Cholesky、HNF/SNF/LLL |
| **数论** | 素性测试、`next_prime/prev_prime`、原根、30/59-bit 素数表 | 整数分解、欧拉函数、除数函数、模平方根、离散对数、Bernoulli/Fibonacci、分拆、椭圆曲线、LLL |
| **数值** | `f64` 标量/SIMD、`Complex64`、`Fp30` 精确模求值、批量求值、WGSL GPU 求值和 WGSL 代码生成 | 任意精度实数、球算术、区间算术、Cranelift/LLVM 原生 JIT、自动微分/dual、C/Rust 源码级 codegen |
| **GPU** | 批量 NTT、GPU 稀疏多项式乘法、批量模 GEMM/LU、CPU 仿真降级 | GPU MNA 回放、GPU F4/Gröbner、GPU 子结果式求值、GPU 因式分解 |
| **I/O** | 无 | parser、printer、LaTeX/MathML、代码生成、序列化、Python/WASM/C API |

### 2.4 测试与工程状态

- `cargo check --workspace --all-targets`：通过（0.47 s 增量）。
- `cargo test --workspace`：**297 passed / 0 failed / 8 ignored**，46 个 test binary。
- 测试属性分布（源码统计，非运行数）：`zym-core` 48、`zym-poly` 61、`zym-factor` 33、`zym-linalg` 44、`zym-rules` 68、`zym-jit` 24、`zym-gpu` 27。
- 目前**没有**根 `README.md`、教程、API 文档站点；`examples/` 只有一个 `cross_bench.rs`。这会让“功能已实现但没人会用”的问题放大。

### 2.5 与参考库的强弱对照（摘要）

| 维度 | zym 强于 | zym 弱于 |
|---|---|---|
| 内存模型 | 所有 8 个符号库（8 B 节点 + 全局 intern + 确定性规范序） | — |
| 多项式乘法/GPU | FLINT（CPU 单机场景）、CUMODP（批处理/同步）、Symbolica（无 GPU 稀疏乘） | FLINT（阵列/LEX 切片、50-bit FFT 细节） |
| 因式分解 | — | SymPy、Symbolica、GiNaC、alkahest、FLINT |
| 微积分 | — | SymPy、GiNaC、alkahest（积分/极限/级数） |
| 求解 | — | SymPy、Symbolica、GiNaC、alkahest |
| 数论 | — | SymPy、FLINT、alkahest、Symbolica（部分） |
| 特殊函数 | — | 除 simplipy/gmpy2 外几乎所有 |
| I/O/绑定 | — | 除 FLINT/GiNaC（C++）外的所有 |
| 电路 MNA | 所有 9 个参考库 | — |

---

## 3. 逐库功能面与 zym 缺口

> 每节的结构：**它有什么 → zym 缺什么 → 值得借鉴的实现 → 不要照抄的部分**。路径均为本地源码路径。

### 3.1 Symbolica：最接近的高性能同侪

**它有什么**

- 核心：`Expression`、`Symbol`/`S()`、`AtomType`、`Float`/`ComplexFloat`、任意精度 `Integer`、`N()`；符号属性（`is_real/is_integer/is_positive/is_scalar`）与自定义函数钩子（`derivative/series/eval/print/normalization`）。
- 多项式：`Polynomial`、`RationalPolynomial`、`NumberFieldPolynomial`、`FiniteFieldPolynomial`；`expand/collect/degree/coefficient/quot_rem/gcd/extended_gcd/resultant/content/primitive/monic/derivative/integrate/interpolate/factor/factor_square_free`；`groebner_basis`、`reduce`、`GroebnerBasis::solve` / `solve_parametric`。
- 根：`root`、`isolate_roots`、`isolate_real_roots`、`approximate_roots`、`IsolatedRoot`。
- 求解：`Expression::solve(system, variables, domain)` 返回 `SolutionSet`（带 `SolutionCondition`、`coverage_guard`），支持多项式/有理方程；`nsolve`、`nsolve_system`。
- 微积分：`derivative`、`series`（Taylor/Laurent/Puiseux，`Series` 类型）；积分是 **host-linked** 扩展点（Python 侧 `PYTHON_INTEGRATION`），Rust 核心只有多项式/有理函数积分；**没有 limits**。
- 变换/匹配：`match/matches`、`replace/replace_iter`、`P()` 模式、`T()` 变换器、并行 `map`。
- 数值/编译：`Evaluator`、`jit_compile`、`export_symjit`、`save/load`、`dualize`（hyper-dual AD）、C++/ASM/SIMD/CUDA 编译、`NumericalIntegrator`（Monte Carlo）。
- 线代/张量/图：`Matrix`（det/inv/solve/row_reduce，entry 为 RationalPolynomial）、`canonize_tensors`、`Graph`（同构/规范形/DOT/Mermaid）、`TermStreamer`。
- 数论/特殊函数/输出：`Integer::{prime_iter,is_prime,factor,totient,chinese_remainder,solve_integer_relation}`；trig/hyperbolic、`zeta/gamma/erf/polygamma/polylog/bessel_*`；`PrintMode`（Symbolica/LaTeX/Mathematica/SymPy/Typst/MathML）、`format()`、`E()` 解析。
- 绑定：Python（`symbolica.pyi`）、C API、Mathematica、WASM、Typst 插件。

**zym 缺什么**

| 缺口 | 说明 |
|---|---|
| 不可约因式分解 | Symbolica 有 `Polynomial::factor` / `Expression::factor(complex/extension)`；zym 只有 Yun 平方自由。 |
| 结式/判别式 | Symbolica `src/poly/resultant.rs` 有 Brown/Ducos/CRT/Euclidean 多条路径；zym 无。 |
| Gröbner + 方程组求解 | Symbolica `src/poly/groebner.rs` + `src/solve.rs`；zym 无。 |
| 根隔离 | Symbolica `isolate_real_roots` / `approximate_roots`；zym 只有二次公式 + 有理根。 |
| 有理多项式/代数扩域/有限域 | Symbolica `RationalPolynomial::apart`、`NumberFieldPolynomial`、`FiniteFieldPolynomial`；zym 只有 `Nmod`/`Fp30`。 |
| 级数 | Symbolica Taylor/Laurent/Puiseux；zym 无。 |
| 打印/解析/绑定 | Symbolica LaTeX/MathML/Mathematica/Typst、Python/C/WASM；zym 无。 |
| JIT/dual/CUDA/流式 | Symbolica `Evaluator`/`Compiled*Evaluator`/`dualize`/`TermStreamer`；zym 有 JIT 但无 AD/原生 JIT/流式。 |

**值得借鉴的实现**

- `symbolica/src/poly/factor.rs`、`src/poly/gcd.rs`、`src/poly/resultant.rs`、`src/poly/groebner.rs`、`src/poly/series.rs`、`src/poly/univariate/roots.rs`。
- `src/domains/algebraic.rs`、`src/domains/rational_polynomial.rs`、`src/domains/factorized_rational_polynomial.rs`。
- `src/solve.rs`、`src/solve/solution_set.rs`。
- `src/printer/`、`src/parser.rs`、`src/transcendental.rs`。
- `symbolica.pyi` 可作为 Python API 的命名/语义参考。

**不要照抄**

- Symbolica 是 **Source-Available License 1.0**，不是开源许可；不能把代码复制进 MIT/Apache 的 zym。只能学算法、API 形状和测试语义。
- Symbolica 的 `Atom` 是“每个表达式一次 `Vec<u8>` 分配、无 DAG 共享”，与 zym 的全局 intern 是相反路线；不要为了对齐而放弃 zym 的内存模型。

### 3.2 SymPy：功能广度的天花板

**它有什么**

- 核心：不可变 DAG、`Basic/Expr/Atom/Add/Mul/Pow`、`Symbol`/`Dummy`/`Wild`/`Function`、`Integer/Rational/Float`、`E/pi/I/oo/nan`、关系/布尔/集合、`UnevaluatedExpr`、`evaluate(False)`。
- 假设：`Symbol('x', positive=True, integer=True)`、`assumptions()`、`ask()`、`Q.positive/real/integer/prime`、`refine()`、`global_assumptions`、fact rules。
- 代数/化简：`simplify`、`trigsimp/fu/TR*`、`powsimp/radsimp/ratsimp/combsimp/gammasimp/sqrtdenest/nsimplify/cse`；`expand_*`、`factor/factor_list`、`collect/cancel/together/apart`、`resultant/discriminant/subresultants`。
- 多项式：`Poly`/`PurePoly`、monomial orders、domains `ZZ/QQ/RR/CC/GF(p)` + algebraic/cyclotomic/fraction/polynomial/quotient/power-series rings、`groebner/reduced`、理想/AGCA、实根隔离。
- 微积分：`diff`；`integrate`（不定/定/广义；Risch、heurisch、Meijer G、manual steps）；`limit`（Gruntz）、`series/aseries/Order/residue`、`fourier_series/fps/pade/approximants`；`Sum/Product/summation/product/gosper_sum`；Laplace/Fourier/Mellin/Hankel 变换；`dsolve`（~48 hints）、`pdsolve`、`pde_separate`。
- 求解：`solve/solveset/nonlinsolve/linsolve/solve_poly_system/solve_triangulated`；`roots/nroots/real_roots/RootOf`；不等式；`diophantine`（线性/二次/DN/Cornacchia）；`rsolve`；Lambert W。
- 线代：稠密/稀疏/矩阵表达式、det/inv/rref/nullspace/eigen/LU/QR/Cholesky/Jordan/charpoly/SVD/condition number、Smith/Hermite 标准形、`DomainMatrix`。
- 数论/组合：`factorint`（trial/Pollard/ECM/QS）、`isprime/primepi/nextprime`、`totient/mobius/divisors`、`sqrt_mod/discrete_log/primitive_root/crt`、连分数、椭圆曲线、`Permutation/PermutationGroup/Partition/Polyhedron`、代数数论。
- 特殊函数：Gamma/Beta/Zeta/Erf/Ei/Bessel/Airy/超几何/正交多项式/椭圆/Mathieu/球谐/DiracDelta/Heaviside 等。
- 输出/互操作：pretty/latex/mathml/srepr/dotprint、C/C++/Fortran/Octave/Julia/Rust/JS/GLSL/Mathematica/Maple/SMT-LIB 代码打印、`lambdify/autowrap/ufuncify`、`parse_expr/parse_latex/parse_mathematica/parse_c`、pickle。
- 其他：统计/概率 54+10 分布、物理/单位/力学/量子、几何、张量/向量/微分几何、集合、逻辑/SAT、绘图、范畴论、密码学、Lie 代数、holonomic。

**zym 缺什么**

- 上面几乎每一行都是 zym 的缺口；最关键的“表 stakes”是：假设、关系/集合、因式分解/结式/Gröbner、积分/极限/级数/求和/变换/ODE、非线性求解/不等式、矩阵特征值/分解、特殊函数、数论、打印/解析/代码生成。
- 但 **不要按 SymPy 的完整清单排期**：物理/统计/几何/绘图/SAT/范畴论对 zym 的定位（高性能代数/电路求解）不是核心。

**值得借鉴的实现**

- 假设/精化：`sympy/assumptions/ask.py`、`refine.py`、`predicates/`。
- 多项式：`sympy/polys/polytools.py`、`orderings.py`、`domains/`、`factortools.py`、`modulargcd.py`、`zippel.py`、`groebnertools.py`、`rootisolation.py`、`numberfields/`。
- 微积分：`sympy/integrals/{integrals,risch,heurisch,meijerint,laplace,transforms,quadrature}.py`、`sympy/series/{series,limits,gruntz,residues,formal,fourier}.py`、`sympy/solvers/ode/`、`sympy/solvers/pde.py`。
- 求解：`sympy/solvers/{solvers,solveset,polysys,inequalities}.py`、`sympy/solvers/diophantine/`、`sympy/solvers/recurr.py`。
- 矩阵：`sympy/matrices/{determinant,inverse,eigen,decompositions,solvers,normalforms}.py`、`sympy/matrices/expressions/`。
- 特殊函数：`sympy/functions/special/`。
- 输出/解析：`sympy/printing/`、`sympy/parsing/`、`sympy/utilities/lambdify.py`。

**不要照抄**

- SymPy 的纯 Python 对象模型/递归遍历/缓存策略与 zym 的 8 B arena + 显式栈是相反路线；只学语义和测试。
- SymPy 的 `simplify` 是启发式大杂烩，不能直接移植成 zym 的“可证明正确”规则集；要拆成可门控的规则表。

### 3.3 alkahest：功能最完整的现代 CAS

**它有什么**

- 核心：hash-consed DAG、n-ary AC `Add/Mul`、FLINT/GMP 大数、符号域（real/positive/nonnegative/integer/complex）、非交换符号、持久化 pool、分片并发插入。
- 化简：规则 fixpoint、trig/log-exp/expanded 专用规则集、自定义规则、彩色 e-graph（假设条件重写）、egglog 饱和、discrimination net、可插拔 cost、并行调度、Pauli/Clifford 重写。
- 多项式：`UniPoly`/`MultiPoly`/`RationalFunction`、Horner、C 代码发射、因式分解（Zassenhaus/van Hoeij/Berlekamp/Cantor–Zassenhaus，含 ℤ、ℤ[x₁…xₙ]、𝔽ₚ）、Hermite/Smith 标准形、LLL、结果式/子结果式 PRS、稀疏插值（Ben-Or/Tiwari、Zippel）、稀疏模 GCD。
- 微积分：符号微分、前向 AD、`symbolic_grad`、Risch 积分（有理 Hermite/Rothstein–Trager、指数/对数塔、代数扩域、非初等认证）、定积分/广义积分、Taylor/Laurent/Puiseux 级数、Gruntz 极限、留数、ODE/DAE 分析、Laplace 变换、渐近展开。
- 离散数学：Gosper 求和、Zeilberger/creative telescoping、q-Zeilberger、`rsolve`、乘积、holonomic 猜测/模求值。
- 求解：`solve`、`real_roots`、regular chains、primary decomposition、CAD projection/lift、有限 `decide` 实量词消去、SOS/Positivstellensatz、精确 LP/MILP、数值代数几何（同伦 + Smale 认证）。
- 线代：符号矩阵、det/inv/transpose、特征值/特征向量/对角化、Jacobian、Routh–Hurwitz、三值零测试。
- 数论/特殊函数：`isprime/factorint/nextprime/totient/jacobi_symbol`、`nthroot_mod/discrete_log`、Dirichlet 特征、丢番图/Pell、LLL、Gosper/Zeilberger；23 个原语 + Ei/li/Si/Ci/Shi/Chi/LambertW/digamma/Bessel/椭圆/Fresnel/dilog/zeta 导数。
- 数值/编译：解释器 → Cranelift → LLVM、`CompileCache`、批量/并行求值、MLIR 方言（StableHLO/LLVM）、CUDA 代码生成、NumPy/JAX/DLPack、球算术（Arb/Acb）、验证积分/ODE。
- 输出/生态：LaTeX/Unicode 打印、`parse`、绘图、Python/Lean、交叉 CAS 基准、RL 环境。

**zym 缺什么**

- 几乎全部高层功能：因式分解、结果式、Gröbner F4/F5、CAD/SOS、Risch 积分、极限、级数、ODE/DAE、求和/Zeilberger、`rsolve`、数论、概率、球算术、MLIR/CUDA/Lean、绘图。
- zym 领先的部分：8 B 节点 + 全局 hash-consing + 确定性规范序；GPU 稀疏多项式乘法/NTT；MNA 稀疏符号求解；`DenseMatrix` 的精确多模/Dixon 线代。alkahest 的 pool 是 72 B/节点且不能回收，GPU 只做 Gröbner 行消元，不做稀疏多项式乘法。

**值得借鉴的实现**

- `alkahest/docs/features.md`：功能清单/错误码/拒绝语义，是最完整的“CAS 功能地图”。
- `alkahest-core/`：e-graph、规则调度、domain/assumption 传播。
- `python/alkahest/__init__.py`：`integrate/series/limit/solve` 等公开 API 的形状。
- 多项式/因式分解/结果式/Gröbner/积分/极限/级数/ODE/求和/数论/球算术的实现可直接对照学习（Apache-2.0，注意保留版权/声明）。

**不要照抄**

- alkahest 是“Python 优先 + FLINT/GMP 依赖 + egglog”的架构；zym 是“纯 Rust、无 C FFI、GPU-ready”。不要为了功能把 FLINT/GMP 拉进核心。
- alkahest 的错误码/拒绝语义值得学，但不要复制它的 72 B 节点/无回收 pool。

### 3.4 SymEngine：轻量 C++ CAS 的功能边界

**它有什么**

- 核心：`Basic/Add/Mul/Pow/Number`、`Integer/Rational/Complex/RealDouble/RealMPFR/ComplexDouble/ComplexMPC`、`Symbol/Dummy/FunctionSymbol/FunctionWrapper`、`Derivative/Subs/UnevaluatedExpr`、`Infty/NaN`。
- 假设/精化：`Assumptions`（complex/real/rational/integer/positive/...，tribool）、`refine()`（Abs/Sign/Floor/Ceiling/Conjugate/Max/Min/Pow/Log/Interval）。
- 求值/替换/微积分：`evalf(bits, domain)`、`eval_double/eval_complex_double`、`eval_mpfr/eval_arb/eval_mpc`、`LambdaRealDoubleVisitor`、`LLVMVisitor`、`subs/xreplace/msubs/ssubs`、`diff/sdiff`、`series/series_invfunc`（`series_generic/series_flint/series_piranha`）。
- 多项式：一元 `UIntPoly/UExprPoly/URatPoly`（FLINT/Piranha 后端）、多元 `MIntPoly/MExprPoly`、`cancel`、`as_numer_denom`；**没有 Gröbner**。
- 矩阵：`DenseMatrix`/`CSRMatrix`、det/inv/rank/LU/LDL/QR/Cholesky/FFLU/FFLDU/LU_solve/linsolve/eigen_values/Berkowitz、矩阵表达式（`MatrixSymbol/MatrixAdd/MatrixMul/Trace/Transpose/...`）。
- 求解：`solve/solve_poly/solve_rational/solve_trig`、线性/二次/三次/四次闭式、`linsolve`、`diophantine.h` 的齐次线性丢番图；无一般非线性求解。
- 数论/集合/逻辑：素性/nextprime/gcd/lcm、Fibonacci/Lucas、阶乘/二项式、Bernoulli/harmonic、欧拉/约数/原根/Legendre/Jacobi/Kronecker、`nthroot_mod/powermod`、Mobius/Mertens、`primepi/primorial`；`sets.h`（区间/并/交/补）、`logic.h`（And/Or/Not/Xor/关系/Piecewise/Contains）。
- 特殊函数：`Sign/Floor/Ceiling/Truncate/Conjugate`、全 trig/反三角/双曲/反双曲、`atan2`、`log/log10/log2`、`LambertW/Zeta/Dirichlet_eta/KroneckerDelta/LeviCivita/Erf/Erfc/Gamma/LowerGamma/UpperGamma/LogGamma/Beta/PolyGamma/Abs/Max/Min`。
- I/O/绑定：`str/unicode/latex/mathml/sbml/ccode/cudacode/metalcode/jscode`、`parser`、C API、`serialize-cereal`。
- 工程：LLVM JIT、CSE、`simplify/expand/rewrite/as_real_imag`、finite differences。

**zym 缺什么**

- 特殊函数、级数、假设/精化、集合/逻辑/Piecewise、数论函数、parser/printers/序列化、LLVM/C API、MPFR/ARB/MPC 求值。
- SymEngine 也缺积分/极限/Gröbner/一般非线性求解；zym 不需要把它当“完整 CAS”模板，但它是**第一阶段功能边界**的好参照：先把 SymEngine 有的做到，再向 Symbolica/alkahest 扩展。

**值得借鉴的实现**

- `symengine/functions.h`（特殊函数全集）、`series.h`/`series_generic.h`、`ntheory.h`、`sets.h`、`logic.h`、`assumptions.h`/`refine.h`、`matrix.h`/`matrix_expressions.h`、`printers.h`/`parser.h`、`eval_*.h`/`llvm_double.h`、`serialize-cereal.h`。

**不要照抄**

- SymEngine 的 `Basic` 对象/RCP 堆分配模型与 zym 的 arena 相反；只学 API 语义。
- SymEngine 的稀疏矩阵很多操作是 `NotImplementedError`（见 `docs/compare/README.md` §10 的复核）；不要把“有 `CSRMatrix` 类”误认为“稀疏线代完整”。

### 3.5 GiNaC / GinacSym：经典 C++ CAS 的参考

**它有什么**

- 核心：`ex`/`basic`、`symbol`（带假设 flags）、`numeric`（CLN 整数/有理/复数）、`Pi/Catalan/Euler`、`add/mul/power/ncmul/relational/lst/matrix`、`wildcard` + `match/find/subs`、`functions.h` 自定义函数、`Infinity`、`inert.h` 惰性 `Diff/Integrate/Limit`。
- 代数：`expand/power_expand/collect`、FLINT-backed `expandflint/factor`、`normal/numer_denom/to_rational/to_polynomial`、`gcd/lcm/quo/rem/prem/sprem/divide/resultant/sqrfree/sqrfree_parfrac/apart/decomp_rational`、`simplify/fullsimplify`。
- 多项式：`degree/ldegree/coeff/lcoeff/tcoeff/is_polynomial`；内部一元 CLN/模整数多项式；模 GCD、启发式 GCD、PRS/子结果式、CRA/Garner；`factor()` 调 FLINT `fmpz_mpoly_factor`。
- 微积分：`diff/fderivative`、`series/pseries`、`limit`（双向/单侧/多变量注释）、`integrate`（模式 + 分部 + 有理函数）、`laplace_transform/inverse_laplace_transform`、`DiracDelta/step/heaviside/cases`。
- 求解：`solve`（非线性多项式系统）、`lsolve`、`fsolve`（区间 Newton+二分）、矩阵 `solve`；无丢番图。
- 线代：稠密符号 `matrix`（add/sub/mul/pow/transpose/trace/determinant/charpoly/inverse/solve/rank/reduced_matrix/sub_matrix）；无特征值、无稀疏矩阵。
- 特殊函数：trig/双曲/反函数、`Li2/Li3/Li/S/H/G`、`zeta/zetaderiv`、`lgamma/tgamma/beta/psi`、`EllipticK/E`、`factorial/binomial/Order`、Jacobi 椭圆、`dirac_delta/step/heaviside/cases`；FLINT/Arb-backed `sinIntegral/cosIntegral/Si/Ci/...`、`chebyshevT/U/legendreP/Q/hermiteH/gegenbauerC/besselJ/Y/I/K`。
- 张量/物理：`color.h`（SU(3)）、`clifford.h`（Dirac gamma/trace）、`idx/indexed/tensor`（metric/epsilon/delta）、`symmetry.h`（对称化/反对称化/循环）、`archive.h` 序列化、`parser.h`/`print.h`（LaTeX/Python/C）。
- 缺失：ODE/PDE、Fourier 变换/级数（README “To do”）；无稀疏矩阵/特征值；无一般 pFq 面。

**zym 缺什么**

- 积分、极限、级数、特殊函数、张量/Clifford/color、parser/print/archive、多项式系统求解、`resultant`、`apart`。
- zym 的 `diff` 只覆盖 15 个初等函数；GiNaC 的特殊函数/积分/极限是“从内核走向 CAS”的关键样板。

**值得借鉴的实现**

- `ginacsym/ginacsym/integrate.h` / `integrate.cpp`（模式 + 分部 + 有理函数）、`limit.h`/`limit.cpp`、`pseries.h`、`integral_transform.h`、`factor.h`、`solve.h`、`inifcns*.cpp`、`clifford.h`/`color.h`/`tensor.h`、`archive.h`、`parser.h`、`print.h`、`simplify.h`。

**不要照抄**

- GiNaC/GinacSym 是 **GPL-3.0**；不能把代码复制进 MIT/Apache 的 zym。只学算法/API。
- GiNaC 的 `ex` 引用计数/递归遍历与 zym 的 arena/显式栈相反。

### 3.6 FLINT：算法内核的 oracle

**它有什么**（152 个模块目录，下面只列与 zym 相关的）

- 整数/有理：`fmpz`、`fmpq`、`fmpz_mod`、`nmod`、`ulong_extras`、`mpn_extras`、`fmpzi`、`fft`、`fft_small`、`n_poly`。
- 多项式：`fmpz_poly`、`fmpq_poly`、`nmod_poly`、`fmpz_mod_poly`、`fmpz_poly_q`、`fmpz_poly_mat`、`nmod_poly_mat`；多元 `fmpz_mpoly/fmpq_mpoly/nmod_mpoly/fmpz_mod_mpoly/fq*_mpoly` + `*_mpoly_q`。
- 因式分解/GCD：`fmpz_factor`（trial/Pollard-Brent/p+1/smooth/proved）、`fmpz_poly_factor`（squarefree/Zassenhaus/van Hoeij/CLD）、`nmod_poly_factor`、`fmpz_mod_poly_factor`、`fq*_poly_factor`、`fmpz_mpoly_factor/fmpq_mpoly_factor/nmod_mpoly_factor/fmpz_mod_mpoly_factor/fq*_mpoly_factor`；各多项式模块的 GCD/xgcd/resultant、`nmod_poly/hgcd`、`fmpz_mod_poly/hgcd`、`gr_poly/hgcd`。
- 级数/FFT：`fft`、`fft_small`、`arith`（partition/Bell/Ramanujan/Bernoulli/Euler/Stirling）、`*_poly` 与 `gr_series` 的级数函数。
- 矩阵：`fmpz_mat/fmpq_mat/nmod_mat/fmpz_mod_mat`、`fmpz_poly_mat/nmod_poly_mat`、`arb_mat/acb_mat`、`ca_mat/gr_mat/padic_mat/bool_mat`；det（Bareiss/cofactor/modular）、rref、fflu、lu、charpoly/minpoly、solve（Dixon/multi-mod/分数自由）、inv、rank、nullspace、HNF/SNF、Howell、Markowitz、`fmpz_lll`。
- 数论/特殊函数：`aprcl`、`ecpp`、`qsieve`、`dlog`、`qfb`；`partitions`、`bernoulli`、`arith`；cyclotomic；`dirichlet/acb_dirichlet`、`acb_modular/acb_elliptic/acb_theta/acb_mzeta`、`qqbar`、`nf/nf_elem`；`arb_hypgeom/acb_hypgeom`（gamma/pFq/Bessel/Legendre/Chebyshev/Hermite/Gegenbauer/U/M）。
- 其他：`padic/qadic`、`fq/fq_default/fq_nmod/fq_zech` + embeddings、`ca/ca_ext/ca_field/ca_poly/ca_mat/calcium/fexpr`、`arb/acb/arf/mag` 球算术、`dfloat/decimal/nfloat/mp_real/double_interval`、`gr` 泛型环、`thread_pool`、`profiler`、`machine_vectors`、`perm`。

**zym 缺什么**

- 不可约因式分解（一元/多元/有限域）、结式、charpoly/minpoly、HNF/SNF/LLL、整数分解/ECM/QS/离散对数、Arb/Acb 球算术、有限域扩域、p-adic、代数数（`qqbar`）、特殊函数。
- zym 已对齐的部分：`fmpz`-style 62-bit 系数、`nmod`、`mpoly` 位打包、GCD、det/solve、NTT。差距主要在**算法覆盖**，不是数据布局。

**值得借鉴的实现**

- `flint/src/fmpz_poly_factor/`、`fmpz_mpoly_factor/`、`nmod_poly_factor/`、`fmpz_mod_poly_factor/`。
- `flint/src/fmpz_mat/`（charpoly/minpoly/HNF/SNF/LLL）、`nmod_mat/`、`ca_mat/`、`gr_mat/`。
- `flint/src/fmpz_factor/`、`aprcl/`、`ecpp/`、`qsieve/`、`dlog/`、`qfb/`。
- `flint/src/arb_hypgeom/`、`acb_hypgeom/`、`arb/`、`acb/`、`qqbar/`、`fq/`、`padic/`。
- `flint/src/gr_series/`、`arith/`、`bernoulli/`。

**不要照抄**

- FLINT 是 **LGPL-3.0**（`COPYING.LESSER`）；动态链接有 LGPL 义务，静态/复制代码到 MIT/Apache 项目更麻烦。**只学算法/常数/测试向量，不复制代码。**
- FLINT 没有 AST/parser/printer/积分/ODE/稀疏矩阵/AMD；不要指望它解决高层 CAS 问题。

### 3.7 simplipy：化简规则规模的参照

**它有什么**

- 目标：百万级机器生成表达式的**快速化简**，不是通用 CAS。
- 规则系统：AC bag、精确有理数（≤1100-bit 分子/分母）、确定性重写；只有当描述长度 μ 严格下降时才触发，保证终止/不变差/幂等。
- 通配符排序：`_`、`?`、`!`、`$` + 有限/非零区间证书；子多重集匹配；可选 μ-hill 搜索。
- 规则集：离线穷举 + 数值认证 + 二阶段确认 + 去重；已发布 138,651 条 f64 / 133,294 条 real / 139,299 条 permissive 规则；可选 LLM 提议规则，仍用同一套认证门。
- 词汇表：23 个算子（`+ - * / pow rootn neg inv abs sin/cos/tan/asin/acos/atan sinh/cosh/tanh/asinh/acosh/atanh exp log`）。
- API：`simplify`、`complexity`、`mask`、`is_valid`、`read_infix/to_infix/to_prefix/to_tagged`、`evaluate_constants`、`as_code/as_callable`、`find_rules/certify_rules`、`to_skeleton/to_expression`。
- 性能：Rust 核心、可选 mimalloc、28 线程挖掘；基准中位 ~260× SymPy，平均尺寸比 0.97，0.00% 变大。

**zym 缺什么**

- 规则规模：zym 59 条表规则 + 45 条 trigsimp + Fu；没有 13 万级挖掘规则，也没有形式化的终止/不变差证明（只有 `simplify_fast` 的 no-bloat 检查）。
- 假设感知：simplipy 用区间证书做 soundness；zym 没有假设系统，无法做 `sqrt(x^2)=x` 这类条件重写。
- 规则挖掘/认证流水线：zym 没有 `find_rules/certify_rules` 对应物。

**值得借鉴的实现**

- `simplipy/docs/rules.md`（规则语义/通配符/认证）、`docs/formal.md`（终止/不变差/幂等证明）、`src/simplipy/operators.py`（23 算子词汇表）、`engine.py`（soundness mode/规则集）。
- 规则挖掘 + 数值认证 + 二阶段确认的流水线。

**不要照抄**

- simplipy 只做标量化简，没有代数/微积分/矩阵；不要把 zym 的 `simplify` 做成 simplipy 的单算子集合，否则会丢掉符号能力。
- 13 万条规则是“数据资产”，不是“代码资产”；zym 需要自己的规则表示/门控/认证。

### 3.8 gmpy2：数值塔的参照

**它有什么**

- 类型：`mpz/mpq/mpfr/mpc`（不可变）+ `xmpz`（可变、原地/切片位赋值）。
- context：`context()/get_context()/set_context()/local_context()/ieee()`、`precision`、`real_prec/imag_prec`、`round/real_round/imag_round`、`emax/emin`、trap（underflow/overflow/inexact/invalid/erange/divzero）、`allow_complex`、`subnormalize`；舍入常量 `RoundToNearest/Zero/Up/Down/AwayZero`。
- 数论：`gcd/gcdext/lcm/invert/powmod`、`is_prime/is_probab_prime/next_prime/prev_prime`、`jacobi/kronecker/legendre`、`is_square/is_power/iroot/isqrt`、`divexact/divm`、`remove/fac/fib/lucas/bincoef/comb/primorial`、随机/打包/位操作、BPSW/Fermat/Euler/Lucas PRP。
- mpq/mpfr/mpc：`qdiv/from_float/from_decimal/limit_denominator`；mpfr 初等/超越函数（exp/log/trig/hyperbolic/gamma/lgamma/digamma/zeta/erf/erfc/li2/eint/agm/Airy/Bessel/const_pi/euler/log2/catalan/next_above/next_below/frexp/modf/fmod/remainder/rint/fma/root/rootn）；mpc exp/log/trig/hyperbolic/sqrt/norm/phase/polar/rect/proj/root_of_unity。
- 转换/序列化：构造器、`__mpz__` 等协议、`to_binary/from_binary`、`pack/unpack`、`to_bytes/from_bytes`、`digits`、`as_integer_ratio`、pickle。
- **没有**符号代数/因式分解。

**zym 缺什么**

- 浮点/复数/任意精度实数、context/precision/rounding/trap、转换/序列化接口。
- zym 的 `Coeff8` 只有整数/有理数；JIT 只有 f64/Complex64/Fp30，没有 MPFR/MPC 级精度控制。

**值得借鉴的实现**

- `gmpy2/docs/contexts.rst`（context/舍入/trap 语义）、`docs/mpfr.rst`/`docs/mpc.rst`（函数覆盖）、`docs/conversion.rst`（转换协议）、`src/gmpy2_context.c`。

**不要照抄**

- gmpy2 是 **GPL-3.0**，且依赖 GMP/MPFR/MPC；zym 的核心约束是纯 Rust/无 C FFI（设计文档明确）。可以学语义，不能把 GMP/MPFR 绑进核心。
- gmpy2 没有符号能力；它不是 CAS 功能清单，只是数值塔参考。

### 3.9 CUMODP：GPU NTT 的参照（zym 已领先）

**它有什么**

- CUDA 30-bit 素域 NTT、批量 Stockham、子结果式链、Kronecker 代换。
- 源码中有 114 处 `cudaThreadSynchronize`、299 处 `cudaMemcpy`（`src/` 口径）、每级 3 个 kernel launch + 3 次同步——这是 zym 设计文档重点批评的对象。

**zym 缺什么**

- zym 的 GPU 批处理、单 Command Encoder、workgroup 共享内存融合 NTT、CPU fallback、稀疏多项式乘法、批量模 LU 都已领先 CUMODP。
- 真正的缺口是 **设计文档里承诺但尚未落地的 GPU 路径**：
  - GPU 批量 MNA 回放（`solve_transfer_function` 的 Step 3，当前只有 CPU）；
  - GPU 子结果式求值（`crates/zym-gpu/shaders/subres_eval.wgsl` 未实现）；
  - GPU F4/Gröbner（alkahest 有 CUDA Macaulay 行消元，但未接入 Python；zym 若做会成为差异化）。
- 这些是 **P1/P2 差异化项**，不是“能用 CAS”的表 stakes。

**值得借鉴的实现**

- `cumodp-2.0/src/list_stockham.cu`、`ct_fft_mont.cu`、`subresultant*.cu`（只学算法/数据流，不抄代码；CUMODP 是 GPL）。

**不要照抄**

- CUMODP 是 GPL，且同步/传输模式已被 zym 超越；不要回退到“每级 3 kernel + 全同步”。

---

## 4. 功能矩阵

> 列说明：`GiNaC` 含 GinacSym；`alkahest` 含其 `experimental` 功能；`FLINT` 是内核库，很多行是 `—`。`zym` 列的备注在最后一列。

### 4.1 核心表达式与 I/O

| 能力 | zym | SymPy | Symbolica | SymEngine | GiNaC | alkahest | FLINT | zym 缺口 / 备注 |
|---|---|---|---|---|---|---|---|---|
| 任意精度整数/有理数 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | `Coeff8` + `BigArena`（malachite） |
| 任意精度实数/浮点 | ❌ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | 无 AST 浮点；JIT 只有 f64 |
| 精确复数 | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 无 `I`/复系数 |
| 符号常量 π/e/i/∞/NaN | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 只能当普通符号名 |
| 假设/定义域 | ❌ | ✅ | 🟡 | 🟡 | 🟡 | ✅ | — | `SymbolAttributes` 只有对称/线性位 |
| 关系/逻辑/集合/Piecewise | ❌ | ✅ | 🟡 | ✅ | 🟡 | ✅ | — | 无关系节点 |
| 自定义函数钩子 | 🟡 | ✅ | ✅ | 🟡 | ✅ | ✅ | — | 有 custom fun 节点，但 `diff` 返回 0 |
| 用户级模式匹配/替换 | 🟡 | ✅ | ✅ | 🟡 | ✅ | ✅ | — | 有底层 `match_pattern`/`replace_all`，缺 `P()/T()` DSL/条件/迭代器 |
| 非交换/张量/索引 | ❌ | ✅ | ✅ | 🟡 | ✅ | ✅ | — | 无 `ncmul`/张量 |
| 解析器 | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | 无表达式输入 |
| 打印（infix/LaTeX/MathML/code） | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | 无表达式输出 |
| 多语言代码生成（C/Rust/LLVM） | 🟡 | ✅ | ✅ | ✅ | 🟡 | ✅ | — | 只有 WGSL 发射；无 C/Rust/LLVM 源码级 codegen |
| 序列化/持久化 | ❌ | 🟡 | 🟡 | ✅ | ✅ | ✅ | 🟡 | 设计里的 `persist.rs` 未实现 |
| Python/WASM/C API | ❌ | ✅ | ✅ | ✅ | 🟡 | ✅ | 🟡 | 无 `zym-py`/`zym-wasm`/facade |

### 4.2 代数与化简

| 能力 | zym | SymPy | Symbolica | SymEngine | GiNaC | alkahest | FLINT | zym 缺口 / 备注 |
|---|---|---|---|---|---|---|---|---|
| `expand` | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | — | 只分配多项式 + 非负整数幂；无 trig/log/exp 展开 |
| `simplify` | 🟡 | ✅ | ✅ | 🟡 | ✅ | ✅ | — | 59 表规则 + 45 trig 模式 + Fu；无假设感知 |
| `collect` / `coeff` | ❌ | ✅ | ✅ | 🟡 | ✅ | ✅ | — | 无用户级 `collect`/`coeff` |
| `cancel` / `together` / `apart` | 🟡 | ✅ | ✅ | 🟡 | ✅ | ✅ | — | 只有 `cancel`；无 `together/apart` |
| 多项式算术 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | zym-poly |
| 多元 GCD | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ | Brown + Zippel |
| 无平方分解 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | Yun |
| 不可约因式分解 | ❌ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ | 只有平方自由，无不可约因子 |
| 结式/判别式/子结式 | ❌ | ✅ | ✅ | ❌ | ✅ | ✅ | ✅ | 无 |
| Gröbner/理想 | ❌ | ✅ | ✅ | ❌ | ❌ | ✅ | ❌ | 无 |
| 多项式根/实根隔离 | 🟡 | ✅ | ✅ | 🟡 | 🟡 | ✅ | ✅ | 二次公式 + 有理根；无三次/四次/隔离 |
| 代数数域/有限域扩域 | ❌ | ✅ | ✅ | 🟡 | 🟡 | 🟡 | ✅ | 只有 `Nmod/Fp30` 素域 |
| 部分分式 | ❌ | ✅ | ✅ | 🟡 | ✅ | ✅ | 🟡 | 无 `apart` |
| 多项式插值 | ❌ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ | Zippel/Newton 在 factor 内部，无公开 API |

### 4.3 微积分与求解

| 能力 | zym | SymPy | Symbolica | SymEngine | GiNaC | alkahest | FLINT | zym 缺口 / 备注 |
|---|---|---|---|---|---|---|---|---|
| 求导 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | 15 个内置函数 + 链式法则 |
| 积分 | ❌ | ✅ | 🟡 | ❌ | ✅ | ✅ | ❌ | 无；Symbolica 的积分是 host 扩展 |
| 极限 | ❌ | ✅ | ❌ | ❌ | ✅ | ✅ | ❌ | 无；GiNaC/alkahest 有 |
| 级数 | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 无 Taylor/Laurent/Puiseux |
| 渐近展开/系数渐近 | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ❌ | 无 |
| 求和/乘积 | ❌ | ✅ | ❌ | ❌ | 🟡 | ✅ | 🟡 | 无 Gosper/Zeilberger |
| 积分变换（Laplace/Fourier） | ❌ | ✅ | ❌ | ❌ | 🟡 | 🟡 | ❌ | 无 |
| ODE/PDE | ❌ | ✅ | ❌ | ❌ | ❌ | 🟡 | ❌ | 无 |
| 留数 | ❌ | ✅ | ❌ | ❌ | 🟡 | ✅ | ❌ | 无 |
| 一元多项式方程 | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 线性/二次/有理根 |
| 超越方程 | 🟡 | ✅ | 🟡 | 🟡 | 🟡 | ✅ | — | exp/log/sqrt/sin/cos/tan 反解；无 Lambert W |
| 线性方程组 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | `solve_linear_system` |
| 非线性/多项式方程组 | ❌ | ✅ | ✅ | ❌ | ✅ | ✅ | ❌ | 无 |
| 不等式 | ❌ | ✅ | ❌ | ❌ | ❌ | 🟡 | ❌ | 无 |
| 丢番图 | ❌ | ✅ | ❌ | 🟡 | ❌ | ✅ | ❌ | 无 |
| 递推/数列 | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ❌ | 无 |

### 4.4 线代、数论、特殊函数、数值与生态

| 能力 | zym | SymPy | Symbolica | SymEngine | GiNaC | alkahest | FLINT | zym 缺口 / 备注 |
|---|---|---|---|---|---|---|---|---|
| 稠密精确数值矩阵 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | det/solve/rref/inv/rank/nullspace |
| 一般符号矩阵 | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | 只有稀疏 MNA 的符号 CSR |
| 特征值/特征多项式 | ❌ | ✅ | ❌ | 🟡 | ❌ | ✅ | ✅ | 无 |
| LU/QR/Cholesky/SVD/Jordan | 🟡 | ✅ | ❌ | 🟡 | 🟡 | 🟡 | 🟡 | LU 只在 `solve` 内部；参考库也不全（SymEngine 无 SVD/Jordan） |
| HNF/SNF/LLL | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ✅ | 无 |
| 稀疏矩阵/排序/稀疏 LU | ✅ | 🟡 | 🟡 | 🟡 | ❌ | 🟡 | ❌ | zym 的 MNA 是独有资产；SymPy 有稀疏矩阵但无 AMD |
| GPU 模线代 | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | 批量 GEMM/LU |
| 素性/素数生成/原根 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | `primes.rs` |
| 整数分解 | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 无 |
| CRT/有理重构 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | `crt.rs` |
| 模平方根/离散对数 | ❌ | ✅ | ❌ | 🟡 | ❌ | ✅ | ✅ | 无 |
| 数论函数（欧拉/除数/Bernoulli/Fibonacci/分拆） | ❌ | ✅ | 🟡 | ✅ | 🟡 | ✅ | ✅ | 只有素数相关 |
| 椭圆曲线/二次型/LLL | ❌ | 🟡 | 🟡 | ❌ | ❌ | ✅ | ✅ | 无 |
| 组合/群论/图论 | ❌ | ✅ | 🟡 | ❌ | ❌ | 🟡 | ❌ | 无 |
| LP/MILP/SOS/优化 | ❌ | 🟡 | ❌ | ❌ | ❌ | ✅ | ❌ | 无 |
| 初等函数（15 个） | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | `FunKind` |
| 特殊函数（Gamma/Zeta/Erf/Bessel/超几何/正交/椭圆） | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 无 |
| f64/Complex/Fp30 批量求值 | ✅ | — | — | — | — | — | — | zym-jit |
| 任意精度/球算术 | ❌ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | 无 MPFR/Arb 级 |
| CPU JIT/LLVM | 🟡 | — | ✅ | ✅ | ❌ | ✅ | ❌ | Cranelift feature 是 stub |
| GPU 表达式求值 | ✅ | ❌ | ❌ | ❌ | ❌ | 🟡 | ❌ | WGSL |
| 自动微分/dual | ❌ | — | ✅ | 🟡 | ❌ | ✅ | ❌ | 只有符号 `diff` |
| 概率/统计 | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | ❌ | 非近期重点 |
| 物理/单位 | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | — | 非近期重点 |
| 几何 | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | — | 非近期重点 |
| 张量/Clifford/color | ❌ | ✅ | ✅ | 🟡 | ✅ | 🟡 | — | 无 |
| 绘图/交互 | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ | — | 非近期重点 |

**读矩阵的三个结论**

1. zym 的 ✅ 主要集中在**内核/性能**（内存、多项式乘法、模算术、精确线代、MNA、JIT、GPU）；❌ 主要集中在**用户级 CAS 功能**（I/O、微积分、求解、特殊函数、数论、符号矩阵）。
2. 没有任何一个参考库在所有行都是 ✅；Symbolica/alkahest 也各自缺 limits/ODE/eigen。zym 不需要“全绿”，但需要把**表 stakes** 补齐。
3. 最有性价比的补齐顺序不是“按库”，而是“按依赖”：I/O + 数值塔 + 假设 → 因式分解/根 → 级数/极限/积分 → Gröbner/方程组 → 特殊函数/数论/线代。

---
## 5. 缺口优先级

### 5.1 工作量记号

- **S**：≤3 天；**M**：1–2 周；**L**：3–6 周；**XL**：2 个月以上（含研究/调参/差分测试）。

### 5.2 P0：让 zym “可用”

| ID | 缺口 | 影响 | 工作量 | 依赖 | 关键参考 | 验收标准 |
|---|---|---|---|---|---|---|
| **P0-1** | parser + printer（infix/LaTeX） | 没有输入输出，所有功能都不可用 | M | — | Symbolica `src/parser.rs`、`src/printer/`；SymEngine `parser.h`/`printers.h` | `parse("x^2+2x+1")` → `simplify` → 打印 `(x + 1)^2`；LaTeX 输出 `\frac`/`\sqrt` |
| **P0-2** | `zym` facade + Python 绑定 MVP | 用户无法从 Python/外部调用 | L | P0-1 | Symbolica Python API；alkahest `__init__.py` | `import zym; x=zym.Symbol("x"); (x+1)**2`；`simplify/expand/diff/subs/eval` 可用 |
| **P0-3** | Arena 序列化/持久化 | 结果不能保存/复现/跨进程 | M | — | Symbolica `TermStreamer`；SymEngine `serialize-cereal.h`；GiNaC `archive.h` | `save/load` 后 `hash64` 与规范序完全一致；mmap 只读打开 |
| **P0-4** | 精确复数 + 浮点/常量（`I/π/e/∞`） | 大量表达式无法表示 | L | 6.1 扩展协议 | SymPy `core/numbers.py`；Symbolica `Float`/`ComplexFloat`；gmpy2 `mpc` | `I^2 -> -1`、`π` 可数值求值、`2.5` 可参与运算/打印 |
| **P0-5** | 假设/关系/集合 MVP | 化简/求解/极限都依赖定义域 | L | P0-4 | SymPy `assumptions/`；SymEngine `assumptions.h`/`refine.h` | `ask(x>0)`、`refine(sqrt(x^2))`、`solve(x^2<4)` 返回区间 |
| **P0-6** | 不可约因式分解 | 代数塔的核心断层 | XL | zym-poly | FLINT `fmpz_poly_factor`/`fmpz_mpoly_factor`；Symbolica `poly/factor.rs` | 一元/多元因式分解，乘积重构；`x^12-1`、随机多项式 |
| **P0-7** | 结式/判别式 + 三次/四次 + 实根隔离 | 方程组消元/积分/特征值都依赖 | L | P0-6 | Symbolica `poly/resultant.rs`/`univariate/roots.rs`；FLINT `*_resultant`/`root` | `resultant`/`discriminant` 正确；`roots` 覆盖 ≤4 次 + `isolate_real_roots` |
| **P0-8** | 级数 + 极限 + 积分 MVP | 微积分栈的第一步 | XL | P0-5/7 | SymPy `series/`/`integrals/`；GiNaC `integrate.h`/`limit.h`；alkahest Risch | `series(sin(x),x,0,8)`；`limit(sin(x)/x,x,0)=1`；有理函数积分 + 初等表 |
| **P0-9** | 一般符号矩阵 + 特征值/charpoly | 线代只支持 `Coeff8` | L | P0-7 | SymPy `matrices/`; SymEngine `matrix.h`; Symbolica `Matrix` | 2×2/3×3 符号 det/inv/eigen/charpoly；与数值路径对拍 |
| **P0-10** | `collect`/`apart`/化简扩展 | 现有 `cancel` 不够用 | M | P0-6/7 | Symbolica `RationalPolynomial::apart`；GiNaC `apart` | `apart(1/(x^2-1))`；`collect` 按变量收集系数 |

### 5.3 P1：让 zym “能解实际问题”

| ID | 缺口 | 影响 | 工作量 | 依赖 | 关键参考 | 验收标准 |
|---|---|---|---|---|---|---|
| **P1-1** | Gröbner + 非线性/多项式方程组 | 代数几何/方程组核心 | XL | P0-6/7/9 | Symbolica `poly/groebner.rs`；alkahest F4；SymPy `groebnertools.py` | `cyclic-3/4`、`katsura-3` 基正确；`solve_polynomial_system` 返回解集 |
| **P1-2** | 特殊函数 | 科学计算刚需 | XL | P0-4 | SymPy `functions/special/`；SymEngine `functions.h`；FLINT `arb_hypgeom` | Gamma/Zeta/Erf/Bessel/LambertW 的 diff/series/eval |
| **P1-3** | 数论函数 | 密码/数论用户 | L | — | FLINT `fmpz_factor`/`aprcl`/`dlog`/`arith`；SymPy `ntheory/` | `factorint`、`totient`、`sqrt_mod`、`discrete_log` |
| **P1-4** | ODE/变换/求和 | 工程应用 | XL | P0-8 | SymPy `solvers/ode/`、`concrete/`；alkahest Gosper/Zeilberger/Laplace | 一阶可分离/线性 ODE；Laplace 表；Gosper 求和 |
| **P1-5** | 矩阵分解 HNF/SNF/LLL/QR/SVD/Jordan | 高阶线代 | L | P0-9 | FLINT `fmpz_mat`/`fmpz_lll`；SymPy `normalforms.py` | HNF/SNF/LLL 正确；QR/Cholesky 数值对拍 |
| **P1-6** | 任意精度/球算术 | 数值可靠性 | L | P0-4 | FLINT `arb`/`acb`；gmpy2 context；alkahest `ArbBall` | 区间包含真实值；精度/舍入可控 |
| **P1-7** | Cranelift/LLVM + AD/dual | 原生 JIT/梯度 | L | zym-jit | Symbolica `Evaluator`/`dualize`；SymEngine `llvm_double.h`；alkahest LLVM | 原生 JIT 比 SIMD 解释器快；梯度正确 |
| **P1-8** | GPU MNA 回放 / `subres_eval.wgsl` | 差异化闭环 | L | zym-gpu/linalg | design.md §5.3；CUMODP 子结果式 | GPU 与 CPU 结果逐位一致；单 Command Encoder |
| **P1-9** | 化简规则库扩展 | 化简质量 | XL | P0-5 | simplipy `docs/rules.md`/`formal.md`；SymPy `simplify/` | 规则数 ≥500；no-bloat；差分测试 |
| **P1-10** | CI/文档/fuzz/差分测试 | 长期质量 | M | 全部 | 各库测试套件 | CI 覆盖 native/wasm；fuzz 无崩溃；对拍报告 |
| **P1-11** | 用户级模式匹配/替换 DSL | 规则扩展性 | M | zym-rules | Symbolica `P()`/`T()`/`replace_iter`；GiNaC `wildcard`/`match` | 条件、迭代器、批量替换可组合；文档示例 |
| **P1-12** | 多语言代码生成（C/Rust/LLVM） | 部署/嵌入 | M | P0-1/zym-jit | SymPy `printing/`；SymEngine `ccode/cudacode`；Symbolica C++/CUDA | 表达式 → C/Rust 源码可编译；与解释器结果对拍 |

### 5.4 P2：研究型/领域型

| ID | 缺口 | 说明 |
|---|---|---|
| **P2-1** | 代数数域/有限域扩域/qqbar | SymPy `numberfields/`、FLINT `qqbar`/`fq`、Symbolica `domains/algebraic.rs`；依赖 P0-6/7 |
| **P2-2** | CAD/SOS/量词消去 | SymPy、alkahest；研究型，先做 CAD projection + 有限 `decide` |
| **P2-3** | 概率/统计 | SymPy `stats/`、alkahest；需要分布/符号期望，优先级低于微积分 |
| **P2-4** | 张量/Clifford/color | GiNaC `tensor.h`/`clifford.h`/`color.h`、SymPy tensor；领域用户 |
| **P2-5** | 物理/单位/几何/绘图 | SymPy 的领域层；非 zym 核心定位，按需求再做 |
| **P2-6** | Lean 证书/流式/增量 | alkahest 的差异化；需要证明日志/持久化，长期 |
| **P2-7** | GPU F4/GPU 因式分解 | 在 P1-1/P0-6 完成后评估；与 MNA 并列的 GPU 差异化 |
| **P2-8** | 组合/群论/图论 | SymPy `combinatorics/`、Symbolica `Graph`；按需求 |
| **P2-9** | LP/MILP/SOS/优化 | SymPy `simplex.py`、alkahest SOS/LP；领域型 |

---

## 6. 关键缺口的详细设计

> 这一节是“怎么落地”，不是“做什么”。每项给出：现状/阻塞 → 目标 API → 算法/数据结构 → 参考 → 验收 → 风险。

### 6.1 表达式扩展协议（所有高层功能的先决条件）

**现状/阻塞**

- `Op` 只有 8 个值（`node.rs:78-111`），`FunKind` 高 4 位只有 15 个内置函数 + 1 个逃逸码（`node.rs:224-350`）。
- `Coeff8` 的 `10` tag 下 subtype 0/1 已用，2/3 空闲（`coeff/mod.rs:1-80`）。
- `SymbolAttributes` 只有 5 个对称性位（`symbol.rs:55-64`），没有数学假设。
- `NodeMeta.feat_mask` 32 bit 已用 22 bit（`node.rs:162-222`）。

**目标 API（建议）**

```rust
// crates/zym-core/src/node.rs
#[repr(u8)]
pub enum Op {
    Zero = 0, Int = 1, Rat = 2, Sym = 3,
    Add = 4, Mul = 5, Pow = 6, Fun = 7,
    Ext = 8, // 新增；op 字节 >= 8 一律映射到 Ext
}

#[repr(u8)]
pub enum ExtKind {
    Relation = 0,   // Eq/Ne/Lt/Le/Gt/Ge
    Logic = 1,      // And/Or/Not/Xor/Implies
    Set = 2,        // Interval/FiniteSet/Union/...
    Piecewise = 3,
    Integral = 4,   // 惰性积分
    Limit = 5,
    Sum = 6, Product = 7,
    RootOf = 8,
    Complex = 9,    // 精确复数叶子 (re, im)
    Float = 10,     // 浮点叶子（f64 或 BigFloat 侧表）
    Const = 11,     // Pi/E/I/Infinity/NaN/...
    Special = 12,   // Gamma/Zeta/Erf/Bessel/...
    Matrix = 13,    // 符号矩阵表达式（可选）
    Tensor = 14,    // 张量/索引（可选）
    Reserved = 15,
}

#[repr(C)]
pub struct ExtNode {
    pub kind: ExtKind,
    pub sub: u16,       // RelOp / LogicOp / SpecialId / ConstId
    pub first_child: u32,
    pub aux: u32,       // 例如 Series 的阶、Float 的 BigId
}
```

**关键设计选择**

1. **不要把 `ExtKind` 塞进 `flags` 低 4 位**：低 4 位在普通节点里已有 `HAS_COEFF/COMMUTATIVE/EXACT/SMALL_INT_EXP` 语义；混用会破坏现有断言。用 `payload` 指向 `ext: Vec<ExtNode>` 侧表，`Node8.arity` 仍表示子节点数，`ExtNode.first_child` 指向 children 区。Ext 节点很少，侧表查找的代价可接受。
2. **`Op::from_u8` 改为**：`v <= 7` 映射原 enum；`v >= 8` 返回 `Op::Ext`。`Node8.op` 本身是 u8，不需要改布局；`Op::Ext` 只作为内存中的判别值。
3. **规范序**：`cmp_canonical` 先比 `op`，再比 `ExtKind`/`sub`，再比 `hash64`，最后 `structural_cmp`；`compute_hash64` 必须把 `ExtNode.kind/sub/aux` 写进哈希。**任何 Ext 字段变化都必须重新 intern/hash**。
4. **Visitor/rewrite/JIT**：所有遍历器遇到 `Op::Ext` 默认按“有子节点就遍历、无子节点就叶子”处理；`JIT` 对未 lowering 的 Ext 返回 `UnsupportedOp`，不能静默算错。
5. **过渡方案**：在 `Op::Ext` 落地前，可以先用 `Arena::intern_custom_fun` 表示 `Integral/Limit/Sum/Product/RootOf/Relation`（`node.rs` 已有 `FUN_CUSTOM_ESCAPE`）。代价是：没有内建语义、`diff` 返回 0、打印/求解要靠符号名特判。**只建议作为 1–2 周的临时桥，不建议长期依赖。**

**系数与常量**

- `Coeff8`：
  - `BIG_FLOAT_SUBTYPE = 2 << 60`：`BigId` 指向 `BigFloatArena`（mantissa + i32 exp，或 `dashu-float`/`astro-float`）。
  - `BIG_COMPLEX_SUBTYPE = 3 << 60`：`BigId` 指向 `BigComplexArena`（两个 `BigVal`/`BigFloat`）。
  - 小浮点/小复数不做内联（没有 tag 空间），统一走 `Op::Ext::Float/Complex` 叶子或侧表；不要为了内联破坏 8 B 系数。
- `ConstId`：`Pi, E, I, Infinity, NegInfinity, NaN, EulerGamma, Catalan, GoldenRatio`。
  - `I` 的算术：`I^2 -> -1`，`I^3 -> -I`，`I*I -> -1`；实部/虚部规范化放在 `canonical.rs` 的 `normalize_complex`。
  - `Pi/E` 的 `diff -> 0`；数值求值走 JIT 常量池；`exp(I*pi) -> -1` 作为后续规则。
- `SpecialId`：`Gamma, Beta, Digamma, PolyGamma, Zeta, Erf, Erfc, BesselJ, BesselY, BesselI, BesselK, AiryAi, AiryBi, LambertW, Polylog, Li2, LegendreP, ChebyshevT, HermiteH, LaguerreL, EllipticK, EllipticE, Hypergeometric`。

**参考**

- Symbolica `src/atom/representation.rs`（紧凑 Atom 的 tag 布局）、`src/domains/algebraic.rs`（代数扩域）、`src/transcendental.rs`（特殊函数）。
- SymEngine `functions.h`（特殊函数全集）、`number.h`/`complex.h`（数值类型）。
- SymPy `core/numbers.py`（`I/pi/E/oo/nan`）、`functions/special/`。
- FLINT `qqbar`/`ca`（代数数/Calcium）——只学语义。

**验收**

- `parse("1/2 + I/3")` → 打印 `1/2 + I/3`；`(1+I)^2` → `2*I`；`I^2` → `-1`。
- `parse("pi")` → `eval_f64` ≈ 3.141592653589793；`diff(pi,x)=0`。
- Ext 节点的 `hash64` 跨进程一致；`cargo test -p zym-core` 全绿。

**风险**

- 8 B 布局不能破；Ext 侧表要处理 Scratch Region 回收（`ExtNode` 也要分区/回滚）。
- 复数规范化可能引入大量重写规则；先做“复数叶子 + 基本算术”，不要一开始做完整复数域。
- `FunKind` 逃逸码的打印/解析要兼容旧表达式。

### 6.2 假设、关系、逻辑、集合

**现状/阻塞**

- `SymbolAttributes` 只有对称性位；没有 `ask/refine`；没有关系节点；`solve_expr` 只返回等式解，不返回不等式/集合。

**目标 API（建议）**

```rust
// crates/zym-core/src/assumptions.rs
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Assumptions(pub u32);
impl Assumptions {
    pub const REAL: u32 = 1 << 0;
    pub const COMPLEX: u32 = 1 << 1;
    pub const INTEGER: u32 = 1 << 2;
    pub const RATIONAL: u32 = 1 << 3;
    pub const POSITIVE: u32 = 1 << 4;
    pub const NONNEGATIVE: u32 = 1 << 5;
    pub const NEGATIVE: u32 = 1 << 6;
    pub const NONPOSITIVE: u32 = 1 << 7;
    pub const NONZERO: u32 = 1 << 8;
    pub const FINITE: u32 = 1 << 9;
}

pub enum Tri { True, False, Unknown }

impl Arena {
    pub fn ask(&self, e: ExprId, q: Predicate) -> Tri;
    pub fn refine(&self, e: ExprId) -> ExprId;
    pub fn solve_inequality(&self, e: ExprId, var: SymbolId) -> SetExpr;
}
```

**语义设计**

- `SymbolData.attrs` 增加 `ASSUMPTION_SHIFT`（例如 bit 8..20），与对称性位并存；`hash64` 继续包含 attrs。
- `ask` 采用**保守三值**：能证明为真返回 `True`，能证明为假返回 `False`，否则 `Unknown`；**不允许把 `Unknown` 当 `True` 用**。
- 传播规则（示例）：
  - `Int` → real/integer/rational/complex；`Rat` → real/rational/complex。
  - `Add`：全 real → real；全 integer → integer；全 nonnegative 且至少一个 positive → positive。
  - `Mul`：任一 zero → zero；全 real → real；符号规则（正×正=正，正×负=负，负×负=正）。
  - `Pow`：整数指数保持 integer/real（底数为负时小心）；正底数 → positive；`x^2` → nonnegative。
  - `Fun`：`sin/cos` ∈ [-1,1]，`exp` > 0，`sqrt` ≥ 0，`abs` ≥ 0；`log` 定义域 `x>0`。
- `refine` 规则：
  - `sqrt(x^2)` → `abs(x)`；若 `x>=0` → `x`；若 `x<0` → `-x`。
  - `abs(x)` → `x` if `x>=0`；`-x` if `x<=0`。
  - `log(exp(x))` → `x` if `x` real。
  - `x/x` → `1` if `x != 0`。
  - `(x^a)^b` → `x^(a*b)` 在条件满足时。
- 关系节点：`ExtKind::Relation{sub: RelOp}`，`RelOp = Eq/Ne/Lt/Le/Gt/Ge`；`solve_inequality` 对一元多项式用实根 + 符号表，对有理式用临界点，对 `Abs` 分情况。
- 集合：先做 `Interval`/`FiniteSet`/`Union`/`Intersection`/`Complement` 的最小集合，够 `solve` 返回即可；复杂集合（ImageSet/ConditionSet）后置。

**参考**

- SymPy `sympy/assumptions/ask.py`、`refine.py`、`predicates/`；`sympy/solvers/inequalities.py`、`sympy/sets/`。
- SymEngine `assumptions.h`、`refine.h`、`sets.h`、`logic.h`。
- alkahest `docs/features.md` 的 colored e-graph/`SimplifyConfig::assumptions`（条件重写）。

**验收**

- `ask(x>0)` 在 `x=Symbol("x", positive=True)` 下返回 `True`；`ask(x>0)` 无假设返回 `Unknown`。
- `refine(sqrt(x^2))` 在 `x>=0` 下返回 `x`。
- `solve_inequality(x^2 < 4)` 返回 `(-2, 2)`；`solve_inequality(abs(x) > 1)` 返回 `(-∞,-1) ∪ (1,∞)`。
- 差分测试：与 SymPy 在 100 个随机一元多项式/有理式上比较。

**风险**

- 假设不一致（`positive` + `negative`）必须拒绝；`SymbolTable` 的属性不可变策略要继续保持。
- 复分析分支切割：`log/exp/sqrt` 在复数域的多值性必须先定义主值，否则 `refine` 会给出错误结果。
- `Unknown` 的传播要保守；不能为了化简把 `Unknown` 当 `True`。

### 6.3 I/O：parser、printer、序列化

**现状/阻塞**

- 没有 parser/printer/persist；`ExprId` 的 `Display` 不存在（只有 `JitError` 等错误的 `Display`）。
- `Arena` 有 Base/Scratch 分区和 children/meta 平行数组，序列化需要保存这些结构。

**目标 API（建议，新 crate `zym-io`）**

```rust
pub struct ParserConfig {
    pub implicit_mul: bool,
    pub allow_unknown_functions: bool,
    pub allow_unicode: bool,
}

pub fn parse(arena: &Arena, src: &str) -> Result<ExprId, ParseError>;
pub fn parse_with(arena: &Arena, src: &str, cfg: &ParserConfig) -> Result<ExprId, ParseError>;

pub enum Style { Infix, LaTeX, MathML, Pretty, Code(Rust/C/WGSL) }
pub struct Printer<'a> { pub arena: &'a Arena, pub style: Style }
impl Printer<'_> {
    pub fn print(&self, e: ExprId) -> String;
}
pub struct ExprDisplay<'a> { arena: &'a Arena, id: ExprId }
impl std::fmt::Display for ExprDisplay<'_> { /* ... */ }

pub fn save(arena: &Arena, path: &Path) -> io::Result<()>;
pub fn load(path: &Path) -> io::Result<Arena>;
pub fn snapshot(arena: &Arena) -> Vec<u8>;
pub fn restore(bytes: &[u8]) -> io::Result<Arena>;
```

**Parser 设计**

- Pratt parser / 递归下降；运算符优先级：`^`（右结合）> 一元 `+/-` > `* /` > `+ -`；隐式乘法（`2x`、`2(x+1)`、`xy` 可配置）。
- 语法：数字（整数/有理/浮点）、符号、函数调用（`sin(x)`、`f(x,y)`）、括号、`|x|`、列表 `[...]`、关系/逻辑（后续）。
- 错误恢复：记录 span、期望 token、建议；不要 panic。
- 对 `parse("x^2+2x+1")` 的输出直接走 `simplify`/`expand`。

**Printer 设计**

- 优先级感知的括号插入；`Add`/`Mul` 的系数/符号格式（`-x + 1` 而不是 `1 + -x`）。
- LaTeX：`\frac{a}{b}`、`\sqrt{x}`、`x^{2}`、`\sin`、`\log`；矩阵/集合后续。
- 代码打印：C/Rust/WGSL；优先复用 `zym-jit::wgsl_codegen` 的表达式 lowering。
- 由于 `ExprId` 需要 arena 才能打印，**不要实现 `Display for ExprId`**；用 `Printer`/`ExprDisplay` 包装。

**序列化格式**

- Magic `ZYM1` + version + endianness + flags。
- 符号表：name/attrs/hash；节点：`nodes`/`meta`/`children` 分块；大数：`BigArena` 的值；Ext 侧表：`ExtNode`。
- 使用**相对偏移**（设计文档的 `persist.rs` 要求），支持 mmap 只读；可选压缩（brotli/zstd）后置。
- 校验和（CRC32/xxhash）；版本升级策略：major 不兼容、minor 只加字段。

**参考**

- Symbolica `src/parser.rs`、`src/printer/`、`src/streaming.rs`。
- SymEngine `parser.h`、`printers.h`、`serialize-cereal.h`。
- GiNaC `parser.h`、`print.h`、`archive.h`。
- alkahest `parse`/`latex`/`unicode_str`。

**验收**

- `parse -> print -> parse` 结构等价（`hash64` 相同）。
- `parse("x^2+2*x+1")` → `simplify` → `print` 得到 `(x + 1)^2`。
- `save/load` 后 `base_node_count`/`hash64`/规范序一致；跨进程读回相同哈希。
- fuzz：随机表达式 parse/print 不 panic；错误输入返回 `ParseError`。

**风险**

- 隐式乘法与函数调用的歧义（`f(x)` vs `f*(x)`）；用配置开关。
- 序列化要处理 Scratch Region：只保存 Base，或把 Scratch 提升后保存。
- 版本兼容：不要在第一版就承诺稳定二进制格式；先标记 experimental。

### 6.4 不可约因式分解

**现状/阻塞**

- `zym-factor/src/factor.rs` 只有 Yun 无平方分解；`hensel.rs` 只有一元两因子 `hlift_quartic2`；没有不可约因子 API。
- `gcd_dispatch` 的 Brown/Zippel 只做 GCD，不输出因子/余因子。

**目标 API（建议）**

```rust
pub struct Factorization {
    pub unit: Coeff8,
    pub factors: Vec<(MPoly, u32)>, // 首一/本原、不可约、重数
}

impl MPoly {
    pub fn factor(&self, arena: &Arena) -> Factorization;
}
impl NmodMPoly {
    pub fn factor(&self, arena: &Arena) -> Factorization;
}
pub fn factor_univariate(p: &MPoly, var: usize, arena: &Arena) -> Factorization;
pub fn factor_squarefree(p: &MPoly, arena: &Arena) -> Factorization; // 已有
```

**算法路线**

1. **一元 `Z[x]`**：
   - 去分母 → 本原部分 → 平方自由（Yun）。
   - 模一个“好素数” `p`（不整除 lc、保持平方自由）→ `F_p[x]` 分解。
   - Hensel 提升到 `p^k`，`k` 由 Mignotte 界 `B = 2^n * ||f||_∞ * ||g||_∞` 决定。
   - 重组：小因子数用 Zassenhaus 子集枚举；大因子数用 van Hoeij LLL。
2. **一元 `F_p[x]`**：
   - 平方自由（含 `f' = 0` 的 p-th root 特判）。
   - 不同次数分解（distinct-degree）。
   - 等次数分解：Cantor–Zassenhaus（随机多项式 + `gcd`）或 Berlekamp。
3. **多元 `Z[x1..xn]`**：
   - 主变量 + 求值点（Wang/EEZ-Hensel）：对 `x1` 的系数在 `x2..xn` 上求值，得到一元多项式；分解；Hensel 提升回多元。
   - 处理首项系数（LCC）：Wang 的 leading-coefficient correction；非首一多项式要先提取 lc。
   - 重组：试除 + 稀疏插值（Zippel）加速。
4. **多元 `F_p[x1..xn]`**：同上，系数域换成 `Nmod`；参考 FLINT `nmod_mpoly_factor`。
5. **Hensel 通用化**：
   - `hensel_lift(f, factors, p, k)` 支持 `r >= 3` 的多因子树；
   - 线性/二次提升；每次提升后做 `f - prod` 的校正；
   - 与 GCD 路径共用 `gcd_info`/`zpoly`。
6. **输出规范化**：首一（或本原 + 正 lc）、因子排序（次数/系数）、单位（content/符号）单独返回。

**参考**

- FLINT：`src/fmpz_poly_factor/`（Zassenhaus/van Hoeij/CLD）、`src/fmpz_mpoly_factor/`、`src/nmod_poly_factor/`、`src/nmod_mpoly_factor/`。
- SymPy：`sympy/polys/factortools.py`、`modulargcd.py`、`zippel.py`。
- Symbolica：`src/poly/factor.rs`、`src/poly/gcd.rs`。
- alkahest：`MultiPoly.factor`（Zassenhaus/van Hoeij/Berlekamp/CZ）。
- 论文：Zassenhaus、van Hoeij（2002）、Wang（1978）、Bernardin（1998）。

**验收**

- `factor(x^2 - 1)` → `(x-1)(x+1)`；`factor(x^4 - 1)` → `(x-1)(x+1)(x^2+1)`；`factor(x^12 - 1)` 分解为 6 个因子。
- 多元：`factor((x+y)^2 * (x-y))` → `(x-y)(x+y)^2`；随机 3 变量多项式乘积重构。
- 与 SymPy/FLINT 对拍 1000 个随机多项式（次数/项数/系数范围可控）。
- 性能：Fateman/随机稠密多项式不慢于现有 GCD 的 3×。

**风险**

- 非首一/非本原、符号归一化；char p 的 `f'=0` 需要 p-th root。
- Hensel 提升精度/重组爆炸；van Hoeij 的 LLL 依赖高精度整数。
- 多元求值点“坏点”检测（lc 为零/因子碰撞）；需要重试策略。
- 不要把“平方自由”误报成“不可约”；API 命名要清晰。

### 6.5 结式、根、Gröbner 与多项式方程组

**现状/阻塞**

- 没有 resultant/discriminant；`solve_poly` 只做二次 + 有理根；没有实根隔离；没有 Gröbner。

**目标 API（建议）**

```rust
// zym-poly
pub fn resultant(a: &MPoly, b: &MPoly, var: usize, arena: &Arena) -> Coeff8;
pub fn discriminant(a: &MPoly, var: usize, arena: &Arena) -> Coeff8;
pub fn subresultants(a: &MPoly, b: &MPoly, var: usize, arena: &Arena) -> Vec<MPoly>;

// zym-factor / zym-poly
pub enum Root {
    Rational(Coeff8),
    Radical(ExprId),       // 三次/四次公式
    RootOf(ExprId),        // 不可约多项式的形式根
    Numeric(Complex64),
}
pub fn roots(p: &MPoly, var: usize, arena: &Arena) -> Vec<Root>;
pub fn isolate_real_roots(p: &MPoly, var: usize, arena: &Arena) -> Vec<(Coeff8, Coeff8)>;

// zym-groebner
pub fn groebner_basis(polys: &[MPoly], vars: &[usize], order: Ordering, arena: &Arena) -> Vec<MPoly>;
pub fn reduce(f: &MPoly, basis: &[MPoly], arena: &Arena) -> MPoly;
pub fn solve_polynomial_system(polys: &[MPoly], vars: &[usize], arena: &Arena) -> SolutionSet;
```

**算法路线**

1. **Resultant**：子结果式 PRS（Collins/Brown/Traub）；大系数用多模 + CRT；`discriminant = (-1)^{n(n-1)/2} res(f, f') / lc(f)`。
2. **闭式根**：三次 Cardano、四次 Ferrari；二次已有；高于四次返回 `RootOf` 或数值根。
3. **实根隔离**：Sturm 序列 + 二分（区间有理数）；或 Vincent–Akritas/连分数；输出互不相交区间。
4. **数值根**：Durand–Kerner / Aberth / Newton（复数）；用 `Complex64`。
5. **Gröbner**：
   - 先 Buchberger + product/chain criteria；单项式序 Lex/GrLex/GRevLex。
   - 性能不足时上 F4：把 S-多项式规约变成 Macaulay 矩阵行消元；复用 `zym-linalg` 的多模 LU/CRT 和 `zym-gpu` 的批量 LU。
   - 有理系数用多模 + 有理重构；避免中间系数爆炸。
6. **方程组求解**：Gröbner 基 → 零维时用 shape lemma/三角化 → 一元多项式求根 + 回代；正维时返回参数化解/未定（不要假装有有限解）。

**参考**

- Symbolica `src/poly/resultant.rs`、`src/poly/groebner.rs`、`src/poly/univariate/roots.rs`、`src/solve/solution_set.rs`。
- SymPy `sympy/polys/groebnertools.py`、`sympy/polys/polytools.py`（`roots`/`real_roots`）、`sympy/solvers/polysys.py`。
- alkahest `docs/features.md` 的 Gröbner F4/F5、regular chains、CAD。
- FLINT `fmpz_mat` 的 charpoly/LLL 可作线代参考，但 FLINT 没有 Gröbner。
- 论文：Buchberger（1985）、Faugère F4（1999）、Collins（1967）、Brown–Traub（1971）、van der Hoeven（2002）。

**验收**

- `resultant(x^2-1, x-1, x) = 0`；`resultant(x^2-a, x-b, x) = b^2-a`。
- `roots(x^3-1)` 返回 3 个根（含复数）；`isolate_real_roots(x^4-1)` 返回 `(-∞,-1)`/`(-1,0)` 等区间内的根。
- `cyclic-3/4`、`katsura-3` 的 Gröbner 基与 SymPy 一致；`solve_polynomial_system` 解集正确。
- 正维系统返回参数化解或明确“未实现”，不返回错误有限解。

**风险**

- 系数爆炸/性能：必须用模方法 + CRT；不要用纯有理数 Bareiss 硬扛。
- 正维/重根/无穷解：需要 regular chain 或至少明确拒绝。
- 实根隔离的边界（重根、端点）；用平方自由 + Sturm 处理。
- `RootOf` 需要表示/打印/数值求值/微分/化简规则，先定义好接口。

### 6.6 微积分栈：级数 → 极限 → 积分 → 求和/变换

**现状/阻塞**

- 没有 series/limit/integrate/sum/transform/ODE；`diff` 已有 15 个初等函数。

**建议顺序**

1. **级数**（其它功能的基础）：
   - `Series { var, point, order, coeffs, kind }`；`kind = Taylor/Laurent/Puiseux`。
   - 支持 `exp/log/sin/cos/tan/sinh/cosh/tanh/asin/atan/sqrt/pow` 的级数；有理函数用多项式除法；复合/逆/乘/除。
   - 多项式部分直接用 `MPoly`/NTT；系数为 `ExprId` 时用符号运算。
2. **极限**：
   - Gruntz：在 `∞`/有限点做级数，比较 `exp/log` 增长尺度；L'Hôpital 作为 fallback；单侧/双侧。
   - 需要符号/假设判断 `>0`/`<0`；没有假设时返回条件或 `Unknown`。
3. **积分**（阶梯式）：
   - 表 + 线性 + 常数因子；
   - `u`-代换（模式匹配 `f(g(x))g'(x)`）；
   - 有理函数：`apart` → Hermite 归约 → Rothstein–Trager（log 部分）→ 二次因子 arctan；
   - 分部积分（多项式 × exp/trig/log）；
   - 三角/双曲恒等式化简；
   - Risch DE（指数/对数扩域）子集；完整 Risch 后置；
   - 失败返回 `Integral`（惰性），不返回错误闭式。
   - 定积分：FTC + 极限；广义积分用极限；数值积分作为可选 fallback（明确标记“数值”）。
4. **求和/乘积**：Gosper（超几何项）→ 定和/无穷和；Zeilberger/creative telescoping 后置。
5. **变换**：Laplace 表 + 线性 + 导数/积分性质 → 有理函数反演（部分分式）；Fourier/Mellin 后置。
6. **ODE**：一阶可分离/线性/恰当；二阶常系数齐次/非齐次；级数解后置；PDE 后置。

**参考**

- SymPy：`sympy/series/{series,limits,gruntz,residues,formal,fourier}.py`、`sympy/integrals/{integrals,risch,heurisch,meijerint,laplace,transforms}.py`、`sympy/concrete/{gosper,summations,products}.py`、`sympy/solvers/ode/`。
- GiNaC/GinacSym：`integrate.h/.cpp`、`limit.h/.cpp`、`pseries.h`、`integral_transform.h`。
- alkahest：Risch/Hermite/Rothstein–Trager、Gruntz、Gosper/Zeilberger、Laplace、ODE/DAE。
- Symbolica：`src/poly/series.rs`（Taylor/Laurent/Puiseux）。
- 教材：Bronstein《Symbolic Integration I》、Gruntz 极限论文、Geddes/Czapor/Labahn《Algorithms for Computer Algebra》。

**验收**

- `series(sin(x), x, 0, 8)` = `x - x^3/6 + x^5/120 - x^7/5040 + O(x^8)`。
- `limit(sin(x)/x, x, 0) = 1`；`limit((1+1/x)^x, x, ∞) = e`；`limit(1/x, x, 0^+) = ∞`。
- `integrate(1/(x^2-1), x)` = `1/2 log(x-1) - 1/2 log(x+1)`（或等价形式）；`diff(F) - f` 化简为 0。
- `integrate(x*exp(x), x)` 分部积分；`sum(1/k^2, k, 1, ∞) = pi^2/6`（先做有限和/表）。
- 差分测试：100 个 SymPy 教材积分/极限/级数；数值抽检。

**风险**

- 积分是研究密集型；先做“能返回正确结果的小子集”，不要承诺完整 Risch。
- 分支切割/主值：`log/sqrt/atan` 在复数域要明确约定；定积分需要处理奇点。
- 极限的符号判断依赖假设系统；没有假设时返回条件表达式。
- 级数的阶/误差项 `O(x^n)` 需要节点表示（`ExtKind::Order` 或 `Series` 内部）。

### 6.7 符号矩阵与分解

**现状/阻塞**

- `DenseMatrix` 只存 `Coeff8`（`crates/zym-linalg/src/dense/matrix.rs:1-20`）；`solve`/`det`/`rref` 都是数值精确路径；`rank/inv/nullspace` 存在但只对 `Coeff8`。
- 稀疏 `CsrMatrix<T>` 是泛型的，`ExprIdCsr` 只有 MNA 使用；没有一般符号矩阵 API。

**目标 API（建议）**

```rust
pub struct Matrix<T> { rows: usize, cols: usize, data: Vec<T> }
pub type ExprMatrix<'a> = Matrix<ExprId>; // 或带 Arena 的 DenseExprMatrix

impl Matrix<ExprId> {
    pub fn det(&self, arena: &Arena) -> ExprId;
    pub fn rref(&self, arena: &Arena) -> (Self, ExprId);
    pub fn solve(&self, b: &Self, arena: &Arena) -> Option<Self>;
    pub fn charpoly(&self, arena: &Arena) -> Vec<ExprId>;
    pub fn eigen(&self, arena: &Arena) -> Vec<(ExprId, u32)>;
    pub fn inverse(&self, arena: &Arena) -> Option<Self>;
    pub fn nullspace(&self, arena: &Arena) -> Self;
}
```

**算法**

- 精确符号矩阵：Bareiss/FFLU 避免分母膨胀；主元选择用“简单表达式优先”（`count_ops` 最小）。
- `charpoly`：Berkowitz（除法自由）或 FFLU；对 `Coeff8` 可用多模 + CRT。
- `eigen`：小矩阵用 `charpoly` + 求根；数值矩阵用 QR 迭代；符号矩阵返回 `RootOf`/条件解。
- 分解：LU（部分主元）、QR（Householder）、Cholesky（正定）、SVD（数值）、Jordan（精确，需特征值/广义特征向量）、HNF/SNF/LLL（整数矩阵）。
- 矩阵表达式：`MatrixSymbol`/`MatMul`/`MatAdd`/`Transpose`/`Inverse`/`Det`；规则如 `det(A*B)=det(A)det(B)`、`(A*B)^T = B^T A^T`；先做构造/打印/数值求值，后做化简。

**参考**

- SymPy `sympy/matrices/{determinant,inverse,eigen,decompositions,solvers,normalforms}.py`、`sympy/matrices/expressions/`。
- SymEngine `matrix.h`、`matrix_expressions.h`、`eigen_values`。
- Symbolica `Matrix`（RationalPolynomial entry，det/inv/solve/row_reduce）。
- GiNaC `matrix.h`（det/charpoly/inverse/solve/rank）。
- FLINT `fmpz_mat`/`nmod_mat`/`ca_mat`/`gr_mat` 的 charpoly/HNF/SNF/LLL/eigen。

**验收**

- 2×2/3×3 符号矩阵 det/inv/eigen/charpoly 与 SymPy 一致。
- `A = [[a,b],[c,d]]`：`det = a*d-b*c`，`charpoly = λ^2-(a+d)λ+(ad-bc)`。
- HNF/SNF/LLL 与 FLINT/SymPy 对拍；QR/Cholesky 数值对拍。
- 奇异矩阵 `solve` 返回 `None` 或参数化解，不返回错误值。

**风险**

- 符号矩阵的表达式膨胀/主元选择；需要 `count_ops` 代价和超时/预算。
- eigen 需要多项式求根；正维/重根要返回 `RootOf`/重数。
- 矩阵表达式与普通表达式节点的边界：先不要做“矩阵代数化简”，只做数值/精确矩阵。

### 6.8 特殊函数

**现状/阻塞**

- `FunKind` 15 个内置函数已满；JIT `Opcode` 只有 27 个（`ir.rs:82-160`）；没有 Gamma/Zeta/Erf/Bessel 等。

**目标 API（建议）**

```rust
pub enum SpecialId { Gamma, Beta, Digamma, PolyGamma, Zeta, Erf, Erfc,
    BesselJ, BesselY, BesselI, BesselK, AiryAi, AiryBi, LambertW,
    Polylog, Li2, LegendreP, ChebyshevT, HermiteH, LaguerreL,
    EllipticK, EllipticE, Hypergeometric }

pub trait SpecialFunction {
    fn id(&self) -> SpecialId;
    fn arity(&self) -> usize;
    fn diff(&self, args: &[ExprId], var: SymbolId, arena: &Arena) -> ExprId;
    fn series(&self, args: &[ExprId], var: SymbolId, point: ExprId, order: u32, arena: &Arena) -> Option<Series>;
    fn eval_f64(&self, args: &[f64]) -> f64;
    fn eval_big(&self, args: &[BigFloat]) -> BigFloat; // 可选
    fn print_latex(&self, args: &[String]) -> String;
}
```

**首批实现（按价值排序）**

1. Gamma/Beta/Digamma/PolyGamma：递推/反射/特殊值；数值用 Lanczos/Stirling。
2. Zeta：`ζ(s)` 的级数/函数方程；整数点用 Bernoulli。
3. Erf/Erfc：级数/渐近；数值用标准实现。
4. Bessel J/Y/I/K：级数/渐近/递推；数值用 `libm` 风格实现。
5. LambertW：Newton/Halley；分支 `W0/W-1`。
6. 正交多项式：Legendre/Chebyshev/Hermite/Laguerre/Gegenbauer；三项递推。
7. 椭圆 K/E、超几何 pFq：后置。

**参考**

- SymPy `sympy/functions/special/`（Gamma/Zeta/Erf/Bessel/Orthogonal/Elliptic/Hypergeometric）。
- SymEngine `functions.h`（函数全集/类层次）。
- GiNaC `inifcns.h`/`inifcns*.cpp`（Li2/Li3/S/H/G/zeta/gamma/beta/psi/elliptic/Bessel/正交）。
- FLINT `arb_hypgeom`/`acb_hypgeom`（数值算法/精度）。
- Symbolica `src/transcendental.rs`。
- DLMF（定义/分支/特殊值）。

**验收**

- `gamma(1/2) = sqrt(pi)`；`gamma(n+1)=n!`；`zeta(2)=pi^2/6`；`erf(0)=0`；`bessel_j(0,0)=1`。
- `diff(gamma(x),x)=gamma(x)*digamma(x)`；`series(gamma(x),x,0,...)` 正确。
- 数值与 mpmath/SymPy 在 1e-12 内一致（f64）。
- 未实现的分支/定义域返回未求值，不返回 NaN 假装成功。

**风险**

- 特殊函数的 branch cut/定义域/多值性；必须在 API 中明确主值。
- 数值稳定性（Gamma 大参数、Bessel 振荡、Zeta 临界带）；先做 f64 + 测试向量。
- 任意精度实现工作量大；先 f64，BigFloat 后置。

### 6.9 数论

**现状/阻塞**

- `zym-core/src/primes.rs` 只有 Miller–Rabin、next/prev prime、primitive root、素数表；没有整数分解/欧拉函数/模平方根/离散对数。

**目标 API（建议，新 crate `zym-ntheory`）**

```rust
pub fn factorint(n: &Integer) -> Vec<(Integer, u32)>; // trial + Pollard rho/Brent + p-1
pub fn is_prime(n: &Integer) -> bool;                 // 已有 u64 版，扩展大数
pub fn totient(n: &Integer) -> Integer;
pub fn mobius(n: &Integer) -> i32;
pub fn divisors(n: &Integer) -> Vec<Integer>;
pub fn sigma(n: &Integer, k: u32) -> Integer;
pub fn sqrt_mod(a: &Integer, p: &Integer) -> Option<Integer>;
pub fn nthroot_mod(a: &Integer, n: u32, p: &Integer) -> Option<Integer>;
pub fn discrete_log(g: &Integer, h: &Integer, p: &Integer) -> Option<Integer>;
pub fn legendre(a: &Integer, p: &Integer) -> i32;
pub fn jacobi(a: &Integer, n: &Integer) -> i32;
pub fn kronecker(a: &Integer, n: &Integer) -> i32;
pub fn bernoulli(n: u32) -> BigRational;
pub fn fibonacci(n: u64) -> Integer;
pub fn binomial(n: u64, k: u64) -> Integer;
pub fn factorial(n: u64) -> Integer;
pub fn partition(n: u64) -> Integer;
```

**算法**

- 分解：试除小素数 → Pollard rho/Brent → Pollard p−1 → ECM（可选）→ 二次筛（大数，后置）；素性用 Miller–Rabin/BPSW + Lucas。
- 模平方根：Tonelli–Shanks（奇素数）、Hensel（p^k）、CRT（合数）。
- 离散对数：BSGS（小群）→ Pohlig–Hellman（光滑阶）→ Pollard rho（大素数阶）。
- Bernoulli：`arith`/递推 + 缓存；Fibonacci：快速倍增；partition：五边形数/生成函数。
- CRT/有理重构：复用 `zym-linalg::crt`，移到/包装成公共 API。

**参考**

- FLINT `src/fmpz_factor/`、`aprcl/`、`ecpp/`、`qsieve/`、`dlog/`、`arith/`、`bernoulli/`、`partitions/`、`ulong_extras/`。
- SymPy `sympy/ntheory/{factor_,primetest,generate,residue_ntheory,partitions_,modular}.py`。
- Symbolica `Integer::{factor,prime_iter,totient,chinese_remainder,solve_integer_relation}`。
- alkahest `number_theory`/`factorint`/`discrete_log`/`pell_classes`。
- gmpy2 的 `powmod/invert/divm` 语义（但 gmpy2 没有 factorint）。

**验收**

- `factorint(2^64-1)` 正确；`totient(100)=40`；`mobius(30)=-1`；`divisors(36)` 正确。
- `sqrt_mod(a,p)`/`discrete_log` 与 SymPy/FLINT 对拍；错误输入返回 `None`。
- `bernoulli(10)=5/66`；`fibonacci(100)` 正确；`partition(100)=79270`。
- 大数素性/分解有性能基准（不要退化）。

**风险**

- 大整数运算依赖 malachite；性能不如 GMP/FLINT，但纯 Rust 可接受。
- 随机算法的确定性/可复现性（种子固定）。
- 数论函数的定义域（负数/零）要明确。

### 6.10 化简、规则库与生态

**现状/阻塞**

- 59 条表规则（`rules_table.rs:751`）+ 45 条 `trigsimp` 模式（`trigsimp.rs:24`）+ Fu TR1..TR22；`simplify_fast` 有 no-bloat 但规则少；没有假设感知。

**建议**

1. **规则库分层**：
   - 基础代数（结合/交换/幂/对数/指数）——已有；
   - 三角/双曲——已有 Fu/trigsimp，继续补 `expand_trig`/`trigexpand`；
   - 假设感知——依赖 P0-5；
   - 特殊函数——依赖 P1-2；
   - 用户规则——`RuleDb`/`TableRule` 已支持，补文档/示例。
2. **规则挖掘/认证**：参考 simplipy 的离线枚举 + 数值/区间认证 + 二阶段确认；把“规则”变成数据文件，运行时加载/门控。
3. **代价/终止**：保留 `simplify_fast` 的 no-bloat；对每条规则标注 `Measure` 变化；禁止可能增大的规则进入 monotonic 层。
4. **`collect`/`apart`/`together`**：
   - `collect(expr, x)`：把表达式按 `x` 的幂收集，系数为子表达式；需要 `MPoly`/`ExprId` 混合。
   - `apart`：有理函数部分分式；依赖因式分解（P0-6）和线性方程组。
   - `together`：通分；`cancel` 已有，补 `together`。
5. **生态**：
   - 根 `README.md`、教程（parse → simplify → diff → integrate → eval）、API 文档；
   - 示例集（电路 MNA、多项式 GCD、JIT 求值、GPU 批量）；
   - CI：native + `wasm32-unknown-unknown` + `--no-default-features`；fuzz（parser/canonicalization/factor）；差分测试（SymPy/Symbolica/FLINT 离线）；
   - 性能门禁：现有 benchmark 不退步。

**参考**

- simplipy `docs/rules.md`、`docs/formal.md`、`engine.py`。
- SymPy `simplify/`、`polys/partfrac.py`、`core/expr.py`（collect）。
- alkahest `docs/features.md` 的化简/assumptions/cost。

**验收**

- 规则数 ≥500；`simplify` 在 SymPy 教材表达式集上不增尺寸/不错误；
- `collect`/`apart`/`together` 示例正确；
- README/教程可跑通；CI 全绿；fuzz 24h 无崩溃。

---

## 7. 建议的 crate / 模块布局

```text
crates/
├── zym/                 # 对外 facade：prelude、Session、Expr handle、版本
├── zym-io/              # parser、printer（infix/LaTeX/MathML/code）、persist
├── zym-py/              # PyO3 绑定（NumPy/DLPack 零拷贝）
├── zym-wasm/            # wasm-bindgen + WebGPU 可选
├── zym-core/            # 扩展 Op::Ext/Coeff8/Assumptions/Const/SpecialId
├── zym-poly/            # resultant、series、polynomial roots、interpolation
├── zym-factor/          # 不可约因式分解、Hensel 多因子、Wang/van Hoeij
├── zym-groebner/        # Buchberger/F4、ideal、solve_polynomial_system
├── zym-calculus/        # series/limit/integrate/sum/transforms/ode
├── zym-ntheory/         # factorint、arithmetic functions、modular sqrt/dlog
├── zym-special/         # Gamma/Zeta/Erf/Bessel/... registry
├── zym-linalg/          # 符号矩阵、charpoly/eigen/decompositions/HNF/SNF/LLL
├── zym-rules/           # 现有规则引擎；calculus 可复用
├── zym-jit/             # 现有 SSA/SIMD/WGSL；Cranelift/LLVM/AD
└── zym-gpu/             # 现有 NTT/稀疏乘/LU；MNA 回放/subres_eval
```

**依赖方向（避免环）**

```text
zym-py / zym-wasm / zym
        │
        ├── zym-calculus ──► zym-rules ──► zym-factor ──► zym-poly ──► zym-core
        ├── zym-groebner ──► zym-poly, zym-linalg
        ├── zym-special ───► zym-core, zym-jit
        ├── zym-ntheory ───► zym-core
        ├── zym-linalg ────► zym-factor, zym-poly, zym-core, zym-gpu
        └── zym-io ────────► zym-core
```

**原则**

- `zym-core` 不依赖任何高层 crate；`Op::Ext`/`Coeff8`/Assumptions 是唯一的扩展点。
- `zym-calculus` 不直接依赖 GPU；数值求值/大规模批量通过 `zym-jit`/`zym-gpu` 注入。
- `zym-groebner` 可以依赖 `zym-linalg`（复用多模 LU/CRT），但不要让 `zym-linalg` 反向依赖 `zym-groebner`。
- 所有新 crate 默认 `no_std` 友好或至少 `wasm32` 可编译；GPU/rayon 用 feature gate。

---

## 8. 里程碑与验收

> 每个里程碑都应该是“垂直切片”：有 API、有测试、有示例、有文档，而不是只写模块。

### M1：可用性（2–3 周）

**交付**

- `zym-io`：parser + infix printer + LaTeX printer（最小集）。
- `zym` facade：`Session`/`Expr`/`simplify/expand/diff/subs/eval`。
- `zym-py`：PyO3 MVP（表达式构造、`__add__` 等、`simplify/expand/diff/subs/eval`、`__repr__`）。
- `zym-core`：`Op::Ext` + `Complex/Float/Const` 最小实现；`Assumptions` 位 + `ask/refine` MVP。
- 文档：根 README、`examples/tutorial.rs`。

**验收命令**

```bash
cargo test -p zym-io -p zym-core -p zym
cargo run --example tutorial
python -c "import zym; x=zym.Symbol('x'); print((x+1)**2)"
```

**验收标准**

- `parse("x^2+2x+1")` → `simplify` → 打印 `(x + 1)^2`。
- `parse("1/2 + I/3")`、`parse("pi")`、`parse("2.5")` 可打印/求值。
- `refine(sqrt(x^2))` 在 `x>=0` 下为 `x`。
- Python 绑定可用，`__repr__` 走 LaTeX 或 infix。

### M2：代数（3–5 周）

**交付**

- `zym-factor`：一元 `Z[x]`/`F_p[x]` 因式分解、Hensel 多因子、多元 Wang 因式分解。
- `zym-poly`：resultant/discriminant、三次/四次公式、实根隔离/数值根。
- `zym-rules`：`collect`/`apart`/`together`。
- 测试：随机多项式对拍 SymPy/FLINT。

**验收**

```bash
cargo test -p zym-factor -p zym-poly
cargo run --example factor
```

- `x^12-1`、`(x+y)^2(x-y)` 分解正确；乘积重构。
- `resultant`/`discriminant` 与 SymPy 一致。
- `roots(x^4-1)`/`isolate_real_roots` 正确。

### M3：微积分（4–6 周）

**交付**

- `zym-calculus`：`series`（Taylor/Laurent）、`limit`（Gruntz + L'Hôpital）、`integrate`（表/代换/有理函数/分部）、`sum`（Gosper）。
- 惰性 `Integral`/`Limit`/`Sum` 节点（`Op::Ext`）。
- 测试：教材/随机对拍 SymPy；`diff(F)-f` 检查。

**验收**

```bash
cargo test -p zym-calculus
cargo run --example calculus
```

- `series(sin(x),x,0,8)`、`limit(sin(x)/x,x,0)`、`integrate(1/(x^2-1),x)`、`sum(1/k^2,k,1,∞)` 正确。
- 无法积分时返回惰性 `Integral`，不返回错误结果。

### M4：高级代数（4–6 周）

**交付**

- `zym-groebner`：Buchberger + criteria；F4（可选）；`solve_polynomial_system`。
- `zym-linalg`：一般符号矩阵、charpoly、eigen（数值/小符号）、HNF/SNF/LLL。
- 测试：cyclic/katsura、随机系统、特征值对拍。

**验收**

```bash
cargo test -p zym-groebner -p zym-linalg
cargo run --example groebner
```

- cyclic-3/4、katsura-3 基正确；零维系统解集正确。
- 符号 3×3 矩阵 charpoly/eigen 正确。

### M5：领域扩展（持续）

- 特殊函数（Gamma/Zeta/Erf/Bessel/LambertW/正交）。
- 数论（factorint/totient/sqrt_mod/dlog）。
- ODE（一阶/二阶常系数）、Laplace、Fourier（后置）。
- 任意精度/球算术、Cranelift/LLVM、AD/dual。
- GPU MNA 回放、`subres_eval.wgsl`、GPU F4（评估）。

### M6：生态（持续）

- `zym-wasm`、C API、文档站点、教程/示例、fuzz/差分测试、benchmark 门禁。
- 版本化/发布/CHANGELOG。

---

## 9. 风险、许可证与工程建议

### 9.1 技术风险

| 风险 | 影响 | 缓解 |
|---|---|---|
| 8 B 布局被破坏 | 所有性能优势失效 | `Op::Ext` 侧表；编译期 `size_of` 断言；基准门禁 |
| 规范序/hash 变化 | 跨进程复现/缓存失效 | Ext 字段纳入 `hash64`；版本化序列化；回归测试 |
| 假设/分支切割语义错误 | 化简/积分给出错误结果 | 三值逻辑；未证明时 `Unknown`；主值约定；差分测试 |
| 因式分解/Hensel 性能/爆炸 | 大多项式不可用 | 模方法 + CRT；van Hoeij；超时/预算 |
| Risch/极限实现难度 | 长期投入 | 阶梯式交付；先表/有理/初等；失败惰性 |
| Gröbner 中间膨胀 | 内存/时间爆炸 | 多模 + F4；zero-dim 优先；预算/拒绝 |
| GPU 数值与 CPU 不一致 | 静默错误 | 逐位等价测试；CPU fallback；不支持的形状拒绝 |
| wasm 无法编译 | 跨平台承诺落空 | feature gate；CI 加 `wasm32-unknown-unknown` |
| 规则库引入错误化简 | 数学错误 | no-bloat + 数值/区间认证；人工审核；对拍 |

### 9.2 许可证（非常重要）

| 库 | 许可证 | 能否把代码复制进 MIT/Apache 的 zym？ | 说明 |
|---|---|---|---|
| **SymPy** | BSD-3-Clause | ✅ 可以（保留版权/许可声明） | 适合移植算法/测试 |
| **SymEngine** | MIT | ✅ 可以 | 适合移植函数/测试 |
| **alkahest** | Apache-2.0 | ✅ 可以（保留 NOTICE/声明） | 适合移植算法/测试 |
| **simplipy** | MIT | ✅ 可以 | 规则数据/算法均可参考 |
| **FLINT** | LGPL-3.0 | ❌ 不建议 | 算法可以学；复制进 MIT/Apache 有许可冲突；动态链接也有义务 |
| **GiNaC / GinacSym** | GPL-3.0 | ❌ 不可以 | 只学算法/API |
| **gmpy2** | GPL-3.0 | ❌ 不可以 | 只学 context/数值语义 |
| **CUMODP** | GPL | ❌ 不可以 | 只学 GPU 数据流 |
| **Symbolica** | Source-Available 1.0 | ❌ 不可以 | 只学 API/测试语义，不复制代码 |
| **zym** | MIT OR Apache-2.0 | — | 保持双许可；新增文件带头注释 |

### 9.3 语义与质量

- **不要静默给出错误结果**：无法证明/无法求解时返回未求值/`Unknown`/错误，而不是“看起来像”的答案。
- **分支切割/主值**：`sqrt/log/atan/pow` 在复数域必须先定义主值；积分/极限的定积分要处理奇点。
- **差分测试**：用 SymPy/FLINT 做离线 oracle；对拍失败时先人工确认语义差异（例如 `simplify` 的等价定义），不要盲目改到“和 SymPy 一样”。
- **fuzz/属性测试**：canonicalization（`add/mul` 结合律/交换律）、parser（round-trip）、factor（乘积重构）、serialize（round-trip）。
- **性能门禁**：`benches/p0..p5` 不退步；新增功能不要破坏 0 分配 fast path。

### 9.4 工程建议

- **垂直切片**：每个里程碑都交付“API + 测试 + 示例 + 文档”，不要先堆模块再补入口。
- **feature gate**：新功能默认开启，但 wasm/无 GPU 环境可关闭；核心 crate 不引入 C FFI。
- **稳定 API**：`zym` facade 只暴露稳定类型；内部 crate 可以演进。
- **文档债务**：根 README、教程、每个 crate 的 `//!` 模块文档、`docs/` 设计记录；新功能必须有示例。
- **版本/变更**：`CHANGELOG.md`；序列化格式版本化；不兼容变更走 major。

---

## 附录 A：参考库功能清单（速查）

### A.1 SymPy（`~/Code/sympy`）

- 顶层模块：`assumptions algebra calculus categories codegen combinatorics concrete core crypto diffgeom discrete functions geometry holonomic integrals interactive liealgebras logic matrices ntheory parsing physics plotting polys printing series sets simplify solvers stats tensor unify utilities vector`。
- 关键路径：`sympy/core/numbers.py`、`sympy/assumptions/ask.py`、`sympy/polys/`、`sympy/integrals/`、`sympy/series/`、`sympy/solvers/`、`sympy/matrices/`、`sympy/functions/special/`、`sympy/ntheory/`、`sympy/printing/`、`sympy/parsing/`。
- 规模：约 1570 个 `.py` 文件（含测试）。功能面是“广度天花板”。

### A.2 Symbolica（`~/Code/symbolica`）

- 模块：`atom expand collect normalize derivative evaluate parser printer poly solve domains transformer tensors transcendental streaming`。
- 关键路径：`src/poly/{factor,gcd,groebner,resultant,series}.rs`、`src/poly/univariate/roots.rs`、`src/domains/algebraic.rs`、`src/solve.rs`、`src/printer/`、`src/parser.rs`、`src/transcendental.rs`、`symbolica.pyi`。
- 定位：高性能 Rust/Python CAS；zym 最接近的同侪；无 limits/ODE/eigen；积分为 host 扩展。

### A.3 SymEngine（`~/Code/symengine`）

- 头文件：`functions.h`、`series.h`、`ntheory.h`、`sets.h`、`logic.h`、`assumptions.h`、`refine.h`、`matrix.h`、`matrix_expressions.h`、`parser.h`、`printers.h`、`eval_*.h`、`llvm_double.h`、`serialize-cereal.h`。
- 定位：轻量 C++ CAS；无积分/极限/Gröbner；稀疏矩阵很多操作未实现。

### A.4 GiNaC / GinacSym（`~/Code/ginacsym`）

- 头文件：`integrate.h`、`limit.h`、`integral_transform.h`、`pseries.h`、`factor.h`、`solve.h`、`inifcns*.h`、`clifford.h`、`color.h`、`tensor.h`、`archive.h`、`parser.h`、`print.h`、`simplify.h`。
- 定位：经典 C++ CAS；积分/极限/特殊函数/张量强；无 ODE/PDE/Fourier；GPL-3.0。

### A.5 alkahest（`~/Code/alkahest`）

- 功能：e-graph/域假设/持久化 pool、因式分解、结果式、F4/F5、CAD/SOS、Risch 积分、极限、级数、ODE/DAE、Gosper/Zeilberger/rsolve、数论、概率、球算术、JIT/MLIR/CUDA、Python/Lean/绘图。
- 路径：`docs/features.md`、`python/alkahest/__init__.py`、`alkahest-core/`。
- 定位：功能最完整的现代 CAS；zym 的长期功能参照；Apache-2.0。

### A.6 FLINT（`~/Code/flint`）

- 模块（节选）：`fmpz fmpq fmpz_mod nmod ulong_extras fmpz_poly fmpq_poly nmod_poly fmpz_mod_poly fmpz_mpoly fmpq_mpoly nmod_mpoly fmpz_mod_mpoly fmpz_poly_factor fmpz_mpoly_factor nmod_poly_factor fmpz_mat fmpq_mat nmod_mat fmpz_mod_mat arb acb arb_poly acb_poly arb_hypgeom acb_hypgeom ca ca_mat qqbar fq fq_nmod fq_zech padic qadic fmpz_factor aprcl ecpp qsieve dlog qfb fmpz_lll arith bernoulli partitions gr_series`。
- 定位：算法内核/oracle；无 AST/parser/积分/ODE/稀疏矩阵；LGPL-3.0。

### A.7 simplipy（`~/Code/simplipy`）

- 关键路径：`docs/rules.md`、`docs/formal.md`、`src/simplipy/engine.py`、`src/simplipy/operators.py`、`rust/`。
- 定位：规模化化简；13.8 万条规则；无代数/微积分；MIT。

### A.8 gmpy2（`~/Code/gmpy2`）

- 关键路径：`docs/contexts.rst`、`docs/mpfr.rst`、`docs/mpc.rst`、`docs/conversion.rst`、`src/gmpy2_context.c`。
- 定位：任意精度数值原语；无符号代数；GPL-3.0。

### A.9 CUMODP（`~/Code/cumodp-2.0`）

- 关键路径：`src/list_stockham.cu`、`ct_fft_mont.cu`、子结果式链相关 `.cu`。
- 定位：CUDA 30-bit NTT/批量 Stockham；GPL；zym 已领先。

---

## 附录 B：zym 证据索引

| 结论 | 证据路径 |
|---|---|
| `Op` 只有 8 个值（`v & 7`） | `crates/zym-core/src/node.rs:78-111` |
| `FunKind` 15 个 + `0xF` 自定义逃逸 | `crates/zym-core/src/node.rs:224-350` |
| `NodeMeta.feat_mask` 32 bit，已用 22 bit | `crates/zym-core/src/node.rs:162-222`、`:416-430` |
| `Coeff8` tag：00/11 小整数、01 小有理、10 大数侧表；subtype 0/1 | `crates/zym-core/src/coeff/mod.rs:1-80` |
| `BigVal` 只有 `num/den` 有理数 | `crates/zym-core/src/coeff/bigint.rs:36-100` |
| `SymbolAttributes` 只有 5 个对称性位 | `crates/zym-core/src/symbol.rs:55-64` |
| 59 条表规则 | `crates/zym-rules/src/rules_table.rs:751` |
| 45 条 trigsimp 模式 | `crates/zym-rules/src/trig/trigsimp.rs:24` |
| `diff` 覆盖 15 个内置函数 | `crates/zym-rules/src/diff.rs:110-179` |
| `solve_poly` 只到二次 + 有理根 | `crates/zym-rules/src/solve.rs:213-311` |
| 只有平方自由分解 | `crates/zym-factor/src/factor.rs:1-140` |
| 只有一元两因子 Hensel | `crates/zym-factor/src/hensel.rs`（`hlift_quartic2`） |
| `DenseMatrix` 只存 `Coeff8` | `crates/zym-linalg/src/dense/matrix.rs:1-20` |
| 没有 parser/printer/persist | 用 `rg -n` 搜索 `latex`、`parser`、`serialize`、`Display for`，仅命中错误类型/注释 |
| Cranelift 是 stub | `crates/zym-jit/Cargo.toml`（`cranelift = []`） |
| GPU 只有 4 个 WGSL | `crates/zym-gpu/shaders/{fp30_arith,stockham_ntt,poly_mul_radix,nmod_gemm}.wgsl` |
| 297 tests / 0 failed / 8 ignored | `cargo test --workspace`（2026-11-21） |
| `cargo check` 通过 | `cargo check --workspace --all-targets`（2026-11-21） |

---

## 附录 C：本文使用的命令

```bash
# 构建/测试
cd /home/todd/Code/zym
cargo check --workspace --all-targets
cargo test --workspace

# 能力审计（示例）
rg -n "pub fn|pub enum|pub struct" crates/*/src
rg -n -i "integrat|limit|series|ode|laplace|fourier|groebner|resultant|eigen|factorint" crates
rg -n -i "latex|parser|serialize|Display for" crates

# 参考库路径
rg -n "pub fn groebner_basis|pub fn factor|pub fn resultant" symbolica/src/poly
rg -n "Risch|Groebner|pde|ODE" alkahest/docs/features.md
rg -n "integrate|limit|series|laplace" ginacsym/ginacsym/*.h
```

**当前结果摘要**

- `cargo check --workspace --all-targets`：通过。
- `cargo test --workspace`：297 passed / 0 failed / 8 ignored，46 个 test binary。
- 源码中约 305 个测试属性；`zym-rules` 68、`zym-poly` 61、`zym-core` 48、`zym-linalg` 44、`zym-factor` 33、`zym-gpu` 27、`zym-jit` 24。

---

## 附录 D：建议阅读

1. Geddes, Czapor, Labahn. *Algorithms for Computer Algebra*. Kluwer, 1992.（多项式/结式/GCD/因式分解基础）
2. Bronstein. *Symbolic Integration I: Transcendental Functions*. Springer, 2005.（Risch/Hermite/Rothstein–Trager）
3. Gruntz. *On Computing Limits in a Symbolic Manipulation System*. PhD thesis, ETH Zürich, 1996.（极限）
4. van Hoeij. "Factoring Polynomials and 0-1 Vectors." *J. Symbolic Computation*, 2002.（van Hoeij 因式分解）
5. Faugère. "A new efficient algorithm for computing Gröbner bases (F4)." *J. Pure Appl. Algebra*, 1999.
6. Buchberger. "Gröbner bases: an algorithmic method in polynomial ideal theory." 1985.
7. Collins. "Subresultants and reduced polynomial remainder sequences." *JACM*, 1967.
8. Brown, Traub. "On Euclid's algorithm and the theory of subresultants." *JACM*, 1971.
9. Akritas. "Vincent's theorem, implementation of a constructive algorithm." 1978.（实根隔离）
10. Zeilberger. "A fast algorithm for proving terminating hypergeometric identities." 1990.（creative telescoping）
11. SymPy/FLINT/Symbolica 的测试套件（最好的语义/边界用例来源）。

---

## 结语

zym 的核心资产是**别人很难补的内存模型、GPU 路径和电路 MNA**；最大的负债是**别人已经有的用户级 CAS 功能**。建议用“先可用、再代数、再微积分、再高级代数”的顺序补齐 P0/P1，把 GPU MNA / GPU F4 / JIT-AD 作为持续差异化线；每做完一个里程碑就补 README、示例和对拍测试，避免“模块很多但没有入口”。这份文档可以直接作为后续 issue/PR 的母清单：每个 `P0-*`/`P1-*` 都可以拆成一个独立任务。

