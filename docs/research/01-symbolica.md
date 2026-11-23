# Symbolica (v3.0.2, commit 238dc61) — Atom 字节树布局、全局状态、匹配器、求值/Codegen 与多项式内核

> 调研对象：`/home/todd/Code/symbolica`，`Cargo.toml:20` 版本 `3.0.2`，git HEAD `238dc61`（v3.0.2）。
> 全部结论以源码 `path:line` 为证据；无法从源码静态确认的标 **[推断]**；源码中不存在的写"未找到"。
> 未修改参考库源码，未运行任何构建/测试。

---

## 0. 结论摘要（TL;DR）

1. **Atom 不是 flat arena，也不是 tagged pointer / NaN-boxing**：`Atom` 是 7 变体 Rust enum，每个变体持有一个 `Vec<u8>`（`src/atom.rs:3244-3259`，各类型 `src/atom/representation.rs:1140/1252/1330/1476/1554/1708`）。整棵子树是一段**连续、自描述、无指针**的字节串；节点之间靠"长度前缀 + 递归扫描"寻址，**没有任何子节点偏移表**。
2. **节点头 = 1 字节 tag/flag**：低 3 bit 是类型（Num=1,Var=2,Fun=3,Mul=4,Add=5,Pow=6），bit7 是 `NOT_NORMALIZED`（脏缓存），bit3-6 复用为符号属性 / `MUL_HAS_COEFF` / `POW_HAS_SMALL_INT`（`src/atom/representation.rs:38-64`）。
3. **极小内联数**：`-15..=15` 的整数压成 **1 字节**，header = `((v+16)<<3)|NUM_ID`（`src/atom/representation.rs:66-77`）；其余有理数走"packed pair"：1 tag + 分子 1/2/4/8 字节 + 分母（=1 时省略）→ Num 节点最小 3 字节（`src/atom/coefficient.rs:1052-1135`）。小型 Var（id≤255、无属性）= **3 字节**；`f(x)` = **8 字节**；`x+y` = **10 字节**。仓库自带 `debug` 测试给出 `v1+f1(v2)` = **15 字节**的逐字节 dump（`src/atom.rs:4911-4923`）。
4. **零全局 hash-consing**：`Atom: Clone` 是 `Vec<u8>` 深拷贝（`src/atom.rs:3238`，各 struct `#[derive(Clone)]`）。唯一"驻留"的是符号名表 `State.str_to_id`（`src/state.rs:288-291`）和 `ID_TO_STR: AppendOnlyVec`（`src/state.rs:271`）；`AliasedAtom` 只是"命名子表达式 + 打印别名"（`src/atom/alias.rs:30-33`），不做自动去重。
5. **全局状态是一个 `RwLock<State>` + 三张 append-only 表**：`STATE: OnceLock<RwLock<State>>`、`ID_TO_STR`、`FINITE_FIELDS`、`VARIABLE_LISTS`、三个 `AtomicUsize` offset（`src/state.rs:269-276`）。注册符号必须拿写锁（`src/state.rs:803-806`, `src/atom.rs:1194`）；读符号名走无锁 append-only（`src/state.rs:1137-1168`）。
6. **匹配器是迭代式"带回溯点的状态机"，不是递归**：`SubSliceIterator` 用 `used_flag: Vec<bool>` + `compatibility_flag: Vec<u64>`（每 pattern 位置 1 bit，最多 64 位）+ `Checkpoint(usize)` 恢复 match stack（`src/id.rs:5548-5566`, `4987-4996`, `6100-6250`）。交换律/结合律（AC）匹配的复杂度上界是组合数乘积（最坏阶乘级），靠 `could_match`（`src/id.rs:3005-3058`）与 64-bit 兼容位图剪枝。
7. **求值器先线性化为 SSA 指令，再跑 3 段优化**：`ExpressionEvaluator`（`src/evaluate/evaluator.rs:8-15`）→ `remove_common_instructions()`（按重命名后操作数做 CSE，Add/Mul 操作数排序实现 AC 归并，`src/evaluate/evaluator.rs:821-978`）→ `remove_common_pairs()`（CPE，`src/evaluate/evaluator.rs:980-1120`）→ `optimize_stack()`。构造期 CSE 的键就是 Atom 原始字节：`HashMap<CompactAtomView<'a>, Slot>`（`src/evaluate/tree.rs:1657`, `1724`）。
8. **SymJIT 是 CPU JIT（外部 crate `symjit 2.27.3`）**：`translator.append_add/mul/pow/...` 逐条翻译 SSA（`src/evaluate/backend.rs:597-696`），默认 `optimization_level = 3`、`direct_translation = false`（`src/evaluate/backend.rs:430-437`）。**CUDA 只是"生成 C 源码 + dlopen 一个已编译 .so"**（`src/evaluate/export.rs:515-760`, `src/evaluate/backend.rs:100-125`, `CudaLoadSettings.block_size=256` at `src/evaluate/backend.rs:60-78`）；仓库内**没有 GPU 运行时**（无 wgpu/cuLaunch 调用）。
9. **多项式是双层 SoA 稀疏表示**：`coefficients: Vec<F::Element>` + `exponents: Vec<E>`（每项 `nvars` 个指数，行优先展平），`Arc<PolynomialContext>` 里故意 `_pad: [u64; 14]`（112 B）把热字段推到下一条 cache line（`src/poly/polynomial.rs:774-788`, `814-838`）；`sizeof(MultivariatePolynomial) = 56`（测试断言 `src/poly/polynomial.rs:8602-8605`）。乘法按规模在 total-degree 稠密 / mixed-radix 稠密 / heap 归并之间切换（`src/poly/polynomial.rs:2359-2374`, `4562-4600`）。
10. **Wasm 用 malachite + astro-float 替换 GMP/MPFR**：`wasm = ["integer-malachite","float-astro","binary_size","dep:getrandom"]`（`Cargo.toml:64`），numerica 用 `malachite-nz`/`astro-float` 实现同一套 trait（`lib/numerica/src/domains/backend/integer.rs:17-29`, `float.rs:183-230`）；wasm 上线程被强制 clamp 到 1（`src/license.rs:679-692`），且 `native_code_generation` 不在 wasm feature 集内。

---

## 1. 版本、源码地图与依赖

- 版本 / HEAD：`3.0.2` / `238dc61`（`Cargo.toml:20-22`，`git log -1`）。
- 规模：`src/**.rs` 共 104 文件、约 **198,002 行**（`find src -name '*.rs' | wc -l` / `wc -l`）。关键文件行数：
  - `src/atom/representation.rs` 4329，`src/atom/core.rs` 2614，`src/atom.rs` 5117，`src/atom/coefficient.rs` 1272
  - `src/id.rs` 7697（模式匹配/替换），`src/transformer.rs` 1310
  - `src/evaluate/evaluator.rs` 1926，`src/evaluate/tree.rs` 6148，`src/evaluate/export.rs` 3272，`src/evaluate/backend.rs` 3435
  - `src/poly/gcd.rs` 12807，`src/poly/factor.rs` 18143，`src/poly/polynomial.rs` 9990，`src/poly/resultant.rs` 1543，`src/poly/groebner.rs` 3675
  - workspace 内 `lib/numerica`（`numerica 3.1.0`）：`domains/finite_field.rs` 约 2900 行 + `finite_field/{montgomery,polynomial_kernels,remainder_kernels,geometric_sequence_kernels}.rs` 共 1726 行。
- 外部依赖（`Cargo.toml:121-167`）：`numerica 3.1.0`、`graphica 3.0.1`、`ahash 0.8.7`、`append-only-vec 0.1`、`rayon 1.8`、`smallvec 1.13`、`smartstring 1.0`、`wide 1.4`、`brotli 8.0`；可选：`rug 1.27`(GMP/MPFR)、`symjit 2.27.3`、`libloading 0.9`、`pyo3 0.28`、`wolfram-library-link`、`flint3-sys`(仅 bench)。
- 本次实际阅读（行号范围；省略号表示中间未读）：
  - `src/atom.rs:1-120,750-2060,2400-3620,4270-4340,4880-4960`；`src/atom/representation.rs:1-1160,1140-1850,1900-2200,2414-2730,2960-3100,3298-3400`；`compact.rs:1-120,250-265`；`src/atom/coefficient.rs:1-260,409-650,1010-1140,1180-1215`；`src/normalize.rs:1-240,250-460,640-860,896-1290`
  - `src/state.rs:1-600,760-1210,1580-1660`；`src/id.rs:40-280,3000-3100,3650-3770,4460-4820,4970-5400,5420-6300,6298-6410`；`src/transformer.rs:1-460,660-720`；`src/utils.rs:1-30`；`src/license.rs:679-700`；`src/streaming.rs:1-120`
  - `src/evaluate.rs:1-130,1550-1600`；`instruction.rs:1-180,540-780`；`evaluator.rs:1-180,760-1130`；`function_map.rs:500-620`；`backend.rs:1-130,300-720`；`export.rs:200-330,380-760,920-1000`；`tree.rs:1-180,1640-1760,2260-2340,2570-2620,4380-4410`
  - `src/poly.rs:1-220,600-850`；`src/poly/polynomial.rs:1-200,760-850,2300-2430,4560-4900,8600-8610`；`src/poly/gcd.rs:30-90,600-700,1450-1700,4090-4200,6650-6900`；`src/poly/factor.rs:30-130,880-960,1160-1240,4880-4990,5140-5200,9890-9960,11000-11030`；`src/poly/resultant.rs:1-200,640-880`；`src/poly/groebner.rs:780-900`
  - `lib/numerica/src/domains/finite_field.rs:1-120,200-330,740-760,1000-1100,1440-1540,2140-2230,2500-2600`；`finite_field/{montgomery,polynomial_kernels,remainder_kernels,kernels}.rs:1-300`；`src/domains/integer.rs:60-130`；`backend/{integer,float}.rs:1-240`；`src/lib.rs:1-60`；`Cargo.toml:1-200`

---

## 2. 字节级内存布局

### 2.1 顶层对象：enum + `Vec<u8>`，不是 arena

```rust
// src/atom.rs:3238-3259
#[derive(Clone)]
pub enum Atom { Num(Num), Var(Var), Fun(Fun), Pow(Pow), Mul(Mul), Add(Add), Zero }
```

