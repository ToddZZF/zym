# Zym 参考库横向调研综合报告

> 输入：`Zym/docs/design.md` + 本目录 8 份源码级报告（Symbolica、FLINT 核心、FLINT 模算法、CUMODP、SymEngine、SymPy、gmpy2、alkahest）。
> 方法：静态阅读源码，所有承重结论可回溯到 `path:line`；未编译、未跑基准。尺寸若由 ABI 静态推算，标 **[推断]**；源码无法确认的标 **未证实**。
> 目标：回答一个问题——**Zym 的 CPU+GPU 异构引擎应该照抄什么、必须改掉什么、第一刀切在哪里。**

---

## 0. 执行摘要（TL;DR）

1. **没有一个现有库同时满足“扁平 8–16 B 节点 + 全局 Hash Consing + GPU-ready 数据布局”。** Symbolica 的 Atom 是最紧凑的**序列化**格式（1 B header，`x+y`=10 B），但每个 Atom 仍是一次 `Vec<u8>` 堆分配、Clone 是深拷贝，且没有全局 hash-consing；alkahest 是最接近 arena 的实现（append-only + 分片锁 intern），但节点是 72 B 的 owning enum、无回收、无零拷贝；FLINT 的系数/多项式内核是黄金标准，但仍是 CPU C 库、无稀疏矩阵；CUMODP 有 GPU NTT/模分解蓝图，但只支持稠密 C-Cube 且被 Host↔Device 同步拖死。
2. **Zym 节点应定为 8 B POD，而不是 72 B enum。** 建议布局：`op:u8 + flags:u8 + arity:u16 + payload:u32`；子节点放在独立的连续 `u32` 数组，payload 存该数组的起始偏移。这样 `(Node, children)` 可直接作为两个 storage buffer 上传 GPU，CPU 侧也能顺序预取。
3. **Hash Consing 必须做，但规范序不能按 ExprId。** alkahest 按原始 `ExprId` 排序，导致规范形依赖 intern 历史、跨进程/跨设备不稳定；Zym 应按 `(opcode, content-hash64, 结构比较)` 排序，保证内容寻址。
4. **系数用 8 B tagged 值 + 侧向 BigInt Arena。** 照抄 FLINT `fmpz` 的 62-bit 内联与 tag 思路，但把 `mpz*` 换成 `BigId(u32)` 偏移；这样 CPU 热路径零指针追逐，GPU 侧只上传 `u32/u64` 有限域系数，绝不传 BigInt。
5. **多元多项式采用 FLINT 式“统一位宽 + guard bit”的单字打包。** 每个 field 宽 `b` 位、最高位是 overflow guard；`bits<=64` 时单项式乘法 = 字级加法，比较 = 整数比较（DEGREVLEX 再 XOR 一个 mask）。这是 Zym 直接可搬的数学编码。FLINT 不支持每变量不同位宽，Zym 可在 CPU 侧做混合位宽，但 GPU 快路径应保持统一 `b`。
6. **稀疏多项式乘法：CPU 用 Johnson 堆归并，GPU 用“展开对 → 基数排序 → 分段归约”。** FLINT 的 Johnson heap 是 O(ℓ_Bℓ_C log min) 且内存 O(ℓ_B)，但严格串行；GPU 上堆没有优势，排序/归约才是数据并行形态。两者按项数/密度阈值切换。
7. **模算法是 GPU 的黄金路径，但 GPU 只做“每素数独立的内层”。** 跨模依赖只有模数乘积、探针标量、支撑集三类小状态；CPU 必须保留算法选择、主变量、主元、探针/证书、CRT 与有理重构。CUMODP 的 114 次全同步、254 次 memcpy 是反例，Zym 要用一次 command encoder 批量提交。
8. **线性代数直接照抄 FLINT 的阈值决策树**：`det` n<5 cofactor / n<25 Bareiss / n<60 多模 / 否则按位宽；`solve` n≤3 Cramer / n≤15 分数自由 / `2·cols≥n` 多模 / 否则 Dixon。Zym 的相对优势是 **FLINT 完全没有稀疏矩阵和 AMD/Markowitz 重排序**——这是可以明显超越的结构性空白。
9. **模式匹配、规范化、算法调度必须留在 CPU。** Symbolica 的 AC 匹配是带回溯点的迭代状态机（最坏阶乘级），SymPy 的 Fu 是固定规则 DAG，alkahest 的规则引擎是 discrimination net + memo；这些都不适合 GPU。GPU 只做 `count_ops`/feature mask/候选打分的批量归约。
10. **JIT 的核心不是“生成机器码”，而是“先把 DAG 变成扁平指令数组”。** Symbolica 的 local CSE → SSA → CSE/CPE → stack optimize 与 alkahest 的 topo-sort + slot 分配都证明了这一点；WGSL 生成应作为最后一层，且要按 `u32` 有限域 → `f32` → 可选 `f64` 分特性档。
11. **五个必须避开的反模式**：SymEngine 每层 Add/Mul 的 3–4 次堆分配；Symbolica 每 Atom 一次 `Vec<u8>` 深拷贝；alkahest 72 B owning 节点 + 无回收；CUMODP 稠密 C-Cube + 每 kernel 全同步；gmpy2/GMP 指针永远不能零拷贝借给 GPU。
12. **实施顺序**：P0 8 B Arena + Hash Consing + Eager 规范化；P1 系数域 + 单字多项式 + CPU 乘法/GCD；P2 WGSL NTT 与批量 `nmod` 矩阵乘；P3 多模 GCD/线代 + CRT/重构；P4 规则引擎 + 扁平指令 + WGSL 代码生成；P5 稀疏矩阵 AMD/Markowitz。

---

## 1. 调研范围、版本与证据等级

| # | 库 | 版本 / commit | 角色 | 报告 |
|---|---|---|---|---|
| 1 | Symbolica | v3.0.2 / `238dc61` | 现代 Rust 字节编码、匹配器、JIT/Codegen | [`01-symbolica.md`](01-symbolica.md) |
| 2 | FLINT（核心） | 3.7.0-dev / `0fc4cb1` | `fmpz`、`nmod`、mpoly 打包、乘法/FFT | [`02-flint-core.md`](02-flint-core.md) |
| 3 | FLINT（模算法） | 同上 | Zippel/Brown/Hensel、Bareiss/Dixon/多模 | [`03-flint-modular.md`](03-flint-modular.md) |
| 4 | CUMODP | 2.0 (2017-05-30) | GPU 有限域 FFT、子结果式链、CUDA 经验 | [`04-cumodp.md`](04-cumodp.md) |
| 5 | SymEngine | v0.15.0 / `b0921c4` | 传统 C++ 树状 CAS 的开销对照 | [`05-symengine.md`](05-symengine.md) |
| 6 | SymPy | `89ca05a` (2026-11-11) | 高层化简/求解/积分启发式规则字典 | [`06-sympy.md`](06-sympy.md) |
| 7 | gmpy2 | v2.4.0a1-30 / `48d73e8` | Python↔GMP 胶水层、对象池、零拷贝边界 | [`07-gmpy2.md`](07-gmpy2.md) |
| 8 | alkahest | v3.14.0 / `343b986` | Rust Arena/Hash Consing、e-graph、JIT/GPU | [`08-alkahest.md`](08-alkahest.md) |

> 说明：设计文档提到的 **GiNaC / Nemo** 不在本地源码列表，本次未做源码级调研。Nemo 的代数内核是 FLINT/Antic 的 Julia 封装，其多项式/数论结论可参考 FLINT 两份报告；GiNaC 的树状 C++ 设计与 SymEngine 同代，对照价值主要由 SymEngine 报告覆盖。

证据等级：

- **[源码]**：直接来自结构体、宏、构造函数、核心循环，附 `path:line`。
- **[推断]**：由源码字段顺序 + ABI 规则静态推算（如 `sizeof`、分配次数），未编译验证。
- **[未证实]**：源码注释/文档声称但本次未跑基准或未读到实现。

---

## 2. 六维横向对比

### 2.0 总表

