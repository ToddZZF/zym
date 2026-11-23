# Zym 设计方案

# 设想

Zym（Zenith Symbolic Engine）是一个跨平台的极致性能符号求解器，核心难点在于符号计算天然的不规则控制流与指针追逐（Pointer Chasing）和 **GPU/SIMD 要求的连续内存与数据并行**之间的矛盾。要突破现有库（如 SymEngine、Symbolica、等等）的性能瓶颈，架构设计必须从底层内存模型开始重构，把符号操作转化为数据导向（Data-Oriented）的流水线。

参考库（后续需要时刻更新到最新版）：

| 内容 | 大小 | 版本 / HEAD | 历史 |
| --- | --- | --- | --- |
| gmpy2 | 15M | 48d73e8 (2026-11-12) | 完整 |
| flint | 191M | 0fc4cb1 v3.7.0-dev | 浅克隆 + 标签 |
| sympy | 47M | 89ca05a (2026-11-11) | 浅克隆 |
| symbolica | 86M | 238dc61 v3.0.2 | 浅克隆 |
| alkahest | 43M | 343b986 v3.14.0 | 浅克隆 |
| symengine | 7.9M | b0921c4 v0.15.0 | 浅克隆 |
| ginacsym | 7.2M | 44a79cb v1.0.7 | 浅克隆 |
| cumodp-2.0/ | 19M | CUMODP 2.0 (2017) | 解压源码 |
| cumodp-latest.tar.gz | 5.1M | 原始压缩包 | 存档 |

**1. 底层内存模型：扁平化 Arena 与 E-Graph**
传统的树状 AST 指针跳转会导致严重的 CPU Cache Miss，且完全无法直接搬运到 GPU 显存。

* **扁平化数组（Flat Arena / SoA）：** 彻底抛弃对象指针，将所有符号节点存储在连续数组中（例如每个节点用定长 `u64` 或双 `u32` 表示：高字节存算子 Opcode，低字节存子节点在 Arena 中的索引 Index）。这不仅能让 CPU 预取器满载，还能实现零序列化开销的 Host-to-Device（CPU 到 GPU）内存拷贝。
* **全局哈希驻留（Hash Consing）：** 保证相同的子表达式在 Arena 中只有一个唯一索引（DAG 而非 Tree）。判等操作直接退化为 $O(1)$ 的整数对比，极大加速代数化简和公共子表达式消除（CSE）。
* **等式饱和（Equality Saturation / E-Graph）：** 借鉴 `egg` 库的思路，用 E-Graph 替代传统的贪心递归重写。E-Graph 的匹配与合并阶段高度结构化，更容易做批处理（Batching）和并行化。

**2. CPU 与 GPU 的异构算力切分**
GPU 极不擅长深度优先的树遍历和动态内存分配，因此不能把整个 CAS 塞进 GPU，必须按算法特型做异构卸载（Offloading）：

* **CPU 负责（控制密集与分支密集）：** 表达式解析、模式匹配（Pattern Matching）、启发式化简策略树搜索、符号微积分规则调度，以及小规模表达式的直接求解。利用多线程（如 Rust 的 `Rayon`）在粗粒度任务（如子表达式分支、分块矩阵元素）上做任务并行，配合 SIMD（AVX-512 / NEON）加速节点哈希和短向量多项式运算。
* **GPU 负责（代数密集与大规模展开）：** 当符号计算退化为大规模代数问题时，将数据块推入 GPU：
* **多元多项式算术：** 将稀疏多项式编码为紧凑的指数向量与系数数组（Monomial Bit-packing），在 GPU 上利用并行基数排序（Radix Sort）与归并实现超大规模的多项式乘法与合并同类项。
* **有限域与模算法（Modular Algorithms）：** 符号 GCD（最大公因数）、大矩阵符号行列式与求逆（如 Cramer 法则或 Bareiss 算法）、Gröbner 基规约。通过同态映射将有理数/大整数投影到多个素数有限域 $\mathbb{Z}_p$ 上，GPU 成千上万个线程同时在不同素数域下独立做密集线性代数或数论变换（NTT），最后在 CPU 或 GPU 上通过中国剩余定理（CRT）和有理数重构还原符号解。
* **编译型混合求解（JIT / Kernel 融合）：** 当符号求导或化简的最终目的是高频数值评估（如构建雅可比矩阵、海森矩阵或传输函数频响扫描）时，直接从扁平 DAG 生成经过 CSE 优化的 GPU Compute Shader 或 CPU 机器码，实现符号到数值的零开销闭环。

**3. 跨平台算力底座选择**
为了兼顾原生端（Windows/Linux/macOS）与 Web 端（Wasm/WebGPU）的跨平台能力：

* **核心语言与并发：** 采用 **Rust** 编写核心内存管理与调度器。CPU 端使用 `Rayon` 做 Work-Stealing 线程池，并用 `wide` 或 `portable_simd` 处理跨架构 SIMD。
* **统一 GPU 抽象层：** 优先采用 **`wgpu`（或 `CubeCL`）** 编写 Compute Shader。它在底层自动映射到 Vulkan、Metal、DX12 以及浏览器的 WebGPU，一套着色器代码即可打通桌面显卡、Apple Silicon 统一内存架构和浏览器环境，彻底避开 CUDA 的硬件绑定。

# 核心架构设计

基于 8 份源码级调研报告的硬核数据，Zym 的整体架构设计将围绕一个核心原则展开：**用连续的 POD 字节流与侧表索引彻底消灭指针追逐，将 CPU 的“分支/启发式控制流”与 GPU 的“无分支有限域/排序归约数据流”在物理内存布局上解耦**。

以下是 Zym 面向极致性能的五层核心架构设计。

---

## 一、 顶层工作区与 Crate 拓扑

为了保证编译期零冗余、天然支持 Native 与 `wasm32 + WebGPU`，Zym 采用无循环依赖的 5 层 Crate 架构（严禁在核心层引入 GMP/FLINT C 绑定）：

```text
                       ┌─────────────────────────────┐
                       │          zym-solver         │
                       │ 稀疏MNA / 多模GCD / 积分路由 │
                       └──────┬───────────────┬──────┘
                              │               │
               ┌──────────────▼───┐       ┌───▼──────────────┐
               │     zym-poly     │       │     zym-jit      │
               │ 位打包mpoly / 堆 │       │ 规则DAG / 扁平SSA│
               └──────┬───────┬───┘       └───┬───────┬──────┘
                      │       └───────┬───────┘       │
                      │         ┌─────▼─────┐         │
                      │         │  zym-gpu  │         │
                      │         │ wgpu 内核 │         │
                      │         └─────┬─────┘         │
                      └───────────────┼───────────────┘
                                ┌─────▼─────┐
                                │ zym-core  │
                                │ Arena/POD │
                                └───────────┘

```