- 每个变体的结构体**只有一个字段** `data: RawAtom`，`RawAtom = Vec<u8>`、`BorrowedRawAtom = [u8]`（`src/atom/representation.rs:462-465`）。
- 因此一个 `Atom` 就是一次堆分配：**头部 24 B（ptr/cap/len）+ 数据字节**。`Atom::Zero` 是不分配的单位变体（`src/atom.rs:3257-3259`）。
- 尺寸（静态推算）**[推断]**：

| 类型 | 字段 | `size_of` | 依据 |
|---|---|---|---|
| `Num`/`Var`/`Fun`/`Pow`/`Mul`/`Add` | `Vec<u8>` | **24 B** | 64-bit `Vec<T>` 布局 |
| `Atom` | 6×24 B + unit | **24 B（niche 优化）或 32 B（8 B tag+pad）** | rustc 对 `Vec` 非空指针对齐 niche 的利用；仓库无 `size_of::<Atom>()` 断言，故两项都列出 |
| `InlineVar` | `[u8;16]` + `u8` | **17 B**（align 1） | `src/atom/representation.rs:734-737` |
| `InlineNum` | `[u8;24]` + `u8` | **25 B**（align 1） | `src/atom/representation.rs:820-823` |
| `CompactAtomView<'a>` | `&'a [u8]` | **16 B**（`repr(transparent)`，有断言） | `src/atom/representation/compact.rs:30-36, 257-261` |
| `AtomView<'a>` | 6 变体，每变体 `&[u8]` | **24 B** **[推断]** | 16 B payload + 8 B tag，无 niche |
| `Symbol` | `u32` + `u8` + 9×`bool` | **16 B** **[推断]** | `src/atom.rs:758-770`，align 4 |
| `Integer` | enum: `i64` / `DoubleInteger(16B)` / `MultiPrecisionInteger` | **24 B**（调试断言） | `lib/numerica/src/domains/integer.rs:5231-5233` |
| `Rational` | `Fraction<Integer>` | **48 B**（断言） | `lib/numerica/src/domains/integer.rs:5235` |
| `FiniteFieldElement<Integer>` | `Integer` | **24 B**（断言） | 同上 `:5237` |
| `Complex<Integer>` | 2×`Integer` | **48 B**（断言） | 同上 `:5238` |
| `MultivariatePolynomial<F,E,O>` | 2×`Vec` + `Arc` | **56 B**（测试断言） | `src/poly/polynomial.rs:8602-8605` |

**关键否定结论**：没有 tagged pointer、没有 NaN-boxing、没有 inline small int（除 1 字节内联整数的**编码**，不是指针打包）、没有 `SmallVec` 参与节点存储（`SmallVec` 只用在 `normalize.rs:5` 的临时数组和多项式算法里）、没有 `Arc` 共享子节点（`Atom` 的 `Clone` 是深拷贝）。

### 2.2 1 字节节点头（tag + flags）

```rust
// src/atom/representation.rs:38-64
const NUM_ID=1; VAR_ID=2; FUN_ID=3; MUL_ID=4; ADD_ID=5; POW_ID=6;
const TYPE_MASK=0b00000_111;
const NOT_NORMALIZED=0b10000_000;
const SYM_LINEAR_FLAG=0b01000_000;   // bit6
const SYM_SYMMETRIC_FLAG=0b00100_000; // bit5
const SYM_ANTISYMMETRIC_FLAG=0b00010_000; // bit4
const SYM_CYCLESYMMETRIC_FLAG=0b00110_000; // bit5|bit4
const SYM_SCALAR_FLAG=0b00001_000;  // bit3
const MUL_HAS_COEFF_FLAG=0b01000000; // bit6 (Mul 专用)
const POW_HAS_SMALL_INT_FLAG=0b00001000; // bit3 (Pow 专用)
```

```
header byte (8 bit)
bit   7   6   5   4   3   2   1   0
    +---+---+---+---+---+---+---+---+
    | D | A | A | A | A |  type (3) |
    +---+---+---+---+---+---+---+---+
      |   |               |
      |   |               +-- 001 Num, 010 Var, 011 Fun,
      |   |                   100 Mul, 101 Add, 110 Pow
      |   +------------------ Var/Fun: symbol attributes
      |                        Mul: MUL_HAS_COEFF_FLAG(bit6)
      |                        Pow: POW_HAS_SMALL_INT_FLAG(bit3)
      +---------------------- NOT_NORMALIZED (dirty: needs re-normalization)
```

`AtomView::from` 类解码只做 `raw[0]&TYPE_MASK` 分发（`src/atom/representation.rs:1109-1121`）；`Atom::Ord` 先比原始字节，不相等才结构比较（`src/atom.rs:3341-3359`）。

### 2.3 变长整数编码 "packed pair"

一个 tag 字节同时编码分子/分母宽度和符号（`src/atom/coefficient.rs:19-39`）：

```
packed pair tag
bit   7   6 5 4   3 2 1 0
    +---+-------+---------+
    | S | den   | num     |
    +---+-------+---------+
 S=1: 负号（只用于 i64 分子）
 num  (低4位): 1=u8, 2=u16, 3=u32, 4=u64   -> 1/2/4/8 字节 LittleEndian
 den  (bit4-6): 0=隐式 1（不写字节）, 1=u8, 2=u16, 3=u32, 4=u64
```

- 写侧 `impl PackedRationalNumberWriter for (u64,u64)`：`if self.1 == 1 {}` 分支**完全不写分母字节**（`src/atom/coefficient.rs:1070-1075`）；读侧 `read_packed_denominator` 对 `tag==U8_NUM` 直接返回 1（`:106`）。
- 宽度表 `SKIP_TABLE[128]` 把 tag 映射为"跳过多少字节"，用于 O(1) 跳过整个原子（`src/atom/coefficient.rs:295-318`, `skip_packed_variable:325-329`）。
- 因此 **packed pair 最小 2 字节**（tag + 1 字节分子，分母隐式 1），最大 17 字节（tag + 8 + 8）。

### 2.4 六种节点的精确布局

#### (a) Num —— 内联小整数（1 字节）

```rust
// src/atom/representation.rs:66-77
const fn inline_number_header(value: i64) -> u8 { (((value + 16) as u8) << 3) | NUM_ID }
const fn inline_number_value(header: u8) -> i64 { (header >> 3) as i64 - 16 }
```

```
byte 0
bit  7 6 5 4 3   2 1 0
   +-------------+-----+
   | v+16 (5 bit)| 001 |
   +-------------+-----+
v ∈ [-15,15]  ->  header ∈ {1,9,17,...,249}
```

跨边界时写回普通编码（`canonicalize_number`，`src/atom/representation.rs:79-91`；`write_number:94-106`）。

#### (b) Num —— 普通系数

```
+--------+------------------+---------------------+-------------------+
| NUM_ID | packed pair tag  | numerator (1/2/4/8B)| denominator (0/1/2/4/8B)
+--------+------------------+---------------------+-------------------+
  1 B          1 B                  LE                      LE
```
- `Complex`（虚部非零）额外前置 `COMPLEX=0x0A`（`src/atom/coefficient.rs:452-460`）。
- Float 用 `COMPACT_FLOAT=0x0B`：`[tag][packed(len_re+4, len_im)][re bytes][im bytes]`（`src/atom/coefficient.rs:215-236`, `595-640`）。
- 大整数：`ARB_NUM|ARB_DEN=0x77`，随后 `(num_bytes_signed, den_bytes)` + LSF 原始字节（`src/atom/coefficient.rs:434-450`）。
- Finite field：`FIN_NUM=0x05` + `(value, field_index)` packed pair（`:506-507`, `635`）。
- 有理多项式系数：`RAT_POLY=0x08` + u32 长度 + 不透明 payload（`:243-246`）。

#### (c) Var

```rust
// src/atom/representation.rs:1280-1289
self.data.put_u8(flags | VAR_ID);
// "shift by 1, so that the no-flag case does not take up extra space"
(symbol.id as u64, (extra * 2) as u64 + 1).write_packed(&mut self.data);
```

```
byte0: VAR_ID|attr flags
byte1: pair tag        <- num width encodes id width; den = 2*extra+1
byte2..: symbol.id (1/2/4/8 B LE)
[optional] (2*extra+1) (1/2/4/8 B LE)   <- 仅当 extra != 0
```

- **无属性、id≤255 时 = 3 字节**：`[0x02][0x01][id]`。
- **技巧**：`extra`（real/integer/positive/flat/wildcard_level 的 32-bit 位集，`src/atom/representation.rs:511-535`）被塞进 packed pair 的"分母"字段 = `2*extra+1`；`extra==0` 时分母=1 被省略 → 零额外开销。
- 注意属性也存在 `Symbol` 的 bit 里（`src/atom/representation.rs:540-571`），所以 Var 的 flags 字节是**冗余快照**，用于免 global state 读取。

#### (d) Fun

```rust
// src/atom/representation.rs:1351-1363
self.data.put_u8(flags | FUN_ID | NOT_NORMALIZED);
(0u64, 1).write_packed(&mut self.data);            // 预留长度头（size=0）
((extra as u64) << 32 | symbol.id as u64, 0).write_packed(&mut self.data); // (name_and_attrs, nargs)
update_function_size(&mut self.data, header_end);  // 回填 payload 字节长度
```

```
+--------+--------------------------+----------------------------+---------+
| FUN_ID | size header              | packed(name_and_attrs, nargs)| args... |
+--------+--------------------------+----------------------------+---------+
  1 B      [1, size_u8]     2 B      tag + id(1/2/4/8) [+ attrs 8]
           [2, size_u16]    3 B      den=nargs (1 时省略)
           packed(size,1)  3..9 B
```
- `size header` 的**语义是 payload 字节数**（不含自身），由 `update_function_size` 在增删参数时 `resize_header` 平移（`src/atom/representation.rs:166-190`, `111-151`）。`function_metadata` 根据 `data[1]==1|2|else` 三种形态取 metadata 起点（`:154-164`）。
- **最小 `f()`：`1(tag) + 2([1,size]) + 2(metadata) = 5 B`；`f(x)`（id≤255）：`5 + 3 = 8 B`**（与 §2.5 实测 dump 一致）。

#### (e) Pow

