# 第一阶段

以下是 `Zym` 的根级配置与 `crates/zym-core` 核心骨架代码，以及可直接下发给 AI Agent 的第一阶段（P0–P1）开发任务规范。

---

### 一、 初始骨架代码

#### 1. 根级 `Cargo.toml`

初期仅激活 `zym-core`，确保零 C/C++ 绑定依赖，支持 Native 与 `wasm32` 编译。

```toml
[workspace]
resolver = "2"
members = [
    "crates/zym-core",
    # P1-P5 按阶段逐步解开:
    # "crates/zym-poly",
    # "crates/zym-gpu",
    # "crates/zym-factor",
    # "crates/zym-linalg",
    # "crates/zym-rules",
    # "crates/zym-jit",
]

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "MIT OR Apache-2.0"

[workspace.dependencies]
bytemuck = { version = "1.18", features = ["derive"] }
hashbrown = { version = "0.15", default-features = false }
foldhash = "0.1"
smallvec = { version = "1.13", features = ["const_generics", "union"] }
parking_lot = "0.12"
rayon = "1.10"
malachite-nz = "0.4"
criterion = "0.5"

```

#### 2. `crates/zym-core/Cargo.toml`

```toml
[package]
name = "zym-core"
version.workspace = true
edition.workspace = true

[dependencies]
bytemuck.workspace = true
hashbrown.workspace = true
foldhash.workspace = true
smallvec.workspace = true
parking_lot.workspace = true
malachite-nz.workspace = true

[dev-dependencies]
criterion.workspace = true

```

#### 3. `crates/zym-core/src/lib.rs`

```rust
pub mod arena;
pub mod coeff;
pub mod intern;
pub mod node;

pub use arena::{Arena, RegionKind};
pub use coeff::{BigId, Coeff8, Nmod};
pub use node::{ExprId, Node8, NodeFlags, NodeMeta, Op};

```

#### 4. `crates/zym-core/src/node.rs`（8B POD 节点与平行 SoA 冷元数据）

采用 8 字节定长 POD 节点，将 64-bit 哈希、特征掩码与 `count_ops` 代价分离到仅驻留 CPU 的 `NodeMeta` 中。