---

## 二、 核心一：8 字节扁平 Arena 与热冷分离内存模型 (`zym-core`)

Alkahest 的 `ExprData` 节点为 72 B（IR 索引项 `Slot{id, hash}` 仅 8 B；旧稿所称 `Entry` 80 B 不准确），因内联了 `String`/`Vec`/大数和冷标志位，导致缓存行利用率极低且无法直传显存；Symbolica 的 `Atom` 虽紧凑，但**每个表达式**是一次 `Vec<u8>` 堆分配（整棵子树平铺、无 DAG 共享），且无子节点偏移表，访问第 $k$ 个孩子必须 $O(k)$ 顺序扫描。Zym 采用 **8 B 定长 POD 节点 + 独立子节点索引流 + 平行 SoA 冷元数据** 的三级结构。

### 2.1 字节级内存布局

```text
Node8 (8 Bytes, #[repr(C)], bytemuck::Pod) —— 1 条 64B Cache Line 精确装载 8 个节点
bit 63..56    55..48       47..32         31..0
+------------+------------+--------------+----------------------------------+
| op: u8     | flags: u8  | arity: u16   | payload: u32                     |
+------------+------------+--------------+----------------------------------+
  op      : 0=Zero, 1=Int, 2=Rat, 3=Sym, 4=Add, 5=Mul, 6=Pow, 7=Fun ...
  flags   : bit0=HAS_COEFF, bit1=COMMUTATIVE, bit2=EXACT, bit3=SMALL_INT_EXP ...
  arity   : 0 = 叶子节点
            1..65534 = 子节点数量（children[payload .. payload + arity]）
            0xFFFF = 超宽节点（真实长度存于 children[payload]，子项从 payload+1 开始）
  payload : 叶子节点 -> SymId / Coeff8 侧表索引 / 内联小整数
            复合节点 -> children: Vec<ExprId> 数组的起始偏移量 (first_child)

```

```rust
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ExprId(pub u32); // Region 内局部索引，4 Bytes

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Node8 {
    pub payload: u32,
    pub arity: u16,
    pub flags: u8,
    pub op: u8,
}

/// 平行 SoA 冷数据表（仅驻留 CPU，绝不上传 GPU，避免污染 Node8 缓存行）
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NodeMeta {
    pub hash64: u64,      // 64-bit 内容哈希（用于 O(1) 规范序比较与跨进程复现）
    pub feat_mask: u32,   // 自底向上 OR 的特征位：HAS_SIN | HAS_COS | HAS_TAN | HAS_EXP | IS_POLY ...
    pub n_trig: u16,      // 子树三角函数原子计数（服务于 Fu 算法代价函数 L(x)）
    pub n_ops: u16,       // 子树 count_ops 代价累加值（饱和加法）
}

```

### 2.2 零分配热路径规范化（Thread-Local Scratchpad）

SymEngine 在每次构造 `Add`/`Mul` 时都会触发 3~4 次 `malloc`（分配紅黑树/哈希表节点）。Zym 将 Eager 规范化彻底改为**工作区原地归并，最后一步写入 Arena**：

1. **确定性全序关系（修复 Alkahest 与 SymEngine 的可复现性缺陷）**：
Alkahest 按分配顺序 `ExprId` 排序，导致同一数学式在不同线程/构建顺序下规范形不同；SymEngine 先按不可变的 `TypeID` 枚举值排序（哈希仅在 `RCPBasicKeyLess` 中作 tiebreak，且 `SYMENGINE_INCLUDE_ALL` 恒定义，`TypeID` 数值**不随编译宏平移**）。Zym 严格按三元组 **`(op, meta.hash64, structural_cmp)`** 排序：

* 先比 `op`（常数项永远排在 `Add`/`Mul` 最前，充当 `HAS_COEFF` 快速槽）；

* 再比 64-bit 内容哈希 `hash64`（99.99% 的情况在此 $O(1)$ 决出胜负）；

* 仅当 64-bit 哈希碰撞且 `ExprId` 不同时，才回退到字典序递归结构比较。

1. **线程本地暂存池（Scratchpad）**：
每个工作线程持有一个常驻的 `SmallVec<[ExprId; 64]>` 暂存区：

* **Flatten**：遍历输入参数，若子节点同为 `Add`（且总长未超 `MAX_FLAT_ARITY = 131_072`），直接将其 `children[payload..]` 切片批量拷贝进暂存区；

* **Sort**：`arity < 16` 走寄存器级插入排序，`arity >= 16` 走 `sort_unstable_by`；

* **Merge**：单趟线性扫描合并相邻同基底项（`Add` 合并系数、`Mul` 合并指数），零项直接剔除；

* **Intern**：仅当暂存区归并完毕后，计算一次 `hash64`，查分片哈希表；未命中时才向 `children` 和 `nodes` 尾部做一次连续 `extend_from_slice` 追加。**命中路径与中间归并过程实现严格的 0 次堆分配。**

### 2.3 分块无锁读 Arena 与 Region 级内存回收

借鉴 Alkahest 的 `boxcar` 分块数组 + 分片索引设计，但补齐其缺失的生命周期回收能力：

* **无锁读 + 分片写**：`nodes` 与 `meta` 采用固定 64K 节点（512 KiB/块）的分块指针数组，读取任意 `ExprId` 只需 `chunk[id >> 16][id & 0xFFFF]` 两次数组寻址，**完全无锁**。驻留索引采用 `clamp(cores * 4, 4, 64)` 个 `#[repr(align(128))]` 的分片 `RwLock<HashTable<Slot8>>`（`Slot8 = { id: u32, hash32: u32 }`），利用 `hash64` 高位选分片、低 32 位存槽位，扩容时无需重算节点哈希。

* **两级 Region 隔离（消灭无界内存泄漏）**：
Alkahest 无法回收中间死节点，长会话必 OOM。Zym 将 `Arena` 划分为 **`BaseRegion`（持久层）** 与 **`ScratchRegion`（计算帧层）**。通过最高位标记（`ExprId` bit 31 = 1 代表 Scratch），在展开、GCD 或消元的局部阶段开启 `ScratchRegion`；阶段结束时仅将最终返回值深拷贝（Promote）回 `BaseRegion`，随后 $O(1)$ 清空整个 `ScratchRegion` 指针。

---

## 三、 核心二：62-bit 内联系数域与模算术底座 (`Coeff8` & `Nmod`)

### 3.1 8 字节 Tagged 系数与侧表大数池