| 维度 | SymEngine | Symbolica | alkahest | FLINT | CUMODP | SymPy |
|---|---|---|---|---|---|---|
| 节点单位 | `Basic` 32 B + RCP 8 B + 子指针 | `Atom` 24/32 B + `Vec<u8>` 堆块 | `Node` 72 B（`Entry` 80 B） | `fmpz` 8 B / mpoly 头 40–48 B | `sfixn` 4 B 数组 | Python 对象 |
| 子节点 | `RCP` 指针 / map | 字节流内递归扫描，无偏移表 | `Vec<ExprId>` u32 | 连续系数/指数数组 | 连续稠密数组 | tuple |
| 共享/驻留 | 无；40 个常量单例 | 仅符号名表；无全局 hash-consing | append-only hash-consing；分片锁 | 无 AST；多项式项不共享 | 无 | 无 |
| 不可变性 | 约定；`const_cast` 偷字典 | 不可变；Clone 深拷贝 | 不可变；Arena 追加 | 值类型，原地可改 | 原地可改 | 不可变 |
| 规范化 | Eager；Add `unordered_map`，Mul `std::map` | Eager；字节排序/分组 | Eager；按 ExprId 排序 | 按单项式序 | 稠密 C-Cube | Lazy simplify |
| 多态分发 | vtable + TypeID | 1 B tag + match | match enum | switch/函数指针 | CUDA kernel | Python 动态 |
| 多项式 | 无专用层 | SoA `coeff[]+exp[]`，无位打包 | FLINT FFI | 位打包 mpoly + 堆/array/dense/FFT | 稠密 C-Cube + FFT | Python `Poly` |
| 系数域 | GMP `mpz_class` | GMP native / Malachite wasm | rug + FLINT | fmpz/nmod/fmpz_mod | 30-bit 素域 | Python int |
| 矩阵 | 稠密 Bareiss/LU；稀疏未实现 | 有符号矩阵/线代 | FLINT + 自研 | fmpz_mat/nmod_mat，稠密 | GPU 结式/行列式 | 稠密/稀疏 Python |
| 匹配 | 递归 Visitor | 迭代 AC 状态机 | discrimination net + egglog | 无 | 无 | 规则 DAG |
| JIT/GPU | LLVM/CUDA 文本 | SymJIT + CUDA 源码 | Cranelift/LLVM/NVPTX | CPU SIMD | CUDA | 无 |

### 2.1 维度一：内存表示与生命周期

#### 2.1.1 四种典型布局

**SymEngine：经典 OO 树，指针追逐 + 每节点堆分配。** [源码]/[推断]

```
Basic (32 B, align 8) [推断]
0        8        12       16                      24       28      32
+--------+--------+--------+-----------------------+--------+-------+
| vptr   | refcnt | pad 4  | hash_ (uint64)        | typeID | pad 4 |
|  (8)   |  (4)   |        |                       |  (4)   |       |
+--------+--------+--------+-----------------------+--------+-------+
```

- `RCP<const Basic>` 本身 8 B（源码 `static_assert`，`symengine/cwrapper.cpp:144-148`）。
- `Add`/`Mul` 继承后分别约 96 B / 88 B（含 `unordered_map`/`std::map` 头）[推断]。
- 引用计数默认 **非原子**，只有 `WITH_SYMENGINE_THREAD_SAFE` 才变 `std::atomic`（`symengine_rcp.h:338-342`）。
- 没有 hash-consing、没有 Symbol interning、没有 Arena；`symbol("x")` 每次新建含 `std::string` 的对象。

**Symbolica：每个 Atom 一条连续字节串，紧凑但仍是“每节点一次堆分配”。** [源码]

```
Atom = enum { Num, Var, Fun, Pow, Mul, Add, Zero }   // src/atom.rs:3244-3259
每个变体只有一个字段 data: Vec<u8>                  // 24 B 头 + 堆块
```

- 1 B header：低 3 bit 类型，bit7 `NOT_NORMALIZED`，bit3–6 复用为属性/`MUL_HAS_COEFF`/`POW_HAS_SMALL_INT`（`src/atom/representation.rs:38-64`）。
- 内联整数 `-15..=15` 编码为 1 B：`((v+16)<<3)|NUM_ID`（`:66-77`）。
- `x+y` = 10 B，`f(x)` = 8 B，仓库自带 `v1+f1(v2)` = 15 B 的逐字节 dump（`src/atom.rs:4911-4923`）。
- **关键否定**：不是 flat arena、不是 tagged pointer、没有 NaN-boxing、没有子节点偏移表；`Clone` 是 `Vec<u8>` 深拷贝（`src/atom.rs:3238`）。整棵子树虽连续，但树与树之间无共享，Hash Consing 无从谈起。

**alkahest：真正的 append-only hash-consed Arena，但节点太胖。** [源码]/[推断]

```
ExprId (4 B)                    Slot (8 B)
+------------------+            +--------------+--------------+
| u32 node index   |            | id: u32      | hash32: u32  |
+------------------+            +--------------+--------------+

ExprData (56 B) [推断] = 14 变体 owning enum（String/Vec/rug::Integer/...）
Node (72 B) = data(56) + mult_commutative(1+pad) + depth(4) + domain flag(1+pad)
boxcar::Entry<Node> (80 B) [推断]
```

- 节点区 `boxcar::Vec<Node>`：无锁、append-only、分块、引用稳定（`alkahest-core/src/kernel/pool.rs:203-240`）。
- 索引是分片 `RwLock<hashbrown::HashTable<Slot>>`：命中也要拿分片读锁，未命中写锁内二次探测（`pool.rs:179-199`）。
- 分片数 `(cores*4).next_power_of_two().clamp(4,64)`，无 `parallel` 时 1 片；每片 128 B 对齐（`pool.rs:110-130`）。
- 无 GC、无 refcount，唯一回收方式是丢弃整个 pool；官方 RSS 约 200 B/节点（`ARCHITECTURE.md:31`），而结构体只有 72 B——差值是分配器/索引/堆对象开销。

**FLINT：没有通用 AST，只有值类型与连续数组。** [源码]

```
fmpz (8 B)
bit 63 62 | 61..0
+--------+------------------------------------+
| 0   0  | small value (62-bit, >=0)          |
| 1   1  | small value (62-bit, two's compl.) |
| 0   1  | (mpz_ptr >> 2)                     |
| 1   0  | unused                             |
+--------+------------------------------------+
```

- `SMALL_FMPZ_BITCOUNT_MAX = 62`；`COEFF_IS_MPZ(x) = ((x)>>62)==1`（`src/flint.h.in:468-478`）。
- `fmpq` = 2×fmpz = 16 B；`nmod_t` = 24 B `{n, ninv, norm}`（`src/flint.h.in:442-458`）。
- `fmpz_mpoly` 头 40 B、`nmod_mpoly` 头 48 B；系数与指数是两条独立连续数组（`src/fmpz_types.h:108-115`）。
- 这是 **Zym 系数/多项式层最该照抄的部分**：值类型、无虚表、数组连续、小值零堆分配。

#### 2.1.2 Zym 应采用的目标布局

建议 `Node` 固定 8 B，children 放在单独的 `u32` 数组：

```
Node (8 B, #[repr(C)], bytemuck::Pod)
bit 63..56   55..48      47..32        31..0
+-----------+-----------+------------+-------------------+
| op: u8    | flags: u8 | arity: u16 | payload: u32      |
+-----------+-----------+------------+-------------------+
  op      : Add/Mul/Pow/Fun/Sym/Int/Rat/Float/...
  flags   : CANONICAL, HAS_COEFF, SORTED, BIG_ARITY, ...
  arity   : 子节点数；0 表示叶子；0xFFFF 表示 arity 在侧表
  payload : 复合节点 = children[] 起始偏移；叶子 = 侧表索引
```

布局理由：