```rust
use bytemuck::{Pod, Zeroable};

/// 表达式句柄：bit 31 区分 BaseRegion (0) 与 ScratchRegion (1)，低 31 位为池内偏移
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Pod, Zeroable)]
pub struct ExprId(pub u32);

impl ExprId {
    pub const SCRATCH_BIT: u32 = 1 << 31;
    pub const INDEX_MASK: u32 = !Self::SCRATCH_BIT;

    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);

    #[inline(always)]
    pub const fn new_base(idx: u32) -> Self {
        debug_assert!(idx <= Self::INDEX_MASK);
        Self(idx)
    }

    #[inline(always)]
    pub const fn new_scratch(idx: u32) -> Self {
        debug_assert!(idx <= Self::INDEX_MASK);
        Self(idx | Self::SCRATCH_BIT)
    }

    #[inline(always)]
    pub const fn is_scratch(self) -> bool {
        (self.0 & Self::SCRATCH_BIT) != 0
    }

    #[inline(always)]
    pub const fn index(self) -> usize {
        (self.0 & Self::INDEX_MASK) as usize
    }
}

/// 算子操作码（定死单字节，決定规范序的第一优先级：常数 < 符号 < 复合节点）
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Op {
    Zero = 0,
    Int  = 1,
    Rat  = 2,
    Sym  = 3,
    Add  = 4,
    Mul  = 5,
    Pow  = 6,
    Fun  = 7,
}

impl Op {
    #[inline(always)]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Zero,
            1 => Self::Int,
            2 => Self::Rat,
            3 => Self::Sym,
            4 => Self::Add,
            5 => Self::Mul,
            6 => Self::Pow,
            _ => Self::Fun,
        }
    }
}

pub struct NodeFlags;
impl NodeFlags {
    pub const NONE: u8          = 0;
    pub const HAS_COEFF: u8     = 1 << 0; // Add/Mul 的 child[0] 为非平凡数值系数
    pub const COMMUTATIVE: u8   = 1 << 1; // 满足交换律
    pub const SMALL_INT_EXP: u8 = 1 << 2; // Pow 指数为小整数
    pub const EXACT: u8         = 1 << 3; // 子树不含浮点数
}

/// 8 字节定长 POD 节点：1 条 64B Cache Line 精确装载 8 个节点，可零拷贝上传 GPU Storage Buffer
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct Node8 {
    /// 叶子节点：SymId / Coeff8 侧表索引 / 内联值
    /// 复合节点：children 数组起始下标 (first_child)
    pub payload: u32,
    /// 0 = 叶子；1..=65534 = 子节点数；0xFFFF = 超宽节点（真实长度存于 children[payload]）
    pub arity: u16,
    pub flags: u8,
    pub op: u8,
}

const _: () = assert!(std::mem::size_of::<Node8>() == 8);

/// 平行 SoA 冷数据表（仅驻留 CPU，绝不上传 GPU）
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct NodeMeta {
    /// 64-bit 内容哈希，用于 O(1) 规范序比较与跨设备复现（严禁按 ExprId 排序）
    pub hash64: u64,
    /// 自底向上 OR 聚合的特征位：bit0=HAS_SIN, bit1=HAS_COS, bit2=HAS_TAN, bit3=HAS_EXP...
    pub feat_mask: u32,
    /// 子树三角函数原子计数（对应 Fu 算法 L(x)）
    pub n_trig: u16,
    /// 子树 count_ops 饱和累加值
    pub n_ops: u16,
}

const _: () = assert!(std::mem::size_of::<NodeMeta>() == 16);

```

#### 5. `crates/zym-core/src/coeff/mod.rs`（62-bit 内联 `Coeff8` 与 24B `Nmod`）

照搬 FLINT `fmpz` 的 62-bit 内联方案，并利用 `01` 标签内联小有理数（30-bit 分子 + 32-bit 分母），将 GMP 指针替换为 `BigId(u32)` 侧表偏移。