直接照搬 FLINT `fmpz` 的 62-bit 内联数学设计，但结合 `gmpy2` 的结论（GMP 的 `_mp_d` 指针可被 realloc 破坏、绝不可跨设备借用），将裸指针替换为可重定位的侧表索引 `BigId(u32)`：

```text
Coeff8 (8 Bytes)
bit 63 62 | 61 ........................................................ 0
+---------+-------------------------------------------------------------+
| 0   0   | 非负机器字整数 (0 <= v <= 2^62 - 1)                           |
+---------+-------------------------------------------------------------+
| 1   1   | 负机器字整数 (-(2^62 - 1) <= v <= -1, 二补数直接算术右移恢复)  |
+---------+-------------------------------------------------------------+
| 0   1   | 小有理数内联: [ num: i30 (bits 61..32) | den: u32 (31..0) ]  |
+---------+-------------------------------------------------------------+
| 1   0   | 大数侧表引用: [ kind: u2 (BigInt/BigRat/Float) | id: u32 ]   |
+---------+-------------------------------------------------------------+

```

* **利用未用的 `10`/`01` 编码空间内联小有理数**：FLINT `fmpz` 只用了 `00/11/01` 三个状态，闲置了 `10`。Zym 将 `01` 分配给**内联小有理数（30-bit 有符号分子 + 32-bit 无符号分母）**，将 `10` 分配给侧表大数索引 `BigId`。这使符号计算中最常见的 $\frac{1}{2}, -\frac{3}{4}$ 等分数也彻底摆脱侧表跳转与堆分配！

* **算术快速通道**：
* 两个 `SmallInt` 相加直接转 `i64` 运算（范围 $[-2^{63}+2, 2^{63}-2]$ 绝不溢出 `i64`），结果落回 $\pm(2^{62}-1)$ 则直接打包，超界才晋升到 `BigArena`。

* 乘法与点积内部强制使用 **`i128`（或 3-word `u64` 累加器）**，完全对齐 FLINT Johnson 堆归并中的 `smul_ppmm + add_sssaaaaaa` 策略，只在最终结果写回时做一次大数分配判定。

* **TLS Limb 缓冲池**：针对超过 62-bit 的大整数，在 CPU 端维护按 2 的幂分档、上限 64 limbs（512 B）的线程本地 LIFO 池（吸收 FLINT `fmpz_single.c` 与 `gmpy2` 100 槽缓存的设计）。

### 3.2 CPU 与 GPU 异构模算术 (`Nmod` vs `Fp30`)

CPU 与 GPU 的硬件指令集差异决定了必须采用**两套不同的模乘算法**：

* **CPU 端（64-bit 素数，最高 59~63 bits）**：
CPU 端采用扩展的 56 B `Nmod`：除 FLINT 的 `{n, ninv, norm}` 外，预存 `d = n << norm`（免去热路径每次移位）以及 RED3 所需的 `b1 = 2^64 mod n`、`b2 = 2^128 mod n` 与 `floor(2^64/n)`：

* 普通模乘走 Möller–Granlund 预归一化（2 次 `u128` 乘取高半 + 1 次低位乘 + 2 次无分支条件减）；

* 固定乘数（如向量标量乘、多项式求值）一律走 **Shoup 预计算** `a_precomp = ((a as u128) << 64) / n`（Zen4/ARM64 下阈值设为 0）；

* 矩阵点积与多项式累加走 **3-Word 延迟归约（`NMOD_RED3`）**，累加数十次后再做一次取模。

* **GPU 端（WGSL `u32` 素域，29~30 bits）**：
WGSL 标准基线无 `u64` 且无 `f64`，因此 CUMODP 依赖 `double` 倒数的 `mul_mod` 完全不可移植。Zym 在 GPU 端固定采用 **29/30-bit Fourier 素数**（首选 CUMODP 默认素数 $p_0 = 469762049 = 7 \cdot 2^{26} + 1$，及 $998244353 = 119 \cdot 2^{23} + 1$ 等）：

* 加减法采用无分支掩码：`let r = a - b; return r + (u32(i32(r) >> 31) & p);`；

* 模乘采用 **16-bit Limb 分解的两乘法 Fourier Montgomery 归约**（利用 $p = c \cdot 2^k + 1$ 中 $-1 \equiv p - 1$ 的性质，用 4 次 `u32` 16-bit 乘法拼出 64-bit 高低半字 `mul_hi_lo_16`，全程零分支、零 64 位指令依赖；若运行时检测到适配器支持 `shader_int64` 则动态切换至原生 `u64` 管线）。

---

## 四、 核心三：多元稀疏多项式双轨引擎 (`zym-poly`)

重度代数运算在进入核心前，立即从通用 DAG 剥离为扁平的 `MPoly` 结构：两条独立连续数组 `coeffs: Vec<Coeff8>`（或 `Vec<u64>`）与 `exps: Vec<u64>`。

### 4.1 统一位宽指数位打包 + Guard Bit

直接照搬 FLINT `mpoly` 的指数编码数学（放弃每变量不同位宽的复杂设计）：

```text
单字模式 (bits = 16, 3 变量 + 1 总次数域, DEGREVLEX, N = 1 Word = 64 bits)
bit 63   62..48 | 47   46..32 | 31   30..16 | 15    14..0
+----+----------+----+--------+----+--------+----+--------+
| G  |  deg     | G  |  e_0   | G  |  e_1   | G  |  e_2   |
+----+----------+----+--------+----+--------+----+--------+
  G = Overflow Guard Bit (初始恒为 0，单次加减溢出即置 1)

```

* **单条指令代数**：当 `N = 1`（`bits` $\in \{8, 16, 21, 32, 64\}$）时：

* **单项式相乘**：`exp_a + exp_b`（1 条 `u64` 加法指令）；

* **溢出检测**：`((exp_a + exp_b) & overflow_mask) != 0`；

* **整除判定**：`((exp_a - exp_b) & overflow_mask) == 0`（任何一维出现负借位都会污染该域最高位的 Guard Bit）；

* **词典序/度逆词典序比较**：`(exp_a ^ cmpmask) < (exp_b ^ cmpmask)`（DEGREVLEX 下 `cmpmask` 将除最高 `deg` 域外的所有位取反，单次无符号比较即完成度逆序判定）。

### 4.2 硬件自适应四级乘法路由器

在乘法入口，先用单趟 SIMD 扫描算出两操作数各维度的最大指数 `max_fields`，据此计算所需位宽 `b` 与稠密体积 $D = \prod (\deg_i(A) + \deg_i(B) + 1)$，按以下决策树分发：