- **8 B 是 GPU 友好与 CPU 缓存的折中。** 一个 64 B cache line 装 8 个节点；同样的带宽下比 72 B 节点多 9 倍节点。若用 16 B 双 u32，带宽翻倍，只有需要内联两个子节点时才划算。
- **子节点独立数组**：`children: Vec<u32>` 可以整段上传；对 `Add`/`Mul` 的 n 元节点，子节点天然连续，便于 SIMD 归并/排序；对二元 `Pow`，两个 `u32` 相邻，一次 8 B 读取。
- **系数作为 child[0]**（`HAS_COEFF` 标志）：避免每个 Add/Mul 节点额外 8 B 侧表；代价是算术遍历时要跳过 child[0]。也可以把系数放侧表，视基准选择。
- **`ExprId = u32` 池内索引**：4 B；配合 region 级回收（丢弃整个 region），不做 per-node generation。GPU buffer 只用 region-local u32。
- **索引槽 8 B**：`{hash32: u32, id: u32}`，与 alkahest 相同；哈希表分片，读多写少。
- **不把 BigInt/String/Vec 放进 Node**：它们是 side arena 的偏移/索引；Node 永远 POD，GPU 可直接映射。

一个 region 的建议布局：

```
Pool / Region
  nodes:     Vec<Node8>        // 8 B/节点，append-only，分块
  children:  Vec<ExprId>       // 4 B/项，append-only
  symbols:   SymbolTable       // 名称驻留，单独锁
  coeffs:    Vec<Coeff8>       // 8 B/项，side arena
  big_limbs: Vec<u64>          // BigInt limb 池，稳定偏移
  index:     [Shard; 4..64]    // 每片 RwLock<HashTable<Slot8>>
  meta:      RegionMeta        // epoch, capacity, drop policy
```

### 2.2 维度二：规范化（Canonicalization）

| 库 | 触发 | 容器 | 全序比较 | 每层分配 |
|---|---|---|---|---|
| SymEngine | Eager，`add()/mul()` 即重建 | Add: `std::unordered_map`；Mul: `std::map` | 先比缓存 hash（O(1)），碰撞再 `__cmp__`（O(N)）；`Add::compare` 会把两个 unordered 字典复制成 `std::map` 再比 | `add(x,y)` ≈ 4 次 malloc；`mul(x,y)` ≈ 3 次 [推断] |
| Symbolica | Eager，构造时 normalize | 字节切片排序 + 分组 | 先比原始字节，再结构比较（`src/atom.rs:3341-3359`） | 每 Atom 1 次 `Vec<u8>` 分配；Clone 深拷贝 |
| alkahest | Eager，intern 时 | 子节点 `Vec<ExprId>`，按 **原始 ExprId** 排序 | 数值 ID 比较，O(1)，但规范序依赖 intern 历史 | Node 1 次；子 Vec 1 次 |
| FLINT | 多项式构造时 | 按单项式序的连续数组 | 打包字整数比较，O(N_words)，通常 N=1 | 系数/指数数组扩容 |
| SymPy | Lazy，`simplify()`/`expand()` | Python tuple + 结构化排序 | 结构化 `__eq__`/hash | Python 对象分配 |

**结论：**

1. **Eager 规范化是 CAS 的默认答案**，但 SymEngine 的容器选择是反面教材：`Add` 用 `unordered_map`、`Mul` 用 `std::map` 是历史硬编码（`symengine/add.h:31`、`symengine/mul.h:77-78`），导致同一种“合并同类项”在两条不同复杂度的路径上；`Add::compare` 还要把 unordered 字典复制成 map 再比（`add.cpp:107-125`，源码自带 `@todo cache`）。
2. **Symbolica 的字节序比较很快，但没有全局共享**：它把“同一个表达式”压成同样的字节，却不保证只存一份；`Clone` 是深拷贝。适合序列化/跨语言，不适合作为 Zym 的 Arena 目标。
3. **alkahest 的 ExprId 排序是隐蔽的正确性/可复现性坑**：`Add/Mul` 子节点按原始 `ExprId` 排序（`pool.rs:830-855`），同一个数学表达式在不同 intern 顺序下会得到不同规范形，跨进程/跨设备（CPU vs GPU）无法做内容寻址。Zym 必须用 **内容哈希 + 结构比较** 作为排序键。
4. **Zym 的规范形建议**：
   - `Add`/`Mul` 扁平 n 元，先 flatten 嵌套同类，再按 `(opcode, hash64, 结构)` 排序，再相邻合并同类项/系数。
   - 合并时系数用 `Coeff` 加法；零项删除；单项 Add → 该项；空 Add → 0；空 Mul → 1。
   - 每次 intern 计算一次 64-bit 内容哈希；哈希碰撞时做完整结构比较。
   - 排序只在 arity > 1 时发生；小 arity 用插入排序，大 arity 用 `sort_unstable_by_key`；GPU 只处理“展开后的大批量项归并”，不处理通用 AST 规范化。

### 2.3 维度三：多元多项式引擎

#### 2.3.1 FLINT 的打包编码（必须照抄的数学）

FLINT 的 `mpoly` 用统一 field 宽度 `b` 打包指数向量（`doc/src/algorithms/multivariate/representation.md:45-82`）：

```
每个 field 宽 b 位，最高位是 guard bit（存储的指数必须 < 2^(b-1)）
单字模式 8 <= b <= 64：一个字装 floor(64/b) 个 field，field 不跨字
N = ceil(nfields / floor(64/b))
多字模式 b 是 64 的倍数：每个 field 占 b/64 个字，N = nfields*b/64
field 0 在最低位；LEX/DEGLEX 中 x_0 在最高 field，DEGREVLEX 中 x_0 在最低 field
```

- `mpoly_monomial_add` 就是逐字 `+`（`src/mpoly.h:233-240`）；溢出用 `mpoly_overflow_mask_sp` 的 guard bit 检测（`:329-343, 374-384`）。
- 比较 = 整数比较，DEGREVLEX 先 XOR `cmpmask`（文档 Lemma，`representation.md:90-110`）。
- 整除 = 逐字减法 + guard bit 检查（`src/mpoly.h:405-419`）。
- 单字下这些操作都是 **1 条或几条整数指令**，无分支、无指针；这是 GPU 化的理想形态。

具体例子（3 变量 + 总次数，LEX，64-bit 字）：

```
b = 21（3 个变量时 64/21=3 field/字，4 个 field 需 2 字）
N = ceil(4/3) = 2
word0: [e_1 (21b) | e_2 (21b) | pad (22b)]
word1: [e_0 (21b) | deg (21b) | pad (22b)]
```

FLINT 不预置素数表，模 GCD 用 `n_nextprime` 现场生成；`fft_small` 的 50-bit 素数只服务整数乘法，不参与模 GCD（`03-flint-modular.md` §6）。

#### 2.3.2 其他库的多项式表示

- **Symbolica**：`coefficients: Vec<F::Element>` + 行优先 `exponents: Vec<E>`，`sizeof(MultivariatePolynomial)=56`；`PolynomialContext` 用 `[u64;14]=112 B` padding 把热字段推到下一条 cache line（`src/poly/polynomial.rs:774-838, 8602-8605`）。存储层不压缩指数，只在 heap 归并时用 `E::pack` 生成 u64 键；乘法在 total-degree 稠密 / mixed-radix 稠密 / heap 归并之间切换，**无 FFT/NTT**。
- **CUMODP**：`preFFTRep` 只存偏次数向量与一块 `∏(deg_i+1)` 的稠密系数缓冲（`modpn/src/Types.h:199-214`），空间与项数无关；这是它无法处理稀疏多项式的根因。
- **alkahest**：多项式走 FLINT FFI（`fmpz_poly`/`fmpz_mpoly`），自身没有独立编码。
- **SymEngine**：没有专用多项式层，展开/合并仍在 `Add/Mul` 字典上做。

#### 2.3.3 乘法策略与阈值

FLINT 的 `fmpz_mpoly_mul` 路径（`src/fmpz_mpoly/mul.c`）：

```
max_fields 扫描 → 算法选择
  ├─ nvars==1 & bits<=64 → dense_univar → _fmpz_poly_mul
  ├─ dense 估计 → mul_dense（Kronecker 代换）→ GMP/FFT
  ├─ try_array → mul_array(_threaded)
  └─ else → mul_heap_threaded / johnson
```

