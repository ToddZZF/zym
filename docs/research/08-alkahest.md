# Alkahest (v3.14.0, 343b986) — 表达式 Arena、零拷贝、简化引擎与 GPU/MLIR 代码生成

> 调研对象：`/home/todd/Code/alkahest`，workspace 版本 3.14.0，commit `343b986`（`git describe` = `v3.14.0`）。
> 方法：静态阅读；未修改源码；未运行构建。环境内没有 Rust 工具链（`rustc`/`cargo` 不存在），因此所有 `size_of` 均为按 ABI 的静态推算，已标 `[推断]`。

## 0. 结论摘要（TL;DR）

1. **`ExprPool` 的精确结构**是 `boxcar::Vec<Node>`（无锁、append-only、分块、引用稳定）+ 分片 `RwLock<hashbrown::HashTable<Slot>>`。节点读取无锁；但 **intern 命中也要拿分片读锁**，未命中拿写锁并在锁内二次探测、锁内 push 和写槽位（`alkahest-core/src/kernel/pool.rs:179-199`）。
2. **`Node` 不是 8 字节**：`ExprData` 是 14 变体的 owning enum，最大 payload 是 `Func{String, Vec}` 的 48 B，静态推算 `ExprData = 56 B`、`Node = 72 B`、`boxcar::Entry<Node> = 80 B`（`[推断]`，见 §2）。文档里的 “114/115 B/node” 和 “~200 B/node” 都是 **RSS 实测/规划值**，不是结构体大小（`CHANGELOG.md:789`、`README.md:350`、`ARCHITECTURE.md:31`）。
3. **没有 “相对偏移量的零拷贝反序列化”**。`ALKP`（整池）和 `ALKD`（单表达式 DAG）都是 `read_u8/read_u32/read_str` 逐字段解析 + 逐节点 `intern` 的格式；`ALKD` 只是把可达节点重编号为 0..n、子节点在前，读取仍要分配、哈希、重建索引（`pool_persist.rs:20-53, 609-656, 739-830`）。把表达式搬出 pool 的 `ExprSnapshot` 甚至是 `HashMap<ExprId, ExprData>` 深拷贝（`jit/mod.rs:1843-1880`）。
4. 真正被称为 “zero-copy” 的只有 **Python ↔ 已编译函数之间的 f64 数组**：`__array_interface__` 取地址后原地读写（`alkahest-py/src/lib.rs:13410-13550`），以及 DLPack 输入（`python/alkahest/_dlpack.py:111-140`）。这与表达式 DAG 无关。
5. **Hash-consing**：`intern` 只做 `ExprData` 的一次 64 位哈希（foldhash fast，每 pool 随机种子）；索引槽只存 `{id: u32, hash32: u32}` 共 8 B；表增长只重排 32 位哈希，不重哈希节点。分片数 = `(cores*4).next_power_of_two().clamp(4,64)`，无 `parallel` 时 1 片；每片 `repr(align(128))`（`pool.rs:85-130`）。
6. **规范化是 Eager、构造期完成的**：`Rational(n/1)→Integer(n)`、单参数 `Add/Mul` 折叠、空 `Add→0`、空 `Mul→1`、`-0/NaN` 取正号；`Add/Mul` 子节点按 **原始 `ExprId` 排序**，因此规范序依赖 intern 历史，不是稳定的内容序（`pool.rs:339-377, 830-855`）。
7. **规则引擎**：自底向上、按节点 memo 的定值点循环，默认最多 100 轮整树 pass；每条规则按 `NodeKinds` 位掩码过滤，命中后从第一条规则重新开始；模式规则用 discrimination net 把 O(规则数) 降到 O(同 head 规则数)（`engine.rs:17-49, 118-157`；`discrimination_net.rs:1-6`）。
8. **egglog e-graph**：因为 alkahest 是 n-ary `Add/Mul` 而 egglog 是固定 arity，编码时左折叠成二叉、提取后展平；不加结合律规则以免 AC 爆炸；调度分 shrink 5 / explore 3 / const-fold 3 轮，`node_limit` 默认 `None`（`egraph.rs:1-45, 533-727, 1661-1673`）。colored e-graph 是独立原生实现，`MAX_ROUNDS=16`，其 `congruent_partner` 对每个节点扫描整个节点集，复杂度 O(n²)（`colored_egraph.rs:243-310`）。
9. **并行**：`simplify_par` 只在 `Add/Mul` arity ≥ 4 时 fork-join，memo 是 `DashMap`；`simplify_redex` 按 DAG 高度分层、每层 `par_iter`，memo 是 `Vec<AtomicU32>`；`simplify_auto` 按平均层宽 ≥ 8.0 且 worker ≥ 8 选 fork-join（`parallel.rs:62`；`redex.rs:1-80`；`dispatch.rs:45-54`）。
10. **GPU/MLIR 的真实边界**：`alkahest-mlir` 只发 **文本 MLIR**（`arith+math` / `stablehlo` / `llvm` 三个 stage），没有 `gpu`/`linalg`/`memref`/workgroup/shared memory；GPU 路径完全绕开 MLIR，由 inkwell 直接发 NVPTX，`sm_86` 硬编码、每点一线程、block=256、shared=0、f64 标量（`alkahest-mlir/src/lib.rs:10-42`；`jit/nvptx.rs:228-243, 392-480, 930-936`）。GPU Gröbner 每消一个 pivot 列都做一次整矩阵 D2H/H2D，是典型反例（`poly/groebner/cuda.rs:447-540`）。

## 1. 版本、源码地图与依赖

### 1.1 规模与目录

- Rust workspace：`alkahest-core`（包名 `alkahest-cas`）、`alkahest-mlir`、`alkahest-py`、`examples/rust_quickstart`（`Cargo.toml:1-4`）。
- 代码量：`alkahest-core/src` 485 个 `.rs`、411 598 行；`alkahest-py/src` 37 921 行；`alkahest-mlir/src` 2 024 行；`vendor/egglog` 42 个文件 16 093 行。整个仓库 584 个 `.rs`、473 973 行（含测试与 vendored egglog）。
- 关键目录：`kernel/`（表达式 DAG/ExprPool）、`simplify/`（规则引擎 + egglog + colored e-graph）、`jit/`（interpreter/Cranelift/LLVM/NVPTX）、`poly/`（UniPoly/MultiPoly/Gröbner）、`matrix/`（符号矩阵/线代/标准形）、`stablehlo/`（StableHLO 文本发射）、`flint/`（FLINT/Arb FFI）。

### 1.2 外部依赖（与本题相关）

| 依赖 | 版本/来源 | 作用 | 证据 |
|---|---|---|---|
| `rug` / `gmp-mpfr-sys` | rug 1，GMP/MPFR | `BigInt/BigRat/BigFloat` 原子 | `alkahest-core/Cargo.toml:83-99` |
| FLINT | 系统库，**强制**；`flint3` 只选 API 版本 | dense `fmpz_poly`、稀疏 `fmpz_mpoly`、factor/GCD/resultant、`fmpz_mat` | `alkahest-core/Cargo.toml:59-68` |
| `boxcar` | 0.2.14 | 无锁 append-only 分块 Vec | `alkahest-core/Cargo.toml:115`；`Cargo.lock:199-202` |
| `hashbrown` | 0.17.1，`default-features=false` | intern 索引 `HashTable<Slot>` | `alkahest-core/Cargo.toml:116-121`；`Cargo.lock:906-909` |
| `foldhash` | 0.2 | 每 pool 随机种子的快速哈希 | `alkahest-core/Cargo.toml:122-124`；`pool.rs:141` |
| `egglog` | 0.4，vendored 到 `vendor/egglog` | e-graph 后端（`egraph` feature） | `Cargo.toml:15-20`；`alkahest-core/Cargo.toml:104` |
| `inkwell` / LLVM 21 | `jit` feature | LLVM/ NVPTX 代码生成 | `alkahest-core/Cargo.toml:105` |
| Cranelift | 0.132 | 纯 Rust JIT（默认 wheel） | `alkahest-core/Cargo.toml:106-110` |
| `cudarc` | 0.19 | CUDA driver/NVRTC/PTX 加载 | `alkahest-core/Cargo.toml:113` |
| `rayon` + `dashmap` | `parallel` feature | 简化/批量求值/Gröbner 并行 | `alkahest-core/Cargo.toml:58, 111-112` |
| `wide` | 0.7 | 唯一显式 SIMD：Horner 4 路 f64 | `horner.rs:132-155` |

**没有 wgpu/WebGPU/SPIR-V/WGSL**：全仓库搜索 `wgpu|WebGPU|shader|SPIR-V|spirv` 只命中无关词；Alkahest 的 GPU 是 CUDA/NVPTX only。

### 1.3 本次实际阅读的文件（关键范围）

| 文件 | 阅读范围 | 用途 |
|---|---|---|
| `alkahest-core/src/kernel/{pool,expr,domain,depth,pool_persist,expr_props}.rs` | pool 1–980；expr 1–280；depth 1–270；pool_persist 1–860 | ExprPool/Node/ExprData/ALKP/ALKD |
| `alkahest-core/src/simplify/{engine,rules,rulesets,discrimination_net}.rs` | 关键段 | 规则引擎/掩码/AC 匹配 |
| `alkahest-core/src/simplify/{parallel,redex,dispatch,stack}.rs` | parallel 1–200；redex 1–200；dispatch 1–120；stack 40–110 | 并行策略/栈分段 |
| `alkahest-core/src/simplify/{egraph,colored_egraph,full}.rs` | 关键段 | egglog/colored e-graph/后处理 |
| `alkahest-core/src/eval/program.rs`；`alkahest-core/src/jit/{mod,cranelift_backend,nvptx,cache}.rs` | program 1–600；jit 关键段 | NumericProgram/slot/CSE/JIT/NVPTX |
| `alkahest-core/src/poly/{unipoly,multipoly,exponent}.rs`；`poly/groebner/{ideal,modp,multimodular,cuda}.rs` | 关键段 | 多项式/Gröbner/GPU |
| `alkahest-core/src/matrix/{mod,zero_test,normal_form,linear_algebra}.rs`；`flint/{ffi,poly,mpoly,mat,integer}.rs` | 关键段 | 矩阵/FLINT ABI 边界 |
| `alkahest-core/src/budget/{mod,memory}.rs`；`alkahest-core/src/horner.rs` | 关键段；horner 100–160 | 预算常数/唯一显式 SIMD |
| `alkahest-mlir/src/{lib,lower,ops}.rs`；`alkahest-core/src/stablehlo/mod.rs` | 关键段 | MLIR lowering |
| `alkahest-py/src/lib.rs`；`python/alkahest/{_pickle,_dlpack}.py` | 关键段 | PyO3/pickle/batch/DLPack |
| `ARCHITECTURE.md`, `README.md`, `ROADMAP.md`, `BENCHMARKS.md`, `docs/mdbook/src/{kernel,budgets,gpu,codegen,interop}.md`, `docs/rfcs/0001-*.md`, `CHANGELOG.md` | 相关段 | 官方口径/实测数字 |