```text
mul(A, B) ──► 扫描 max_fields，确定位宽 b 与稠密体积 D
  │
  ├─ 1. 极小规模 (min(ℓ_A, ℓ_B) < 20 或 max < 50)
  │      ──► [CPU 单线程] Johnson Min-Heap 链式堆归并
  │
  ├─ 2. 局部稠密 (b <= 37 且 D <= 50,000,000 且 D / (ℓ_A·ℓ_B) < 10)
  │      ──► [CPU 多线程] Tight Mixed-Radix Array Scatter-Add (O(ℓ_A·ℓ_B + D))
  │          或 Kronecker 代换压成一元多项式 -> KS / Toom / FFT
  │
  ├─ 3. 大规模稀疏且在 Z_p 上 (ℓ_A·ℓ_B >= 65536 且 N <= 2 且 GPU 可用)
  │      ──► [GPU 数据并行] Pair Expansion -> Radix Sort -> Segmented Reduce
  │
  └─ 4. 通用稀疏大规模 (CPU 兜底或大整数系数)
         ──► [CPU Rayon] 4t 阶梯分块多线程 Johnson Heap (按输出秩 ((i+1)/4t)^2 切分)

```

* **GPU 稀疏乘法内核（Tier 3）**：
绝不在 GPU 上写堆（堆的 `pop/push` 是串行分支控制流）。假设 $\vert{}A\vert{} = M, \vert{}B\vert{} = N$：

1. **Pass 1 (`pair_expand_kernel`)**：启动 $M \times N$ 个线程，线程 `(i, j)` 直接计算 `key[i*N + j] = exp_a[i] + exp_b[j]` 与 `val[i*N + j] = mul_mod(coeff_a[i], coeff_b[j], p)`；

2. **Pass 2 (`device_radix_sort`)**：在显存内对 `(key, val)` 按 64-bit `key` 执行并行基数排序；

3. **Pass 3 (`segmented_reduce_kernel`)**：按相邻相等 `key` 做分段归约（Segmented Reduction）求和 $\bmod p$，再经一次 Prefix-Sum 过滤掉系数为 $0$ 的项，直接得到规范有序的稀疏多项式！

---

## 五、 核心四：异构模算法与电路 MNA 稀疏求解器 (`zym-linalg` & `zym-gpu`)

这是 Zym 压榨 GPU 算力并形成对 FLINT / SymEngine 绝对代差的核心模块。

### 5.1 消除同步瓶颈：单 Command Encoder 批量管线

CUMODP 之所以加速比受限，是因为源码中充斥着 114 处 `cudaThreadSynchronize`、299 处 `cudaMemcpy`（`src/` 口径；全树 902 处）和每次调用重传 `__constant__`；其 `src/` 另有 342 个 `cudaMalloc` 调用点（单次调用约 3 次，而非旧稿所称“每次 275 次”）。Alkahest 的 GPU Gröbner 更是每消一个主元列就把整张矩阵 D2H/H2D 往返三次。

Zym 的 `zym-gpu` 执行引擎强制实行“显存常驻 + 单 Command Encoder 批处理 + 标量探针回读”：

* **预分配显存池（Device Arena）**：启动时按适配器 `maxStorageBufferBindingSize` 预建雙缓冲池，彻底消灭运行期 `create_buffer` 开销。

* **Workgroup 协作型 Radix-$2^r$ Stockham NTT**：
CUMODP 的 `list_stockham` 每级蝶形拆成 3 个全局内存 Kernel，算术强度不足 0.1 FLOP/B，完全卡死在显存带宽。Zym 将前向/逆向 NTT 实现为 **Workgroup 共享内存融合核**：每个 Workgroup（256 线程）一次加载 1024 或 2048 个 `u32` 点到 `var<workgroup> smem: array<u32, 2048>`（仅占 8 KiB，低于 WebGPU 16 KiB 下限），在片上连续完成 10~11 级蝶形（仅用 `workgroupBarrier()` 同步），将全局显存往返次数直接砍掉 80%！所有转置核统一采用 `tile[16][17]`（+1 Padding 消除 Shared Memory Bank Conflict）。

### 5.2 稠密精确线性代数决策树（对齐 FLINT 阈值）

对于稠密整数/有理数矩阵，CPU 调度器直接复用 FLINT 经过实战检验的硬阈值：

* **行列式 `det(A)`**：$n < 5$ 走余子式展开；$5 \le n < 25$ 走分数自由 Bareiss；$n \ge 25$ 走多模素数 LU + CRT（含 100-bit 稳定提前终止）。`n >= 60` 的 Dixon 行列式因子加速目前**未实现**，标记为 `Planned (Phase 3.5 / Phase 5)`。

* **线性求解 `solve(A, B)`**：$n \le 3$ 走 Cramer；$4 \le n \le 15$ 走分数自由 LU（`fflu`）；$n > 15$ 且 $2 \cdot \text{cols} \ge n$ 走 **GPU 批量多模求解**；否则走 **Dixon $p$-adic 提升**（初始素数取 $p \approx 2^{30}$，用 4-bit 随机权重探针 $s = u^T x \bmod p^i$ 每 $i/16$ 步尝试连分数有理重构，提前终止提升）。

### 5.3 差异化杀手锏：面向电路 MNA 的“图论重排 + GPU 多模插值”稀疏求解器

FLINT 完全没有稀疏矩阵和 AMD/Markowitz 重排序；SymEngine 的 `CSRMatrix` 连 `mul_matrix` 都抛 `NotImplementedError`（仅 `transpose`/`conjugate`/`elementwise_mul_matrix` 可用，`csr_matmat_pass1/pass2` 是无调用者的死代码），因此其稀疏 LU 也未实现。而在模拟 IC 的修正节点分析（MNA）或开关电容（Switched-Capacitor）$z$ 域求解中，矩阵规模往往在数十至数千阶、极度稀疏，且元素是关于复频率 $s$（或 $z$）与器件符号参数的多项式。直接做符号高斯消元会因灾难性的非零元填充（Fill-in）与分母膨胀瞬间爆内存。

Zym 设计专用的 **Sparse Symbolic-Modular Solver** 异构流水线：