- Johnson heap：`O(ℓ_Bℓ_C log min(ℓ_B,ℓ_C))`，内存 `O(ℓ_B)`；每步 pop 当前最小单项式并 push 后继。
- array 法：`O(ℓ_Bℓ_C + D)`，用一块稠密 `D` 数组做 scatter-add；适合输出范围可控。
- dense：Kronecker 代换成一元后调 `fmpz_poly`/`nmod_poly`，后者可用 KS/Toom/FFT。
- 多线程：按输出秩切成 `4t` 个阶梯条带，`((i+1)/4t)^2·ℓ_Bℓ_C` 作为工作估计（`mul_heap_threaded.c:658,680-686`）。

**Zym 的建议：**

```
CPU 稀疏：Johnson heap + sorted merge（照抄）
CPU 中等稠密：Kronecker → 一元 KS/Toom
GPU 大规模：pair expansion → radix sort by monomial key → segmented reduce
超大稠密：NTT（多素数 CRT）
```

GPU 路径的关键是 **不要用堆**：堆的 pop/push 是串行控制流；改成“先物化所有 (key, coeff) 对，再并行排序/归约”。代价是临时内存 O(ℓ_Bℓ_C)，但 GPU 的带宽/并行度可以把排序压到 O(N) 级别。用输出项数/密度/显存三个阈值决定是否走 GPU。

### 2.4 维度四：系数域与大数

| 表示 | 大小 | 小值快路径 | 大值 | 备注 |
|---|---|---|---|---|
| FLINT `fmpz` | 8 B | 62-bit 内联，tag `00/11` | `mpz*`，tag `01` | TLS 页块 freelist，64 limbs 上限 |
| FLINT `fmpq` | 16 B | 2×fmpz | 2×mpz | 规范形 `den>0, gcd=1` |
| FLINT `nmod_t` | 24 B | `n, ninv, norm` | — | `nmod_mul` = 2 mulhi + 1 mul + 2 修正 |
| Symbolica `Integer` | 24 B | `i64` / `DoubleInteger` | `MultiPrecisionInteger` | GMP native / Malachite wasm |
| Symbolica `Rational` | 48 B | `Fraction<Integer>` | — | — |
| gmpy2 `MPZ_Object` | 40 B + limbs | `mpz_set_si` | GMP `_mp_d` | 100 槽 TLS 缓存，64 limbs |
| SymEngine `Integer` | 48 B [推断] | GMP `mpz_class` | GMP | 每节点一次 GMP 分配 |

**核心结论：**

1. **`fmpz` 的 62-bit tag 是 CPU 系数层的最佳起点**：8 B/系数、零指针、数组连续；超过 62 bit 才退化为指针。Zym 应照抄“小值内联 + 大值侧表”，但把指针换成 `BigId(u32)`。
2. **`nmod` 的 24 B 预计算上下文是 GPU uniform buffer 的天然形态**：`{p, ninv, norm}` 三个标量，每素数一份；`nmod_mul` 用 Möller–Granlund 预归一化，不需要 Montgomery。Montgomery 只在固定乘数/长链/幂/素性测试中更划算。
3. **gmpy2 证明了“跨语言零拷贝”几乎不存在**：Python int 是 30-bit digit，GMP 是 64-bit limb，`mpz_import` 必然重打包；只有同类型 INCREF 和 `xmpz.limbs_read()` 是零拷贝，但指针不可持久化。Zym 若做 Python/JS FFI，应传 **arena index + 只读 buffer view**，而不是对象指针。
4. **GPU 系数域只做 `Z_p`**：`u32`（p<2^30）或 `u64`（p<2^50）。BigInt/Rational 永远留在 CPU；GPU 不分配、不指针追逐、不做任意精度。

**Zym 系数设计草案：**

```rust
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Coeff(u64);

// bit 63..62 tag:
//   00 = small signed int, 62-bit payload (two's complement)
//   01 = BigIntRef  { index: u32 } -> side arena
//   10 = RationalRef{ index: u32 } -> side arena
//   11 = FloatRef / reserved
```

- `BigInt` side arena：`limbs: Vec<u64>` + `meta: Vec<BigMeta{ sign, len, off }>`；所有引用是 `u32` 偏移，稳定、可序列化、可 mmap。
- `Rational` side arena：`num: BigId`, `den: BigId`，规范形在写入时保证。
- 可选 `SmallRat` 快路径：8 B 内 `num: i32`(30 bit) + `den: u32`(30 bit) + tag，覆盖常见小有理数；溢出再升级。
- 运算顺序：`i64`/`i128` 快路径 → 溢出提升 `BigInt` → 结果可降级时 demote。
- GPU：单独的 `Vec<u32>`/`Vec<u64>` 系数 buffer，按素数批量；上传前断言所有系数已归约到 `Z_p`。

### 2.5 维度五：符号线性代数

| 库 | 行列式 | 求逆/求解 | 稀疏 | 备注 |
|---|---|---|---|---|
| FLINT | n<5 cofactor；n<25 Bareiss；n<60 多模；否则按 `dim<|bits|` 选普通模法/先算 det 因子 | n≤3 Cramer；n≤15 fflu；`2·cols≥n` 多模；否则 Dixon | **无稀疏矩阵类型，无 AMD/Markowitz** | 阈值在 `src/fmpz_mat/det.c:24-38`、`solve.c:23-30` |
| SymEngine | n≥4 Bareiss；只做零主元换行 | 带主元 LU + 前后代 | `CSRMatrix` 的 rank/det/inv/LU 全部 `NotImplementedError` | `dense_matrix.cpp:1727-1748, 1904-1911`；`sparse_matrix.cpp:177-337` |
| alkahest | FLINT FFI | FLINT FFI + 自研 | 有矩阵模块，但 GPU Gröbner 每 pivot 一次 D2H/H2D（反例） | `poly/groebner/cuda.rs:447-540` |
| CUMODP | GPU 稠密行列式/结式 | 结式链、bivariate solver | 无 | 稠密 C-Cube，显存 `B·d(d+1)/2` |

**FLINT 的模算法流水线**（`03-flint-modular.md` §5.1）：

```
A,B ∈ Z[x]
  [CPU-控制] 去 content / 归一化 / deflate / 选主变量 / 算 bound
  [传输] 一次性把 A,B 归约到全部素数（fmpz_comb 树）
  [GPU-数据并行] 每个素数独立：
      nmod_mat_lu_with_pivots / nmod_mat_solve / nmod_mat_mul
      nmod_mpolyn_gcd_brown_smprime / Zippel 模像 + Vandermonde
  [传输] 回传每素数小结果
  [CPU-控制] 跨模判据：changed / coeffbits / 度数比较 / 探针 / 证书
      未完成 → 取下一个素数，回到 GPU
      完成   → [CPU-SIMD] CRT 合并 → [CPU-控制] 试除/有理重构/证书
```

**GPU 化第一刀：**

- **切在 `nmod_mat` 的“素数 × 行块”批量层**，不是多变量 GCD 高层。`nmod_mat` 是 `(r,c,stride)` 头 + 连续 `ulong`（`src/nmod_types.h:23-29`），批量后就是 `(np, r, c)` 三维 buffer；每素数的 `nmod_t` 是 3 个标量，放 uniform buffer。
- 先搬 **矩阵乘**（无分支、规则访存）与 **LU 消元内层**；主元选择留 CPU，每列一次同步。
- 跨素数完全独立已被源码确认：`mm_solve_worker` 每素数一个任务、写自己的 `Xbatch[k]`（`solve_multi_mod_den.c:104-109`）。
- 不要试图把整条多模循环塞进 GPU：素数个数依赖 CPU 侧证书判定（`solve_dixon_den.c:869-1027` 全是控制流）。

**Zym 的稀疏矩阵机会：**

FLINT 没有稀疏矩阵类型，也没有 AMD/Markowitz；SymEngine 的稀疏矩阵线代基本未实现。Zym 若面向电路 MNA/状态方程，应做：