## 2. 字节级内存布局

### 2.1 `ExprId` 与索引槽 `Slot`

`ExprId` 只有一个 `u32` 字段，`Copy`、无 lifetime、无 pool 标识：

```
ExprId (4 B, align 4)
byte 0                     3
+---------------------------+
| u32 node index            |
+---------------------------+
```
证据：`alkahest-core/src/kernel/expr.rs:5-7`。

索引槽 `Slot` 是 id + 低 32 位哈希：

```
Slot (8 B, align 4)
0            3 4            7
+--------------+--------------+
| id: u32      | hash32: u32  |
+--------------+--------------+
```
证据：`pool.rs:85-89`。槽里**不存 ExprData**，探测时拿槽的 id 回指 `nodes[id]` 比较（`pool.rs:174`）。

### 2.2 `ExprData`：14 变体、拥有堆内存的 enum

定义：`alkahest-core/src/kernel/expr.rs:214-276`。原子类型：

- `BigInt(pub rug::Integer)`：`expr.rs:21-22`
- `BigRat(pub rug::Rational)`：`expr.rs:47-48`
- `BigFloat { inner: rug::Float, prec: u32 }`：`expr.rs:77-81`
- `Domain` 6 变体：`domain.rs:3-11`

64 位 Linux 上 GMP/MPFR 的 ABI 大小（GMP `mpz_t` 16 B、`mpq_t` 32 B，MPFR `mpfr_t` 32 B；本机无 C 编译器，未能用 `sizeof` 实测，标 `[推断]`）：

| 变体 | payload 字段 | payload B | 是否堆拥有 |
|---|---|---:|---|
| `Symbol` | `String(24) + Domain(1) + bool(1)` | 32（含 padding） | 是（名字） |
| `Integer` | `BigInt(16)` | 16 | 是（limbs） |
| `Rational` | `BigRat(32)` | 32 | 是（两组 limbs） |
| `Float` | `BigFloat(40)` | 40 | 是（尾数 limbs） |
| `Add` | `Vec<ExprId>(24)` | 24 | 是（子节点数组） |
| `Mul` | `Vec<ExprId>(24)` | 24 | 是 |
| `Pow` | `{base, exp}` 8 | 8 | 否 |
| `Func` | `String(24) + Vec(24)` | 48 | 是（名字 + 参数） |
| `Piecewise` | `Vec<(ExprId,ExprId)>(24) + ExprId(4)` | 32 | 是 |
| `Predicate` | `PredicateKind(1) + Vec(24)` | 32 | 是 |
| `Forall/Exists` | 2×ExprId | 8 | 否 |
| `BigO` | ExprId | 4 | 否 |
| `RootSum` | 3×ExprId | 12 | 否 |

Rust `repr(Rust)` 的多变体 enum 需要一个判别 tag。按 rustc 当前的“tag 作为独立字段、不复用变体内部 padding”的布局算法，最大 variant 是 `Func` 48 B，加 tag 后为 56 B：

```
ExprData (56 B, align 8)  [推断]
0        7 8                                              55
+----------+-----------------------------------------------+
| tag u8   | payload / padding (最大 48 B: Func 的 24+24)    |
+----------+-----------------------------------------------+
```

**注意**：若未来 rustc 把判别值塞进 `BigFloat` 尾部 4 B padding，则可能为 48 B；但 `Func` 的 48 B payload 没有空洞，仍需 tag，因此 56 B 是最合理值。这个不确定性只影响 `Node` 是 64 还是 72 B，不影响其余结论。

### 2.3 `Node`：72 B，含 depth 与 5 个标志/原子

`Node` 定义在 `pool.rs:212-256`，字段：

| 字段 | 类型 | 作用 | 行号 |
|---|---|---|---|
| `data` | `ExprData` | 结构内容 | 213 |
| `mult_commutative` | `bool` | 子树是否乘性交换 | 220 |
| `depth` | `u32` | 最长根到叶路径，叶=1，饱和 | 232 |
| `static_domain_fact` | `bool` | 子树是否含 Positive/NonZero 符号 | 240 |
| `non_finite` | `bool` | 子树是否含 ∞/非有限 Float | 245 |
| `zero_flags` | `AtomicU8` | 零和筛查位 `ZF_*`，可后置 `ZF_CLEAN` | 250, 260-274 |
| `zero_screen` | `AtomicU64` | 子树 f64 伪值 memo，`SCREEN_UNKNOWN/NONE` 哨兵 | 255, 273-274 |

按声明顺序、64 位：

```
Node (72 B, align 8)  [推断]
0                          55 56       59 60 61 62 63 64               71
+----------------------------+-----------+--+--+--+--+-----------------+
| ExprData data (56 B)       | depth u32 |MC|SD|NF|ZF| zero_screen u64 |
+----------------------------+-----------+--+--+--+--+-----------------+
                              ^ mult_commutative
                                 ^ static_domain_fact
                                    ^ non_finite
                                       ^ zero_flags (AtomicU8)
```

即使 rustc 为最小 padding 重排字段，总量也是 56+4+4+8=72。**`ExprData=48` 的替代情形则是 48+4+4+8=64 B。**

**缓存行影响**：64 B 缓存行下，72 B 节点平均跨 **1.125 条缓存行**；每 8 个节点跨 9 行。这是 Zym “8 B/节点” 目标的 9 倍。

### 2.4 `boxcar::Vec` 的分块与每槽开销

Alkahest 只依赖其行为；这里引 **upstream boxcar v0.2.14 源码**（`Cargo.lock:199-202` 锁定版本）：

- `Vec<T>` 字段：`inflight: AtomicUsize`、`buckets: Buckets<Entry<T>, BUCKETS>`、`count: AtomicUsize`（`boxcar v0.2.14 src/vec/raw.rs:13-29`）。
- `BUCKETS = buckets_for_index_bits(usize::BITS - 1)` → 64 位下 **58 个 bucket**（`raw.rs:396`；`buckets.rs:884-899`）。
- 跳过最小的 5 个 bucket，因此第一块容量 **2^5=32**，随后 64、128、…、2^62（`buckets.rs:603-608, 846-871`；`raw.rs:24`）。
- 每槽 `Entry<T> { active: AtomicBool, slot: UnsafeCell<MaybeUninit<T>> }`（`raw.rs:305-312`）。对齐到 `T` 的 8 B 后，`Entry<Node>` = 1 B flag + 7 B padding + 72 B Node = **80 B**（`[推断]`）。
- `Vec` 结构体内联 58 个 `AtomicPtr`：8 + 58×8 + 8 = **480 B**（`[推断]`；bucket 数组不额外堆分配，源码注释明确 “bucket array is stored inline”，`src/vec/mod.rs:50-55`）。
- 读取：`get(index)` 先算 bucket、原子 load 指针、再 `active` Acquire；**无锁**（`raw.rs:75-91`）。写入：`fetch_add(inflight)` 取唯一 index，首次触达 bucket 时 zeroed 分配，写值后 `active` Release（`raw.rs:140-216`）。`len()` 用 `count`（`raw.rs:67-72`），不是 `inflight`，所以并发 push 进行中可能短暂出现 `get` 为 `None` 的“洞”。

### 2.5 intern 索引：分片数、锁与哈希

`PoolIndex`（`pool.rs:124-130`）：

- `shards: Box<[Shard]>`，`Shard` 是 `#[repr(align(128))] RwLock<HashTable<Slot>>`（`pool.rs:102-103`）。128 B 对齐让每把锁独占 2 条缓存行，避免相邻分片锁字互相争用。
- `shard_count()`：`parallel` 下 `(available_parallelism()*4).next_power_of_two().clamp(4,64)`，进程内 `OnceLock` 缓存；无 `parallel` 时 **1**（`pool.rs:109-122`）。例：1 核→4，4 核→16，8 核→32，16/32 核→64。
- `shard_shift = 64 - n.trailing_zeros()`；分片用哈希**高**位（`hash >> shard_shift`），与 Slot 里存的**低 32**位不重叠（`pool.rs:126-128, 140, 169-172`）。
- 哈希：`foldhash::fast::RandomState::default()`，每 pool 随机种子；`self.seed.hash_one(&data)` 得 64 位，取低 32 存槽（`pool.rs:141, 152-153, 169`）。每节点每次 intern 只哈希一次。
- hashbrown 的 64 位表哈希由 `slot_hash(h32) = h32 | (h32<<32)` 复制高低半得到，使 control byte（高 7 位）与 bucket index（低位）都拿到混合输入（`pool.rs:91-98`）。
- 语义：**哈希位从不决定相等**；32 位碰撞会落到 `nodes[s.id].data == data` 的深比较（`pool.rs:174`），因此不会错误合并。
- 扩容：`HashTable` 只重排 Slot 的 32 位 hash，不访问/重哈希 Node（`pool.rs:69-71`）。

**关键并发细节**：命中路径是 `lock.read()...find(...)`，未命中是 `lock.write()` 后**再 find 一次**，然后才 `make(data)`（在写锁内），再 `insert_unique`（`pool.rs:179-199`）。所以：
- 相同值的并发 intern 会在同一分片的写锁上串行化；`make` 至多执行一次/不同值（注释 `pool.rs:61-67`）。
- 普通读取节点（`with/get/len`）无锁；但 **intern 命中不是无锁**，有一次 `RwLock` 读锁原子操作。

### 2.6 为什么 “约 200 B/node” 与 “114 B/node” 不矛盾

静态下限（`[推断]`，64 位）：

| 组成 | 字节 | 证据 |
|---|---:|---|
| `boxcar::Entry<Node>`（active + padding + Node） | 80 | boxcar `raw.rs:305-312` + §2.3 |
| intern 索引 Slot 摊销（8 B / 0.875 装载率，另加 1 B control） | ≈ 10 | `pool.rs:85-89`；hashbrown 默认 7/8 装载率 `[推断]` |
| **无堆子对象的叶节点下限** | **≈ 90** | 上两行之和 |
| `Add/Mul` 的子节点数组 | 4·arity B 堆 + 分配器取整（通常 ≥16 B） | `ExprData::Add(Vec<ExprId>)` |
| `Symbol` 名字、`Integer/Rational/Float` 的 limb 数组 | ≥8–32 B 堆/节点 | GMP/MPFR |
| 最后一个未满 bucket 的 slack | 最坏 < 一个 bucket | boxcar 分块 |