```rust
// src/atom/representation.rs:1497-1510
self.data.put_u8(POW_ID | NOT_NORMALIZED);
self.data.extend(base.get_data());
if let (AtomView::Var(_), AtomView::Num(number)) = (base, exp) {
    if number.data.len() == 1 {                 // 1 字节内联整数
        self.data[0] |= POW_HAS_SMALL_INT_FLAG; // 省掉子节点边界扫描
        self.data.push(number.data[0]);
        return;
    }
}
self.data.extend(exp.get_data());
```

```
[x^3]  base=Var, exp 内联:
+--------+---------+-----------+
| POW_ID | Var(3B) | inline exp|   = 1+3+1 = 5 B
+--------+---------+-----------+
  1 B       3 B        1 B

[x^y]:
+--------+---------+----------+
| POW_ID | base    | exponent |
+--------+---------+----------+
          <-- 无长度/偏移，靠顺序解析 -->
```
`get_base_exp()` 对 small-int 形态直接切片 `data[1..len-1]` / `data[len-1..]`（`src/atom/representation.rs:2513-2536`），不必迭代。

#### (f) Mul / Add —— 变长参数列表

```rust
// src/atom/representation.rs:1578-1583 / 1760-1765（空列表）
self.data.extend_from_slice(&[MUL_ID | NOT_NORMALIZED, 0x11, 0, 0]);
// src/atom/representation.rs:134-151（回填头）
if (nargs | size) <= u8::MAX as u64 && size != 1 {
    resize_header(data, old_end, 4);
    data[1..4].copy_from_slice(&[0x11, nargs as u8, size as u8]);
} else { /* packed(nargs, size) 变长头 */ }
```

```
+--------+------+-------+-------+---------+---------+-----+---------+
| MUL/ADD| 0x11 | nargs | size  | child_0 | child_1 | ... | child_{n-1} |
+--------+------+-------+-------+---------+---------+-----+---------+
  1 B      1 B    1 B     1 B     <---- size bytes total, 无 padding ---->
```

- **`size` 是 payload 总字节数，不是每个孩子的偏移**。孩子的边界只能顺序扫描：`ListIterator::next` 逐节点调用 `skip_rational` / `skip_packed_variable` / `skip_packed_function` / `skip_packed_list`（`src/atom/representation.rs:3018-3100`）。
- **访问第 k 个孩子是 O(k)（按字节），`nth(k)` 就是循环 `next()` k 次**（`src/atom/representation.rs:3036-3052`）。
- 头是 **4 字节**（常见情况：nargs≤255 且 payload≤255），否则 `1 + packed(nargs,size)`（约 3~11 B）。
- 注意 `size != 1` 才用 4 字节紧凑头（否则走变长分支）——与旧格式消歧。

### 2.5 实测字节 dump（仓库自带断言，最硬证据）

`src/atom.rs:4911-4923`：

```rust
let x = parse!("v1+f1(v2)");
assert_eq!(format!("{x:#?}"),
  "AddView { data: [5, 17, 2, 11, 2, 1, 17, 3, 1, 5, 1, 47, 2, 1, 18] }");
assert_eq!(x.as_view().get_byte_size(), 15);
```

逐字节解码：

```
idx : 00 01 02 03 | 04 05 06 | 07 08 09 10 11 | 12 13 14
byte: 05 11 02 0B | 02 01 11 | 03 01 05 01 2F | 02 01 12
      \__ADD 头__/  \_Var v1_/  \_____ Fun f1(v2) _____/
```

| 字节 | 含义 |
|---|---|
| `05` | `ADD_ID`，flags=0（已归一化） |
| `11 02 0B` | packed pair `(2, 11)`：0x11=`U8_NUM|U8_DEN`，2 个参数，payload=11 B |
| `02 01 11` | Var：`VAR_ID`，pair tag `0x01`（1 B 分子、分母隐式 1），id=17 (`v1`) |
| `03 01 05` | Fun：`FUN_ID`，size-header `[1,5]` → payload=5 B |
| `01 2F` | Fun metadata pair `(0x2F=47, 1)`：符号 `f1`，nargs=1（分母隐式） |
| `02 01 12` | Var：id=18 (`v2`)，3 B |

总计 4 + 3 + 8 = **15 B**。这个 dump 同时验证了：Add 头 4 B、Var 3 B、Fun 6 B 头 + 参数、**无对齐/无 padding**。

### 2.6 常见子表达式的字节成本（按上式推算，均标 **[推断]** 除已断言者）

| 表达式 | 编码 | 字节数 |
|---|---|---|
| `0` / `1` / `-15` | inline number | **1** |
| `16`（整数 ≤255） | `[01][01][10]` | **3** |
| `1/2` | `[01][11][01][02]` | **4** |
| `x`（id≤255，无属性） | `[02][01][id]` | **3**（`InlineVar::size = 1+get_packed_size`，`src/atom/representation.rs:776-778`） |
| `x^3` | Pow small-int | **5** |
| `x+y` | Add 头 + 2 Var | **10** |
| `x*y*z` | Mul 头 + 3 Var | **13** |
| `f()` | Fun + 空 metadata | **5** |
| `f(x)` | Fun + 1 Var | **8** |
| `(x+y)^2` | Pow(Add) + inline exp | **12** |
| `v1+f1(v2)` | 实测 | **15** |

**回答提问"单个表达式节点/整棵子表达式多少字节"**：叶子节点 1~3 B；容器节点头 4 B + 孩子；**整棵子表达式就是一棵连续字节树，字节数 = 节点编码之和（无共享、无重复消除）**。同一子表达式出现两次就存两份字节（对比 Zym 的 hash-consing 设计目标）。

### 2.7 遍历/比较成本

- `AtomView::cmp`：先 `self == other`（整段字节相等，memcmp）再 `cmp_structural`（`src/normalize.rs:49-56`；`src/atom.rs:2750-2754`）。
- `Ord for Atom`：原始字节相等 → Equal；否则 `cmp_structural`（`src/atom.rs:3341-3359`）。
- `Hash for Atom/AtomView`：直接 `get_data().hash(state)`，即**对整段字节做 hash**（`src/atom.rs:3334-3339`, `2756-2768`；`MulView`/`AddView` 派生 `Hash` on `&[u8]`，`src/atom/representation.rs:2556-2558`, `2671-2673`）。
- `Add` 归一化的排序键 `get_term_cmp_slice()`：**去掉系数后的原始字节切片**（`src/normalize.rs:25-40`），排序用 `sort_unstable_by(|a,b| a.1.cmp(b.1))`（`src/normalize.rs:1147`）。→ 这是**字节字典序**（注意 packed 整数是 LE，所以顺序不是数值序，但一致性足够做 canonical form）。

---

## 3. 生命周期、不可变性与并发

### 3.1 分配/释放与线程本地池

- 每条 `Atom` 独立 `Vec<u8>` 分配；`Clone` 深拷贝；`Drop` 走全局分配器（默认 feature `faster_alloc` 用 mimalloc，`src/lib.rs:207-208`，`Cargo.toml:52-55`）。
- **线程本地 Workspace 回收池**：`thread_local! { static WORKSPACE: Workspace }`（`src/state.rs:278-281`），`Workspace { atom_buffer: RefCell<Vec<Atom>> }`，容量上限 `ATOM_BUFFER_MAX = 30`（`src/state.rs:1587-1593`）；`new_atom()` 弹出一个 `RecycledAtom`，`return_atom()` 压回（`:1610-1646`）。注意：**回收的是 `Vec` 的容量，不是树结构**（`Atom::to_add()` 等会 clear 并复用 buffer）。
- 常量 `ATOM_CACHE_SIZE_MAX = 20_000_000`（`src/state.rs:1593`）控制某些缓存上限。

### 3.2 全局 State：一个 RwLock + 三张 append-only 表

```rust
// src/state.rs:269-276
static STATE: OnceLock<RwLock<State>> = OnceLock::new();
static ID_TO_STR: AppendOnlyVec<(Symbol, SymbolData)> = AppendOnlyVec::new();
static FINITE_FIELDS: AppendOnlyVec<Zp64> = AppendOnlyVec::new();
static VARIABLE_LISTS: AppendOnlyVec<Arc<Vec<PolyVariable>>> = AppendOnlyVec::new();
static SYMBOL_OFFSET: AtomicUsize = AtomicUsize::new(0);
static FINITE_FIELDS_OFFSET: AtomicUsize = AtomicUsize::new(0);
static VARIABLE_LIST_OFFSET: AtomicUsize = AtomicUsize::new(0);
```

```rust
// src/state.rs:288-291
pub struct State { str_to_id: HashMap<String, Symbol>, builtin_symbols: HashSet<String> }
```

- **没有分片锁**：只有一把 `RwLock<State>`；`get_global_state()` 每次返回 `&'static RwLock`（`src/state.rs:587-592`）。
- **注册路径（多线程）**：`symbol!` → `SymbolBuilder::build()` → `State::get_state_mut()` = `STATE.write().unwrap()`（`src/atom.rs:1193-1195`，`src/state.rs:803-806`）。写锁内：查 `str_to_id`；vacant 时 `id = ID_TO_STR.len() - SYMBOL_OFFSET`，`ID_TO_STR.push(...)`，然后插入 map（`src/state.rs:1050-1131`）。注释明确写"only one thread can insert at a time as the state itself is behind a mutex"（`src/state.rs:773-774`, `1056-1057`）。
- **读路径（热路径，无锁）**：`State::get_name` / `get_symbol_namespace` / `get_symbol_data` / `get_normalization_function` 只读 `AppendOnlyVec`（`src/state.rs:1135-1181`）；`symbol_from_id` 也是无锁（`:710-718`）。`AppendOnlyVec` 保证元素地址稳定、push 不移动旧元素。
- **`unsafe fn State::reset()`**：`SYMBOL_OFFSET.store(ID_TO_STR.len())` 等，使旧 Atom 的 symbol id 失效（`src/state.rs:684-708`）——即 **Atom 不是自包含的**，依赖全局 state 才能解释 symbol id。
- 初始化：`inventory` 收集 `StateInitializer`，按 crate 名拓扑排序执行（`src/state.rs:206-267`, `465-585`）；内建 16 个符号 id 0..15 硬编码（`src/state.rs:300-409`）：`arg=0, coeff=1, exp=2, log=3, sin=4, cos=5, sqrt=6, conj=7, abs=8, if=9, der=10, E=11, PI=12, sep=13, opt=14, alt=15`。