1. 稀疏 CSR/CSC 符号矩阵，列计数 + 符号分解。
2. AMD/Markowitz 枢轴排序，减少 fill-in；数值阶段在 `Z_p` 上批量消元。
3. 符号阶段用分数自由 Bareiss 仅在稠密小矩阵；大稀疏矩阵走“图重排 + 多模数值 + CRT/重构”。
4. 保留精确证书/试除，避免插值假阳性。

### 2.6 维度六：遍历、模式匹配与代码生成

| 库 | 遍历 | 匹配 | CSE/JIT |
|---|---|---|---|
| SymEngine | 递归双重分发 `accept/visit`，无显式栈、无深度上限；`get_args()` 按值返回 `vec_basic`，`Mul::get_args()` 为每个非 1 指数新建 `Pow` | 手写 `if-else`/虚函数，无 Rete | `opt_cse` + `tree_cse`；LLVM ORC LLJIT；CUDA 只打印文本 |
| Symbolica | 迭代 `SubSliceIterator`，`used_flag: Vec<bool>` + `compatibility_flag: Vec<u64>` + `Checkpoint` 回溯；最坏阶乘级 | 迭代 AC 状态机，位图剪枝 | local CSE → SSA → `remove_common_instructions` → `remove_common_pairs` → `optimize_stack`；SymJIT；CUDA 生成 C 源码 + dlopen |
| alkahest | 规则引擎自底向上 + memo，默认 100 轮；`simplify_redex` 按 DAG 高度分层 | discrimination net + egglog/colored e-graph；AC 深度上限 6 | topo sort + CSE → NumericProgram slot；Cranelift/LLVM/NVPTX；无 wgpu |
| SymPy | Python 递归 | Fu 固定管线 + 45 条 trigsimp 模式 | 无 JIT；`count_ops` 代价 |
| FLINT | 无通用 AST | 无 | CPU SIMD |

**Zym 的建议：**

- **遍历**：所有树遍历用显式 `Vec<Frame>` 栈，禁止系统递归；后序/前序各一套迭代器；深度上限用 `u32` 饱和计数，超限返回错误而不是爆栈。
- **匹配**：CPU 侧 discrimination net（按 head opcode 分桶）+ 规则 DAG（Chain/Choose/Leaf）+ AC 回溯栈；GPU 只做候选节点的 `count_ops`/feature mask/代价打分批量归约。不要把 AC 匹配搬到 GPU——Symbolica 的最坏阶乘级回溯是控制流，不是数据并行。
- **CSE**：hash-consing 已经保证相同子表达式唯一 `ExprId`，CSE 退化为“按拓扑序给每个 ExprId 分配 slot”；再跑一次局部公共对消除（CPE）即可。
- **JIT 分层**：
  1. 解释器（无代码生成，调试/小表达式）。
  2. Cranelift（Rust 原生，快启动）。
  3. LLVM（大表达式，优化）。
  4. WGSL compute（数值评估/批量样本）。
- **WGSL 生成**：DAG → 拓扑序 → 扁平指令数组 → 每个 `ExprId` 一个 SSA 寄存器 → 生成 `let rN = ...;`；输入/输出用 storage buffer；常量用 uniform；workgroup 只用于归约。WGSL 基线无递归、无函数指针、无 u64、无 f64；因此数值核要按 `u32` 素域 / `f32` / 可选 `f64` 分档。

---

## 3. Zym 目标架构

### 3.1 内存模型与生命周期

```
┌───────────────────────────── Pool / Region ─────────────────────────────┐
│ nodes:     Vec<Node8>        8 B/节点，append-only，分块（64K 节点/块）    │
│ children:  Vec<ExprId>       4 B/项，append-only                          │
│ coeffs:    Vec<Coeff8>       8 B/项，side arena                           │
│ big_limbs: Vec<u64>          BigInt limb 池，稳定偏移                     │
│ index:     [Shard; 4..64]    每片 RwLock<HashTable<Slot8>>                │
│ symbols:   SymbolTable       名称→SymbolId，独立锁/只读快路径              │
└──────────────────────────────────────────────────────────────────────────┘
```

- **节点不可变**：Node 一旦写入不修改；规范化返回新 ExprId。
- **回收**：region 级 drop；不做 per-node refcount。长生命周期表达式用“问题级 pool”（参考 alkahest 的 one-pool-per-problem），但要提供 region 快照/导出。
- **并发**：intern 命中走分片读锁；未命中写锁内二次探测 + 插入。读节点完全无锁（append-only）。
- **GPU 视图**：`nodes` + `children` 是 POD 数组，直接 `bytemuck` 转 `&[u8]` 上传；GPU 内只用 region-local `u32` 索引。系数/指数 buffer 单独上传；BigInt 不上传。
- **哈希**：64-bit 内容哈希（op/flags/payload/children），分片用高 bits，Slot 存低 32 bits；碰撞时比较完整结构。
- **规范序**：`(opcode, hash64, structural)`，绝不按 ExprId。

### 3.2 规范化流水线（CPU）

```
intern(op, args, coef)
  [CPU-控制] flatten: Add(Add(a,b),c) -> Add(a,b,c); Mul 同理
  [CPU-控制] sort: 按 (opcode, hash64, structural) 排序
  [CPU-控制] merge: 相邻同类项合并；系数相加；零项删除
  [CPU-控制] trivial: 空 Add->0, 空 Mul->1, 单项->该项, 单因子->该因子
  [CPU-SIMD] hash: 对 (op, flags, payload, children) 做 64-bit mix
  [CPU-控制] intern: 分片查表；命中返回；未命中创建 Node + 写槽
  [CPU-控制] memo: 可选按 ExprId 缓存规范化结果
```

- 小 arity（<16）用插入排序；大 arity 用 `sort_unstable_by_key`；超大批量（展开后 >10k 项）可走 GPU 排序/归并，但输出仍回 CPU intern。
- 规范化只做“数学上唯一”的形式，不做启发式化简；启发式留给规则引擎。

### 3.3 多项式流水线（CPU→GPU）

```
[CPU-控制] 从 DAG 识别多项式（operators: Add/Mul/Pow(nonneg int)）
[CPU-控制] 提取 gens、次数上界、选择 b / N（单字优先）
[CPU-SIMD] 打包 monomial: key = sum e_i << (b*field_i)，guard bit 置零
[CPU-控制] 选择乘法算法：heap / array / dense / NTT
        │
        ├─ CPU 稀疏: Johnson heap + merge
        ├─ CPU 稠密: Kronecker -> univariate KS/Toom
        └─ GPU: [传输 H2D] coeffs u32 + keys u64
                 [GPU-数据并行] pair expansion（i,j）
                 [GPU-数据并行] radix sort by key
                 [GPU-数据并行] segmented reduce（同 key 系数相加 mod p）
                 [传输 D2H] 结果项
[CPU-控制] 规范化/排序/去零 -> intern 回 DAG
```

- **单字快路径**：`N=1`、`bits<=64`、所有指数 < 2^(b-1)；此时 key 是 `u64`，乘法 = 加法，比较 = 整数比较。
- **多字回退**：`N>1` 或指数超 guard；用 `[u64; N]` 或 `u128`；GPU 侧用两个 `u32` 字模拟。
- **GPU 阈值**：建议先以“pair 数 > 2^16 且显存足够”为起点，实测后调；不要在小多项式上付上传/排序开销。
- **避免 C-Cube**：输出只存非零项；稀疏度是 Zym 相对 CUMODP 的核心优势。

### 3.4 模算法流水线（GPU 黄金路径）

```
[CPU-控制] 选算法/主变量/素数生成/算 bound
[CPU-SIMD] 系数归约到 Z_p（每素数一次）
[传输 H2D] 批量 (prime, poly/matrix) 数据
[GPU-数据并行] 每个 prime 一个 workgroup / 多个 workgroup：
    - 批量 NTT / 卷积
    - nmod poly GCD（一元 Euclid/子结式）
    - Zippel 的 l×(n+l) 小矩阵 rref / Vandermonde 解
    - nmod_mat 批量 LU/乘法
[传输 D2H] 每素数小结果（解向量/因子/residue）
[CPU-控制] 跨模判据（一次 O(1) 回传）
    未完成 -> 追加素数，下一批
    完成   -> [CPU-SIMD] CRT -> [CPU-控制] 有理重构/试除/证书
```