实测：3.8 的 release 记录 “resident memory per pool node **225 → 114 bytes**”（`CHANGELOG.md:789`）；文档给用户的规划值是 **115 B**（`README.md:350`、`docs/mdbook/src/kernel.md:107`），另一处给 **~200 B**（`ARCHITECTURE.md:31`、`docs/mdbook/src/budgets.md:415`、`CHANGELOG.md:6740`）。114 是优化后实测，200 是含更重节点/索引/分配器抖动的保守规划值。**两者都不是 `sizeof(Node)`**；`sizeof(Node)` 是 72（或 64）B。

### 2.7 `Add/Mul` 的扁平化与“按 ExprId 排序”的规范序

- `add`：先 `flatten_assoc(args, false)` 递归拼接嵌套 `Add`，再 `args.sort_unstable()`（按 `ExprId` 的 u32），再 `intern(Add(args))`（`pool.rs:830-840`）。
- `mul`：同样拼接 `Mul`；仅当所有子树的 `mult_commutative` 为真时才排序，否则保留顺序（非交换代数 V3-2）（`pool.rs:842-855`；`expr_props.rs:12-18`）。
- 拼接有上限 `MAX_FLAT_ARITY = 131_072`；超过则**放弃拼接**、返回嵌套节点（保持 `add/mul` 不可失败），注释说明测量到诚实最大 arity 50 001、失控从 32 768 起（`pool.rs:304-312, 759-828`）。
- 后果：`a+b` 与 `b+a` 共享同一 `ExprId`，但排序键是 **pool 内部分配的 id**，不是项的全序、也不是内容哈希。**同一表达式在不同 pool/不同构建顺序下会得到不同 id 顺序**；RFC 0001 也明确指出 `ExprId` 不是跨进程内容地址（`docs/rfcs/0001-incremental-merkle-pool.md:20-45`）。这是 Zym 若要跨 CPU/GPU 共享 arena 必须改掉的第一点。

### 2.8 序列化格式（ALKP/ALKD）：有局部索引，但没有零拷贝

`pool_persist.rs:20-53` 定义文件格式：

```
ALKP 文件头 (20 B)
0        3 4        7 8        11 12                          19
+----------+----------+-----------+----------------------------+
| "ALKP"   | u32 ver  | u32 flags | u64 node_count             |
+----------+----------+-----------+----------------------------+
NodeCount × TaggedNode（tag u8 + 变体字段，little-endian）
```

Tag 表（`pool_persist.rs:30-46, 339-419`）：

| tag | 节点 | 编码 |
|---:|---|---|
| 0 | Symbol | `domain:u8`, `commutative:u8`(≥v4), `len:u32`, UTF-8 name |
| 1/2/3 | Integer/Rational/Float | Integer: `len:u32`+base-10 ASCII；Rational: 分子/分母各 `len:u32`+ASCII；Float: `prec:u32`+`len:u32`+base-16 尾数 |
| 4/5 | Add/Mul | `arity:u32`, `u32` 子 id × arity |
| 6/7 | Pow/Func | Pow: `base:u32, exp:u32`；Func: `len:u32`+name+`arity:u32`+子 id × arity |
| 8/9 | Piecewise/Predicate | Piecewise: `n:u32`+`(cond,val)`×n+`default:u32`；Predicate: `kind:u8`+`arity:u32`+子 id×arity |
| 10/11/12/13 | Forall/Exists/BigO/RootSum | 各为 1–3 个 `u32` id（如 `var,body`；`inner`；`poly,var,body`） |

版本：写 v5，读 v1..v5（`pool_persist.rs:62-73, 610-618`）。`MIN_NODE_BYTES=5` 用于在解析前用剩余字节数拒绝伪造 node_count；`MAX_FILE_FLOAT_PREC=1<<24` 防止 `prec=u32::MAX` 预分配半 GB（`pool_persist.rs:195-199, 620-631`）。

**ALKD（单表达式 pickling）**：

```
"ALKD" | ver u32 | flags u32 | node_count u64
       | TaggedNode × n（可达节点，children-before-parents，重编号 0..n-1）
       | n_roots u32 | root_index u32 × n_roots
```
`dag_to_bytes` 用显式栈做后序 DFS，保证每个子引用是更早的局部索引（`pool_persist.rs:739-796`）。读取 `dag_from_bytes` 仍走 `read_body`：逐节点 `read_node` → `remap_children`（文件索引→pool id）→ `pool.add/mul/intern`（`pool_persist.rs:805-830, 609-656`）。因此：

- **有** “局部/相对索引”（文件内 0..n-1），但**没有** “相对偏移量的零拷贝反序列化”。
- 没有 mmap、没有指针修补、没有 `rkyv/zerocopy/bytemuck`、没有 Cap'n Proto/FlatBuffers/serde/bincode。全仓库搜索这些关键词，只命中 `vendor/egglog` 的 serde feature 和文档中的 `mmap` 字样。
- 读取需要：分配 `Vec<ExprId>`、分配 `ExprData` 的 Vec/String/大数、重新哈希、重新插索引；成本与节点数线性，且每个节点至少一次堆分配（对复合节点）。
- `docs/sphinx/api/core.rst:61` 声称 `open_persistent` 是 “mmap-backed persistent pool，drop 时 flush”，**与源码矛盾**：`pool_persist.rs:9-18` 明确写 “v1.0 scope: a versioned binary file (not a true mmap-backed arena)”，且 PyO3 只暴露 `save_to`/`load_from`，未找到 `open_persistent` 的 Python 绑定（`alkahest-py/src/lib.rs:2690-2739`）。这是**陈旧文档**，不能作为设计依据。

### 2.9 跨层数据传递的真实方式

| 边界 | 传递内容 | 机制 | 证据 |
|---|---|---|---|
| Rust 内部 PyO3 之前 | `ExprId` + `&ExprPool` | 直接内存引用，无序列化 | `jit/mod.rs:1-28` |
| Python ↔ Rust 表达式 | `PyExpr { id: ExprId, pool: Py<PyExprPool> }` | 每个 Python `Expr` 持有 pool 强引用；结构访问 `Expr.node()` 逐节点把 `ExprData` 克隆并转成 Python list/bigint | `alkahest-py/src/lib.rs:2747-2750, 2761-2860` |
| Python pickle | `Expr` 的可达 DAG | `dag_to_bytes` → `PyBytes` → `dag_from_bytes`（重新 intern） | `alkahest-py/src/lib.rs:2932-2942`；`python/alkahest/_pickle.py:1-60` |
| Python ↔ 已编译数值函数 | f64 输入/输出数组 | `__array_interface__` 取地址原地读写；或 `PyBuffer::to_vec` 批量拷贝；GIL 释放 | `alkahest-py/src/lib.rs:13410-13550, 13780-13869` |
| DLPack | CPU 数组 | `np.from_dlpack` → NumPy 视图（CPU 匹配 dtype 时零拷贝；CUDA 张量先到 host） | `python/alkahest/_dlpack.py:9-11, 111-140`；`docs/mdbook/src/interop.md:189-191` |
| MLIR | **文本字符串** | `String` 形式发 `module { func.func ... }`，无二进制/无内存 buffer | `alkahest-mlir/src/lib.rs:69-103` |
| JIT | `ExprId` | 同进程直接读 pool，然后 `topo_sort` 生成 IR | `jit/mod.rs:2081-2105` |
| GPU (NVPTX) | PTX 源字符串 + host 数组 | `compile_cuda` 发 PTX 字符串；launch 时 `clone_htod`/`clone_dtoh` | `jit/nvptx.rs:118-226, 930-936` |

`ExprSnapshot` 是“把表达式搬出 pool”的官方方式，但它是 `HashMap<ExprId, ExprData>` 的**深拷贝**，`ExprData` 仍含 String/Vec/bigint（`jit/mod.rs:1838-1880`）。因此它既不是布局无关的，也不是零拷贝的。

**结论（明确回答重点问题 2）**：Alkahest **没有** “相对偏移量的零拷贝反序列化”。它只有：
1. 文本/二进制重放格式（ALKP/ALKD），读取时重建；
2. 深拷贝快照（ExprSnapshot）；
3. 仅 f64 数组边界的零拷贝（NumPy/DLPack）。
如果 Zym 需要 mmap/GPU 共享 arena 的零拷贝，必须自己设计 POD 节点 + 相对 offset + 校验，而不能照抄这里。

## 3. 生命周期、不可变性与并发

### 3.1 分配/释放与“无 GC、无 refcount”

- 节点分配：`intern` 未命中时 `make_node(data)` 后 `boxcar::push`（`pool.rs:339-352`）。`make_node` 只从子节点读缓存标志，是 O(arity)（`pool.rs:381-396`）。
- 释放：**没有** `Drop for ExprPool` 的自定义逻辑，也没有 `clear/truncate/remove`；pool 被 drop 时字段自然析构：boxcar 逐 Entry `drop_in_place` 已激活值（boxcar `raw.rs:380-392`），HashTable/Slot 释放。节点内部堆（Vec/String/limbs）随之释放。
- 不可变性：`ExprData` 一旦 intern 不再修改；`Node` 中唯一可变的是两个原子（`zero_flags.fetch_or`、`zero_screen.store`，`pool.rs:459-498`）。因此任何已发布 `ExprId` 的内容终生不变。
- 引用计数：没有。`ExprId` 是纯 u32，不带 pool 指针、不带 generation、不带计数。池的所有权在 `ExprPool` 外部（Rust 调用者，或 Python 的 `Py<PyExprPool>`）。
- GC：没有。原因（`[推断]`，由结构决定）：DAG 大量共享，树形所有权不成立；若加 per-node refcount，需要 8 B/节点和每次构造/销毁的原子操作，且根集合不可知；实现选择了“整池 region 生命周期”，代价是不可回收。

**正确性风险**：`ExprId` 只在所属 pool 有意义，但类型上不绑定 pool。把 A pool 的 id 传给 B pool，若 id 在 B 范围内会**静默指向错误节点**；越界则在 `node()` 的 `.expect("ExprPool: ExprId out of range")` panic（`pool.rs:634-638`）。PyO3 层用 `same_pool!` 宏在构造入口检查（`alkahest-py/src/lib.rs:1088-1110` 等），Rust 层没有强制。