### 3.3 ID 表示、命名空间

- `Symbol { id: u32, wildcard_level: u8, 9×bool }`（`src/atom.rs:758-770`），`get_id() -> u32`（`src/atom.rs:1492`）。**不是 u64**；上限 `u32::MAX-1` 且 panic "Too many variables defined"（`src/state.rs:767-769`, `1052-1054`）。
- **命名空间 = 完全限定名字符串前缀**：`NamespacedSymbol { namespace, symbol, file, line }`（`src/atom.rs:94-103`），`symbol!` 生成 `"<namespace>::<name>"`（`src/atom.rs:158-176`），默认 namespace = `env!("CARGO_CRATE_NAME")`（`src/atom.rs:281-283`）。`str_to_id` 直接以全名为键，因此不同 namespace 同名符号是不同 id；内置符号固定在 `symbolica::` 命名空间（`src/state.rs:424-450`）。
- **通配符级别由名字尾部下划线个数决定**：`get_wildcard_level` 从字符串末尾数 `_`（`src/state.rs:748-758`）；注册时写入 `Symbol.wildcard_level`（`src/state.rs:1060-1061`），Var 编码时再写进 `extra`（`src/atom/representation.rs:529-535`）。

### 3.4 哈希与冲突

- 内部 map 用 **ahash**（`src/atom.rs:62`, `Cargo.toml:129`）。哈希种子：`thread_local! { static HASH_STATE: ahash::RandomState = ahash::RandomState::new(); }`，`thread_local_hash_state()` 克隆 key（`src/utils.rs:12-25`）。**库内没有自定义乘法常数/种子**，全部委托 ahash；`AHasher::default()` 也用于求值器缓存哈希（`src/evaluate/tree.rs:2590-2612`）。
- 符号表 `HashMap<String, Symbol>` 的冲突处理 = 标准开放寻址（hashbrown，ahash 0.8 默认）+ `String` 相等；无自定义 Robin Hood。
- Atom 集合/映射的 key 语义：`Borrow<[u8]>` + `KeyLookup`（`src/atom/representation.rs:467-489`），允许 `HashMap<Atom, _>.get::<[u8]>(view.get_data())`（测试 `src/atom/representation.rs:2235-2242`）。
- **没有全局 hash-consing 表**：`rg -i "hash.?cons|intern"` 在 `src/` 只命中注释与无关项；`AliasedAtom` 是显式命名的别名表 `HashMap<Atom, Atom>`（`src/atom/alias.rs:30-33`），用于压缩输出/打印（`"root, alias=original"`），**不做自动去重、不做原子共享**。

### 3.5 并发的代价分布

| 操作 | 同步开销 |
|---|---|
| 解析/构造表达式（已注册符号） | 0（只读 append-only + thread-local workspace） |
| `symbol!` 首次注册（同名但属性不同会报错） | 全局写锁 + 字符串 hash + `AppendOnlyVec` push（`src/state.rs:844-1131`） |
| 求值/多项式运算 | 无锁；可显式传 `rayon::ThreadPool`（`src/atom/core.rs:1790-1815`, `src/transformer.rs:289`, `674-695`） |
| 大表达式流式处理 | 每 term 一个任务，`LicenseManager::max_threads(n)` 夹取线程数；**wasm 恒为 1**（`src/streaming.rs:684-700`, `src/license.rs:679-692`） |

### 3.6 Wasm 大数妥协：`integer-malachite` + `float-astro`

`Cargo.toml` 把"整数后端"和"浮点后端"做成互斥 feature（默认走 GMP/MPFR）：

```toml
# Cargo.toml:44-64
default = ["tracing_max_level_info","faster_alloc","integer-gmp","float-mpfr","native_code_generation"]
integer-gmp       = ["dep:rug", "numerica/integer-gmp"]        # GMP
integer-malachite = ["numerica/integer-malachite"]             # 纯 Rust
float-mpfr        = ["numerica/float-mpfr"]                    # MPFR
float-astro       = ["numerica/float-astro"]                   # 纯 Rust
wasm = ["integer-malachite", "float-astro", "binary_size", "dep:getrandom"]
```

- **替换机制在 numerica，不在 symbolica**：`RawMultiPrecisionInteger = malachite_nz::integer::Integer`（`integer-malachite`）或 `rug::Integer`（`integer-gmp`）二选一（`lib/numerica/src/domains/backend/integer.rs:17-29`）；浮点同理 `pub use rug::{Float as MultiPrecisionFloat, ...}`（`float-mpfr`，`backend/float.rs:15-21`）或 `astro_float::BigFloat` 模块（`float-astro`，`backend/float.rs:183-230`）。两者都实现同一组 trait（`MultiPrecisionFloat{Rounding,Integer,Rational,Magnitude}`）。
- **编译期强约束**：两两互斥 + 必须二选一，否则 `compile_error!`（`lib/numerica/src/lib.rs:38-45`）。即 **Symbolica 不存在"同时带 GMP 和 malachite"的构建**，wasm 与原生是两套二进制。
- **热路径不变**：`Integer` 仍是 `Single(i64) | Double(DoubleInteger) | Large(MultiPrecisionInteger)`（`lib/numerica/src/domains/integer.rs:90-108`），`DoubleInteger` 是 `[lo:u64, hi:i64]` 的 `repr(C)` 16 B（`:99-108`）。小/中整数在 wasm 与原生上走相同机器码，只有 `Large` 分支换实现。
- **wasm 的额外代价**：
  1. `binary_size` → `ModularGcdFieldWorkspace = u64`（`src/poly/gcd.rs:38-41`），只编译 64-bit 模像路径，二进制更小但小素数场景更慢（**未跑基准，未量化**）。
  2. `native_code_generation` 不在 wasm feature 集 → **SymJIT/CUDA 完全不可用**，wasm 只能解释执行。
  3. `LicenseManager::max_threads` 在 wasm 恒返回 `min(requested,1)`（`src/license.rs:684-687`）→ 所有 Rayon 路径退化为单线程。
  4. AVX2 有限域核有 `#[cfg(target_arch="x86_64")]` 门（`lib/numerica/src/domains/finite_field/montgomery.rs:8`）→ wasm 走标量。
  5. `getrandom` 需 `dep:getrandom`（`Cargo.toml:64,134`）；`directories` 只在非 wasm 依赖（`Cargo.toml:183-184`）。
- **对 Zym 跨平台底座的含义**：
  - **不要把 GMP/MPFR 放进核心 crate**。Symbolica 的"trait 化后端 + 小整数 fast path + 纯 Rust fallback"可移植；但"两个后端互斥、整包重编译"对 Zym 的 GPU 流水线不友好——GPU 侧只接受定长 `u32/u64`，大整数必须留在 CPU。
  - Zym 应把系数域做成**每 dispatch 一种**的编译期参数（`Zp<u32>` / `Zp<u64>` / `f64`），大整数/有理数走 CPU 侧 `malachite`（wasm 可用、纯 Rust、无 FFI），并保留 `rug` 作为 `cfg(not(wasm))` 的加速后端。
  - 若 Zym 目标包含浏览器：**WGSL 基线不支持 64-bit 整数**，有限域只能选 `u32`（p < 2^32，如 Symbolica 的 `2147483659`），大素数域要在 CPU 分块或用两个 u32 模拟——Symbolica 的 `Zp`/`Zp64` 双实现正好给出这条边界。

---

## 4. 规范化与核心算法

### 4.1 触发时机：Eager + "dirty bit"

- 构造 API（`Add::extend`、`Mul::extend`、`Fun::add_arg`）只做**追加**并置 `NOT_NORMALIZED`（`src/atom/representation.rs:1610-1611`, `1374-1375`）。
- 用户可见操作（`AtomCore::add/mul/pow/expand` 等）在结尾调用 `normalize(ws, out)`（`src/atom/core.rs:177-198`；`src/atom/core.rs:588-608`）。
- `needs_normalization()` 只看 header bit7（`src/normalize.rs:653-662`）；`normalize()` 分派到 `normalize_mul/fun/pow/add`（`src/normalize.rs:665-680`）。

### 4.2 规范形式（canonical form）

**Add**：
1. 递归规范化每个 term，吸收/丢弃 `0`，遇到 `Indeterminate` 直接返回（`src/normalize.rs:1080-1110`）。
2. 用 `get_term_cmp_slice()`（去系数后的原始字节）做 `sort_unstable`（`src/normalize.rs:1147`）。
3. `chunk_by(|x,y| x.1==y.1)` 分组同 key 项，合并系数（优先 i64 快速求和，`src/normalize.rs:1130-1185`）。
4. 系数为 0 删除；系数为 1 时"降级"（`2*x -> x`）；若降级暴露出嵌套 Add 则第二遍（`src/normalize.rs:1196-1282`）。

```
normalize_add(a):
  terms = []
  for t in flatten(a):            # 递归 normalize，扁平化嵌套 Add
     if t==0: skip
     terms.push((t, key=bytes_of(t_without_coefficient)))
  sort_unstable(terms by key)     # O(T log T * |key|)
  out = Add
  for group in groupby(terms, key):   # O(T)
     c = sum(coeff(group))
     if c != 0: out.push(term_with_coeff)
  return out
复杂度: O(T log T * L) 字节比较，L=term 字节长度；分组 O(T)
```

**Mul**：先 `sort_by(cmp_factors)`（`src/normalize.rs:732`），`cmp_factors` 保证数字优先（`(Num, _) => Less`，`src/normalize.rs:157-162`）、`x` 与 `x^2` 相邻（按 base 比较，`:163-176`），然后相邻合并同类因子（`merge_factors`，`:303-420`），数字系数置 `MUL_HAS_COEFF_FLAG`（`src/normalize.rs:769-771`）。

**Fun**：属性驱动（Symmetric → 排序；Antisymmetric → 排序 + 符号；Cyclesymmetric → 最小循环旋转，`minimum_rotation_by` O(n) O(1)，`src/utils.rs:27-62`；`src/normalize.rs:1542-1760`）。
**Pow**：`x^0=1`, `x^1=x`, `(x^a)^b` 合并、`x^a*x^b` 合并到 Mul 层（`src/normalize.rs:896-1069`）。