```rust
use bytemuck::{Pod, Zeroable};

#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Pod, Zeroable)]
pub struct BigId(pub u32);

/// 8 字节 Tagged 系数
/// bit 63..62:
///   00 -> 非负小整数 [0, 2^62 - 1]
///   11 -> 负小整数   [-(2^62 - 1), -1] (二补数)
///   01 -> 内联小有理数: bits 61..32 为有符号 i30 分子，bits 31..0 为无符号 u32 分母
///   10 -> 大数侧表引用: bits 61..60 为子类型 (0=BigInt, 1=BigRat, 2=Float)，bits 31..0 为 BigId
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Pod, Zeroable)]
pub struct Coeff8(pub u64);

impl Coeff8 {
    pub const SMALL_BITS: u32 = 62;
    pub const COEFF_MAX: i64 = (1i64 << Self::SMALL_BITS) - 1;
    pub const COEFF_MIN: i64 = -Self::COEFF_MAX;

    pub const TAG_SMALL_RAT: u64 = 0b01 << 62;
    pub const TAG_BIG_REF: u64   = 0b10 << 62;
    pub const TAG_MASK: u64      = 0b11 << 62;

    pub const ZERO: Self = Self(0);
    pub const ONE: Self  = Self(1);

    #[inline(always)]
    pub const fn is_small_int(self) -> bool {
        let tag = self.0 >> 62;
        tag == 0b00 || tag == 0b11
    }

    #[inline(always)]
    pub const fn as_small_int(self) -> Option<i64> {
        if self.is_small_int() {
            Some(self.0 as i64)
        } else {
            None
        }
    }

    #[inline(always)]
    pub const fn from_small_int(v: i64) -> Option<Self> {
        if v >= Self::COEFF_MIN && v <= Self::COEFF_MAX {
            Some(Self(v as u64))
        } else {
            None
        }
    }

    /// 构造内联小有理数（要求调用方已约分且 den > 1）
    #[inline(always)]
    pub const fn from_small_rat(num: i32, den: u32) -> Option<Self> {
        const NUM_MAX: i32 = (1 << 29) - 1;
        const NUM_MIN: i32 = -(1 << 29);
        if num >= NUM_MIN && num <= NUM_MAX && den > 1 {
            let num_bits = ((num as u32) & 0x3FFF_FFFF) as u64;
            Some(Self(Self::TAG_SMALL_RAT | (num_bits << 32) | (den as u64)))
        } else {
            None
        }
    }

    #[inline(always)]
    pub const fn as_small_rat(self) -> Option<(i32, u32)> {
        if (self.0 & Self::TAG_MASK) == Self::TAG_SMALL_RAT {
            let raw_num = ((self.0 >> 32) & 0x3FFF_FFFF) as i32;
            // 30-bit 符号扩展至 i32
            let num = (raw_num << 2) >> 2;
            let den = (self.0 & 0xFFFF_FFFF) as u32;
            Some((num, den))
        } else {
            None
        }
    }

    #[inline(always)]
    pub const fn from_big_int_id(id: BigId) -> Self {
        Self(Self::TAG_BIG_REF | (id.0 as u64))
    }
}

/// 对齐 FLINT nmod_t (24 Bytes)：用于 CPU 端单字模算术与 GPU Uniform 常量
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct Nmod {
    pub n: u64,
    pub ninv: u64,
    pub norm: u64,
}

const _: () = assert!(std::mem::size_of::<Nmod>() == 24);

impl Nmod {
    /// Möller–Granlund 预计算逆元
    pub const fn new(n: u64) -> Self {
        assert!(n > 1);
        let norm = n.leading_zeros() as u64;
        let d = n << norm;
        let num = ((!d) as u128) << 64 | (u64::MAX as u128);
        let ninv = (num / (d as u128)) as u64;
        Self { n, ninv, norm }
    }

    #[inline(always)]
    pub const fn add(self, a: u64, b: u64) -> u64 {
        let neg = self.n - a;
        if neg > b { a + b } else { b - neg }
    }

    #[inline(always)]
    pub const fn sub(self, a: u64, b: u64) -> u64 {
        if a >= b { a - b } else { self.n - b + a }
    }

    #[inline(always)]
    pub const fn mul(self, a: u64, b: u64) -> u64 {
        let b_norm = b << self.norm;
        let p = (a as u128) * (b_norm as u128);
        let u1 = (p >> 64) as u64;
        let u0 = p as u64;
        let d = self.n << self.norm;
        let q = ((u1 as u128) * (self.ninv as u128)) + (p);
        let q1 = (q >> 64) as u64;
        let r = u0.wrapping_sub((q1.wrapping_add(1)).wrapping_mul(d));
        let r = if r > (q as u64) { r.wrapping_add(d) } else { r };
        let r = if r >= d { r - d } else { r };
        r >> self.norm
    }
}

```

#### 6. `crates/zym-core/src/intern.rs`（128B 对齐分片驻留表）

照搬 Alkahest 的 8 字节 `Slot8` 与 128 字节缓存行对齐分片设计，利用高位哈希选分片、低 32 位存槽位，扩容时无需重哈希节点。