### 3.2 增长无界的证据

- 官方：`ARCHITECTURE.md:23-37`、`README.md:347-353`、`docs/mdbook/src/budgets.md:391-418`、`docs/mdbook/src/kernel.md:102-111`。
- 实测：20 000 次 `integrate`，共享 pool 1 992 B/call 线性增长；每轮新建 pool 0 B/call（`budgets.md:400-405`）。
- 时间平坦、内存 O(n)：同段落；失败模式是 OOM 而非变慢。
- 无法从 Python 观测：`PyExprPool` 没有 `__len__`/`stats`（`ARCHITECTURE.md:34`；PyO3 实现见 `alkahest-py/src/lib.rs:2337-2739`，未提供这两个方法）。

### 3.3 并发模型

| 操作 | 同步 | 证据 |
|---|---|---|
| `ExprPool::with/get/len` 读节点 | 无锁；boxcar `get` 一次原子 load + `active` Acquire | `pool.rs:51-54, 634-653`；boxcar `raw.rs:75-91` |
| `intern` 命中 | 分片 `RwLock` **读锁** + hashbrown find | `pool.rs:179-185` |
| `intern` 未命中 | 分片 `RwLock` **写锁** → 再 find → `make`（锁内）→ boxcar push → `insert_unique` | `pool.rs:186-199` |
| 两个线程 intern 同值 | 同分片写锁串行；第二个在 re-probe 命中，不会建重复节点 | `pool.rs:61-67, 186-198` |
| 读节点同时有人 append | 安全：boxcar 引用稳定，节点地址不迁移 | `pool.rs:51-54`；`ARCHITECTURE.md:23` |
| 索引扩容 | 每分片独立；只重排 32 位 hash | `pool.rs:69-71` |
| 缓存标志更新 | `AtomicU8::fetch_or` / `AtomicU64::store/load`，Relaxed | `pool.rs:459-498` |
| 预算 | 线程本地 `RefCell<Vec<Frame>>`（`STACK`）；取消标志进程级 `AtomicBool`（`CANCELLED`） | `budget/mod.rs:168, 297-321` |

注意 `Node` 的两个原子让 `Node` 不是 `Copy`，但 `Node: Send+Sync` 是编译器自动推断并用 const 断言强制的（`pool.rs:284-302`），不是 `unsafe impl`。

## 4. 规范化与核心算法

### 4.1 Eager 规范形（构造期，非完整化简）

`intern` 先调 `canonical_form`（`pool.rs:339-343, 356-377`）：

```text
canonical_form(data):
  Rational(r) if r.denom == 1        -> Integer(r.numer)
  Float(f) if f is ±0 or NaN and neg -> Float(abs(f))
  Add(args) if len <= 1              -> args[0] or Integer(0)
  Mul(args) if len <= 1              -> args[0] or Integer(1)
  otherwise                          -> data
```

复杂度：`Rational` 分母检查 O(1)（大数比较），`Add/Mul` 长度 O(1)。真正成本在 `flatten_assoc`（O(子节点数)）和排序（O(k log k)，k 为 flat arity）。

`add/mul` 是全库最热的两个构造器；它们不可失败，超过 `MAX_FLAT_ARITY` 时退回嵌套（`pool.rs:304-312, 794-826`）。

### 4.2 Hash-consing 伪代码（可直接实现的程度）

```text
intern(data):
  data = canonical_form(data)                 # O(1) / O(k)
  h64  = pool.seed.hash_one(data)             # 一次，O(payload)
  h32  = low32(h64)
  sh   = h64 >> (64 - log2(n_shards))         # 高位
  th   = h32 | (h32 << 32)                    # hashbrown 64-bit
  lock = shards[sh]
  if found = lock.read().find(th, s => s.hash==h32 && node[s.id].data == data):
      return ExprId(found.id)                 # 命中：读锁
  lock = lock.write()
  if found = lock.find(...): return ...       # 双检
  node = make_node(data)                      # O(arity)，读子节点的缓存标志
  id   = boxcar.push(node)                    # 无锁，O(1) 摊销
  lock.insert_unique(th, Slot{id, h32})
  return ExprId(id)
```

复杂度：命中 O(1) + 一次深比较（碰撞时）；未命中 O(payload) 哈希 + O(arity) 建节点 + O(1) 摊销 push + 索引插入。空间：Node 72 + Slot 8（摊销 ~10）+ 堆子对象。

### 4.3 规则引擎：定值点 + 掩码 + discrimination net

**主循环**（`engine.rs:118-157`）：

```text
apply_rules(expr):
  current = expr; firings = 0
  loop:
    firings += 1
    if firings % 64 == 0 and budget.check().is_err(): break
    kind = node_kind(current)
    for rule in rules:                    # 顺序固定
      if not rule.node_kinds().contains(kind): continue
      if let Some(next) = rule.apply(current): 
        log += step; current = next
        fired = true; break               # 命中后从第一条规则重启
    if not fired: break
  return current
```

最坏 O(firings × rules)。`SimplifyConfig::max_iterations=100` 是外层“整树 pass”上限（`engine.rs:17-49`）；内层每条规则自己到局部定值点。

**自底向上 + memo**（`engine.rs:181-232`）：`simplify_node` 先查 `IdMap<(ExprId, bool)>`（结果 + “settled” 标志）；递归简化子节点，再 `apply_rules`，最后写 memo。共享子表达式只简化一次。`settled` 的定义是“本次 pass 没改、无 log、所有子节点也 settled”，可在后续 pass 复用，避免确认 pass 重新跑全树。

**规则集合**：默认顺序是 `FlattenMul, FlattenAdd, MulZero, AddZero, MulOne, PowZero, PowOne, ConstFold, PrimitiveFold, SqrtInteger, SubSelf, DivSelf, CanonicalOrder, NegateAdd, SqrtEvenPower`，然后 `special_values`，可选 `ExpandPow/ExpandMul`，最后 `ZeroSum`（`engine.rs:56-100`）。规则 trait 只有 `name/apply/node_kinds`（`rules.rs:28-50`），`NodeKinds` 是 u16 位掩码（`rules.rs:33-78`）。

**模式规则**：`PatternRule { lhs: Pattern, rhs: ExprId }` + `PatternRuleSet` 的 `DiscriminationIndex`（`rulesets.rs:1026-1054`）。`PatternHead` 按根构造子分类（`Any/Add/Mul/Pow/Func(name)/Integer/Symbol(name)`），只试同 head 的规则（`discrimination_net.rs:12-30, 92-102`）。AC 匹配（`Add/Mul` 结合+交换）对子集分裂搜索，深度上限 `MAX_AC_DEPTH=6` 且候选分裂数按组合数计，因此大 n-ary 和/积的 AC 匹配是**有界搜索**，不是穷尽的（`pattern/matcher.rs:18-29`）。

### 4.4 egglog e-graph 的编码、调度与饱和

**为什么是字符串往返**：alkahest n-ary，egglog 固定 arity。编码器把 n-ary `Add/Mul` 左折叠成二叉，提取后 `flatten` 恢复 n-ary；不添加结合律/交换律规则，避免 AC 爆炸；交换律已在构造期排序（`egraph.rs:1-18`）。每个不同子表达式绑定一次，避免把共享 DAG 展开成指数树（`egraph.rs:196-220`）。

**不透明原子**：egglog datatype 只支持 `Num(i64), Var(String), Add, Mul, Pow, Sin, Cos, Exp, Log, Sqrt, Fn(String, Expr)`；其它（Rational/Float/大整数/n-ary Func/Piecewise/Predicate/Forall/Exists/RootSum/BigO）都替换成 `(Var "a<k>")`，侧表按 `ExprId` 映射回原节点（`egraph.rs:25-45, 58`）。符号也不按用户名字发射，统一用原子表，避免 `a0` 碰撞（`egraph.rs:39-45`）。

**调度**（`egraph.rs:533-727`，默认 `disjoint_schedule=true`）：

```text
lets: (let __n0 (Num ...)) ... (let __expr ...)
(run shrink-add 5)
(run shrink-mul 5)
(run shrink-pow 5)
(run const-fold 3)
(run explore-trig 3)
(run explore-log 3)
(run explore-mul 3)
(run shrink-add 5)
(run shrink-mul 5)
(run shrink-pow 5)
(run const-fold 3)
(extract __expr)
```

- 默认 `shrink_iters=5, explore_iters=3, const_fold_iters=3`（`egraph.rs:1661-1673`）。
- `node_limit` 默认 `None`；非 None 时在交给 egglog **之前**统计输入 DAG 的不同节点数并拒绝超限（`egraph.rs:1374-1391`）。原因：egglog 0.4 不暴露 per-run node cap；若按树展开，120 节点输入可生成 ~10^8 项（同段注释）。
- `iter_limit` 默认 None；非 None 时把每个 `(run rs n)` 的 n 夹到上限，而不是发 `set-option`（egglog 0.4 不认） （`egraph.rs:539-548`）。
- prelude（options/datatype/rulesets）只依赖 config，不依赖表达式；每线程 `RefCell<HashMap<String, EGraph>>` 缓存，容量 16（`egraph.rs:730-762`）。
- 提取：`egraph.get_extract_report()` 得到 `ExtractReport::Best { termdag, term, .. }`，再逐节点解码回 `ExprId`；TermDag 是 hash-consed，所以共享子项解码一次（`egraph.rs:775-850`）。
- 提取后 Rust 侧还有 `fold_numeric_pow → canonicalize_linear → apply_const_folds` 三段后处理，每段 O(n) 到局部定值点（`egraph.rs:1190-1310, 1395-1420`）。
- `_cost: &dyn EgraphCost` 参数**未使用**（`egraph.rs:1700-1705`）；实际提取偏好由 egglog 自身 best extraction 决定。这是 API 与实现的缺口。

**colored e-graph**（不依赖 egglog feature，`colored_egraph.rs:1-10`）：

- 每个 color 一个 `ColorUnionFind { parent: HashMap<ExprId,ExprId> }`；`ROOT_COLOR=0` 无条件，`CONTEXT_COLOR=1` 仅在假设下合并（`colored_egraph.rs:20-88`）。
- `union_root` 同时传播到 context；`union_context` 只改 context（`colored_egraph.rs:114-123`）。
- 重建：`rebuild_rec` 递归把子节点按 color 的 representative 规范化，再重新 `pool.add/mul/...`（`colored_egraph.rs:144-240`）。
- 一致性传播：`rebuild_congruence` 最多 `MAX_ROUNDS=16` 轮；每轮对每个节点调 `congruent_partner`，后者**线性扫描所有节点**并逐个比较算子/子节点（`colored_egraph.rs:243-310`）。因此最坏 O(16·n²·arity)。这是 Zym 不应照搬的部分。
- 规则是硬编码的 `ConditionalRule` 列表，`assumptions_satisfy` 用 `SideCondition`/`Domain` 的蕴含关系判断（`colored_egraph.rs:320-400`）。