```text
输入: 稀疏符号矩阵 A(s, p_1..p_k) ∈ Z[s, p][n × n], 激励向量 b(s, p)
  │
  ├─► Step 1 [CPU-控制] 稀疏图论预处理（一次性，仅依赖拓扑结构）
  │     • 提取非零结构图，执行精确最小度 (Textbook Exact Minimum Degree, $O(n^3)$) / Markowitz 枢轴重排序: P·A·Q
  │     • 构建消元树（Elimination Tree），符号分解预算出 L/U 的精确非零元位置（CSR/CSC 静态槽位）
  │     • 生成无分支的扁平“稀疏消元指令流”：记录每步乘加的 (src_slot, piv_slot, dst_slot)
  │
  ├─► Step 2 [CPU-控制] 同态网格规划
  │     • 估计行列式与余子式关于频率变量 s 的次数上界 D_s，取 FFT 长度 B = 2^ceil(log2(D_s + 1))
  │     • 根据系数高度界挑选 M 个 30-bit 素数 p_0 .. p_{M-1}
  │
  ├─► Step 3 [GPU-数据并行] 批量求值 + 批量稀疏 LU + 批量插值（单次 Command Encoder 提交！）
  │     • [H2D 传输] 上传稀疏槽位指令表 + 多项式系数
  │     • Kernel 1 (Batch Eval): 对 M 个素数 × B 个单位根 ω^j，用批量 Stockham NTT 求出数值矩阵实例 A_{m, j}
  │     • Kernel 2 (Batch Sparse LU): M × B 个独立线程（或协作 lane），沿着 Step 1 固定的静态非零槽位，
  │       在 Z_{p_m} 上执行无分支稀疏 LU 分解与前代/回代，解出 x_{m, j} 和 det_{m, j}
  │       （注：若某采样点主元恰好 mod p 为 0，置奇异标志位，由外层平移基点重试）
  │     • Kernel 3 (Batch Inv-NTT): 对每个输出分量跨 B 个点做逆向 Stockham NTT，直接还原出模 p_m 下的多项式系数！
  │     • [D2H 传输] 仅回传最终传递函数分子/分母在 M 个素数下的多项式系数数组
  │
  └─► Step 4 [CPU-SIMD + 控制] CRT 合并与有理重构
        • 用 comb 树将 M 个素数的系数合并回大整数 Z，执行有理数重构与试除证书验证，输出最简传递函数 H(s)

```

> **实现状态**：Step 1–2 与 Step 4 的 CPU 路径已落地；Step 3 的 **GPU 批量 MNA 回放**（单 Command Encoder 内的批量求值 / 批量稀疏 LU / 逆 NTT）标记为 `Planned (Phase 3.5 / Phase 5)`，当前由 CPU 稀疏模块化求解路径承担。

**为什么这套架构能实现数量级碾压？**

1. **消灭 Fill-in 与表达式膨胀**：CPU 上的精确最小度 / Markowitz 将消元填充压到最低，而所有消元算术都在 GPU 的 32-bit 整数寄存器 $\mathbb{Z}_p$ 上进行，中间过程单个矩阵元永远只占 **4 Bytes**！

2. **静态消元指令流消灭 GPU 分支**：传统稀疏 LU 在 GPU 上慢是因为动态寻址和选主元分支。而在符号矩阵中，非零元结构对几乎所有采样点 $(\omega^j, p_m)$ 是**完全恒定**的（扎里斯基开集）！因此 Step 1 在 CPU 上把稀疏寻址预编译成固定偏移表后，GPU 上的 $M \times B$ 个实例执行的是**100% 相同的直线型指令序列**，天然契合 SIMT 锁步执行！

---

## 五、 核心五：混合规则引擎与扁平 SSA JIT 管线 (`zym-jit`)

### 6.1 特征位门控 + 策略 DAG + 迭代式 AC 状态机

吸收 SymPy（Fu 规则图）、Symbolica（迭代 AC 状态机）与 Alkahest（Discrimination Net）的精华：

* **$O(1)$ 门控剪枝**：SymPy 的 `fu()` 频繁调用整树扫描 `rv.has(tan, cot)`。在 Zym 中，直接读取根节点 `NodeMeta.feat_mask` 的对应 bit，1 个时钟周期即可跳过整个无关规则集。

* **策略 DAG 与二元代价函数**：将化简策略编码为编译期常量 `enum Strategy { Chain(&[Strategy]), Choose(&[Strategy]), Leaf(RuleId) }`。代价比较器直接读取 `NodeMeta` 中的 `(n_trig, n_ops)` 二元组做字典序比较（严格保留 SymPy Fu “少一个三角函数优于少十个乘法”及整数 0 代价的数学直觉，并固定稳定平局决胜顺序以保证并发可复现）。

* **模式匹配全留 CPU**：
* 顶层按 `NodeKinds`（`u16` 掩码）+ `DiscriminationNet`（按头部算子与函数 ID 分桶）做 $O(1)$ 过滤；

* 交换律/结合律（AC）匹配照搬 Symbolica 的 `SubSliceIterator`：使用显式回溯栈 + `Checkpoint(usize)` 栈截断 + `u64` 兼容位图（`compatibility_flag`）剪枝，绝不使用系统调用栈递归，并设置 `MAX_AC_DEPTH = 6` 防止阶乘级爆炸。

### 6.2 零开销 CSE 与四级代码生成（Interpreter / SIMD / Cranelift / WGSL）

SymEngine 的 `eval_double` 在 `Pow` 分支直接对 `double` 求 `std::pow`，**不会**新建 `Pow` 节点；真正的反复堆分配发生在 `Add::get_args()`（每个系数 ≠ 1 的项都新建一个 `Add` 节点）。Alkahest 的 `NumericProgram` 则不为死变量复用槽位。Zym 的数值编译管线设计如下：

```text
ExprId (已驻留 DAG)
  │
  ├─► 1. 显式栈拓扑排序 (天然完成全局 CSE！每个唯一 ExprId 恰好发射一次，O(V) 时间)
  ├─► 2. 算术恒等折叠 + 局部公共对消除 (Symbolica CPE: 提升重复出现的 a+b / a*b 子对)
  ├─► 3. 线性扫描生命周期分析 (Liveness Analysis: 复用死变量槽位，最小化寄存器/Scratch 占用)
  ▼
FlatProgram { instrs: Vec<Instr8>, consts: Vec<f64>, num_slots: u16 }

```

```rust
/// 8 字节定长三地址指令，彻底消除 Vec<usize> 堆分配
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instr8 {
    pub op: u16,     // Add, Mul, Sub, Div, Powi, Sin, Cos, Fma ...
    pub dst: u16,    // 目标寄存器槽位 (0 .. num_slots)
    pub src0: u16,   // 源槽位 0
    pub src1: u16,   // 源槽位 1 / 小整数指数 / 常量池偏移
}

```

从 `FlatProgram` 出发，按评估点数 `n_evals` 与节点数 `n_nodes` 自动分发到 4 个后端（吸收 Alkahest 的 Tier 阈值）：

1. **Tier 0（`n_nodes <= 64 && n_evals <= 16`）**：CPU 标量/4 路 SIMD 字节码解释器（每次处理 `f64x4` 四个采样点，零编译延迟）；

2. **Tier 1（中等规模高频调用）**：**Cranelift JIT**（纯 Rust、毫秒级编译，直接生成原生 AVX2 / NEON 函数指针）；