```rust
use hashbrown::HashTable;
use parking_lot::RwLock;

/// 8 字节驻留槽位：不存节点数据，碰撞时通过 id 回指 Arena 比较
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Slot8 {
    pub id: u32,
    pub hash32: u32,
}

const _: () = assert!(std::mem::size_of::<Slot8>() == 8);

/// 128 字节对齐（独占 2 条缓存行），彻底消除多线程并发 Intern 时的伪共享 (False Sharing)
#[repr(align(128))]
pub struct Shard {
    pub table: RwLock<HashTable<Slot8>>,
}

impl Default for Shard {
    fn default() -> Self {
        Self {
            table: RwLock::new(HashTable::new()),
        }
    }
}

pub struct ShardedIndex {
    shards: Box<[Shard]>,
    shard_shift: u32,
}

impl ShardedIndex {
    pub fn new(num_shards: usize) -> Self {
        let n = num_shards.next_power_of_two().clamp(4, 64);
        let shard_shift = 64 - n.trailing_zeros();
        let shards = (0..n).map(|_| Shard::default()).collect::<Vec<_>>().into_boxed_slice();
        Self { shards, shard_shift }
    }

    #[inline(always)]
    pub const fn slot_hash(h32: u32) -> u64 {
        (h32 as u64) | ((h32 as u64) << 32)
    }

    #[inline(always)]
    pub fn shard_for(&self, hash64: u64) -> &Shard {
        let idx = (hash64 >> self.shard_shift) as usize;
        &self.shards[idx]
    }

    pub fn clear(&self) {
        for s in self.shards.iter() {
            s.table.write().clear();
        }
    }
}

```

#### 7. `crates/zym-core/src/arena.rs`（Base/Scratch 双区 Arena 与双检锁 Intern）