### 4.5 并行阶段与策略选择

| 阶段 | 并行方式 | 粒度 | 证据 |
|---|---|---|---|
| `simplify_par` | Rayon fork-join | 仅 `Add/Mul` arity ≥ `PAR_THRESHOLD=4`；更小走顺序 | `parallel.rs:62, 160-200` |
| `simplify_par` memo | `DashMap<ExprId, ExprId>` | 每 pass 一张；允许重复计算 | `parallel.rs:64-65, 19-31` |
| `simplify_redex` | 按 DAG 高度分层，每层 `par_iter` | 任意节点类型；并行度=层宽 | `redex.rs:20-30, 178` |
| `simplify_redex` memo | `Vec<AtomicU32>`，按可达节点建表 | 无锁、单 relaxed load | `redex.rs:8-16, 166-180` |
| `simplify_auto` | 形状选择 | 平均层宽 ≥ `WIDTH_THRESHOLD=8.0` 且 worker ≥ 8 → fork-join；否则 level-scheduled | `dispatch.rs:41-54, 89-110` |
| 批量求值 | Rayon `par_chunks_mut` | `PAR_CHUNK=8192`；<2 chunks 走顺序 | `jit/mod.rs:596, 809-880` |
| 多模 Gröbner | Rayon batches | 第一个素数单独算，之后 `batch_width=clamp(threads,1,16)` 个素数并行，各自克隆 `MonoTable` | `multimodular.rs:640-680` |
| egglog / colored e-graph | **串行** | 无 Rayon 使用 | `egraph.rs`, `colored_egraph.rs` |

### 4.6 JIT / 解释器 / 代码生成

**三层选择**（`jit/mod.rs:1-28, 143-148, 1243-1270`）：

| 条件 | tier |
|---|---|
| `nodes <= INTERP_MAX_NODES(64)` 且 `expected_evals <= INTERP_MAX_EXPECTED_EVALS(16)` | Interpreter |
| `evals >= LLVM_MIN_EXPECTED_EVALS(4096)` 且有 `jit` | LLVM |
| 有 `cranelift` | Cranelift |
| 否则有 `jit` | LLVM |
| 都没有 | Interpreter |

`force_tier` 可覆盖。`needs_exact_integer_exponent` 会让含超出 f64 精确范围的整数指数的表达式强制走解释器（`jit/mod.rs:1360-1390`）。

**DAG 拓扑排序**（`jit/mod.rs:2081-2105`）：

```text
topo_sort(root):
  visited = IdSet; order = []
  topo_dfs(node):
    if !visited.insert(node): return
    children = pool.with(node, match Add/Mul/Func args => args.clone(),
                              Pow => vec![base,exp], BigO => vec![inner], _ => vec![])
    for c in children: topo_dfs(c)
    order.push(node)
```

后序 = 子节点先于父节点；`visited` 同时充当 CSE（共享节点只发一次）。注意 `children` 每个节点都 `Vec` 克隆一次（对宽 Add/Mul 是 O(arity) 分配）；Deep 表达式用递归，可能栈溢出（JIT 入口没有简化引擎的 stack 分段）。

**NumericProgram**（`eval/program.rs:1-166, 249-500`）：

- 对每个不同节点分配一个 `Slot(u32)`；`slot_of: IdMap<Slot>` 同时完成 CSE/共享。
- `template: Vec<f64>` 初始为输入槽 + 常量槽；每个 op 写一个新槽，**不复用死槽**（无 liveness/寄存器分配）。因此 scratch 大小 = 不同节点数 + 常量数。
- `ops: Vec<Op>`，`OpKind` 是 `Add2/Add/Mul2/Mul/Pow/Func1/FuncN/Fail/Cmp/Not/And/Or/Piecewise`；`operands: Vec<Slot>` 是 CSR 操作数数组（`program.rs:68-142`）。
- 常量折叠：数字节点直接进 `template`；未绑定符号/无 f64 值的 RootOf 进 `failing` 槽（NaN）。
- 批量求值按 block：每个 slot 持有每点一个 lane，逐 op 在所有 lane 上执行（`program.rs:33-45, 560-600`）。这正是 CPU 自动向量化的地方（`Add/Mul`/常量指数 `Pow` 的循环简单）。

**Cranelift 后端**（`jit/cranelift_backend.rs:1-20`）：

```text
ExprId -> topo_sort -> codegen_node -> Cranelift IR -> JITModule
                                        -> fn(*const f64, u64) -> f64
                                        -> cols fn(*const *const f64, *const *mut f64, u64, u64)
```

数学函数（sin/cos/exp/log/sqrt/tan/abs/pow）是 `extern "C"` trampoline，注册进 `JITBuilder`；通用 primitive 用 `args_slot: StackSlot(max_arity*8)` 和 `fail_slot`（`cranelift_backend.rs:349-520, 800-815`）。寄存器分配由 Cranelift 自己做；alkahest 不做显式 regalloc。

**LLVM 后端**：同一 `topo_sort`；每个节点发 `fadd/fmul/pow` 等；批量入口是列式 `JitColsFn`（`jit/mod.rs:2170-2300`）。`CompileCache` 以 `(ExprId, Vec<ExprId>, CompileConfig)` 为 key，`&mut self`，非线程安全；值是 `Arc<CompiledFn>`（`jit/cache.rs:1-110`）。

**NVPTX 后端**（`jit/nvptx.rs`）：

- kernel ABI：`alkahest_eval(double* out, const double* in, u64 n_pts)`；输入 SoA：变量 v 的点 t 在 `in[v*n_pts + t]`（`nvptx.rs:7-10`）。
- `compile_cuda` 目标 `sm_86`，PTX `.version 7.5`，链接 `libdevice.10.bc` 的 `__nv_*`（`nvptx.rs:228-243, 259, 297-355`）。
- kernel：`tid = blockIdx.x*blockDim.x + threadIdx.x`，越界 return；每个线程读 n_inputs 个输入，按 `topo_sort` 顺序在 SSA `HashMap<ExprId, FloatValue>` 中求值，写 `out[gid]`（`nvptx.rs:392-490`）。
- 支持节点：常数、`Add/Mul`、`Pow`（整数指数 0..=16 展开为乘法，其余 `__nv_pow`）、少量一元函数；其它拒绝 `E-CUDA-002`（`nvptx.rs:500-560`；`docs/mdbook/src/gpu.md:133-140`）。
- launch：`block=256`，`grid=ceil(n/256)`，`shared_mem_bytes=0`（`nvptx.rs:930-936`）。
- 没有 workgroup 协作、没有 shared memory、没有 f64x2/f64x4 向量化、一个线程一个点。
- `call_device_ptrs` 是 Rust-only，无 PyO3 绑定；Python 侧只能 host list in/out（`nvptx.rs:199-225`；`docs/mdbook/src/gpu.md:140-142`）。

**GPU Gröbner**（`poly/groebner/cuda.rs`）：静态 PTX 字符串，`sm_86`，每个 pivot 列一个 kernel，每线程一行做 `row[c] = (row[c] + p - factor*piv[c] % p) % p`（`cuda.rs:39-60, 447-540`）。**数据流极差**：每个 pivot 列都 `clone_dtoh` 整个矩阵找 pivot/归一化，再 `clone_htod` 回设备，最后才 launch（`cuda.rs:490-533`）；即 O(n_cols) 次全矩阵往返。`shared_mem_bytes=0`，`block=256`（`cuda.rs:526-531`）。

### 4.7 poly / matrix：稀疏与稠密的选择

| 类型 | 表示 | 选择依据 | 证据 |
|---|---|---|---|
| `UniPoly` | `{ var: ExprId, coeffs: FlintPoly }`，dense `fmpz_poly` | 一元、需要 FLINT 的 GCD/因子/结式；`MAX_DENSE_DEGREE=2^26`（x^n 占 8(n+1) B） | `poly/unipoly.rs:93, 573-576` |
| `MultiPoly` | `{ vars: Vec<ExprId>, terms: BTreeMap<Vec<u32>, rug::Integer> }` | 稀疏多元；指数向量尾部零剥离，总 degree 必须 ≤ u32::MAX | `poly/multipoly.rs:17-20, 396-399`；`poly/exponent.rs:1-12` |
| `MultiPoly` 乘法 | 教科书双重循环；`|a|·|b| ≥ 128` 时转 `fmpz_mpoly` | 经验阈值 | `multipoly.rs:99-110, 185-190` |
| `MultiPoly` 幂 | 平方-乘；`|base|^n ≥ 16` 时转 FLINT | 经验阈值 | `multipoly.rs:106-110` |
| `GbPoly` | `{ terms: BTreeMap<Vec<u32>, rug::Rational>, n_vars }` | Gröbner 的 ℚ 表示 | `groebner/ideal.rs:17-22` |
| mod-p `ModPoly` | `{ mons: Vec<u32>, coefs: Vec<u64> }`；monomial id 指向 `MonoTable`（`exps: Vec<u16>`, `map: HashMap<Box<[u16]>,u32>`） | 模 p 图像、机器字运算；p<2^31 | `groebner/modp.rs:42-51, 143-151, 303-306` |
| `Matrix` | dense row-major `Vec<ExprId>` | 符号矩阵 | `matrix/mod.rs:50-57` |
| `IntegerMatrix` | dense `Vec<rug::Integer>` | HNF/Smith 的输入；实际运算用 FLINT `FlintMat` | `matrix/normal_form.rs:89-93`；`flint/mat.rs:1-20` |
| `PolyMatrixQ` | dense `Vec<RatUniPoly>`（每个元素 `Vec<Rational>`） | ℚ[x] 矩阵 | `normal_form.rs:331-334, 542-546` |
| `MacaulayMatrix` | dense `Vec<u64>` row-major + `monomials: Vec<Vec<u32>>` | GPU 行消元 | `groebner/cuda.rs:327-340` |