- **一次 command encoder 批量提交多个 kernel**，只在轮末 map buffer；对标 CUMODP 的 114 次 `cudaThreadSynchronize` 反例。
- **GPU 不做**：算法选择、主元选择、探针/证书、CRT 进位链、有理重构、BigInt 除法。
- **素数批大小**：按显存/工作量取 8–64 个素数一批；每批内完全独立。
- **WGSL 约束**：基线无 `u64`/`f64`；`u32` 素域用 30-bit 素数 + 16-bit limb 乘法（4 次 `u32` 乘），或用可选 `shader-f64`/`packed_4x8_integer_dot_product`；`workgroupBarrier` 必须在 uniform control flow 中，不能像 CUDA 那样在数据依赖分支里 `__syncthreads`。

### 3.5 线性代数

```
if n <= 3:            Cramer（符号/小整数）
elif n <= 15:         分数自由 LU（Bareiss/fflu）
elif 2*cols >= n:     多模 + CRT
else:                 Dixon p-adic
```

- **稠密符号小矩阵**：Bareiss，精确除法；只做零主元换行；检查整除。
- **大矩阵**：多模；每素数在 GPU 上批量 LU/求解；CPU 选主元/探针/CRT。
- **稀疏矩阵**：CSR/CSC + AMD/Markowitz；符号阶段做符号分解/列计数；数值阶段批量 `Z_p` 消元；保留精确证书。
- **GPU 布局**：`(prime, row, col)` 连续 `u32`/`u64`；`nmod_t` 每素数一个 uniform；行块 tiling 提高复用。

### 3.6 模式匹配、规则引擎与 JIT

- **规则表示**：`Rule { op_mask: u16, guard: GuardId, action: ActionId, delta: i8 }`；按 opcode 分桶；Guard 编译成范围/集合/奇偶/函数存在等谓词。
- **策略 DAG**：`Chain([...])` / `Choose([...], cost_fn)` / `Leaf(RuleId)`；对应 SymPy Fu 的 tuple/list/min 语义。
- **AC 匹配**：迭代状态机 + `used_flag` 位图 + checkpoint 回溯；深度/组合数上限；候选剪枝用 `could_match` 位图。
- **CSE**：Hash Consing 已去重；拓扑序分配 slot；局部公共对消除（CPE）。
- **指令流**：`Instr { op: u16, dst: u16, src: [u16; 2] }` 扁平数组；常量/参数/中间值分槽；无递归、无指针。
- **WGSL 生成**：每个指令一个 `let`；输入/输出 storage buffer；uniform 常量；workgroup 归约；特性档：`u32` 素域 → `f32` → `f64`（若 adapter 支持）。

---

## 4. 可复用常数、素数表与魔数

### 4.1 表示与布局常数

| 用途 | 值 | 来源 | 备注 |
|---|---|---|---|
| FLINT small fmpz 位宽 | 62 bit | `src/flint.h.in:468` | `FLINT_BITS-2` |
| fmpz mpz tag | bit62=1, bit63=0 | `:475-478` | 指针右移 2 位，4 B 对齐 |
| fmpz freelist 缓存 | 64 limbs | `src/fmpz/link/fmpz_single.c:44` | 超出缩回 2 |
| fmpz 页块 | 16 页/块，约 64 个 `__mpz_struct` | `:52,55` | 64 KiB 块 |
| `nmod_t` | 24 B `{n,ninv,norm}` | `src/flint.h.in:442-448` | `norm=clz(n)` |
| `fmpz_mod_ctx` | 112 B | `src/fmpz_mod/ctx.c:17-76` | 4 条路径 |
| `MPOLY_MIN_BITS` | 8 | `src/mpoly_types.h:23` | 起始 field 宽度 |
| `fmpz_mpoly` 头 | 40 B | `src/fmpz_types.h:108-115` | coeffs/exps/alloc/length/bits |
| `nmod_mpoly` 头 | 48 B | 同上 | 比 `fmpz_mpoly` 多 `length/coeffs_alloc/exps_alloc` 三个 slong |
| gmpy2 缓存槽 | 100/类型/线程 | `src/gmpy2.c:104` | PyPy 为 0 |
| gmpy2 mpz 缓存上限 | 64 limbs (512 B) | `src/gmpy2.c:108` | 入池不 `mpz_clear` |
| gmpy2 mpfr 缓存上限 | 1024 bit | `src/gmpy2.c:109` | |
| alkahest 分片数 | `(cores*4).next_power_of_two().clamp(4,64)` | `pool.rs:110-121` | 无 parallel 时 1 |
| alkahest 节点 | 72 B（Entry 80 B）[推断] | `expr.rs:215-276`、`pool.rs:212-240` | RSS ~200 B/节点 |
| SymEngine Basic | 32 B [推断] | `symengine/basic.h:96-120` | vptr+refcnt+hash+type |
| Symbolica Atom | 24/32 B + Vec 堆块 [推断] | `src/atom.rs:3244-3259` | 1 B header |

### 4.2 FLINT 多项式/矩阵阈值

| 用途 | 值 | 来源 |
|---|---|---|
| `_try_dense` 最大位宽 | 37 | `src/fmpz_mpoly/mul.c:23` |
| array 上限 / 填充率 | 50,000,000 / <10 | `:80-81` |
| DEG array 上限 | 5,000,000 | `:111` |
| Johnson 小规模 | `min<20` 或 `max<50` | `:262` |
| 线程切分 | `min/512`（自动），`min/16`（显式） | `:256` |
| array BLOCK / MAX_ARRAY_SIZE / MAX_LEX_SIZE | 128 / 300,000 / 300 | `mul_array.c:26-28` |
| fft_small 阈值（Zen4） | 240 limbs（乘）/400（平方） | `zen4/flint-mparam.h:18-19` |
| fft_small 阈值（Intel） | 500/500 | `icelake/flint-mparam.h:18-19` |
| fft_small 阈值（generic/ARM64） | 1000/1400 | `generic/flint-mparam.h:17-18` |
| 整数 FFT 阈值 | 32000 limbs | `zen4/flint-mparam.h:21-22` |
| fft_small 最大深度 | 40（`W2TAB_SIZE=40`） | `src/fft_small.h:205-206` |
| det 阈值 | 5 / 25 / 60 | `src/fmpz_mat/det.c:24-38` |
| solve 阈值 | 3 / 15 / `2·cols≥n` | `src/fmpz_mat/solve.c:23-30` |
| rref 阈值 | 3,2,20,100,80 | `src/fmpz_mat/rref.c:21` |
| rank 阈值 | 30 / 25 | `src/fmpz_mat/rank.c:28-33` |
| charpoly 阈值 | n≤8；或 n<bitcount(bits) | `src/fmpz_mat/charpoly.c:82-88` |
| 多模素数个数 | `1 + ceil((bits-63+58)/58)` | `src/fmpz_mat/mul_multi_mod.c:57` |
| 模矩阵最优素数位宽 | 59 | `src/nmod_mat.h:431` |
| Dixon 初始素数 | 2^30，长提升后 2^59 | `solve_dixon_den.c:1458,1050-1057` |
| Dixon kexp | `bits/(50+bits/150)` 或 `bits/58` | `:1417-1421` |
| Zippel 重试 | betas 10 / underdetermined 3 / exceeded 3 | `nmod_mpoly_factor/gcd_zippel.c:242-244` |
| Hensel 因子数分档 | 2 / <20 / ≥20 | `mpoly_hlift.c:515-520` |
| Brown 初始素数 | 2^63 | `gcd_brown.c:149` |
| Zippel 初始素数 | 2^63 | `gcd_zippel.c:112` |

### 4.3 NTT/Fourier 素数

**FLINT `fft_small` 的 8 个 50-bit 素数**（`src/fft_small/mpn_mul.c:69-79`）：