```rust
use crate::coeff::Coeff8;
use crate::intern::{ShardedIndex, Slot8};
use crate::node::{ExprId, Node8, NodeFlags, NodeMeta, Op};
use foldhash::fast::FixedState;
use std::hash::{BuildHasher, Hash, Hasher};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegionKind {
    Base,
    Scratch,
}

pub struct RegionStorage {
    pub nodes: Vec<Node8>,
    pub children: Vec<ExprId>,
    pub meta: Vec<NodeMeta>,
    pub coeffs: Vec<Coeff8>,
    pub index: ShardedIndex,
}

impl RegionStorage {
    pub fn with_capacity(node_cap: usize, shards: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(node_cap),
            children: Vec::with_capacity(node_cap * 2),
            meta: Vec::with_capacity(node_cap),
            coeffs: Vec::with_capacity(node_cap / 4),
            index: ShardedIndex::new(shards),
        }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.children.clear();
        self.meta.clear();
        self.coeffs.clear();
        self.index.clear();
    }
}

pub struct Arena {
    pub base: RegionStorage,
    pub scratch: RegionStorage,
    /// 固定种子保证跨进程/跨设备 hash64 与规范序 100% 可复现
    hasher_state: FixedState,
}

impl Default for Arena {
    fn default() -> Self {
        Self::new(65536, 16)
    }
}

impl Arena {
    pub const DETERMINISTIC_SEED: u64 = 0x5A59_4D5F_4341_5330; // "ZYM_CAS0"

    pub fn new(initial_cap: usize, num_shards: usize) -> Self {
        let mut arena = Self {
            base: RegionStorage::with_capacity(initial_cap, num_shards),
            scratch: RegionStorage::with_capacity(initial_cap / 4, num_shards),
            hasher_state: FixedState::with_seed(Self::DETERMINISTIC_SEED),
        };
        // 预驻留槽位 0 (Zero) 与槽位 1 (One)
        let zero_id = arena.intern_small_int(RegionKind::Base, 0);
        let one_id = arena.intern_small_int(RegionKind::Base, 1);
        debug_assert_eq!(zero_id, ExprId::ZERO);
        debug_assert_eq!(one_id, ExprId::ONE);
        arena
    }

    #[inline(always)]
    pub fn node(&self, id: ExprId) -> Node8 {
        if id.is_scratch() {
            self.scratch.nodes[id.index()]
        } else {
            self.base.nodes[id.index()]
        }
    }

    #[inline(always)]
    pub fn meta(&self, id: ExprId) -> NodeMeta {
        if id.is_scratch() {
            self.scratch.meta[id.index()]
        } else {
            self.base.meta[id.index()]
        }
    }

    #[inline(always)]
    pub fn children(&self, id: ExprId) -> &[ExprId] {
        let reg = if id.is_scratch() { &self.scratch } else { &self.base };
        let n = reg.nodes[id.index()];
        if n.arity == 0 {
            &[]
        } else if n.arity < 0xFFFF {
            let start = n.payload as usize;
            &reg.children[start..start + (n.arity as usize)]
        } else {
            let start = n.payload as usize;
            let len = reg.children[start].0 as usize;
            &reg.children[start + 1..start + 1 + len]
        }
    }

    /// 计算节点内容的确定性 64-bit 哈希（基于子节点的 hash64 而非 ExprId）
    pub fn compute_hash64(&self, op: Op, flags: u8, leaf_payload: u64, children: &[ExprId]) -> u64 {
        let mut h = self.hasher_state.build_hasher();
        (op as u8).hash(&mut h);
        flags.hash(&mut h);
        if children.is_empty() {
            leaf_payload.hash(&mut h);
        } else {
            children.len().hash(&mut h);
            for &cid in children {
                self.meta(cid).hash64.hash(&mut h);
            }
        }
        h.finish()
    }

    pub fn intern_small_int(&mut self, kind: RegionKind, val: i64) -> ExprId {
        let op = if val == 0 { Op::Zero } else { Op::Int };
        let coeff = Coeff8::from_small_int(val).expect("fits in 62-bit small int");
        let hash64 = self.compute_hash64(op, NodeFlags::EXACT, coeff.0, &[]);
        let meta = NodeMeta {
            hash64,
            feat_mask: 0,
            n_trig: 0,
            n_ops: 0, // SymPy 规则：整数 count_ops 代价为 0
        };
        let reg = match kind {
            RegionKind::Base => &mut self.base,
            RegionKind::Scratch => &mut self.scratch,
        };
        let h32 = hash64 as u32;
        let th = ShardedIndex::slot_hash(h32);
        let shard = reg.index.shard_for(hash64);

        if let Some(slot) = shard.table.read().find(th, |s| {
            s.hash32 == h32 && {
                let n = reg.nodes[s.id as usize];
                n.op == (op as u8) && reg.coeffs[n.payload as usize] == coeff
            }
        }) {
            return match kind {
                RegionKind::Base => ExprId::new_base(slot.id),
                RegionKind::Scratch => ExprId::new_scratch(slot.id),
            };
        }

        let mut write_guard = shard.table.write();
        if let Some(slot) = write_guard.find(th, |s| {
            s.hash32 == h32 && {
                let n = reg.nodes[s.id as usize];
                n.op == (op as u8) && reg.coeffs[n.payload as usize] == coeff
            }
        }) {
            return match kind {
                RegionKind::Base => ExprId::new_base(slot.id),
                RegionKind::Scratch => ExprId::new_scratch(slot.id),
            };
        }

        let coeff_idx = reg.coeffs.len() as u32;
        reg.coeffs.push(coeff);
        let id = reg.nodes.len() as u32;
        reg.nodes.push(Node8 {
            payload: coeff_idx,
            arity: 0,
            flags: NodeFlags::EXACT,
            op: op as u8,
        });
        reg.meta.push(meta);
        write_guard.insert_unique(th, Slot8 { id, hash32: h32 }, |s| {
            ShardedIndex::slot_hash(s.hash32)
        });

        match kind {
            RegionKind::Base => ExprId::new_base(id),
            RegionKind::Scratch => ExprId::new_scratch(id),
        }
    }
}

```

---

### 二、 接下来让 AI Agent 编写的第一阶段代码清单（P0 + P1）

你可以按以下 **4 个递增的子任务**让 AI Agent 逐步实现并补全单元测试。每个任务都有明确的源码级参考标准与性能红线：

#### 任务 1：无锁分块 `ChunkedVec` 与 `ScratchRegion` 晋升回收 (`crates/zym-core/src/arena.rs`)