**FLINT 边界**：`UniPoly` 的 `coeffs` 就是 `FlintPoly`（`fmpz_poly_struct { coeffs *mut fmpz, alloc slong, length slong }`，24 B inline，`flint/ffi.rs:49-56`；`flint/poly.rs:96-119`）。`MultiPoly` 在阈值以上转 `FlintMPoly`（`fmpz_mpoly_t` 40 B，`fmpz_mpoly_ctx_t` 608 B，`flint/ffi.rs:15-33`；`flint/mpoly.rs:34-40, 76-84`）。矩阵行列式：numeric 路径走 FLINT `fmpz_mat_det`，符号路径走 memoized cofactor（`matrix/mod.rs:376-402`）。RREF：整数矩阵转 FLINT `fmpz_mat_rref`（`matrix/linear_algebra.rs:440-441`）。**FLINT 不是可选依赖**：`src/flint/` 无条件编译，`UniPoly` 存 `FlintPoly`，factor/resultant/normal form/number_theory 无纯 Rust 回退（`alkahest-core/Cargo.toml:59-68`）。

**矩阵零判定**：三值 `ZeroStatus { Zero, NonZero, Unknown }`；`NonZero` 用 128-bit Arb ball 在最多 3 个样本点排除 0；`Unknown` 必须拒绝而不是当非零（`matrix/zero_test.rs:1-80`，`PROBE_PREC=128`、`PROBE_ROUNDS=3`）。

**Gröbner 多模**：随机素数从 `[2^30, 2^31)` 独立均匀抽取；先按 shape 多数表决，CRT + 有理重构，然后**在 ℚ 上验证**（输入归零 + 临界对归零）；`MAX_PRIMES=65536`，验证失败 3 次回退 ℚ 算法（`groebner/multimodular.rs:1-30, 53-56, 83-104, 650-700`）。

## 5. 无状态数据流图与 CPU/GPU 切分

标注约定：`[CPU-控制]` 分支/哈希/动态分配/递归；`[CPU-SIMD]` 可向量化但仍在 CPU；`[GPU-数据并行]` 无分支、规则访存、可大批量；`[传输]` Host↔Device 边界（图中细分为 `[传输 H2D]` / `[传输 D2H]`）。

### 5.1 主流水线

```text
用户输入（字符串 / Python 对象）
        │
        ▼
[CPU-控制] parse（Pratt） ──► ExprPool::intern
        │                       ├─ canonical_form（Rational→Integer、单参数折叠）
        │                       ├─ [CPU-控制] foldhash 64-bit（每 pool 种子）
        │                       ├─ [CPU-控制] shard RwLock read → HashTable find → hit
        │                       └─ miss: write-lock → re-find → [CPU-控制] make_node
        │                                              → [CPU-控制] boxcar push(Node)
        │                                              → [CPU-控制] insert Slot{id,h32}
        ▼
[CPU-控制] simplify（默认 max_iterations=100）
        ├─ [CPU-控制] bottom-up memo（IdMap<ExprId,(ExprId,settled)>）
        ├─ [CPU-控制] NodeKinds 掩码 + discrimination net
        ├─ [CPU-控制] 规则 apply：first-match restart
        ├─ [多核 CPU] simplify_par：Add/Mul arity≥4 fork-join（DashMap memo）
        └─ [多核 CPU] simplify_redex：按高度分层 par_iter（Vec<AtomicU32> memo）
        ▼
[CPU-控制] 可选 egglog（feature=egraph）
        ├─ [CPU-控制] DAG → 字符串（左折叠二叉 + opaque atoms + lets）
        ├─ [CPU-控制] egglog 饱和：shrink 5 / explore 3 / const-fold 3
        ├─ [CPU-控制] extract TermDag → 解码回 ExprId（hash-consed）
        └─ [CPU-控制] Rust 后处理：fold_numeric_pow → canonicalize_linear → const_folds
        ▼
        ├───────────────────────────────┬───────────────────────────────┐
        ▼                               ▼                               ▼
[CPU-控制 + FLINT/GMP] poly/matrix   [CPU-控制] JIT 编译             [CPU-控制] 序列化
  UniPoly  = dense fmpz_poly            topo_sort(root)                ALKP / ALKD
  MultiPoly= BTreeMap<Vec<u32>,Int>     → Cranelift/LLVM IR            → Vec<u8>/文件
  GbPoly   = BTreeMap<Vec<u32>,Rat>     → fn ptr                        （逐字段 write_u32/str）
  Matrix   = Vec<ExprId>                → [CPU-SIMD] batch eval         （读取时重新 intern）
  Gröbner  = mod-p + CRT + 验证           （PAR_CHUNK=8192, Rayon）      ✗ 无零拷贝
        │                               │
        │                               ▼
        │                     [传输 H2D] 输入列 SoA
        │                               ▼
        │                     [GPU-数据并行] 每线程一个点，block=256, shared=0
        │                               ▼
        │                     [传输 D2H] out[n_pts]
        ▼
[CPU-控制] 回填 ExprPool（numeric 结果或符号结果）
```

**可整段搬到 shader 的**：
- 每点独立的 DAG 数值求值（已是 NVPTX 的形态；Zym 可用 WGSL compute 重写）。
- Macaulay 矩阵的**单列行消元**内层（每行独立；但当前实现被传输拖死）。
- 多项式乘法/合并同类项、NTT/FFT（Alkahest 未实现，全部交给 FLINT；Zym 可自己做）。
- 批量 f64 的逐点函数/逐点多项式求值（规则访存、无分支）。

**必须留在 CPU 的**：
- 解析、canonical_form、哈希、intern、索引、去重。
- 规则匹配/重写、discrimination net、egglog/colored e-graph（分支密集、动态分配、字符串）。
- 任意精度整数/有理数/FLINT（GMP 内存管理、不可 GPU 化）。
- 稀疏自适应结构（BTreeMap、HashTable、Vec 增长）。
- pivot 选择、Gröbner 的 Buchberger 控制流、CRT/有理重构。
- 序列化/校验/版本迁移。

### 5.2 NVPTX 每点求值的数据布局

```text
Host 输入（SoA，列主序）
  x: [x0 x1 x2 ... x_{n-1}]   ──┐
  y: [y0 y1 y2 ... y_{n-1}]   ──┤  [传输 H2D]  in[v*n_pts + t]
                               ▼
Device grid = ceil(n_pts/256) blocks × 256 threads
  for each thread:
    gid = blockIdx.x*blockDim.x + threadIdx.x
    if gid >= n_pts: return
    [GPU-数据并行] load in[v*n_pts + gid] for v=0..n_inputs-1
    [GPU-数据并行] evaluate DAG in topo order (values in SSA registers)
    [GPU-数据并行] out[gid] = result
                               │
                               ▼
  [传输 D2H] out[n_pts]
```
证据：`jit/nvptx.rs:7-10, 392-490, 930-936`。没有 shared memory，没有 block 内规约，没有 f64 宽向量。

### 5.3 GPU Gröbner 的“反例”数据流

```text
[CPU-控制] 构造 dense Macaulay 矩阵 (n_rows × n_cols, u64)
        │
        ▼
  for each pivot column c:
    [传输 D2H] clone_dtoh(整个矩阵)          ← 为了找 pivot
    [CPU-控制] 行交换
    [传输 H2D] clone_htod(整个矩阵)
    [传输 D2H] clone_dtoh(整个矩阵)          ← 为了读 pivot 值
    [CPU-控制] 归一化 pivot 行（CPU）
    [传输 H2D] clone_htod(整个矩阵)
    [GPU-数据并行] eliminate_row_kernel: 每线程一行，block=256, shared=0
        │
        ▼
  [传输 D2H] clone_dtoh(最终矩阵)
```
证据：`poly/groebner/cuda.rs:447-540`。每列 3 次整矩阵传输，n_cols 次循环；这是“GPU 只做内层、控制留在 CPU”但没有做**驻留设备内存**的典型失败模式。

### 5.4 MLIR：只有文本，没有 GPU dialect

```text
ExprId
  │
  ▼
[CPU-控制] MLIR walker（HashMap<ExprId,String> SSA 名）
  ├─ stage ArithMath  → "arith.addf/mulf/divf, math.sin/..., math.fma"
  ├─ stage StableHlo → "stablehlo.add/multiply/..., tensor<f64>"
  └─ stage Llvm      → "llvm.fadd/fmul/..., llvm.intr.sin"
  │
  ▼
String（文本 MLIR），交给 mlir-opt/mlir-translate 或 jaxlib
```

没有 `gpu.module`、`gpu.launch`、`workgroup`、`shared`、`linalg`、`memref`；所有值都是标量 `f64` 或 0-d `tensor<f64>`（`stablehlo/mod.rs:201-212, 257`）。`alkahest-mlir/src/lib.rs:10-42` 明确只列出 `ArithMath/StableHlo/Llvm` 三个 stage；`mlir-native` feature 尚未接通（同文件 24-29）。GPU 代码生成走 `jit/nvptx.rs` 的 inkwell 直发 NVPTX，不经过 MLIR。

## 6. 可复用常数、素数表与魔数

### 6.1 表达式内核

| 用途 | 值 | 位宽 | 来源 | 备注 |
|---|---:|---:|---|---|
| `ExprId` 宽度 | u32 | 32 | `kernel/expr.rs:7` | 最大 2^32-1 节点；文件加载拒绝 > u32::MAX |
| `Slot` 大小 | 8 B | 64 | `kernel/pool.rs:85-89` | id u32 + hash32 |
| `Node` 静态大小 | 72 B（备选 64） | — | `[推断]`，§2.3 | 56 B ExprData + 4 B depth + 4 B flags + 8 B screen |
| `ExprData` 静态大小 | 56 B（备选 48） | — | `[推断]`，§2.2 | 最大 variant `Func` 48 B + tag |
| `boxcar::Entry<Node>` | 80 B | — | `[推断]`；boxcar `raw.rs:305-312` | active 1 B + 7 pad + Node 72 |
| `boxcar` 首块容量 | 32 | 2^5 | boxcar `buckets.rs:603-608` | 之后 64, 128, …, 2^62 |
| `boxcar` bucket 数 | 58（64 位） | — | boxcar `raw.rs:396` | `buckets_for_index_bits(63)` |
| intern 分片数 | `(cores*4).next_power_of_two().clamp(4,64)` | — | `pool.rs:109-122` | 无 parallel 时 1 |
| 分片对齐 | 128 B | — | `pool.rs:102-103` | 2 条缓存行 |
| 每个 `ExprData` 哈希次数 | 1 | — | `pool.rs:69-71, 152` | 扩容不重哈希节点 |
| 存储的哈希位 | 32 | 32 | `pool.rs:85-89` | 碰撞回落深比较 |
| `MAX_FLAT_ARITY` | 131 072 | — | `pool.rs:312` | 超过则放弃拼接，返回嵌套 |
| `MAX_EXPR_DEPTH` | 2 048 | u32 | `kernel/depth.rs:196` | PyO3 入口检查；简化遍历用分段栈绕过 |
| `MAX_FILE_FLOAT_PREC` | 2^24 | u32 | `pool_persist.rs:195` | 防 `prec=u32::MAX` 预分配 |
| `MIN_NODE_BYTES` | 5 | — | `pool_persist.rs:199` | 节点数上界校验 |
| pool 文件 magic / 版本 | `ALKP` / 5 | 4 B / u32 | `pool_persist.rs:62-73` | 读 1..5 |
| DAG 文件 magic | `ALKD` | 4 B | `pool_persist.rs:739` | 局部索引、children-first |