3. **Tier 2（大规模批量采样 / 频响扫描 / 雅可比评估，`n_evals >= 4096`）**：**WGSL Compute Shader 生成器**：

* 将 `FlatProgram` 直接翻译成无分支的 WGSL 直线型 SSA（`let r4 = fma(r1, r2, r3);`）；

* 输入采用 **SoA 列主序布局** `in[var_idx * n_pts + tid]`（保证同一 Workgroup 的 256 个线程合并访存）；

* 按硬件能力自动分三档生成着色器：**`u32` 有限域精确核**（用于模算法求值） $\rightarrow$ **`f32` 高吞吐核** $\rightarrow$ **可选 `f64` 核**（当 `wgpu::Features::SHADER_F64` 可用时开启）。

---

## 六、 核心性能指标对标与第一阶段落地切口

| 核心维度 | 现有库痛点 | Zym 架构设计指标 |
| --- | --- | --- |
| **AST 节点体积** | Alkahest 72 B（IR 索引 `Slot` 8 B，无 `Entry` 类型）；SymEngine Release 24 B + 80~88 B 容器头（Debug/Teuchos 为 32 + 88~96 B）

 | **8 B POD (`Node8`)** + 4 B 子索引；64 B 缓存行装 8 个节点，带宽效率提升 **9×**

 |
| **单次 `a + b` 分配** | SymEngine ~4 次 `malloc`；Symbolica 1 次 `Vec<u8>` 深拷贝

 | **0 次堆分配**（命中时）或 **1 次 Arena 尾部追加**（通过 TLS Scratchpad 归并）

 |
| **规范序可复现性** | Alkahest 依赖 `ExprId` 历史；SymEngine 依赖 `TypeID`（数值不随编译宏平移）

 | **`(op, hash64, structural)` 内容寻址**，跨线程/跨进程/跨设备 100% 确定性复现

 |
| **系数小值快路径** | SymEngine Release 每整数 40 B + GMP 分配（Debug 48 B）

 | **8 B `Coeff8**`：62-bit 整数与 30/32-bit 小有理数全内联，零指针跳转

 |
| **GPU 同步与传输** | CUMODP 114 次全同步；Alkahest Gröbner 每列 3 次全矩阵拷贝

 | **显存池常驻 + 单 Command Encoder 批提交**，仅在轮末回读标量探针

 |
| **电路稀疏矩阵求解** | FLINT 无稀疏矩阵/无 AMD；SymEngine 稀疏 LU 未实现

 | **CPU AMD/Markowitz 静态消元槽位编译 + GPU 批量 $\mathbb{Z}_p$ 稀疏 LU 与 NTT 插值**

 |

### 建议立即动手的第一刀（P0 最小闭环）

不要一上来写高层化简规则，先用 1~2 周把 **`zym-core`** 的地基打穿并跑通第一个 Micro-benchmark：

1. 实现 `Node8`、`Coeff8`（含 62-bit 整数与内联小有理数）、`NodeMeta` 与分块 `Arena`；

2. 实现基于 TLS Scratchpad 的 `add` / `mul` 零分配归并与分片 Hash Consing；

3. 编写基准测试：构造 $(x_1 + x_2 + \dots + x_{16})^{20}$ 的符号展开与同类项合并，直接对比 `Node8` Arena 的吞吐量、缓存未命中率（Cache Miss）以及内存峰值。

要现在直接给出 `zym-core` 中 `Node8`、`Coeff8`、TLS Scratchpad 归并和分片 `Arena::intern` 的首批核心 Rust 源码实现吗？

# 文件规划

`Zym` 采用 Rust Cargo Workspace 多 Crate 分层规划，将底层 8 字节 POD 内存布局、CPU 控制流、GPU (`wgpu`) 着色器管线以及高层代数求解器彻底解耦，确保核心库零 C/C++ 强绑定并原生支持 Native 与 `wasm32 + WebGPU` 跨平台编译。

**完整目录树规划**