* **背景**：当前骨架中的 `RegionStorage` 用了普通 `Vec`，在多线程并发 `intern` 时需要 `&mut self`。参考 `08-alkahest.md` §2.4 的 `boxcar::Vec` 设计，需要将底层存储升级为**无锁读、分块追加**的容器。

* **要求 Agent 实现**：

1. 编写固定块大小（65,536 元素/块，即 `id >> 16` 选块、`id & 0xFFFF` 取偏移）的 `ChunkedArenaVec<T>`，支持 `&self` 下的无锁随机读和受分片锁保护的尾部追加。

2. 实现复合节点的通用驻留函数 `Arena::intern_node(&self, kind: RegionKind, op: Op, flags: u8, children: &[ExprId], meta: NodeMeta) -> ExprId`（包含 `arity >= 0xFFFF` 超宽节点的 `children[payload] = len` 编码）。

3. 实现 `Arena::promote_to_base(&self, scratch_id: ExprId) -> ExprId`（使用显式栈后序遍历，将 `ScratchRegion` 中的结果子图递归复制驻留到 `BaseRegion`）以及 `Arena::reset_scratch(&mut self)`。

#### 任务 2：确定性内容规范序与零分配 TLS Scratchpad (`crates/zym-core/src/canonical.rs` & `symbol.rs`)

* **背景**：修复 `08-alkahest.md` §2.7 按 `ExprId` 排序不可复现的缺陷，以及消除 `05-symengine.md` §4.5 每层 `Add/Mul` 3~4 次堆分配的开销。

* **要求 Agent 实现**：

1. **`symbol.rs`**：基于无锁读追加数组 + `RwLock<HashMap<String, u32>>` 实现全局/池级符号驻留表，支持属性位（`LINEAR`, `SYMMETRIC`, `SCALAR` 等，参考 `01-symbolica.md` §2.2）。

2. **确定性全序比较器 `cmp_canonical(arena: &Arena, a: ExprId, b: ExprId) -> Ordering**`：

* 若 `a == b` 返回 `Equal`；
* 先比较 `(arena.node(a).op, arena.meta(a).hash64)` 与 `(arena.node(b).op, arena.meta(b).hash64)`（常数 `Int/Rat` 的 `Op` 最小，天然排在 index 0 充当系数槽）；

* 若 `hash64` 发生碰撞且 `a != b`，执行基于显式栈的字典序结构比较。

1. **零分配 `add` 与 `mul` 构造器**：

* 使用 `thread_local! { static SCRATCH: RefCell<SmallVec<[ExprId; 64]>> }` 作为暂存区；

* **Flatten**：展平同类的嵌套 `Add` 或交换律 `Mul`（上限 `MAX_FLAT_ARITY = 131_072`）；

* **Sort & Merge**：对暂存区排序（长度 `< 16` 用插入排序），单趟扫描合并同类项（`Add` 提取 `HAS_COEFF` 系数相加，如 `2*x + 3*x -> 5*x`；`Mul` 合并同底数 `Pow` 的指数，如 `x * x^2 -> x^3`）；

* **Trivial 折叠**：剔除 `Add` 中的 `0`、`Mul` 中的 `1`；若 `Mul` 含 `0` 直接返回 `ExprId::ZERO`；空 `Add -> 0`，空 `Mul -> 1`，单项直接剥壳返回该项；

* **元数据同步计算**：在构造节点时同步算出 `NodeMeta` 的 `feat_mask`、`n_trig` 和 `n_ops`（严格遵循 `06-sympy.md` §4.1.3 的 `count_ops` 权重：正整数计 0，`Pow` 计 1，`Add/Mul` 计 `arity - 1`）。

#### 任务 3：`Coeff8` 完整算术、大数侧表 `BigArena` 与 `Fp30` (`crates/zym-core/src/coeff/`)

* **背景**：对齐 `02-flint-core.md` §2.1 的 `fmpz` 升降级语义与 `07-gmpy2.md` §3.2 的线程本地缓存池，以及 `04-cumodp.md` §4.1 的 30-bit 素数域算术。

* **要求 Agent 实现**：