| p | 位宽 | v2(p−1) | 奇数部分 |
|---|---:|---:|---:|
| 1108307720798209 | 50 | 44 | 63 |
| 659706976665601 | 50 | 43 | 75 |
| 1086317488242689 | 50 | 42 | 247 |
| 910395627798529 | 50 | 42 | 207 |
| 699289395265537 | 50 | 42 | 159 |
| 1022545813831681 | 50 | 41 | 465 |
| 1013749720809473 | 50 | 41 | 461 |
| 868614185943041 | 50 | 41 | 395 |

- 最大 depth 40（`src/fft_small.h:205-206`）；模乘用 double-double + Barrett，SIMD 走 AVX2/AVX-512/NEON。
- 这些素数适合 **64-bit 容器 + 浮点 double-double** 的 CPU 路径；不是 WGSL `u32` 路径。

**CUMODP 的素数表**（`include/primesFFT.h:32-85`、`modpn/src/CONSTANTS.c:36-48`）：

| 用途 | 值 | 备注 |
|---|---|---|
| GPU 表大小 | 512 个素数 | 全部 ∈ [790331393, 962396161] ⊂ (2^29,2^30) |
| GPU 表 v2(p−1) | 15..23 | 最大 FFT 2^23 = 8,388,608 |
| 最大 2-adic 素数 | 897581057 = 107·2^23+1；880803841 = 105·2^23+1 | 表内最长 FFT |
| 默认测试素数 | **469762049 = 7·2^26+1** | npow=26，最大 FFT 2^26 |
| 其它小素数 | 257, 65537, 12289, 7681, 7340033 | 仅正确性测试 |
| modpn 表 | 100 个素数 ∈ [7340033, 962592769] | v2 20..26 |
| v2=25/24 | 167772161=5·2^25+1；754974721=45·2^24+1 | |

**p = 469762049 的 Montgomery/GENE 常数**（`include/inlines.h:493-504`、`modpn/src/FMUL.c:211-233`）：

```
p        = 469762049
npow     = 26          # v2(p-1)，最大 FFT 2^26
c        = 7           # (p-1)>>26
rpow     = 29          # ceil_log2(p)
r        = 67108863    # 2^29 mod p = 2^29 - p
rnpow    = 3           # rpow - npow
Base_Rpow= 3
Base_Npow= 6
c_sft    = p-1         # c << npow
N2_Rpow  = 23
Rmask    = 2^29-1
```

**建议 Zym 自带的 NTT 素数集**（标准、可验证；需在初始化时预计算原根/逆元）：

| p | 位宽 | v2(p−1) | 最大 FFT | 适用 |
|---|---:|---:|---:|---|
| 998244353 | 30 | 23 | 2^23 | u32 素域，常用 |
| 1004535809 | 30 | 21 | 2^21 | u32 素域 |
| 469762049 | 29 | 26 | 2^26 | u32 素域，CUMODP 默认 |
| 167772161 | 28 | 25 | 2^25 | u32 素域 |
| 754974721 | 30 | 24 | 2^24 | u32 素域 |
| 1224736769 | 31 | 24 | 2^24 | 需要 31-bit 容器/64-bit 中间积 |

> WGSL 基线没有 `u64`，`a*b mod p` 需要 16-bit limb 分解；因此 **p 选 30-bit 以下**、用 4 次 `u32` 乘法或 `packed_4x8_integer_dot_product` 扩展。不要直接照搬 CUMODP 的 `double` 倒数商——WGSL 基线只有 `f32`，无法精确表示 60-bit 乘积。

### 4.4 SymPy 启发式阈值（CPU 规则引擎）

| 用途 | 值 | 来源 |
|---|---|---|
| 三角幂改写上限 | 4 | `fu.py:357,378,1353,1386,1451` |
| 特殊角分母集 | {1,2,3,4,6} | `fu.py:288` |
| Fu 最终候选数 | 4 | `fu.py:1665` |
| RL1/RL2 层数 | 8 / 4 分支 | `fu.py:1562,1570-1575` |
| `simplify` 膨胀比 | 1.7 | `simplify.py:445,791` |
| trigsimp 模式数 | 15+6+12+12=45 | `trigsimp.py:870-939` |
| `count_ops` 权重 | Int=0, Pow=1, Add/Mul=n−1, DIV/NEG/SUB=1, EXP=1 | `core/function.py:3364-3435` |
| biquadratic 捷径 | 2 方程、2 生成元、deg≤2 | `polysys.py:91-98` |
| 零维判据 | `len(basis)>=len(gens)` 且有单变量基 | `polysys.py:304-316` |
| heurisch 重试 | 3 | `heurisch.py:296` |
| manual 递归深度 | 100 | `manualintegrate.py:3819` |
| Risch case 数 | 6 | `risch.py:938-955` |
| `@cacheit` 容量 | 1000 | `core/cache.py:129-149` |

---

## 5. 架构决策记录（ADR）

| # | 决策 | 理由 | 证据 |
|---|---|---|---|
| 1 | Node 固定 8 B POD + 独立 children 数组 | GPU 带宽、cache line、零序列化 | alkahest 72 B 反例；Symbolica 24 B 但每 Atom 一分配 |
| 2 | `ExprId=u32`，region 级回收 | GPU buffer 用 u32；避免 generation 位开销 | alkahest 的 4 B ExprId 可复用；但要加 region |
| 3 | Eager 规范化 + Hash Consing | 判等 O(1)、CSE 免费、DAG 共享 | SymEngine 的 eager 但无 consing；alkahest 的 eager+consing |
| 4 | 规范序按内容哈希，不按 ID | 跨进程/跨设备可复现 | alkahest 按 ExprId 的反例（`pool.rs:830-855`） |
| 5 | 系数 8 B tagged + BigInt 侧表 | 小值零堆分配、GPU 可传 | FLINT fmpz 62-bit；gmpy2 无零拷贝 |
| 6 | 多项式统一 field 宽 + guard bit | 乘法=加法、比较=整数比较 | FLINT `representation.md:45-82` |
| 7 | 稀疏多项式排序数组 + heap/radix | 连续、SIMD/GPU 友好 | FLINT mpoly；CUMODP 稠密反例 |
| 8 | GPU 乘法用 pair→radix sort→reduce | 堆是串行控制流 | FLINT Johnson heap 只适合 CPU |
| 9 | 模算法 CPU 控流程、GPU 跑每素数内层 | 跨模依赖只有标量 | FLINT `solve_multi_mod_den.c:104-109` |
| 10 | 线代阈值照抄 FLINT；稀疏 AMD 作为差异化 | 阈值经过实战；FLINT 无稀疏 | `det.c:24-38`、`solve.c:23-30` |
| 11 | 匹配/规则/调度留 CPU；GPU 只批打分 | AC 回溯不适合 GPU | Symbolica AC 状态机；SymPy 规则 DAG |
| 12 | JIT 先扁平指令，后选后端 | 指令流是可移植核心 | Symbolica SSA；alkahest NumericProgram |

**明确不要做的五件事：**

1. **不要把 `mpz_t*` 放进 GPU buffer**：GMP 的 limb 所有权/指针不稳定；gmpy2 的零拷贝只有同类型 INCREF 和只读 limbs，不能跨设备。
2. **不要用稠密 C-Cube 表示稀疏多项式**：CUMODP 的 `SIZ=∏(deg_i+1)` 与项数无关，显存会被瞬间打爆（d=120 的子结果式链约 907 MiB）。
3. **不要在每个 kernel 后全同步**：CUMODP 114 次 `cudaThreadSynchronize`、254 次 `cudaMemcpy` 是性能杀手；WebGPU 用 command encoder 批量提交。
4. **不要用系统递归遍历深表达式**：SymEngine 的递归 Visitor 无深度上限；Zym 用显式栈。
5. **不要按 intern 历史排序**：alkahest 的 ExprId 序不可复现；Zym 用内容哈希。

---

## 6. 风险与待验证问题