```text
zym/
├── Cargo.toml                      # Workspace 根配置、统一依赖版本与 Feature 门控
├── README.md
├── docs/
│   ├── design.md                   # Zym 顶层架构设计文档
│   └── research/                   # 参考库源码级调研报告 (00-synthesis 至 08-alkahest)
│
├── crates/
│   ├── zym-core/                   # [P0/P1] 8B Arena、分片 Hash Consing、Coeff8 与 Nmod
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── node.rs             # Node8 (8B POD)、ExprId(u32) 与 NodeMeta (冷数据 SoA)
│   │   │   ├── arena.rs            # 64K 分块无锁读数组、Base/Scratch Region 回收
│   │   │   ├── intern.rs           # 4..64 分片 RwLock<HashTable<Slot8>> (128B 对齐)
│   │   │   ├── canonical.rs        # TLS Scratchpad 零分配 flatten/sort/merge 与内容哈希序
│   │   │   ├── symbol.rs           # Append-only 符号驻留表与属性位编码
│   │   │   ├── visitor.rs          # 显式栈 Vec<Frame> 后序/前序遍历器与深度上限保护
│   │   │   ├── coeff/
│   │   │   │   ├── mod.rs          # Coeff8 (62-bit 内联整数 + 小有理数 + BigId 侧表偏移)
│   │   │   │   ├── bigint.rs       # BigInt/Rational Limb Arena 与 64-limb TLS 对象池
│   │   │   │   ├── nmod.rs         # Nmod (56B Möller-Granlund 预归一化、Shoup、无除法 RED3)
│   │   │   │   └── fp30.rs         # Fp30 (30-bit 素域、FourierPrime 24B Uniform 结构)
│   │   │   └── persist.rs          # 相对偏移量零拷贝二进制序列化与 mmap 视图
│   │
│   ├── zym-poly/                   # [P1] 位打包多元稀疏多项式与 CPU 乘法/NTT 内核
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── ctx.rs              # MPolyCtx: 统一位宽 b (8..64)、overflow guard 与 cmpmask
│   │   │   ├── monomial.rs         # 单字 u64 与多字加减、整除、无分支 max/min、词典序比较
│   │   │   ├── mpoly.rs            # SoA 多项式 (coeffs[] + exps[]) 与 DAG 互转提取
│   │   │   ├── mul/
│   │   │   │   ├── mod.rs          # 乘法路由器 (_try_dense / _try_array / heap / GPU 阈值)
│   │   │   │   ├── johnson.rs      # CPU 单线程 Johnson 堆归并與 4t 阶梯秩分块多线程归并
│   │   │   │   ├── array.rs        # 混合基数紧致打包与稠密分片 Scatter-Add
│   │   │   │   └── kronecker.rs    # Kronecker 代换展平与一元 KS/Toom 乘法
│   │   │   └── fft/
│   │   │       ├── primes.rs       # 8 个 50-bit 浮点 NTT 素数与 512 个 30-bit 素数表
│   │   │       └── sd_ntt.rs       # CPU AVX2/NEON double-double Barrett 截断 NTT
│   │
│   ├── zym-gpu/                    # [P2] wgpu 设备池、单 Encoder 批调度与 WGSL 内核
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── context.rs          # wgpu Adapter/Queue 管理、特性档探测 (u32/f32/shader-f64)
│   │   │   ├── buffer_pool.rs      # 常驻显存双缓冲 Arena (消灭运行期 malloc 与逐列往返)
│   │   │   ├── batch_ntt.rs        # 批量 I_m ⊗ DFT_n Stockham 调度与根幂表生成
│   │   │   ├── poly_mul.rs         # Pair 展开 -> 基数排序 -> Segmented Reduce 管线
│   │   │   └── mat_mod.rs          # (prime, row, col) 批量模矩阵乘与 LU 消元内层发射
│   │   └── shaders/
│   │       ├── fp30_arith.wgsl     # 无分支加减与 16-bit limb 两乘法 Fourier Montgomery
│   │       ├── stockham_ntt.wgsl   # Workgroup 共享内存融合蝶形与 [16][17] 无冲突转置
│   │       ├── radix_sort.wgsl     # 64-bit 单项式 key 并行基数排序与前缀和压缩
│   │       ├── seg_reduce.wgsl     # 同类项系数模 p 分段归约
│   │       ├── nmod_gemm.wgsl      # 批量 Z_p 矩阵乘法与延迟归约行消元
│   │       └── subres_eval.wgsl    # 批量网格采样求值与粗/细粒度一元子结果式链
│   │
│   ├── zym-factor/                 # [P3] 多变量模 GCD、Hensel 提升与因式分解
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── gcd_info.rs         # GcdInfo 单次分配 SoA 与 Brown/BMA/Zippel 浮点代价模型
│   │   │   ├── gcd_dispatch.rs     # 6 级快速路径过滤 (monomial/trivial/univar/missing_var)
│   │   │   ├── brown.rs            # Brown 稠密模 GCD + 高度界提前终止 (CPU 控流 + GPU 内层)
│   │   │   ├── zippel.rs           # Zippel 稀疏插值、Gmarks 分段 (l×(n+l) RREF 缩放系统未实现)
│   │   │   ├── hensel.rs           # 双因子提升 (r=2)；多因子 r>=3 标记为 Planned (Phase 3.5 / Phase 5)
│   │   │   └── factor.rs           # Content 剥离、Yun 无平方分解、Wang/Kaltofen LCC 与重组
│   │
│   ├── zym-linalg/                 # [P3/P5] 稠密精确线代与电路 MNA 稀疏符号求解器
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── crt.rs              # fmpz_comb 模归约/CRT 树、有理重构与试除证书
│   │   │   ├── dense/
│   │   │   │   ├── mod.rs          # FLINT 阈值路由器 (det: 5/25; 60+ Dixon 因子: Planned (Phase 3.5 / Phase 5); solve: 3/15/multi_mod/Dixon)
│   │   │   │   ├── bareiss.rs      # 分数自由 LU (fflu) 与 128-bit 小整数快路径
│   │   │   │   ├── multi_mod.rs    # 59-bit 素数批处理 LU/Solve 与 100-bit 稳定判据
│   │   │   │   └── dixon.rs        # Dixon p-adic 提升、二进制数字块累加与 4-bit 随机探针
│   │   │   └── sparse/
│   │   │       ├── csr.rs          # 稀疏符号矩阵 CSR/CSC 存储与 Gustavson 乘法
│   │   │       ├── ordering.rs     # 精确最小度 ($O(n^3)$) 与 Markowitz 枢轴重排序
│   │   │       ├── etree.rs        # 消元树构建、非零槽位静态预算与无分支消元指令编译
│   │   │       └── mna_solver.rs   # 电路 MNA/状态方程: 静态槽位 + CPU Z_p 消元 + NTT 插值 (GPU 批量回放: Planned (Phase 3.5 / Phase 5))
│   │
│   ├── zym-rules/                  # [P4] 模式匹配、Fu 三角化简与高层求解/积分路由
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── cost.rs             # count_ops 显式栈后序归约与 (L, count_ops) 字典序度量
│   │   │   ├── discr_net.rs        # NodeKinds 位掩码与头部算子 Discrimination Net 索引
│   │   │   ├── ac_matcher.rs       # 迭代式 SubSliceIterator、64-bit 兼容位图与 Checkpoint
│   │   │   ├── engine.rs           # Strategy DAG (Chain/Choose/Leaf) 与 bottom-up settled memo
│   │   │   ├── trig/
│   │   │   │   ├── fu.rs           # TR0..TR22/TRmorrie 算子与 RL1/RL2 固定管线
│   │   │   │   └── trigsimp.rs     # 45 条模式表 (14 条顺序敏感 division 快速幂计数)
│   │   │   ├── solve.rs            # 微分线性判定、连通分量切分、多项式/超越方程路由
│   │   │   └── integrate.rs        # 5+9 级积分阶梯、微分域塔 6 case、heurisch 与 Meijer G 表
│   │
│   ├── zym-jit/                    # [P4] 扁平 SSA 指令流、CSE/CPE 与四级数值代码生成
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── ir.rs               # Instr8 定长指令数组、拓扑排序 CSE 与线性扫描槽位复用
│   │   │   ├── cpe.rs              # 局部公共对消除 (PROMOTED_PAIR) 与 Horner 搜寻
│   │   │   ├── interp.rs           # Tier 0: 标量与 wide::f64x4 块式解释器
│   │   │   ├── cranelift.rs        # Tier 1: Cranelift 原生 CPU JIT 后端
│   │   │   ├── llvm.rs             # Tier 2: 可选 LLVM O3 + SLP 向量化后端
│   │   │   └── wgsl_codegen.rs     # Tier 3: WGSL 直线 SSA 发射器與 SoA 批量采样执行器
│   │
│   ├── zym/                        # 对外统一 Facade Crate (重导出核心 API 与宏)
│   │   └── src/lib.rs
│   ├── zym-py/                     # PyO3 绑定 (仅传 Arena 索引 + NumPy/DLPack 零拷贝视图)
│   │   └── src/lib.rs
│   └── zym-wasm/                   # wasm-bindgen + WebGPU 浏览器端绑定
│       └── src/lib.rs
│
└── benches/                        # 对拍与性能基准测试套件
    ├── p0_arena_intern.rs          # 节点吞吐、Cache Miss 与 (x1+..+x16)^20 分配次数基准
    ├── p1_mpoly_mul.rs             # 单字打包、Johnson 堆 vs Array vs FLINT 对拍
    ├── p2_gpu_ntt_radix.rs         # WGSL Stockham NTT 带宽利用率与 GPU 稀疏乘阈值测定
    ├── p3_modular_gcd_linalg.rs    # 多模矩阵 LU/Dixon 与 Brown/Zippel GCD 正确性/耗时对拍
    └── p5_circuit_mna.rs           # 模拟 IC 稀疏 MNA 传递函数推导基准

```