### 4.3 模式匹配：Pattern IR + 迭代状态机 + AC 多集匹配

**Pattern IR**（`src/id.rs:56-79`）：`Literal(Atom) | Wildcard(Symbol,bool 可选) | Fn(Symbol,Vec<Pattern>) | Pow([Pattern;2]) | Mul(Vec) | Add(Vec) | Alternative(Vec) | Transformer(...)`。

**匹配入口**：`AtomMatchIterator`（单节点，`src/id.rs:5375-5383`）与 `AtomTreeIterator`（整树 DFS，显式栈 `Vec<(Option<usize>, usize, ListIterator)>`，`src/id.rs:6298-6302`）。`PatternAtomTreeIterator` = 两者组合（`:6379-6400`）。

**AC 匹配核心 `SubSliceIterator`**（`src/id.rs:5548-5566`）：

```rust
pattern: &'b [Pattern],
target: TypedSlice<'a>,           // 把 Mul/Add/Fun/Pow 统一成 Vec<AtomView>
iterators: Vec<PatternIter>,      // 每个 pattern 元素一个子迭代器或 WildcardIter
used_flag: Vec<bool>,             // target 中每个元素是否已被消费（多集匹配）
compatibility_flag: Vec<u64>,     // 位图：pattern 位置 i 与 target 位置 j 结构上不可能
frame: Option<Checkpoint>,
complete: bool,                   // 是否必须吃完整 slice（partial 匹配时为 false）
ordered_gapless: bool,            // Pow 或非交换函数
cyclic: bool,                     // cyclesymmetric
```

`Checkpoint(usize)` 只记录 match stack 的长度；`restore()` 截断回该长度（`src/id.rs:4987-4996`, `5421`, `5770-5860`）——**回溯 = 栈截断，不递归**。

- **伪代码**（由 `src/id.rs:5865-6249` 的 `SubSliceIterator::next()` 提炼）：

```
next():
  forward = !initialized
  loop:
    if forward and processed == m:                # 所有 pattern 均已绑定
        if complete and any(!used_flag): forward = false   # 还有 target 未消费
        elif single_atom_in_list_guard: forward = false
        else: return used_flag                    # 产出一次匹配
    if forward:
        p = pattern[processed]
        if p is Wildcard(w):
            range = [min(w), min(max(w), size_left)]
            if complete: range 再按后续 pattern 的 min/max 收缩   # 前缀和剪枝
            if range invalid: forward=false; continue
            set w.size_target = greedy ? range.max : range.min
        processed += 1
    # 反向/正向统一处理最后一个 pattern 元素
    if iter[processed-1] is Wildcard:
        if backtracking: restore(resume_point)       # 撤销上次绑定
        loop over k in [start_index..n):
            skip used_flag[k] or compatibility_flag[k] 命中
            mark k used; indices.push(k)
            if |indices| == size_target:
                matched = Single/Multiple(...)       # 1 项特例: 把 Mul/Add 展开
                if match_stack.insert(w, matched) ok:
                    save Checkpoint; continue outer     # 前进到下一个 pattern
                else if StructurallyImpossible and processed<=64 and level==1:
                    compatibility_flag[k] |= 1<<(processed-1)   # 记住死路
            k += 1
        所有放置失败 -> 缩小/放大 size_target（greedy 递减，否则递增）
    else if iter is Node(index, atom_iter):
        从上次 index+1 或 0 开始找未用 target 位置 ii
        对每个 ii：atom_iter.set_new_target(target[ii]); next_result()
        成功 -> 记录 index=ii, used_flag[ii]=true, continue outer
        结构不可能 -> compatibility_flag[ii] |= bit(processed-1)
    失败 -> forward=false; processed -= 1            # 回溯一层
```

**复杂度**：
- 交换律（Add/Mul/Fun）多集匹配最坏 `∏_{i} C(n - Σ_{j<i} s_j, s_i)` → **最坏阶乘级**；对每个候选还要跑 `Condition::evaluate`（`src/id.rs:5429-5440`）。
- 剪枝：`could_match`（`src/id.rs:3005-3058`）做 O(1) 头符号/类型检查；`compatibility_flag` 上限 64 个 pattern 位置（`processed_iterators < 64`，`src/id.rs:6132`, `6196`, `6220`），超出后退化为不剪枝。
- 线性快速路径：`ordered_gapless=true`（Pow）走顺序放置 O(n)；非交换函数 `ordered_gapless=true`（`set_list_target(..., ordered, ...)`，`src/id.rs:5806`）。

**通配符范围/限制**：`WildcardRestriction::{Length, IsAtomType, HasTag, IsLiteralWildcard, Filter, Cmp, NotGreedy}`（`src/id.rs:3652-3675`）；`PatternRestriction` 可挂任意 `MatchStackFn`（`:3762-3770`）；`Condition::evaluate` 三值（`True/False/Inconclusive`，`src/id.rs:3957-3959`），只有 `True` 才把匹配交给 replace（`src/id.rs:5429-5440`）。

**可批量化评估**：匹配状态机本身是"每 pattern 一个线程"的独立任务（`MatchStack` 可按值克隆，`src/id.rs:4708-4724`），**但没有 SIMD/GPU 实现**；AC 多集匹配天然适合 GPU 的位图/排序（见 §7）。

### 4.4 替换

- `ReplaceIterator`（`src/id.rs:6491-6550`）每步"复制目标 + 在给定位置替换一个匹配"（`copy_and_replace`，:6522-6599），匹配位置由 `PatternAtomTreeIterator`（DFS 先序）给出；`rhs_cache: HashMap<(usize, Vec<(Symbol, Match)>), Atom>`（`src/id.rs:2029-2150`），`MatchSettings::cached()` 默认 `rhs_cache_size=100`（`src/id.rs:4642-4652`）。
- `Transformer` 链（`src/transformer.rs:232-314`）是高层策略：`IfElse / IfChanged / ReplaceAll / ReplaceAllMultiple / MapTerms / Collect* / Expand / Series / Permutations / Sort / CycleSymmetrize / Deduplicate / Repeat / Stats`。`MapTerms` 可传 `Arc<rayon::ThreadPool>` 并行（`src/transformer.rs:289`, `674-695`）。

### 4.5 多项式：表示与算法

**表示**（`src/poly/polynomial.rs:774-788`）：

```
MultivariatePolynomial<F,E,O> (56 B)
+-------------------+     +---------------------------------------+
| coefficients: Vec | --->| c0 | c1 | c2 | ...                      |  F::Element
+-------------------+     +---------------------------------------+
| exponents: Vec<E> | --->| e00 e01 .. e0(n-1) | e10 .. | ...      |  行优先展平
+-------------------+     +---------------------------------------+
| context: Arc<PolynomialContext<F>> ---> { _pad:[u64;14]; ring; nvars; variables:Arc<Vec<PolyVariable>> }
+-------------------+                         112 B 故意把热字段推离 Arc 引用计数 cache line
| PhantomData<O>    |
+-------------------+
```
- 每项字节数 = `sizeof(F::Element) + nvars*sizeof(E)`（`src/poly/polynomial.rs:4823-4825`）；默认 `E=u16`（`src/poly/polynomial.rs:774`），`INLINED_EXPONENTS=6` 决定 `SmallVec<[E;6]>`（`src/poly.rs:44`）。Zp + u16 时每项 **4 + 2·nvars** 字节。
- **指数编码（回答提问）**：**存储层不做位压缩**——每项固定 `nvars × sizeof(E)` 字节的原生指数数组，缺失变量写 0；位压缩只出现在**临时键**：`E::pack`（8×u8）/`E::pack_u16`（4×u16）生成单个 u64 用于 heap 归并（`src/poly.rs:226-247`, `287-320`），以及 Kronecker 映射 `kronecker_map/kronecker_inv_map`（`src/poly/polynomial.rs:2693-2730`）和 mixed-radix 稠密索引（`mul_dense`）。
- 按单序排序：`LexOrder` = 指数向量字典序（`src/poly.rs:799-807`），`GrevLexOrder` = 先总度、再逆序字典序（`src/poly.rs:771-797`）；`MonomialOrder` trait 只有 `cmp`（`src/poly.rs:763-768`）。
- 变量可以是 `Symbol / Function(Symbol,Atom) / Power(Atom) / Temporary(usize)`（`src/poly.rs:825-835`）——非多项式部分自动变成新变量（`try_to_polynomial`，`src/atom/core.rs:1376-1428`）。

**乘法选择**（`src/poly/polynomial.rs:2359-2374`）：

```
mul(a,b):
  if 常数 -> 标量乘 ; if nterms==1 -> mul_monomial
  if try_preferred_total_degree_mul_before_mixed_radix:  # 总度单纯形稠密核
  elif try_homogeneous_dense_mul ; elif mul_dense(a,b)   # mixed-radix 稠密卷积
  else heap_mul(a,b)
```

- `heap_mul` 以项数少的一侧为"行"，用 `BinaryHeap<Reverse<u64>>` 归并指数和；指数可打包（≤8 变量且每维 ≤255 → u8×8；≤4 变量 ≤65535 → u16×4）时走 `heap_mul_packed_exp`，键是 **单个 u64**（`src/poly/polynomial.rs:4562-4600`, `4836-4900`）。`BinaryHeap` 归并复杂度 `O(P log m)`，P=乘积项数，m=行数；打包把指数比较降为 u64 加法/比较。
- `mul_dense` 把指数映射到 mixed-radix 稠密索引，分配 `Vec<u32>` 工作区，上限 `MAX_DENSE_MUL_BUFFER_SIZE = 1<<24`（16M u32 = 64 MiB，`src/poly/polynomial.rs:48`）。分块内核 `ChunkedDensePolynomialMulRequest` 定义在 numerica（`lib/numerica/src/kernels.rs:34-44`）。
- **未找到 FFT/NTT/Karatsuba**：`rg "fft|ntt|karatsuba|toom"` 在 `src/poly/*` 无命中；乘法只有稀疏堆归并 + 稠密卷积。**未使用 Z_p/CRT/FFT 做乘法**，CRT 只用于 GCD/resultant/factor 的模像重构。

**GCD**（`src/poly/gcd.rs`）：