| 风险 | 影响 | 缓解/验证 |
|---|---|---|
| WGSL 基线无 `u64`/`f64` | 30-bit 素域模乘需 16-bit limb 分解，性能未知 | 先做 u32 素域 NTT 微基准；对比 4×u32 乘 vs 可选扩展 |
| WebGPU workgroup 存储 ≥16 KiB | 大 tile/FFT stage 受限 | radix-2^r + 多次 dispatch；用 `override` 特化 |
| GPU 稀疏乘法输出爆炸 | 临时内存 O(ℓ_Bℓ_C) | 分块 + 阈值 + 稀疏度预测；小规模回 CPU heap |
| Hash Consing 锁竞争 | 多线程 intern 成瓶颈 | 4–64 分片；读锁快路径；可选 lock-free CAS |
| 节点 8 B 表达力不足 | 大 arity/大系数需侧表 | `BIG_ARITY` 侧表；系数 child[0]/侧表；压测 |
| BigInt 任意精度无法 GPU 化 | 大整数 GCD/线代只能 CPU | 模算法投影；GPU 只跑 Z_p |
| 模式匹配规则爆炸 | 启发式化简慢 | discrimination net + 规则 DAG + 代价剪枝 |
| WGSL 精度/一致性 | 数值结果与 CPU 不一致 | 只用整数 Z_p 做精确核；浮点核标注容差 |
| 缺少基准 | 阈值全是 FLINT 的 CPU 经验 | 建立 Zym microbench：intern、mul、NTT、LU、GCD |

**未解问题：**

- Symbolica `sizeof(Atom)` 是 24 还是 32 B（niche 优化）未编译确认；不影响 Zym 设计，但引用时需标 [推断]。
- FLINT `gr_mpoly` 是否走 Montgomery 未展开；不影响 mpoly 主路径。
- CUMODP 的 `BigPrimeFieldFFT_3/4` 大素数本身未在源码给出，无法反推。
- alkahest 的 `ExprData/Node` 大小未编译验证；56/72/80 B 是 ABI 推算。
- 所有 GPU 性能数字均为静态/带宽模型，需在目标 adapter 上实测。

---

## 7. 实施路线（建议）

**P0 — 地基（1–2 周）**

- `Node8` + `children: Vec<u32>` + 分块 arena。
- 分片 Hash Consing（先 RwLock，后压测 lock-free）。
- Eager 规范化：Add/Mul flatten/sort/merge；内容哈希；规范序。
- 显式栈遍历 + 深度上限。
- 基准：intern 吞吐、节点/cache miss、Add/Mul 分配次数。

**P1 — 系数与多项式（2–4 周）**

- `Coeff8` tagged + BigInt limb arena；`i64/i128` 快路径；demote。
- `nmod_t` 等价物 + 预计算逆元；`Z_p` 向量。
- mpoly：统一 field 宽 + guard bit；单字 `u64` 快路径；多字回退。
- CPU：Johnson heap、array、dense Kronecker；与 FLINT 对拍正确性/性能。

**P2 — GPU 内核（2–4 周）**

- WGSL：u32 素域 NTT/Stockham（批量）、pointwise、radix sort、segmented reduce。
- 批量 `nmod_mat` 乘/LU 内层；主元 CPU。
- 基准：带宽/占用/与 CPU 对比；确定 GPU 阈值。

**P3 — 模算法（3–6 周）**

- 多模 GCD：Brown/Hensel/Zippel 的 CPU 控制流；GPU 每素数内层。
- 线代：Bareiss/fflu/多模/Dixon 决策树；CRT/有理重构/证书。
- 与 FLINT 对拍：随机多项式/矩阵，检查因子/解/证书。

**P4 — 规则与 JIT（3–6 周）**

- 规则 DAG + discrimination net + AC 匹配。
- 扁平指令数组 + CSE/CPE。
- 解释器 → Cranelift →（可选）LLVM → WGSL 求值。
- 移植 SymPy Fu/trigsimp 规则表与代价函数；对拍输出。

**P5 — 稀疏线代与差异化（持续）**

- CSR/CSC + AMD/Markowitz；符号分解 + 数值多模。
- 电路 MNA/状态方程基准；与 SymEngine/FLINT 对比 fill-in 和耗时。

---

## 附录 A：源码索引（承重证据）

| 主题 | 文件:行 |
|---|---|
| FLINT fmpz tag | `src/flint.h.in:450-478` |
| FLINT nmod 预计算 | `src/ulong_extras/preinvert_limb.c:45-56`；`src/nmod.h:166-181` |
| FLINT mpoly 打包 | `doc/src/algorithms/multivariate/representation.md:45-110`；`src/mpoly.h:233-419` |
| FLINT Johnson/array/dense | `src/fmpz_mpoly/mul.c`；`mul_johnson.c`；`mul_array.c`；`mul_dense.c` |
| FLINT fft_small 素数 | `src/fft_small/mpn_mul.c:69-79` |
| FLINT 矩阵阈值 | `src/fmpz_mat/det.c:24-38`；`solve.c:23-30` |
| FLINT Zippel | `src/nmod_mpoly_factor/gcd_zippel.c:344-441` |
| FLINT Brown | `src/fmpz_mpoly_factor/gcd_brown.c:132-257` |
| FLINT 多模并行 | `src/fmpz_mat/solve_multi_mod_den.c:104-109` |
| CUMODP 默认素数 | `include/primesFFT.h:32-85`；`modpn/src/CONSTANTS.c:36-48` |
| CUMODP 批量 Stockham | `src/list_stockham.cu:595-630` |
| CUMODP 子结果式 | `src/subres.cu:399-445`；`src/subres_p.cu:404-441` |
| SymEngine Add/Mul | `symengine/add.h:26-43`；`symengine/mul.h:73-84` |
| SymEngine 引用计数 | `symengine/symengine_rcp.h:338-342` |
| SymEngine 矩阵 | `symengine/dense_matrix.cpp:1727-1748,1904-1911` |
| Symbolica Atom | `src/atom.rs:3244-3259`；`src/atom/representation.rs:38-77` |
| Symbolica 匹配器 | `src/id.rs:5548-5566,5865-6249` |
| Symbolica 求值/CSE | `src/evaluate/evaluator.rs:821-1120` |
| SymPy Fu | `sympy/simplify/fu.py:1648-1666` |
| SymPy count_ops | `sympy/core/function.py:3364-3435` |
| SymPy solve 路由 | `sympy/solvers/solvers.py:1414-1745,2219-2236` |
| SymPy 积分阶梯 | `sympy/integrals/integrals.py:1178-1395` |
| gmpy2 对象布局 | `src/gmpy2.h:122-151` |
| gmpy2 缓存 | `src/gmpy2.c:104-140`；`src/gmpy2_cache.c:43-47,182-199` |
| alkahest ExprPool | `alkahest-core/src/kernel/pool.rs:110-200` |
| alkahest ExprData | `alkahest-core/src/kernel/expr.rs:214-276` |
| alkahest JIT/GPU | `alkahest-core/src/jit/{mod,nvptx}.rs`；`poly/groebner/cuda.rs:447-540` |

## 附录 B：报告清单

| 报告 | 内容 |
|---|---|
| [`01-symbolica.md`](01-symbolica.md) | Atom 字节树、State、AC 匹配、求值/CSE、SymJIT/CUDA、Wasm 大数 |
| [`02-flint-core.md`](02-flint-core.md) | fmpz/nmod、mpoly 打包、Johnson/array/dense、fft/fft_small、常数表 |
| [`03-flint-modular.md`](03-flint-modular.md) | Zippel/Brown/Hensel、Bareiss/Dixon/多模、矩阵阈值、GPU 切分 |
| [`04-cumodp.md`](04-cumodp.md) | GPU NTT、子结果式链、Kronecker、传输/同步、wgpu 映射 |
| [`05-symengine.md`](05-symengine.md) | Basic 布局、Add/Mul 规范化、RCP、Visitor、矩阵/级数、CSE/LLVM |
| [`06-sympy.md`](06-sympy.md) | Fu/trigsimp 规则图、count_ops、solve 路由、积分阶梯、GPU 规则分类 |
| [`07-gmpy2.md`](07-gmpy2.md) | C-API 对象布局、对象池、转换/零拷贝、GMP 分配器、FFI 教训 |
| [`08-alkahest.md`](08-alkahest.md) | ExprPool/Hash Consing、零拷贝真相、e-graph、JIT/MLIR/NVPTX |