**关键目录与工程约束设计说明**

* **`zym-core` 与大数后端的编译期隔离**：借鉴 Symbolica 的 `numerica` 后端切分经验，但避免其“整包互斥重编译”的限制。`zym-core/src/coeff/bigint.rs` 默认使用纯 Rust 的 `malachite-nz` 作为 `BigArena` 的 Limb 算术内核（保证 `wasm32` 与 Windows/Linux 零 C 依赖开箱即用），仅将 `rug`/GMP 作为一个可选的 `#[cfg(feature = "gmp-accel")]` 加速后端。

* **`zym-gpu` 的单向依赖边界**：`zym-gpu` 只依赖 `zym-core` 中的 POD 类型（`Node8`、`Fp30`、`FourierPrime`），绝不感知高层 AST 或大整数 `BigInt`。所有 WGSL 着色器源码存放在 `crates/zym-gpu/shaders/` 下，编译期通过 `include_str!` 嵌入二进制并利用 WGSL `override` 常量特化 Workgroup 尺寸与素数参数，彻底消灭 CUMODP 每次调用重传 `__constant__` 的设备同步开销。

* **`zym-linalg/src/sparse` 的独立演进**：专门针对 FLINT 和 SymEngine 的结构性空白设立独立子目录。其中 `etree.rs` 负责在 CPU 上完成图论层面的 AMD/Markowitz 排序与非零槽位静态预算，生成的无分支索引表直接喂给 `zym-gpu` 进行批量 $\mathbb{Z}_p$ 消元，实现符号电路分析的异构闭环。

* **按 P0–P5 路线图渐进激活 Workspace**：初期在根 `Cargo.toml` 的 `members` 中仅开启 `crates/zym-core` 和 `benches/p0_arena_intern.rs`，跑通 8 字节节点与零分配规范化基准后，再按 P1 $\rightarrow$ P5 顺序逐个挂载下游 Crate。

要不要我们先生成根级 `Cargo.toml` 和 `crates/zym-core`（含 `node.rs`、`coeff/mod.rs`、`arena.rs`、`intern.rs`）的初始骨架代码？

---

## 附录 A：参考库勘误（2026-11-18 复核）

以下条目修正本文早期版本与 `docs/compare/README.md` §10 的参考库论断；实现仍按 design 的目标推进，但引用事实以本表为准。

| 旧论断 | 复核结果 |
| --- | --- |
| SymEngine 的 `CSRMatrix` “除乘法外全部抛 `NotImplementedError`” | ❌ 方向反了：`mul_matrix` **也**抛（`symengine/sparse_matrix.cpp:197-200`）。仅 `transpose`/`conjugate`/`elementwise_mul_matrix` 在结果仍为 CSRMatrix 时可用；`csr_matmat_pass1/pass2` 全库无调用者。 |
| SymEngine 的 `eval_double` 每次求值都 `new Pow` | ❌ 关于 `Pow` 不成立：`eval_double.cpp:71-80` 直接对 `double` 求 `std::pow`。真正的堆分配在 `Add::get_args()`（`add.cpp:397-413`）：每个系数 ≠ 1 的项新建一个 `Add` 节点。 |
| SymEngine 按“含编译宏平移的 `TypeID` 哈希”排序 | ⚠️ 部分属实：确实先按 `TypeID` 排序（`basic.cpp:33-45`），`TypeID` 也用作哈希种子；但排序键不含哈希，且 `SYMENGINE_INCLUDE_ALL` 恒定义，`TypeID` 数值**不随构建配置平移**。 |
| Alkahest “72 B 节点（含 `Entry` 达 80 B）” | ⚠️ 72 B 属实（`ExprData` 56 B + 8 B flags + 8 B `zero_screen`）。但 alkahest 的 IR **没有 `Entry` 类型**；索引项是 `Slot{id: u32, hash: u32}` = 8 B。80 B 只是 `boxcar::Entry<Node>` 的推算值，本机无源码可证。 |
| Symbolica 的 `Atom` “每个节点一次独立的 `Vec<u8>` 堆分配” | ⚠️ 粒度不对：每个变体持有一个 `RawAtom = Vec<u8>`，但**整个表达式**的子树平铺进同一个 `Vec<u8>`（`representation.rs:1721`）⇒ **每个表达式一次分配**，代价是没有 DAG 共享；“无子节点偏移表、第 k 个孩子 O(k)”属实。 |
| “SymEngine 32 B + 88~96 B 容器头 / 每整数 48 B” | ⚠️ 这些是 Debug/Teuchos 构建的数字。默认 Release（自带 RCP）为 `Basic` 24 B、`Integer` 40 B、`Add` 88 B、`Mul` 80 B；Debug/Teuchos 才是 32/48/96/88。 |
| “CUMODP 源码 114 处 `cudaThreadSynchronize`、254 处 `cudaMemcpy`” | ✅ `cudaThreadSynchronize` 114 处精确命中。⚠️ `cudaMemcpy` 的 254 在任何口径都复现不了：`src/` **299** 处、`src/+include/` 391 处、全树 902 处。 |
| “CUMODP 每次调用执行 275 次 `cudaMalloc`” | ❌ 混淆了调用点与单次调用：`src/` 有 **342 个调用点**（全树 803），但单次调用只做约 3 次（如 `list_stockham_host` 的 `X_d`/`W`/`Y`）。 |
| “CUMODP 的 `list_stockham` 每级 3 个全局内存 Kernel” | ✅ 属实且更糟：每级 3 次 kernel launch **+ 3 次 `cudaThreadSynchronize`**（transpose/twiddle/butterfly）。 |

被完整证实并可继续引用的高价值论断：FLINT `fmpz` 的 `10` tag 闲置；Alkahest 按 `ExprId` 排序且无法回收死节点；SymEngine 每次构造二元 `Add` 简单路径约 4 次 `malloc`；SymPy `fu()` 的 `rv.has(tan, cot)` 全树扫描；Symbolica 的 `SubSliceIterator` 截断/位图设计；FLINT 没有稀疏矩阵与 AMD/Markowitz。