```
gcd(a,b):
  if simple_gcd -> normalize
  去除单项式因子 / content
  if (force || auto) && should_use_hu_monagan(...) :
       try gcd_hu_monagan (稀疏插值 + Kronecker 打包 + 离散对数)
  gcd_zippel_auto:
       gamma = gcd(lcoeff(a), lcoeff(b))
       for p in primes:                 # u32 或 u64（高度≥512 bit 才用 u64）
          gp = gcd mod p                 # 递归到一元，Zippel 稀疏插值 + 主变量 lcoeff 预测
          CRT 累积; 有理重构; 精确除法验证
          成功 -> return; 否则换 prime / 更多像
```
- 证据：`src/poly/gcd.rs:6774-6800`（Hu-Monagan vs Zippel 选择）、`6802-6860`（`gcd_zippel_auto`）、`1478-1487`（`should_use_u64_zippel`，阈值 `U64_ZIPPEL_HEIGHT_BITS=512`，`:1459`）、`1598-1615`（prime 迭代器）。
- 复杂度：概率型；`O(#images × (递推一元 GCD + 插值 O(T·d) 次求值))`，Hu-Monagan 的稀疏插值在低项数时优于 Zippel。
- 开关：`GLOBAL_SETTINGS.use_hu_monagan_poly_gcd = true`（默认开）、`force_hu_monagan_poly_gcd = false`（`src/lib.rs:211-230`）。

**因式分解**（`src/poly/factor.rs`）：square-free → DDF（`factor` at `:903-960`，`x^(p^d) mod f` 迭代 + `gcd(f, h-x)`）→ EDF（Cantor–Zassenhaus 随机分裂，`:5672`；稠密 Zp 专用上下文 `:994-1100`）→ Hensel 提升（线性/二次，精度调度 `univariate_hensel_precision_schedule` `:1483-1497`；乘积树 `:1422-1476`）→ Wang 主系数重构 / LLL(van Hoeij) 重组（`:9893-9960`，`basis_reduction_approximate(&lattice, 0.75)` `:9952`）。多元：univariate-start / bivariate-start / 二次预分裂，开关 `GLOBAL_SETTINGS.use_univariate_factorization/use_bivariate_factorization`（`src/lib.rs:217-222`）。

**Resultant**（`src/poly/resultant.rs:145-180`）：默认 Lazard–Ducos 子结式；系数域可通过 `PolynomialKernels::prefer_brown_resultant` 选择 Brown（`:156-168`）；整数域另有 `resultant_crt`（`:660-760`）。

**Gröbner**：Faugère F4，`src/poly/groebner.rs:826-900`（按最小 lcm 度选临界对、构造矩阵、`zp_matrix` 模像消元）。

### 4.6 Evaluate：SSA + CSE/CPE + JIT

**指令**（`src/evaluate/instruction.rs:762-773`）：

```rust
enum Instr { Add(usize, Vec<usize>), Mul(usize, Vec<usize>), Pow(usize,usize,i64),
             Powf(usize,usize,usize), BuiltinFun(usize,Symbol,usize),
             ExternalFun(usize,usize,Vec<usize>),
             IfElse(usize,Label), Goto(Label), Label(Label), Join(usize,usize,usize,usize) }
```

- 栈式 SSA：`stack: Vec<T>`，`param_count` 参数 + `reserved_indices` 常量 + 临时槽（`src/evaluate/evaluator.rs:8-15`）。
- 线性化：递归 `linearize_impl`，**局部 CSE 表 `HashMap<CompactAtomView<'a>, Slot>` 以原始字节为键**（`src/evaluate/tree.rs:1657`, `1724`, `1826`），对 `Var/Fun` 还查 `params` 表（`:1720-1724`）。
- CSE（`remove_common_instructions`，`src/evaluate/evaluator.rs:821-978`）：
  1. 操作数按 `rename_map` 重命名（前向一遍即可折叠依赖重复，`:845-880`）；
  2. Add/Mul 的操作数 **sort_unstable**（`:865-873`）→ 交换律等价指令共享同一 key `CSE::Add(&[usize])`；
  3. 用 `dag_nodes/current_node/branch_exits` 追踪 if/else 分支，**只允许父分支的值被复用**（`:917-946`）；跨兄弟分支的"重复"重置为首次出现。
  4. 复杂度 `O(I·(k log k + k))`，I=指令数，k=平均 arity。
- CPE（`remove_common_pairs`，`src/evaluate/evaluator.rs:980-1120`）：枚举每条 Add/Mul 的所有操作数对，key = `(l<<32)|(r<<1)|is_add`（`:1029`）；第二次出现时提升为"公共对"，后续插入一条临时指令并被替换（`:1030-1060`）；上限 `max_common_pair_cache_entries=1_000_000`、`max_common_pair_distance=1000`；`PROMOTED_PAIR = 1<<31`（`:987`）。复杂度 `O(Σ k_i² + #pairs log #pairs)`。
- 优化循环：CSE 直到不动点，然后 CPE × `cpe_iterations`（默认无限直到 0），每次 CPE 后再 CSE（`src/evaluate/evaluator.rs:789-817`）。
- 默认参数：`horner_iterations=10`、`max_horner_scheme_variables=500`、`n_cores=1`、`direct_translation=true`（`src/evaluate/function_map.rs:603-620`）。
- 执行：解释器 `Expression::evaluate`（递归树，`src/evaluate/tree.rs:4383-4410`）或 JIT（见下）。

**Codegen 能力边界**：
- CPU JIT：SymJIT `Translator` 逐条 `append_add/mul/pow/powf/fun/join/label/if_else/goto`（`src/evaluate/backend.rs:597-696`）；`jit_compile::<f64>` / `wide::f64x4`（`src/evaluate/backend.rs:474-490` 文档）。
- SIMD：C++ 源码导出 + `xsimd::batch<double, best_arch>`（`src/evaluate/export.rs:391-520`）；**运行时没有 Rust SIMD 解释器**。
- CUDA：`export_cuda_str` 生成 `__global__ void {name}_cuda(...)` + 主机 `cudaMalloc/cudaMemcpy/cudaDeviceSynchronize`（`src/evaluate/export.rs:515-760`），Rust 侧用 `libloading` 打开编译好的 `.so`，符号 `{name}_vec`、`{name}_init_data`、`{name}_destroy_data`（`src/evaluate/backend.rs:100-125`、`412-420`）；`CudaEvaluationData { params, out, n, block_size, in_dimension, out_dimension, last_error, errmsg[256] }`（`src/evaluate/backend.rs:24-46`），默认 `block_size=256`、`number_of_evaluations=1`（`:60-78`）。
- **结论**：Symbolica 没有自己的 GPU kernel/wgpu 后端；CUDA 是"编译期文本生成 + 用户自编译 + dlopen"。CPU 侧唯一手写 SIMD 在 numerica 的有限域核（AVX2，见 §5）。

---

## 5. 无状态数据流图与 CPU/GPU 切分

### 5.1 端到端 CAS 流水线

```
 text/API
   │ [CPU-控制] parse：词法/语法 + 符号注册（% 全局 RwLock 写）
   ▼
 [CPU-控制] Atom 字节树构造：tag|len|children，Vec<u8> 追加/深拷贝
   ▼
 [CPU-控制] normalize：Add = sort(去系数字节键) + group_by + 系数求和
   │                    Mul = sort(cmp_factors) + 相邻同类合并
   ├──────────────► [CPU-控制] 模式匹配 replace（SubSliceIterator 状态机，回溯=Checkpoint 截断）
   ▼
 [CPU-控制] try_to_polynomial：Atom 树 ──► SoA 稀疏多项式 (coeff[], exp[])
   ▼
 [CPU-控制] 算法调度：mul{dense|heap} / gcd{Hu-Monagan|Zippel} / factor{DDF,EDF,Hensel,LLL}
   ├──► [CPU-SIMD] 有限域核：AVX2 Montgomery 乘、稠密取余、几何序列
   └──► [CPU-控制] CRT 累加 + 有理重构 + 精确除法验证 ──► [CPU-控制] 结果转回 Atom
   ▼
 [CPU-控制] 求值器：linearize → SSA → CSE×n → CPE×k → optimize_stack
   ├──► [CPU-控制] 解释执行（Expression 树递归）
   ├──► [CPU-SIMD] SymJIT 生成 x64/AVX2/aarch64 机器码
   └──► [传输] 导出 C++/CUDA 源码 + 用户 nvcc 编译 .so
             └──► [GPU-数据并行] __global__ kernel：每线程一个样本，参数/结果扁平数组
```

标注说明（BRIEF 要求）：

- **[CPU-控制]**：解析、符号注册（全局写锁）、Atom 字节树追加、normalize 的字节排序/分组、模式匹配状态机、算法调度、CRT/有理重构、SSA 线性化与 CSE/CPE、解释执行。
- **[CPU-SIMD]**：numerica 的 `Zp` AVX2 Montgomery 归约（`lib/numerica/src/domains/finite_field/montgomery.rs:1-31`，`_mm256_mul_epu32` 处理 4 个 u32 通道）、AVX2 稠密一元取余（`remainder_kernels.rs:9-60`）、AVX2 几何序列（`geometric_sequence_kernels.rs:22-100`，`current.len()>=16` 才启用）；`wide::f64x4` 的浮点 SIMD 是 **portable wide**（`lib/numerica/src/domains/float/simd.rs:1-245`），不是手写 intrinsics。
- **[GPU-数据并行]**：只有"生成的 CUDA kernel"：每个样本一个线程，指令流是直线 SSA，参数/输出是扁平数组（`src/evaluate/export.rs:692-720`）。
- **[传输]**：Host→Device = `cudaMemcpy(...HostToDevice)` 拷 `n*in_dimension` 个 `CudaNumber`；Device→Host 拷 `n*out_dimension`；没有分块/流水，整批一次拷完（`src/evaluate/export.rs:674-721`）。

### 5.2 多项式模像流水线（Symbolica 实际路径 vs Zym 可搬段）