### 6.2 简化 / e-graph / 栈

| 用途 | 值 | 来源 |
|---|---:|---|
| `SimplifyConfig.max_iterations` | 100 | `simplify/engine.rs:43` |
| `PAR_THRESHOLD`（fork-join arity） | 4 | `simplify/parallel.rs:62` |
| `WIDTH_THRESHOLD` | 8.0 | `simplify/dispatch.rs:45` |
| `MIN_WORKERS_FOR_FORK_JOIN` | 8 | `simplify/dispatch.rs:54` |
| colored `MAX_ROUNDS` | 16 | `simplify/colored_egraph.rs:245` |
| `MAX_AC_DEPTH` | 6 | `pattern/matcher.rs:29` |
| `EgraphConfig` 默认 | shrink 5 / explore 3 / const-fold 3 | `simplify/egraph.rs:1664-1666` |
| egglog prelude 缓存 | 16/线程 | `simplify/egraph.rs:730` |
| `MAX_CANCEL_SIZE` | 400 | `simplify/full.rs:55` |
| `MAX_EXPAND_PRODUCTS` | 64 | `simplify/full.rs:58` |
| `MAX_EXPAND_SIZE` | 200 | `simplify/full.rs:60` |
| 分段栈大小 | 16 MiB | `simplify/stack.rs:52` |
| 外来栈预算 | 512 KiB | `simplify/stack.rs:57` |
| 自有栈预算 | 16 MiB − 4 MiB = 12 MiB | `simplify/stack.rs:62` |
| 每层最坏栈 | 16 KiB（实测 debug+ASan 10 832 B/层） | `simplify/stack.rs:70-78` |
| 外来/自有层预算 | 32 / 768 层 | `stack.rs:90, 94` |

### 6.3 预算 / JIT / GPU / 多项式

| 用途 | 值 | 来源 |
|---|---:|---|
| `DEFAULT_MAX_GROWTH_UNITS` | 1<<26 = 67 108 864 | `budget/mod.rs:446` |
| `PROBE_INTERVAL` | 16 | `budget/mod.rs:500` |
| `GROWTH_RESERVE_FACTOR` | 4 | `budget/mod.rs:513` |
| `reserve_bytes` 下限/上限 | 32 MiB / 256 MiB | `budget/memory.rs:316-319` |
| `GMP_MAX_BITS` | `(i32::MAX as u64)*64` | `budget/mod.rs:664` |
| `MAX_INTEGER_BITS` | 1<<31（2 147 483 648 bits，256 MiB） | `budget/mod.rs:674` |
| `INTERRUPT_POLL_INTERVAL` | 16 | `budget/mod.rs:764` |
| `INTERP_MAX_NODES` | 64 | `jit/mod.rs:144` |
| `INTERP_MAX_EXPECTED_EVALS` | 16 | `jit/mod.rs:146` |
| `LLVM_MIN_EXPECTED_EVALS` | 4096 | `jit/mod.rs:148` |
| `PAR_CHUNK` | 8192 | `jit/mod.rs:596` |
| NVPTX target | `sm_86` | `jit/nvptx.rs:228, 309` |
| NVPTX launch | block 256, grid ceil(n/256), shared 0 | `jit/nvptx.rs:930-936` |
| PTX 版本 | 7.5 | `jit/nvptx.rs:259` |
| GPU Gröbner 素数域 | p < 2^31 | `groebner/modp.rs:42-51` |
| GPU Gröbner launch | block 256, shared 0 | `groebner/cuda.rs:526-531` |
| `MAX_PRIMES` | 1<<16 = 65 536 | `groebner/multimodular.rs:53` |
| `MAX_FAILED_VERIFICATIONS` | 3 | `groebner/multimodular.rs:56` |
| 素数采样区间 | [2^30, 2^31) | `groebner/multimodular.rs:96-100` |
| SplitMix64 常数 | `0x9e3779b97f4a7c15`, `0xbf58476d1ce4e5b9`, `0x94d049bb133111eb` | `groebner/multimodular.rs:86-89` |
| `MAX_DENSE_DEGREE` | 1<<26 = 67 108 864 | `poly/unipoly.rs:93` |
| `FLINT_MUL_MIN_PAIRS` | 128 | `poly/multipoly.rs:104` |
| `FLINT_POW_MIN_WORK` | 16 | `poly/multipoly.rs:109` |
| 矩阵零判定精度/轮数 | 128 bit / 3 | `matrix/zero_test.rs:71, 78` |
| Horner SIMD 宽度 | 4×f64 (`wide::f64x4`) | `horner.rs:132-155` |

### 6.4 没有找到的常数

- **没有** alkahest 自定义哈希乘法常数：哈希完全交给 foldhash fast（每 pool `RandomState` 种子；FoldHasher 内部 6 个 u64 seed、folded multiply、128-bit sponge，见 foldhash `src/fast.rs`）。
- **没有** NTT/FFT 素数表、Montgomery 常数、原根表：多项式乘法/因子全部交给 FLINT，源码中没有这些表（`rg "ntt|fft|montgomery|primitive_root"` 无相关命中）。
- **没有** GPU 的 workgroup/shared memory 配置常数（除 block=256 和 shared=0 外）。
- **没有** wgpu/WebGPU 相关常数或 shader。

## 7. 对 Zym 的可操作建议

### 7.1 可直接照搬的设计

1. **`ExprId(u32)` newtype + pool 外置**：表达式是值，不是拥有对象；`Copy`；节点只在 pool 中存一次（`expr.rs:5-7`）。
2. **索引只存 `{id, h32}`，不存 ExprData**：探测时回指节点比较；避免每节点两份数据（`pool.rs:55-60`）。Zym 的 CPU 侧 intern 可照搬。
3. **分片 `RwLock` + 高 hash 位选片 + 未命中写锁内二次探测**：这是简单且正确的并发 hash-consing 模板（`pool.rs:61-67, 179-199`）。
4. **每节点缓存自底向上的标量属性**：`depth`、`mult_commutative`、`non_finite` 等 O(arity) 计算一次，查询 O(1)（`pool.rs:381-396`）。Zym 的 GPU lowering 可缓存 “是否可 GPU 化 / 子树是否纯数值 / 深度 / 寄存器需求”。
5. **构造期扁平化 n-ary + 按 id 排序 + 上限**：`flatten_assoc` + `MAX_FLAT_ARITY` 的“拒绝拼接而非失败”策略（`pool.rs:759-828`）。Zym 若用 n-ary，必须保留一个爆炸上限。
6. **ALKD 的 children-before-parents 后序 + 局部索引**：这是可 mmap 化的良好起点；Zym 可以在此之上做真正的偏移量布局（见 7.3）。
7. **`NumericProgram` 的 slot/CSR 设计**：每不同节点一个 slot、操作数放 `operands: Vec<Slot>`、按 block 求值（`eval/program.rs:68-166`）。这是 CPU/GPU 都能用的扁平求值计划。
8. **分段栈 trampoline**：Zym 若保留递归简化，需要同样的“栈将尽时换线程”机制；常数可直接借鉴（`simplify/stack.rs:52-94`）。
9. **多层 tier 选择**：小 DAG → interpreter；大 batch → 原生；Zym 可映射为 “小 → CPU 标量 / 中 → SIMD / 大 → GPU”。

### 7.2 必须改掉的坑（附证据）

| 坑 | 证据 | 对 Zym 的影响 |
|---|---|---|
| `Node` 72 B，不是 8 B | §2.3；`pool.rs:212-256` | 同样节点数占 9 倍内存/带宽；GPU storage buffer 很快耗尽 |
| `ExprData` 拥有 3 类堆对象（`String/Vec/rug`） | `expr.rs:214-276` | 不能 `memcpy` 到 GPU；每个节点有 pointer chase；无法共享 arena |
| 无 GC/refcount，整池 drop 才回收 | `ARCHITECTURE.md:23-37` | 长会话 OOM；Zym 需要 region/epoch/引用计数或可压缩 arena |
| 增长线性无界，时间平坦 | `budgets.md:391-418` | 无早期预警；必须在架构层提供 “one pool per problem” 或回收 |
| `ExprId` 无 pool 标识/generation | `expr.rs:5-7`；`pool.rs:634-638` | 跨 pool/跨设备 id 可能静默别名；Zym 需要 `(arena_id, generation, offset)` 或强类型句柄 |
| 规范序 = 按内部 id 排序 | `pool.rs:830-855` | 同一表达式不同构建顺序 id 不同；不能作为跨进程/跨设备内容哈希；GPU 端无法复现 |
| 32 位 id 上限 | `expr.rs:7`；`pool_persist.rs:626-631` | 最多 4.29 G 节点；对超大展开可能不够，且 offset 需要 u32 限制 |
| `get()` 克隆整个 ExprData | `pool.rs:645-648` | 每次结构查询分配 Vec/String/bigint；Zym 必须只读视图/借用 |
| `topo_dfs` 每节点克隆 children Vec | `jit/mod.rs:2089-2101` | 宽节点上是 O(arity) 分配；Zym 应使用 CSR/借用切片 |
| colored e-graph O(n²·16) | `colored_egraph.rs:243-310` | 大 DAG 不可用；Zym 若做 e-graph 要按 e-class 索引，而非全表扫描 |
| egglog 字符串往返 + 左折叠 | `egraph.rs:1-45, 196-220` | 编码/解析成本高、丢失 n-ary 共享形态；Zym 应避免文本中间层 |
| GPU 每点一个线程、无 shared/vector | `nvptx.rs:392-490, 930-936` | 只适合“独立点”求值；多项式/矩阵需要自定义 workgroup 规约 |
| GPU Gröbner 每次 pivot 全矩阵往返 | `cuda.rs:490-533` | 传输瓶颈；Zym 必须让数据驻留 device |
| MLIR 只有文本、无 GPU dialect | `alkahest-mlir/src/lib.rs:10-42` | 不能从 MLIR 直接得到 workgroup/shared；Zym 的 wgpu 后端必须自己发 WGSL |
| wgpu 无 f64 核心支持 | 外部平台事实；Alkahest 全是 f64（`nvptx.rs`、`docs/gpu.md:134`） | Zym 的 GPU 路径应默认 f32，或检测 `shader-f64` 扩展；需要误差策略 |
| 文档声称 mmap 但源码不是 | `docs/sphinx/api/core.rst:61` vs `pool_persist.rs:9-18` | 不要相信高层文档；以源码为准 |