1. **`coeff/bigint.rs`**：基于 `malachite-nz` 实现 `BigArena`，管理任意精度整数与有理数，并提供 `_demote_val` 逻辑（当大数运算结果落回 $\pm(2^{62}-1)$ 或小有理数范围时，自动降级回内联 `Coeff8`）。

2. **`coeff/mod.rs`**：补全 `Coeff8` 的 `add / sub / mul / div / neg / gcd`：

* `SmallInt + SmallInt` 走 `i64` 溢出检测快路径；

* `SmallInt * SmallInt` 走 `i128` 快路径；

* `SmallRat` 运算用 `i128` 算分子分母并做快速 Stein Binary GCD 约分，超界才晋升至 `BigArena`。

1. **`coeff/fp30.rs`**：实现 `Fp30(pub u32)` 与 `FourierPrime`（24 Bytes，见 `04-cumodp.md` §2.1 & §7.4），包含预计算 $p = 469762049$ 等常用 NTT 素数常量，以及纯 `u32` 的 16-bit limb 分解 `mul_hi_lo_16` 和两乘法 `fourier_reduction`（作为后续 WGSL 着色器的 CPU 对拍黄金基准）。

#### 任务 4：单字打包多元稀疏多项式与 CPU Johnson 堆乘法 (`crates/zym-poly`)

* **背景**：对齐 `02-flint-core.md` §2.5 & §4.3–4.4 的 `mpoly` 核心算法。

* **要求 Agent 实现**：

1. **`ctx.rs` & `monomial.rs**`：实现统一位宽 $b \in \{8, 16, 21, 32, 64\}$ 的单字（`u64`）与多字指数打包、最高位 Overflow Guard 掩码生成、LEX/DEGLEX/DEGREVLEX 的 `cmpmask` 异或比较、单指令单项式加减与整除判定 (`((a - b) & overflow_mask) == 0`)。

2. **`mpoly.rs`**：实现 `ZymPoly`（`coeffs: Vec<Coeff8>`, `exps: Vec<u64>`, `bits: u8`）与 `Arena` DAG 之间的双向提取/回填转换。

3. **`mul/johnson.rs`**：实现 CPU 端的 **Johnson Min-Heap 链式堆归并乘法**（总是交换使左操作数项数更少，使用链式同指数挂载 + 3-word `i128` 累加器，复杂度 $O(\ell_A \ell_B \log \min(\ell_A, \ell_B))$，内存 $O(\min(\ell_A, \ell_B))$）。

---

### 三、 第一阶段验收标准（让 AI Agent 必须跑通的 3 个测试）

在交给 AI Agent 执行时，要求它在交付代码的同时必须通过以下三个测试：

1. **尺寸与对齐静态断言**：`Node8 == 8B`、`Coeff8 == 8B`、`Slot8 == 8B`、`NodeMeta == 16B`、`Nmod == 24B`、`align_of::<Shard>() == 128`。

2. **跨顺序规范形可复现性测试**：创建两个独立的 `Arena`，Arena 1 按 `x, y, z` 顺序注册并构造 `(x + y + z) * (z + y + x)`，Arena 2 按 `z, y, x` 逆序注册并构造 `(z + x + y) * (x + z + y)`。断言两个 Arena 最终根节点展开后的 `NodeMeta.hash64` 与子节点拓扑序列 **100% 逐字节一致**。

3. **零分配与吞吐基准 (`benches/p0_arena_intern.rs`)**：对已驻留的表达式重复调用 `arena.add(a, b)` / `arena.mul(a, b)` 100 万次，断言堆内存分配次数为 `0`；在 `zym-poly` 中跑通 Fateman 经典基准 $((1 + x + y + z + t)^{20}) \cdot ((1 + x + y + z + t)^{20} + 1)$ 的单字打包 Johnson 堆乘法。

需要我直接为你生成一段喂给本地 Coding Agent（如 Claude Code / Cursor）的阶段一执行指令（Prompt）吗？