```
Symbolica（全部 CPU）                          Zym 可切分
────────────────────────────────────────────  ──────────────────────────────────────────
[CPU-控制] 选 prime p (u32/u64)               [CPU-控制] 选 prime、维护 CRT 状态
[CPU-控制] 系数模 p：Integer -> Zp            [CPU-控制] 上传系数缓冲 [传输]
[CPU-SIMD] 图像 GCD/乘法（AVX2 仅取余/    ──► [GPU-数据并行] 每素数一个 workgroup：
           Montgomery，卷积仍是标量）            并行做 Zp 稠密卷积/NTT
[CPU-控制] Zippel 稀疏插值（逐点求值+解线性）  [CPU-控制] 插值点选择；求值可 GPU 批处理
[CPU-控制] CRT 累积 + 有理重构 + 精确除法验证  [CPU-控制] CRT 可用 GPU 多线程归约
[CPU-控制] 还原为 Atom 字节树                  [CPU-控制] 回传 [传输]
```

**"哪一段可以整段搬进 shader"**（明确判断）：

1. **可以**：`Mul` 的稠密 mixed-radix 卷积（纯 `u32/u64` 有限域乘加 + 索引加法，无分支、无分配，正是 numerica `DensePolynomialMulRequest` 的语义，`lib/numerica/src/kernels.rs:20-32`）；每个素数的模像 GCD 内层（GCD 递归到一元后的 Euclid/子结式）；CRT 逐系数合并；JIT 生成的直线 SSA 求值（符号→数值）。
2. **不可以**：Atom 的 normalize（需要变长字节排序 + 动态 `Vec` 增长 + 系数域分派，`src/normalize.rs:1071-1285`）；模式匹配（回溯 + `match_stack` 哈希查找 + `Box<dyn Fn>` 条件，`src/id.rs:5375-6250`）；Zippel 的插值点选择（依赖运行时失败/重试与稠密/稀疏切换）；`State` 注册（全局写锁）。
3. **边界数据形态**：上传前必须把变长 Atom 树压成定长 SoA。Symbolica 本身已经给出可复用的"展平键"：`Add` 的 `get_term_cmp_slice()`（去系数字节切片）+ `u64` 打包指数（`E::pack`，`src/poly.rs:226-247`）。GPU 化的第一步是**把这些键显式物化为 `u64` 数组**（见 §7）。

---

## 6. 可复用常数、素数表与魔数

### 6.1 Atom/编码

| 用途 | 值 | 位宽 | 来源 | 备注 |
|---|---|---|---|---|
| 类型 tag | Num=1,Var=2,Fun=3,Mul=4,Add=5,Pow=6 | 3 bit | `src/atom/representation.rs:38-44` | `TYPE_MASK=0b111` |
| dirty 位 | `0b1000_0000` | 1 bit | `:45` | header bit7 |
| 属性位 | Linear=0x40, Sym=0x20, AntiSym=0x10, Cycle=0x30, Scalar=0x08 | bits 3-6 | `:46-51` | Var/Fun header |
| `MUL_HAS_COEFF` | `0x40` | bit6 | `:61` | Mul |
| `POW_HAS_SMALL_INT` | `0x08` | bit3 | `:64` | Pow(Var, 1B int) |
| 内联整数范围 | `[-15, 15]` | 5 bit + tag | `:66-77` | header=`((v+16)<<3)|1` |
| 系数 tag | FIN=5, ARB=7, RATPOLY=8, FLOAT=9, COMPLEX=10, COMPACT_FLOAT=11, INDET=12, CPLXINF=13, DIRINF=15 | low nibble | `src/atom/coefficient.rs:19-31` | |
| 宽度码 | 1→u8, 2→u16, 3→u32, 4→u64 | 3 bit 每侧 | `:19-22,32-36` | 分母码 0=隐式 1 |
| 符号位 | `0x80` | 1 bit | `:39` | 分子 |
| 导出格式 | `ATOM_EXPORT_FORMAT=6`, `EXPORT_FORMAT_VERSION=11`, magic `0x37871367` | u8/u16/u32 | `src/atom/representation.rs:36`; `src/state.rs:39-42` | 兼容读 v10 |
| `SKIP_TABLE` | 21 项，最大 16 | 128 B | `src/atom/coefficient.rs:295-318` | tag→跳过字节 |

### 6.2 状态/池/哈希

| 用途 | 值 | 来源 | 备注 |
|---|---|---|---|
| 符号上限 | `u32::MAX-1` | `src/state.rs:767-769` | id 是 u32 |
| Workspace 池上限 | 30 | `src/state.rs:1592` | `ATOM_BUFFER_MAX` |
| Atom 缓存上限 | 20,000,000 | `src/state.rs:1593` | 常量名 `ATOM_CACHE_SIZE_MAX`，未找到使用点 |
| hash 种子 | `ahash::RandomState::new()` **每线程一次** | `src/utils.rs:12-25` | 库内无自定义常数 |
| 求值器哈希 | `AHasher::default()` + 1 字节域标签(0..12) | `src/evaluate/tree.rs:2590-2737` | 无显式种子 |

### 6.3 匹配器

| 用途 | 值 | 来源 |
|---|---|---|
| 兼容位图宽度 | 64 个 pattern 位置 | `src/id.rs:6132,6196,6220` |
| 默认 rhs cache | 0（`cached()`=100） | `src/id.rs:4636,4648` |
| 默认 level 范围 | `(0, None)` | `src/id.rs:4632` |
| `partial` 默认 | `true` | `:4634` |

### 6.4 求值/Codegen

| 用途 | 值 | 来源 |
|---|---|---|
| Horner 搜索迭代 | 10 | `src/evaluate/function_map.rs:606` |
| Horner 最大变量数 | 500 | `:613` |
| CPE 缓存条目上限 | 1,000,000 | `:614` |
| CPE 距离上限 | 1000 | `:615` |
| `PROMOTED_PAIR` | `1<<31` | `src/evaluate/evaluator.rs:987` |
| JIT opt level | 3 | `src/evaluate/backend.rs:434` |
| CUDA block | 256 | `src/evaluate/backend.rs:72-75` |
| CUDA errmsg | 256 B | `src/evaluate/backend.rs:24` |
| 流式默认 | 4 核 / 1 GiB / brotli window 22, quality 6, buf 4096 | `src/streaming.rs:79-85, 65` |

### 6.5 多项式/GCD/Factor

| 用途 | 值 | 来源 |
|---|---|---|
| `INLINED_EXPONENTS` | 6 | `src/poly.rs:44` |
| dense mul 缓冲上限 | `1<<24` u32 = 64 MiB | `src/poly/polynomial.rs:48` |
| dense div 缓冲上限 | `1<<20` | `:49` |
| mixed-radix 稠密/乘积比 | 64 | `:50` |
| 分块稠密最小变量数 | 5 | `:51` |
| 分块内层上限 | `1<<16` | `:57` |
| packed row merge | 64 terms / 4096 pairs / 16 rows / 16384 few-row pairs | `:63-66` |
| last-var pow cache | 100,000 | `:2757` |
| `U64_ZIPPEL_HEIGHT_BITS` | 512 | `src/poly/gcd.rs:1459` |
| GCD pow cache | 1000 | `src/poly/gcd.rs:45-46` |
| 一元稠密 GCD 上限 | 4096 coeff，sparsity 8 | `:53-56` |
| heuristic GCD 位上限 | 32,768 bit（= 4 KiB） | `:72` |
| 一元模 GCD 最小评估位 | 8192 bit（= 1 KiB） | `:76` |
| Hu-Monagan 目标 CRT 像 | 8 | `:618` |
| 因式分解 Wang 采样 | 3 次 / 3 旋转 / box 密度 5.0 / 4.0 / 最大 5 变量 / 总度 96 | `src/poly/factor.rs:41-71` |
| 二次 Hensel 最小位数 | 64 | `:81` |
| wide prime 起点/次数 | 65,000,000 / 8 | `:90-92` |
| early factor probe prime | 65,519 | `:123` |
| LLL 近似因子 | 0.75 | `src/poly/factor.rs:9952` |

### 6.6 有限域常数

| 用途 | 值 | 来源 | 备注 |
|---|---|---|---|
| `HENSEL_LIFTING_MASK` | 128 × `u8` | `lib/numerica/src/domains/finite_field.rs:28-36` | 用于 Newton 迭代求 `-a^{-1} mod 2^32/2^64` 的初值 |
| `u32::get_large_prime()` | **2147483659** | `:324-327` | 2^31+11，素数；一元模 GCD 首选 prime |
| `u64::get_large_prime()` | **18346744073709552000** | `:742-745` | **偶数、非素数**，仅作为"下界"使用（测试断言首素数 > 它，`src/poly/gcd.rs:11272-11275`）；不要当模数 |
| `UNIVARIATE_U64_MODULAR_GCD_PRIMES[32]` | 18_346_744_073_709_552_031 … 18_346_744_073_709_553_459 | `src/poly/gcd.rs:1496-1528` | 约 1.83e19 < 2^64，32 个连续素数 |
| Zp64 Montgomery | `p, m=-p^{-1} mod 2^64, r2=R^2 mod p, r_bits=64` | `lib/numerica/src/domains/finite_field.rs:1023-1040`, `inv_2_64:1065-1074` | R=2^64 |
| Zp (32-bit) | `r_bits=32`, `m=-p^{-1} mod 2^32` | `:271-300`, `:315-321` | |
| Mersenne 域 | `2^31-1`（`Mersenne32`，`:1762-1782`）/ `2^61-1`（`Mersenne64`，`:2143-2163`） | `lib/numerica/src/domains/finite_field.rs` | 专用快速域；`r_bits=31/61` |
| Integer 大素数 | `85070591730234615865843651857942052871` | `:2519-2521` | ≈2^126 |
| 零/一判定 | `data[1]==U8_NUM && data[2]==0/1` | `src/atom/coefficient.rs:1010-1020` | 快速路径 |

**哈希/乘法常数**：本库**未自定义**；ahash 内部常数不在仓库内（依赖 crate）。`NTT/Fourier 素数`、`Montgomery NTT 参数`：**未找到**（无 NTT）。

---

## 7. 对 Zym 的可操作建议

### 7.1 可直接照搬的设计