### 7.3 若要做 CPU↔GPU 共享 arena，需要改什么

**目标布局**：固定宽度、POD、相对 offset、无指针、无大数。

```rust
// Zym 草案：16 B 节点 + 独立操作数数组（CSR）
#[repr(C)]
#[derive(Clone, Copy)]
struct GpuNode {
    op: u8,       // opcode
    arity: u8,    // 子节点数
    flags: u16,   // 数值类型/可交换/常量/…
    a: u32,       // child0 offset 或 atom id
    b: u32,       // child1 offset 或 atom id
    c: u32,       // child2 offset / aux
}                 // 16 B, align 4/16

struct Arena {
    nodes: Vec<GpuNode>,       // 16 B/节点
    operands: Vec<u32>,        // CSR 子节点 offset；宽节点用 first+len
    atoms: AtomTable,          // 符号名、整数/有理数/浮点、函数名；CPU 侧
    // 冷数据（不传 GPU）：
    depth: Vec<u32>,
    hash: Vec<u64>,
}
```

节点数 N、16 B/节点时 GPU 内存 = 16N + 4·arities；对比 Alkahest 的 80N（boxcar）+ 索引 ~10N，约 **5.6×** 缩减。若用 8 B 节点（op u8 + arity u8 + flags u16 + a u32，仅一元/二元），可到 8N；三元以上用 16 B 或 24 B 变体。

**必须改的 9 点**：

1. **固定宽度 + 无堆**：节点里不能有 `String/Vec/BigInt`。大数、符号名、函数名放 `atoms` 侧表；GPU 只看到 `atom_id: u32`，遇到非数值原子就拒绝或走 CPU 回退。
2. **相对 offset，不是绝对指针**：所有子引用是 `u32` 字节/元素偏移，相对 arena 基址；这样同一 buffer 可以映射到 CPU 虚拟地址或 GPU 设备地址。offset 0 保留为 null/sentinel；`u32` 最大 4 GiB；若节点 16 B，最多 2^28 节点（268 M），需要分块/多 buffer 或 64 位 offset。
3. **AoS 热/冷分离**：GPU 只需 `{op, arity, flags, child offsets}`；`depth/hash/flags2` 放 CPU 侧 SoA。Alkahest 把 `depth`、`zero_flags`、`zero_screen` 全塞进 Node，导致 72 B 且 GPU 传输浪费。
4. **重新设计规范序**：不要按 pool 分配 id 排序。Zym 可用 `(opcode, child hash)` 的稳定内容哈希排序，或显式排序键；保证同一表达式在不同进程/设备得到同一布局。Alkahest 的按 id 排序（`pool.rs:830-855`）在 GPU 共享场景不可用。
5. **可回收 arena**：region/slab + epoch；`one pool per problem` 不够。需要：
   - 每个 region 有 generation，句柄 `(region_id, generation, offset)`；
   - 释放整 region 时递增 generation，防止 stale handle 别名；
   - 或在 CPU 侧做 mark-sweep（需要根集合，Alkahest 没有）；
   - GPU buffer 用双缓冲/环形 buffer，避免每轮 realloc。
6. **内容哈希/去重只在 CPU**：GPU 不做 intern。CPU 维护 `HashMap<hash128, offset>`；GPU 只读节点。若必须 GPU 侧去重，用排序+unique，而不是哈希表。
7. **零拷贝序列化**：用 `rkyv`/自研 offset 格式：文件头 + 节点数组 + 操作数数组 + atoms 表；所有内部引用是相对 offset；校验长度/offset 上界；CPU 可 mmap 直接读，GPU 可 `queue.write_buffer` 或 `mapped_at_creation` 直传。Alkahest 的 ALKD 只是“局部索引”，读取仍重建，不能作为零拷贝方案。
8. **GPU 节点子集/lowering pass**：不是所有表达式都能上 GPU。先做 `classify_gpu(expr)`：纯数值、无 Piecewise/Predicate/RootSum/大数、深度/宽度在阈值内；把可 GPU 的子树抽出成 `GpuNode` 数组，其余走 CPU。Alkahest 的 NVPTX `emit_ptx` 遇到不支持节点直接 `E-CUDA-002` 拒绝（`nvptx.rs:500-560`），Zym 应做**部分 lowering**而不是整树拒绝。
9. **wgpu 特有的约束**：
   - WGSL 核心无 `f64`；默认用 `f32`，并检测 `shader-f64`（若 wgpu 适配器支持）走双路径；需要误差/溢出策略。
   - storage buffer 绑定大小有上限（常见 128 MiB，具体由 adapter limits 决定）；16 B/node → ~8.4 M 节点/128 MiB；80 B/node → ~1.7 M。必须按 `maxStorageBufferBindingSize` 分块。
   - workgroup 大小固定（如 64/128/256），shared memory 显式声明；Alkahest 的 `shared_mem_bytes=0` 没有可借鉴的规约代码。
   - 没有 `libdevice`；sin/cos/exp/log 等需要自己实现多项式近似或依赖 WGSL 内建（精度/分支不同），并做与 CPU 的逐点一致性测试。

### 7.4 建议的迁移顺序（不改 Alkahest，仅在 Zym 侧）

1. **先做 CPU 侧 POD arena**：16 B `GpuNode` + CSR operands + atoms 侧表；保留 Alkahest 式 `ExprId(u32)` 和 slot 索引；先不追求回收。
2. **加稳定内容哈希**：`hash(op, atom_id, child_hashes…)` 128-bit；用它排序/去重/跨进程缓存。取代“按 id 排序”。
3. **加 region + generation 回收**：先做“每问题一个 region，整 region 释放”，再做分代。
4. **做零拷贝文件格式**：offset-based，mmap 直接读；与内存布局完全一致（`#[repr(C)]` + 显式 endianness + 对齐检查）。
5. **做 GPU lowering 子集**：先只支持 `Integer/Float/Symbol/Add/Mul/Pow/Func` 的 f32/f64 求值；每点一线程，workgroup 256；与 CPU 结果逐点对拍。
6. **再做 GPU 数据并行代数**：多项式乘法/合并、NTT、Macaulay 行消元；这次让数据**驻留 device**，只在开始/结束传输，绝不按 pivot 列往返。

## 8. 未解问题与源码缺口

1. **`size_of` 未经编译验证**：环境无 Rust 工具链；`ExprData=56`、`Node=72`、`Entry=80` 是按 GMP/MPFR ABI + rustc 布局算法的静态推算。若 `Func` 的 tag 被塞进尾部 padding，可能为 48/64。建议在有工具链的机器上跑 `std::mem::size_of::<ExprData>()` 和 `size_of::<Node>()` 确认。
2. **`boxcar` 源码来自 upstream v0.2.14，不在本仓库**：本报告引用了 GitHub tag `v0.2.14` 的 `src/vec/raw.rs`、`src/buckets.rs`。本仓库只锁定了版本（`Cargo.lock:199-202`），没有 vendored 源码；若上游修改，分块/Entry 细节可能不同。
3. **`PoolIndex`/`foldhash::RandomState` 的精确大小未测**：不影响节点布局，但影响 `ExprPool` 本身的大小（约 480 B 的 boxcar 内联 bucket 数组 + 索引）。
4. **egglog 实际提取代价未确认**：`EgraphCost` 参数被忽略（`egraph.rs:1700-1705`），实际使用 egglog 的 best extraction；其内部 cost function 未在 alkahest 源码中定义。
5. **GPU 实测数字缺失**：`docs/symbolic-gpu-benchmarks.md` 只给 harness 和 crossover 政策（`min_gpu_speedup=1.10`），没有硬件实测结果；本报告无法判断 NVPTX/GPU Gröbner 的实际加速比。
6. **`open_persistent` 的 Python 绑定未找到**：`docs/sphinx/api/core.rst:61` 描述 mmap + `len()` + `version()`，但 `alkahest-py/src/lib.rs` 只找到 `save_to`/`load_from`，且 `PyExprPool` 无 `__len__`/`stats`。该文档视为陈旧/错误。
7. **`Base::len()` 与 `boxcar::count` 的并发语义**：`len()` 用 `count` 而非 `inflight`（boxcar `raw.rs:67-72`），并发 push 进行中可能短暂出现 `get(i)=None`；Alkahest 未在文档中承诺“任意时刻前缀稠密”。
8. **`MAX_FLAT_ARITY` 的行为边界**：超过上限时 `add/mul` 返回嵌套节点，但 `simplify` 仍会尝试展平；对于超大和/积，规范形可能依赖是否经过 `simplify`，源码注释承认这一点（`pool.rs:786-805`）。
9. **FLINT 内部算法未读**：`fmpz_poly_mul` 是否用 NTT/FFT、`fmpz_mat_det` 的 multimodular 细节、`fmpz_mpoly_mul` 的堆/排序策略，均在外部库中；本报告只确认 alkahest 的调用边界，不声明 FLINT 内部实现。
10. **wgpu/WebGPU 可行性未验证**：Alkahest 没有 wgpu 代码；Zym 的 wgpu 路径需要自己处理 f32/f64、storage buffer 上限、workgroup/shared memory、精度一致性。本报告只能给出设计约束，不能给出实测。

---

### 附：一句话总结

Alkahest 是一个 **“表达式 DAG 用 72 B owning enum 存在分块无锁 arena 里、哈希索引只存 8 B 槽、没有回收、没有零拷贝序列化、GPU 只做每点独立求值”** 的成熟 CAS。Zym 应复用它的 `ExprId`/slot 索引/并发 intern/扁平 n-ary/缓存谓词/tier 选择，但必须在节点布局（8–16 B POD）、回收（region/generation）、规范序（内容哈希）和跨设备序列化（相对 offset + mmap + GPU 驻留）四点上有本质不同的设计。