1. **"长度前缀 + 无偏移"的自包含表达式字节串**（Symbolica 的 `[tag][len][children]`）是 Zym 零序列化 H2D 拷贝的最佳原型：整棵子表达式就是一段连续内存，`cudaMemcpy`/`wgpu::Queue::write_buffer` 可直接搬。**但必须补一列偏移**（见 7.2 坑 1）。
   ```rust
   // Zym 建议：定长 16B 节点 + 独立 payload 池
   #[repr(C)]
   pub struct Node {          // 恰好 16 B，2 个/32B cache line 的一半
       pub op: u8,            // 0..=7  (Num/Var/Add/Mul/Pow/Fun/Alias/Const)
       pub flags: u8,         // dirty / has_coeff / small_int / ...
       pub nargs: u16,        // ≤65535；更大走 Ext 节点
       pub first_child: u32,  // 子节点在 arena 中的起始下标（O(1) 跳转，替代扫描）
       pub extra: u32,        // 符号 id / 常量池偏移 / 变长 payload 偏移
   }  // 16 B
   ```
2. **1 字节 tag 复用 + 1 字节内联整数**：把 `-15..=15` 压进 tag 的 5 个高位（Symbolica 的 `((v+16)<<3)|1`），Zym 可以直接用 `[u8;N]` 的 SIMD 比较来批量识别小常数（`vmin`/`vmax` 同等宽度），非常适合 GPU 端的规则化扫描。
3. **分母字段复用为属性位**：Symbolica 用 `(2*extra+1)` 塞进 packed pair 的分母（`src/atom/representation.rs:1288`），使"无属性"零开销。Zym 可在 16B 节点里用同样思想：`extra` 的高 16 bit 放属性、低 16 bit 放符号 id。
4. **规范化 = 字节键排序 + 分组**：`Add` 用去系数后的原始字节做 key（`src/normalize.rs:25-40,1147`）。Zym 可**先物化 `u64` 键（xxh3(bytes)）再做 GPU 基数排序**，把 "sort + group-by + 系数求和" 整段搬上 GPU；这是 Symbolica 里最规则、最适合 GPU 的一段。
5. **求值器 SSA + CSE**：`linearize → HashMap<bytes, Slot> → CSE/CPE → stack slots`（`src/evaluate/tree.rs:1657`, `evaluator.rs:821-1120`）。Zym 可以：
   - 用 arena index 做 key（比 `&[u8]` 更快）；
   - 把 CSE 表放在 CPU（控制密集），把 CPE 后的直线 SSA 生成 `wgpu` compute shader（每个 slot 一个 `var<private>` 或 storage buffer 元素）。
6. **两层 SoA 多项式**（`coefficients: Vec<F::Element>` + `exponents: Vec<E>`，`src/poly/polynomial.rs:774-788`）：直接对应 GPU 的 storage buffer（`array<u32>` 系数 + `array<u32>` 指数）。把 `nvars` 编译成 shader 常量或第二 uniform，避免变长。
7. **`_pad: [u64;14]` 的 cache-line 隔离**（`PolynomialContext`，`:820-838`）：Zym 的 arena header 也应把"每次 clone/drop 都写的 refcount"与"热只读字段"分到不同 64B line。

### 7.2 必须避开的坑（附源码证据）

1. **子节点只能顺序扫描**：`Mul/Add` 头只存 payload 总长，`ListIterator::next` 必须逐字节跳过每个孩子（`src/atom/representation.rs:3018-3100`）。在 GPU 上"并行取第 k 个孩子"会退化为 O(k) 串行。Zym 必须显式存 `first_child/nargs` 或上传时构建 offset 表。
2. **`Atom: Clone` 深拷贝**：`#[derive(Clone)]` + `Vec<u8>`（`src/atom.rs:3238`）。任何"共享子表达式"的操作都会复制整棵子树；Symbolica 靠 `AliasedAtom` 手动别名（`src/atom/alias.rs:30-33`）。Zym 的 hash-consing/DAG 必须在 arena 层强制。
3. **符号 id 依赖全局 state**：`State::reset()` 会使旧 Atom 失效（`src/state.rs:684-708`），且注册要全局写锁（`:803-806`）。GPU 上传时必须把 symbol id 重新映射到"本 dispatch 的局部 id"，不能跨会话缓存 shader 的符号表。
4. **合并所有算术为一个 `Vec<u8>` 会丢对齐**：Symbolica 的字节流是 1 字节对齐、packed 整数 LE；在 GPU 上非对齐 `u32`/`u64` 读取会触发慢路径。Zym 应保持 8B/16B 对齐或只用 `array<u32>` 的 word 寻址。
5. **没有 FFT/NTT**：Symbolica 的乘法是稀疏堆 + 稠密卷积累加（`src/poly/polynomial.rs:2359-2374, 4562-4600`），大规模乘法会退化为 `O(P)` 内存写入。Zym 若要在 GPU 上做大规模多项式乘法，**必须自己实现 NTT/CRT**（本库无参考实现）。
6. **匹配器是控制密集的回溯**：`SubSliceIterator` 每步都做 `match_stack.insert`（线性查找 `Vec<(Symbol,Match)>`，`src/id.rs:4726-4740`），AC 最坏阶乘级。不要在 GPU 上尝试；Zym 应把匹配留在 CPU（Rayon 粗粒度并行），只把匹配**之后的**规则化代数搬 GPU。
7. **`get_large_prime()` 的 u64 值不是素数**（`18346744073709552000`，偶数，`lib/numerica/src/domains/finite_field.rs:742-745`），只可当作下界；Zym 的素数表必须自建并做 Miller–Rabin 验证。
8. **`binary_size` 会改变数值路径**：开启后 `ModularGcdFieldWorkspace = u64`（只编译 u64 路径），否则默认 u32 且按 512 bit 高度切换（`src/poly/gcd.rs:38-41, 6810-6825`）。Zym 若做 wasm/小体积构建，要意识到这会改变性能与内存（模像字宽翻倍）。

### 7.3 GPU 化第一步与瓶颈预判

- **第一步**：只改"归一化后的 Add/Mul"这一段。在 CPU 上把 `Add` 的每个 term 转成 `(u64 key, coeff_idx)`，用 GPU 基数排序 + 分段归约合并同 key 项；`Mul` 的每一项转成 `(packed_exponent_u64, coeff)`，用 GPU 排序做同类项合并。Symbolica 已经证明键可以是"原始字节的字典序"（`src/normalize.rs:25-40`），所以 key 生成是 O(total bytes)，无分支。
- **第二步**：把 `gcd_zippel` 的"每素数一个模像"改成 GPU workgroup 并行（每个素数独立、无通信），CRT 用 GPU 多线程前缀和/原子加。
- **瓶颈预判**：
  - Host→Device 传输：Symbolica 的 Atom 是变长字节树，必须先 flatten；flatten 成本约等于 normalize 的一次遍历（O(total bytes)）。
  - 系数域分派：`Coefficient` 是 enum（`Num/Complex/FiniteField/Float/RatPoly`），在 GPU 上必须按 shader 特化（Zym 应当每 dispatch 只允许一种系数域）。
  - 指数宽度：`E` 是泛型（默认 u16），GPU 必须固定为 u16/u32；超过 u16 的多项式要降级到 CPU。
  - 小规模表达式：Symbolica 的 `heap_mul` 在 `P < ~10^4` 时很快，GPU 传输开销会碾压收益；建议设阈值（参考 `MAX_PACKED_ROW_MERGE_PAIR_PRODUCTS=4096`，`src/poly/polynomial.rs:64`）。

---

## 8. 未解问题与源码缺口

1. **`sizeof(Atom)` 未静态确认**：仓库无 `size_of::<Atom>()` 断言；24 B（niche）还是 32 B（tag+pad）需要 `cargo` 实际编译确认 **[推断]**。`AtomView` 同。
2. **ahash 的内部常数**：`ahash 0.8` 的乘法/轮函数常数不在本仓库；本报告只能确认"种子 = 每线程 `RandomState`，无库级常数"。
3. **SymJIT 内部**：`symjit 2.27.3` 是外部 crate，未见其 IR/寄存器分配/向量化策略；无法确认它是否自动生成 AVX2 而非标量（只能确认 `InlineASM::{AVX2,...}` 选项存在，`src/api/python/evaluator.rs:1864-1868`）。
4. **CUDA 路径未在本机验证**：需要 `nvcc` + CUDA runtime；源码只生成 C 并 `dlopen`，`CudaEvaluationData` 的内存所有权在生成的 host 代码（`src/evaluate/export.rs:660-721`），未读到实际 `.so` 编译脚本。
5. **Zippel/Hu-Monagan/LLL 的实际复杂度常数**：需要基准才能给出；本报告只给出算法选择条件与数据结构。
6. **`Atom` 的 `Ord` 与字节序的一致性**：`Add` 排序用的是 packed-LE 字节序（`src/normalize.rs:1147`），不是数值序；这对"同样的数学项是否总能得到同一 canonical 形式"是充分的，但对跨版本兼容/跨平台（大端）**未验证**（代码始终 `put_u16_le`，所以大端平台编码相同，但 `get_data().cmp` 仍是字节序）。
7. **`E::pack` 的约束**：`pack` 只在 `nvars ≤ 8 且每维 ≤255`（u8）或 `nvars ≤ 4 且每维 ≤65535`（u16）时启用（`src/poly/polynomial.rs:4577-4588`），超出时回退到通用 `BTreeMap` 归并；未找到 GPU 相关路径。
8. **wasm 的实际构建**：feature 组合 `wasm = [integer-malachite, float-astro, binary_size, getrandom]`（`Cargo.toml:64`）在源码层面成立（`numerica` 的 `compile_error!` 互斥检查，`lib/numerica/src/lib.rs:38-45`），但本机没有 wasm target，**未验证编译通过**。
9. **`numerica` 是 workspace patch**：`[patch.crates-io] numerica = { path = "lib/numerica" }`（`Cargo.toml:189-191`）；发布的 `symbolica 3.0.2` 可能依赖 crates.io 的 `numerica 3.1.0`，与本仓库 `lib/numerica` 的细节可能有差异。本报告以仓库内 `lib/numerica` 为准。
10. **`State::reset()` 的线程安全**：文档标 `unsafe`，但只清 `str_to_id`/offset；已存在的 `AppendOnlyVec` 元素不释放，旧 `Symbol` 的 id 可能被重新解释。未读到任何 epoch/version 校验，跨线程误用会导致符号混淆（源码未提供防护）。

