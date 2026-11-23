# SymEngine (v0.15.0, b0921c4) — Basic 布局、规范化、遍历、矩阵与代码生成

## 0. 结论摘要（TL;DR）

- `Basic` 是「1 个 vptr + 4B 侵入式引用计数 + 8B 缓存 hash + 4B TypeID」的经典多态节点；x86-64 SysV 下 `sizeof(Basic)==32`［推断］。`RCP<const Basic>` 恰好 8B，由源码 `static_assert` 保证（`symengine/cwrapper.cpp:144-148`）。
- 引用计数默认**非原子**（`unsigned int`），只有 `WITH_SYMENGINE_THREAD_SAFE` 才变成 `std::atomic<unsigned int>`，同时 `Basic::hash_` 也才变成 `std::atomic<hash_t>`（`symengine/symengine_rcp.h:338-342`、`symengine/basic.h:104-108`）。该开关默认 **OFF**（`CMakeLists.txt:31,515`，`BUILD_FOR_DISTRIBUTION` 默认 `no`）。
- **没有 hash consing、没有 Symbol interning、没有 Arena/GC**。全库唯一「驻留」是 40 个常量单例（`zero/one/pi/E/Nan/Inf/C0..C6` 等，`symengine/constants.cpp:52-92`）。`symbol("x")` 每次都 `new` 一个含 `std::string` 的新对象（`symengine/symbol.h:87-90`）。
- `Add` 用 **`std::unordered_map`**（哈希表），`Mul` 用 **`std::map`**（红黑树）。这是类定义级别的硬编码（`symengine/add.h:31`、`symengine/mul.h:77-78`、`symengine/dict.h:34-36,54-57`）。两者迭代顺序语义不同：`Add::__hash__` 用 xor 做「顺序无关」聚合（`add.cpp:72-82`），`Mul::__hash__` 用顺序敏感的 `hash_combine`（`mul.cpp:78-87`）。
- 全序比较 `RCPBasicKeyLess` 先比**缓存 hash**（O(1)），hash 相等才 `eq`/`__cmp__`（O(N)），因此「排序一个 Mul 字典」平均 O(N log N) 次 O(1) 比较（`symengine/basic.h:228-238`）。但 `Add::compare` 会把两个 unordered 字典**各复制成 std::map** 再比（`add.cpp:107-125`）→ O(N log N) + 2N 次堆分配。
- 规范化是 **Eager**：每次 `add()/mul()` 都重建字典、产出全新节点；`Add::from_dict` 在 `use_count()==1` 时用 `const_cast` **偷走** `Mul::dict_`（`add.cpp:155-177`）——不可变性只是约定，不是类型系统保证。
- 遍历是**递归双重分发**（虚 `accept(Visitor&)` + `visit`），无显式栈、无深度上限（`visitor.cpp:19-31`）；每个 `get_args()` 都按值返回 `vec_basic`（堆分配）。`eval_double` 这条「最快」路径对 `Add/Mul` 也调用 `get_args()`（`eval_double.cpp:55-69`），而 `Mul::get_args()` 会为每个非 1 指数 **新建 `Pow` 节点**（`mul.cpp:517-534`）→ 每次数值求值都在堆上重建表达式。
- 行列式走 **Bareiss 无分数消元**（n≥4，O(n³)，只做零主元换行），逆矩阵走 **带主元的 LU + 前后代**，`DenseMatrix::rank()` 直接 `throw NotImplementedError`（`dense_matrix.cpp:75-78,335-346,1693-1752,1904-1911`）。`CSRMatrix` 的 `rank/det/inv/LU/LU_solve/QR/cholesky` **全部抛 NotImplementedError**（`sparse_matrix.cpp:177-190,298-337`）。
- 代码生成有 3 条互不相干的路径：`lambda_double.h` 组一棵 `std::function` 闭包树（间接调用、不可内联/向量化）；`llvm_double.cpp` 发 LLVM IR → O3 function pipeline + SLP vectorizer → ORC LLJIT；`printers/codegen.cpp` 只把表达式**打印成 C99/CUDA/Metal 文本**，不生成 kernel 骨架、不做 CSE。
- CSE 是「两阶段 SymPy 式」算法（`opt_cse` + `tree_cse`），纯 CPU、基于 `std::set/std::map`（`cse.cpp:403-417,494-554`），可作 LLVM 路径的 `symbolic_cse` 预处理（`llvm_double.cpp:214-226`）。
- Series 的截断靠「乘法后丢弃 `exp>=prec` 项」，求逆/开方用牛顿迭代 + 精度倍增；倍增步长表缓存在一个**函数级 mutable static** 里（`series.h:179-197`）→ 非线程安全。

## 1. 版本、源码地图与依赖

- 版本：`SYMENGINE_MAJOR/MINOR/PATCH = 0/15/0`（`CMakeLists.txt:7-10`）；仓库 HEAD `b0921c4`（浅克隆）。
- 规模：`symengine/` 下 178 个 `.cpp` + 109 个 `.h`，合计 **107,058 行**（含 tests）。
- 语言/构建：C++11 起（`using`/`nullptr`/lambda 随处可见），CMake；Release 默认 `-DNDEBUG`，断言另由 `WITH_SYMENGINE_ASSERT` 控制（默认 `no`，`CMakeLists.txt:509-511`、`symengine/symengine_assert.h:6-50`）。
- 外部依赖：**GMP**（默认 `INTEGER_CLASS=gmp`，`CMakeLists.txt:106,147`），可选 MPFR / MPC / FLINT / Piranha / ECM / primesieve / Boost / **LLVM**；`HAVE_SYMENGINE_*` 宏由 `symengine/symengine_config.h.in` 生成。
- 关键目录：
  - 核心：`basic.*`, `dict.*`, `add.*`, `mul.*`, `pow.*`, `symbol.*`, `constants.*`
  - 遍历：`visitor.*`, `basic-methods.inc`, `test_visitors.*`
  - 矩阵：`matrix.h`, `dense_matrix.cpp`(2100 行), `sparse_matrix.cpp`(776 行), `matrices/*.cpp`（符号矩阵表达式，ImmutableDenseMatrix 等）
  - 级数：`series.h`(727), `series.cpp`, `series_visitor.h`, `series_generic.*`, `series_flint.*`, `series_piranha.*`
  - 代码生成：`lambda_double.h`(675), `llvm_double.*`(1000), `eval_double.cpp`(776), `cse.cpp`(555), `printers/codegen.cpp`(716), `cwrapper.cpp`(2106)
  - 展开：`expand.cpp`(454), `pow.cpp`（multinomial）
- 本次实际阅读（行号区间）：
  - `basic.h:43-53,96-200,210-240,330-356`；`basic.cpp:1-110`；`basic-inl.h:1-100`
  - `symengine_rcp.h:100-380`；`dict.h:30-70,150-300`；`dict.cpp:1-140`
  - `add.h:26-152`；`add.cpp:64-498`；`mul.h:73-133`；`mul.cpp:10-534`；`pow.cpp:10-80,220-264`
  - `symbol.h:14-114`；`symbol.cpp:7-88`；`constants.cpp:15-100`
  - `visitor.h:34-424`；`visitor.cpp:1-348`；`basic-methods.inc:1-9`
  - `matrix.h:10-104,110-200,377-386,388-536`；`dense_matrix.cpp:19-120,335-500,683-735,1133-1200,1318-1520,1693-1933,1975-1996`；`sparse_matrix.cpp:14-200,290-340,534-621`
  - `series.cpp:1-85`；`series.h:17-40,86-200,200-330`；`series_generic.cpp:1-170`；`series_generic.h:1-86`；`series_visitor.h:1-150`
  - `cse.cpp:1-555`；`llvm_double.h:1-231`；`llvm_double.cpp:96-320,386-520,840-1000`；`lambda_double.h:1-230`；`eval_double.cpp:1-130,286-345,400-460,730-776`
  - `expand.cpp:1-200,250-410`；`printers/codegen.cpp:470-716`；`printers/codegen.h:1-168`；`printers.h:1-46`；`cwrapper.cpp:120-180,717-763`；`cwrapper.h:40-110`

## 2. 字节级内存布局

### 2.1 `Basic` 头部（x86-64 SysV，GCC/libstdc++，默认 Release 配置）［推断］

源码顺序（确定）：基类 `EnableRCPFromThis<Basic>` 唯一成员 `refcount_`（`symengine_rcp.h:338-344`）→ `Basic::hash_`（`basic.h:104-108`）→ `Basic::type_code_`（`basic.h:110-116`）。`hash_t` 是 `uint64_t`（`dict.h:32`），`TypeID` 是底层 `int` 的枚举（`basic.h:43-53`）。

Itanium ABI 下 `EnableRCPFromThis` 非多态，因此 `Basic` 独占偏移 0 的 vptr，基类子对象排在其后：

```
Basic (32 bytes, alignof 8)  [推断]
byte 0                    8        12       16                     24       28      32
     +--------------------+--------+--------+----------------------+--------+-------+
     | vptr               | refcnt | pad 4  | hash_ (uint64_t)     | typeID | pad 4 |
     |  (8)               |  (4)   |        |  (8, mutable)        |  (4)   |       |
     +--------------------+--------+--------+----------------------+--------+-------+
       ^ EnableRCPFromThis::refcount_       ^ Basic::hash_        ^ Basic::type_code_
```

- `WITH_SYMENGINE_THREAD_SAFE` 打开时：`refcount_` → `std::atomic<unsigned int>`（仍 4B）、`hash_` → `std::atomic<hash_t>`（仍 8B），**sizeof 不变**，每个 RCP 拷贝从 `lock inc` 变成 `lock incl`（`symengine_rcp.h:110-160`、`basic.h:104-108`）。
- `WITH_SYMENGINE_VIRTUAL_TYPEID`（`CMakeLists.txt:111,203-206`，默认 `False`）打开时 `type_code_` 消失，改用虚函数 `get_type_code()`；此时 `sizeof(Basic)` 仍为 32（尾部 padding 吸收），但每次取类型码变成一次虚调用。
- `Basic` 显式 `= delete` 了拷贝/移动构造与赋值（`basic.h:126-133`）→ 表达式永远只能通过 `RCP` 持有，节点地址稳定（`hash_` 缓存与 `this` 指针可以安全互换）。

### 2.2 派生节点

| 类 | 成员（源码顺序） | sizeof［推断］ | 证据 |
|---|---|---|---|
| `Basic` | vptr, refcnt, hash_, type_code_ | 32 | `basic.h:96-120` |
| `Pow` | + `RCP base_`, `RCP exp_` | 48 | `pow.h:19-20` |
| `Symbol` | + `std::string name_`（SSO 32B） | 64 | `symbol.h:16-18` |
| `Dummy` | + `size_t dummy_index`（另 1 静态原子计数器） | 72 | `symbol.h:50-60` |
| `Integer` | + `integer_class`（`mpz_class`=16B） | 48 | `integer.h:18-22`；`mp_class.h:9-22` |
| `Rational` | + `rational_class`（`mpq_class`=32B） | 64 | `rational.h:15-22` |
| `Complex` | + 2×`rational_class` | 96 | `complex.h:38-39` |
| `RealDouble` | + `double i` | 40 | `real_double.h:22` |
| `Add` | + `RCP coef_` + `umap_basic_num dict_`（libstdc++ `unordered_map` 56B） | 96 | `add.h:29-32` |
| `Mul` | + `RCP coef_` + `map_basic_basic dict_`（libstdc++ `map` 48B） | 88 | `mul.h:76-78` |
| `DenseMatrix` | vptr + `vec_basic m_`(24) + `unsigned row_` + `unsigned col_` | 40 | `matrix.h:379-382` |
| `CSRMatrix` | vptr + 3×vector(24×3) + row_ + col_ | 96 | `matrix.h:529-535` |
| `RCP<T>` | 单个 `T* ptr_` | **8（源码保证）** | `cwrapper.cpp:144-148` 的 `static_assert` |

`Add` 布局：

```
Add (96 bytes)  [推断]
0        8        16                                                          96
+--------+--------+-----------------------------------------------------------+
| Basic  | coef_  | dict_: unordered_map (56B, 内含 bucket 指针/size/掩码等)    |
|  (32)  |  (8)   |   -> 堆上 bucket 数组 + 每项 1 个 node(≈32B)               |
+--------+--------+-----------------------------------------------------------+
```

`Mul` 布局：

```
Mul (88 bytes)  [推断]
0        8        16                                                          88
+--------+--------+-----------------------------------------------------------+
| Basic  | coef_  | dict_: std::map (48B, 3 个指针 + size + color)             |
|  (32)  |  (8)   |   -> 堆上每项 1 个 RB 节点(≈48B: 3 ptr + color + pad + 2 RCP)|
+--------+--------+-----------------------------------------------------------+
```

**关键**：`Add` 的「项」在哈希表里（每项 1 个 node + 共享 bucket 数组），`Mul` 的「因子」在红黑树里（每项 1 个 node，无 bucket 数组）。两者都是**每项一次独立 malloc**，节点地址随机散布 → 遍历即指针追逐。

### 2.3 `TypeID` 枚举

- 共 **122** 个值（`symengine/type_codes.inc` 122 行，`TypeID_Count` 由计数器推导，`basic.h:43-53`）。
- 下面数值是**全特性构建**（MPFR/MPC/Piranha/FLINT 全开）下的值：`INTEGER=0, RATIONAL=1, COMPLEX=2, COMPLEX_DOUBLE=3, REAL_MPFR=4, COMPLEX_MPC=5, REAL_DOUBLE=6, INFTY=7, NAN=8, URATPSERIESPIRANHA=9, UPSERIESPIRANHA=10, URATPSERIESFLINT=11, NUMBER_WRAPPER=12, SYMBOL=13, DUMMY=14, MUL=15, ADD=16, POW=17, ...`。关闭任一可选后端，后续所有值整体前移（`type_codes.inc` 中的 `#if defined(HAVE_SYMENGINE_*)`）。
- **注意**：这些数值会因编译选项**整体平移**，而它们同时被用作哈希种子（见 §6）→ 哈希值与 `Mul` 的规范排序在不同构建间**不可复现**。

## 3. 生命周期、不可变性与并发

### 3.1 分配/释放

- `make_rcp<T>(args...)` = `rcp(new T(...))`，构造 +1 次 `malloc`（`symengine_rcp.h:377-386`）。
- `RCP` 拷贝是 `++refcount_`；析构是 `if (--refcount_ == 0) delete ptr_`（`symengine_rcp.h:119-148`）。**非原子**，所以默认构建里多线程共享同一个 `RCP` 变量会 data race。
- 析构是**递归的**：`delete Add` → 销毁 `dict_` → 销毁所有 key/value RCP → 逐层 `delete` 子表达式。深表达式（深度 10⁵）会爆栈；源码无深度保护、无迭代式释放。
- 没有 `weak_ptr` 路径（`EnableRCPFromThis::weak_self_ptr_` 只在 Teuchos 模式存在，`symengine_rcp.h:346-357`）。

### 3.2 不可变性

- 所有 `Basic` 派生类成员都是 private，接口只返回 `const &` 或拷贝（如 `Add::get_dict()` 返回 `const umap_basic_num&`，`add.h:148-151`）。
- 唯一「可变」状态：`mutable hash_`（惰性缓存）与 `mutable refcount_`。
- **破坏不可变性的一处**：`Add::from_dict` 在 `!WITH_SYMENGINE_THREAD_SAFE && WITH_SYMENGINE_RCP` 且 `use_count()==1` 时，对 `Mul::dict_` 做 `const_cast` 后 `std::move`（`add.cpp:154-177` 与 `add.cpp:190-213`）。注释明说「refcount 是 1，没别人用」。这在语义上是安全的（对象即将销毁），但说明「不可变」是约定而非保证，且**依赖精确的引用计数语义**。
- `Mul::dict_add_term_new` 内部同样会对 `it->second` 直接赋值（`mul.cpp:229,231`），但它操作的是正在构建的局部字典。

### 3.3 Hash Consing / Interning / 全局表

- **无 hash consing**：`add(x,y)` 两次会得到两个不同的 `Add` 对象；`eq()` 只能退化到结构比较（`basic.h:210-238`）。
- **无 Symbol 驻留**：`Symbol` 只持有一个 `std::string`，`__eq__` 逐字符比较（`symbol.cpp:17-22`），`__hash__` 逐字符 `hash_combine`（`symbol.cpp:10-15`，经 `basic-inl.h:78-83`）→ 字符串长度 L 的符号每次 `eq` O(L)、每次首哈希 O(L)。
- **全局表**只有：
  1. 常量单例（`zero/one/minus_one/two/ten/I/pi/E/EulerGamma/Catalan/GoldenRatio/Inf/NegInf/ComplexInf/Nan` 等），由 nifty-counter 在静态初始化期建立，`std::atomic<int>` 仅用于计数（`constants.cpp:43-47,52-92`）。
  2. 素数筛 `static std::vector<unsigned> primes`，初值 `{2,3,5,7,11,13,17,19,23,29}`（`prime_sieve.cpp:19-23,25-26`）。
  3. `Dummy::count_` 全局自增（`symbol.cpp:38-55`）。
  4. `series.h:181` 的 `static std::list<unsigned int> steps`（模板类内静态，见 §4.8）。
  5. `eval_double` 的单分发函数表（`eval_double.cpp:469-473,754-758`），C++11 静态局部初始化，线程安全。
  6. `cwrapper.cpp:260-278` 的两个 `static std::map<string,TypeID>`（仅字符串转换用）。

  没有 `std::mutex`，没有分片锁，没有线程本地缓存（`rg "std::mutex|thread_local"` 在非测试代码中无命中）。

### 3.4 多线程下的原子开销

| 操作 | 默认构建 | `WITH_SYMENGINE_THREAD_SAFE=ON` |
|---|---|---|
| RCP 拷贝/析构 | 普通 `inc/dec`（可重排、会竞态） | `lock inc/dec`（约 20 cycles 级） |
| `Basic::hash()` 首次 | 写 `hash_`（竞态，但幂等） | `std::atomic` store（release 语义未显式指定） |
| `Add::from_dict` 偷字典 | **允许**（依赖 `use_count()==1`） | 禁止，退化为复制（`add.cpp:155,192`） |
| `Dummy` 计数 | `count_++` | `fetch_add(1, relaxed)`（`symbol.cpp:48-50`） |
| 级数 `step_list` | 共享 `std::list` | 同上，仍非线程安全 |

`Basic::hash()` 实现（`basic-inl.h:7-11`）：

```cpp
inline hash_t Basic::hash() const {
    if (hash_ == 0) hash_ = __hash__();   // 非原子读改写
    return hash_;
}
```

→ 即使 `hash_` 是 `std::atomic`，这也是「读-算-写」，两个线程可能都算一次（无害），但 `0` 被当作「未计算」哨兵，若某类型真实哈希为 0 会退化为每次重算（`Integer(0)` 的 `__hash__` 恰好返回 0，`integer.cpp:9-14`）。

## 4. 规范化与核心算法

### 4.1 触发时机：Eager

- `add()`/`mul()`/`pow()` 立即规范化并返回规范形式（`add.cpp:425-475`、`mul.cpp:362-417`、`pow.cpp`）。
- 构造函数本身**不再规范化**——`Add::Add` 只 `std::move` 字典并（在断言模式下）检查 `is_canonical`（`add.cpp:64-67`）。Release 下 `SYMENGINE_ASSERT` 展开为空（`symengine_assert.h:43-46`），所以上层算法可以喂入「自认为规范」的字典来跳过检查（`basic.h` 类注释明确推荐这种用法）。
- 规范形式定义（可执行版本 = `is_canonical`）：
  - `Add`：`coef_ != null`；`dict` 非空；`dict.size()==1` 时 `coef_ != 0`；每项 key 非 null/非数值/非 `1`/非系数≠1 的 `Mul`；value 非 null/非零（`add.cpp:348-384`）。
  - `Mul`：`coef_ != 0`；`dict` 非空；`dict.size()==1` 时 `coef_ != 1`；key 不含数值^整数（除非 Complex）、不含 `0`/`1`；value 非零；key 不能是 `Mul`；`Pow` 的指数不能是整数；数值 key/value 不能有非精确数（`mul.cpp:17-76`）。
  - `Pow`：`1**x`、`x**0`、`x**1`、`2**3`、`(x*y)**2`、`(x**y)**2`、`2**(-1/2)` 都非法（`pow.cpp:17-62`）。

### 4.2 `Add::from_dict`（`add.cpp:140-230`）

伪代码（复杂度已标注）：

```
from_dict(coef, d):                       # d 已被 move，无拷贝
  if |d| == 0:            return coef                       # O(1)
  if |d| == 1 and coef == 0:
      (t, c) = only(d)
      if c is Integer:
          c==0 -> return c        # 0
          c==1 -> return t
          if t is Mul:
              if !THREAD_SAFE and t.use_count()==1:
                  return Mul::from_dict(c, move(const_cast(t.dict)))   # 偷
              else:
                  return Mul::from_dict(c, copy(t.dict))               # O(k)
          if t is Pow: return Mul(c, {t.base: t.exp})
          else:        return Mul(c, {t: 1})
      if t is Number: ... 同上
      else: return Mul(1, {t1:1, t2:1})       # 两个非数值项 → 乘起来
  return new Add(coef, move(d))               # 1 次对象 malloc
```

分支 5 条（0/1/多项、数值/符号）全部在**每次构造**时重走。

### 4.3 `Add::dict_add_term` / `coef_dict_add_term`

```cpp
void Add::dict_add_term(umap_basic_num &d, const RCP<const Number> &coef,
                        const RCP<const Basic> &t) {          // add.cpp:237-250
    auto it = d.find(t);              // O(1) 平均：先比缓存 hash 再 eq
    if (it == d.end()) { if (!coef->is_zero()) insert(d, t, coef); }  // +1 node
    else { iaddnum(it->second, coef); if (it->second->is_zero()) d.erase(it); }
}
```

`coef_dict_add_term`（`add.cpp:261-281`）额外处理三种情况：`term` 是 `Number` → 并入 `coef`；`term` 是 `Add` 且 `c==1` → 把内层字典摊平进 `d`（**递归展平，这正是 `x+(y+z)` 不产生嵌套 Add 的原因**）；否则 `as_coef_term` 拆成 `(coef2, t)` 再 `dict_add_term`。

### 4.4 `Mul::dict_add_term` / `dict_add_term_new`

- 旧版 `dict_add_term`（`mul.cpp:150-174`）：只做指数相加，不做数值底化简 → 会被 `is_canonical` 判非法，仅用于 `expand.cpp` 的内部中间表示。
- 新版 `dict_add_term_new`（`mul.cpp:177-317`）是唯一合法路径，处理：
  1. 数值底 → 直接 `pownum` 并入 `coef`（`2**3 → 8`）；
  2. 有理指数 → `rpowrat/powrat`，若结果仍是 `Mul` 则递归摊平（`mul.cpp:200-208`）；
  3. 指数相加后为整数且底是数值 → 计算并删除（`mul.cpp:233-245`）；
  4. `(x**a)**n`（n 整数）→ 展开成 `x**(a*n)`（`mul.cpp:287-296`）；
  5. `E**非精确` → 数值化（`mul.cpp:297-307`）。
  - 复杂度：每项平均 O(1) 哈希查找（`std::map` 则为 O(log n) 次比较），但**每次合并都可能触发递归**，最坏 O(depth·n)。

### 4.5 构造一层要多少次堆分配

以最常见的二元情形为例（libstdc++，`[推断]`）：

| 表达式 | 对象 malloc | 容器 node malloc | bucket 数组 malloc | 合计 |
|---|---|---|---|---|
| `pow(x,2)` | 1（`Pow`,48B） | 0 | 0 | **1** |
| `mul(x,y)` | 1（`Mul`,88B） | 2（RB node≈48B） | 0 | **3** |
| `add(x,y)` | 1（`Add`,96B） | 2（hash node≈32B） | 1（首个 node 用内联单桶，第 2 个触发 rehash） | **4** |
| `mul(2,x)` | 1 | 1（`{x:1}`） | 0 | **2** |
| `add(2*x, 3*y)` | 1（Add） | 2（项） | 1 | 4 + 2×（2 个 Mul 各自 2）= **8** |

- 每个 RCP 成员 copy 还会 +1 次 refcount 自增（非分配，但会写同一 cacheline）。
- 每次 rehash 都是 O(N) 重新挂链；从 0 构造 n 项 `Add` 的 bucket 数组分配次数约 `⌈log₂n⌉`，node 分配 n 次。
- 因此 `n` 项 `Add` 的构造成本：**n 次 node malloc + O(log n) 次 bucket malloc + 1 次对象 malloc + n 次哈希查找**；`Mul` 则是 **n 次 node malloc + n×O(log n) 次比较 + 1 次对象 malloc**（哈希表 vs 红黑树的直接差别）。

### 4.6 全序比较的复杂度

`RCPBasicKeyLess`（`basic.h:228-238`）：

```cpp
hash_t xh = x->hash(), yh = y->hash();   // 首次 O(子树)，之后 O(1)
if (xh != yh) return xh < yh;            // 绝大多数情况到此为止 → O(1)
if (eq(*x, *y)) return false;            // hash 冲突才结构比较 O(N)
return x->__cmp__(*y) == -1;             // TypeID 不同 O(1)，同类型 O(N)
```

- **平均 O(1)**，最坏 **O(N)**（hash 相等但不等价）。
- 首次 `hash()` 是 O(子树大小)：`Add::__hash__` 遍历整个 dict（`add.cpp:72-82`），`Mul::__hash__` 同样（`mul.cpp:78-87`）。由于没有 hash consing，结构相同的两份子表达式各自付一次。
- `Add::__cmp__` 路径最坏：`Add::compare` 会把两个 `unordered_map` **各复制成 `std::map`** 再 `unified_compare`（`add.cpp:107-125`），即 **O(N log N) + 2N 次分配**，源码里就挂着 `//!< @todo cache adict and bdict`（`add.cpp:120-123`）。
- `Mul::compare` 直接对有序 `std::map` 做 `unified_compare`（O(N) 次 `__cmp__`，`mul.cpp:98-113`）。

推论：**`std::map<RCP<Basic>,...,RCPBasicKeyLess>` 的插入/查找比较是 O(1)（hash 不同时），但排序结果由 64-bit hash 决定，不是数学顺序**——同一表达式在不同 build 下可能打印成不同顺序（因为 TypeID 种子变化 → hash 变化）。这对 Zym 的「可复现字节布局」是反面教材。

### 4.7 展开（expand）

- 入口 `expand(self, deep=true)` → `ExpandVisitor`（`expand.cpp:22-47,448-454`）。
- `Add`：把每项的系数并入 `multiply` 后递归（`expand.cpp:60-73`）。
- `Mul`：先 `as_two_terms` 拆成两个因子，递归展开后 `mul_expand_two`（`expand.cpp:126-139,141-250`）。
- `Pow(Add, n)`：
  - `n==2` → `square_expand`：只走 `i<=j` 的 `m(m+1)/2` 对（`expand.cpp:251-273`）；
  - `n>=3` → `pow_expand`：先 `multinomial_coefficients_mpz(m, n, r)` 生成**全部多重组合数**，再对每个组合建 `Mul`（`expand.cpp:275-355`）。
  - `multinomial_coefficients` 用「滚动向量 + 递推」枚举，`r` 是 `std::map<vec_uint, integer_class>`（`pow.cpp:226-264`；`dict.h:63-65`）→ **每个组合一次 RB-tree 插入 + 一个 vec 键**，空间 O(C(m+n-1,n))，无上限检查。
- **没有任何项数/阶数阈值**：`(x+y+z+w)**60` 会尝试生成 5456 个组合（注释里给的 benchmark，`expand.cpp:280-284`）；更大指数直接 OOM。`rg "threshold|MAX|limit"` 在 `expand.cpp` 无命中。
- 反面参考：`d_.reserve(...)` 是唯一的性能保护（`expand.cpp:150-154,282-284`），依赖 `HAVE_SYMENGINE_RESERVE`。

### 4.8 矩阵算法

**稠密**（`DenseMatrix`：row-major `vec_basic m_`，`get(i,j)=m_[i*col_+j]`，O(1)，`dense_matrix.cpp:44-54`）：

| 操作 | 入口 | 算法 | 复杂度 | 证据 |
|---|---|---|---|---|
| 行列式 | `det()` → `det_bareis` | n=1/2/3 显式公式；上/下三角 → 对角乘；否则 **Bareiss 无分数消元**，仅零主元换行 | O(n³) 次符号 `mul/sub/div` | `dense_matrix.cpp:335-338,1693-1752` |
| 逆 | `inv()` → `inverse_pivoted_LU` | `eye()` 作 RHS，`pivoted_LU` + 前代/回代，**带除法** | O(n³)+n×O(n²) | `dense_matrix.cpp:340-346,1904-1911` |
| 线性解 | `LU_solve` | `LU`（无主元）+ 前代 + 回代 | O(n³) | `dense_matrix.cpp:1318-1327,1148-1193,1391-1430` |
| LU | `LU()` | SymPy `LUdecomposition`：`U[i][j] -= Σ U[i][k]U[k][j]`，再 `scale=1/U[j][j]` | O(n³) | `dense_matrix.cpp:1391-1430` |
| 带主元 LU | `pivoted_LU` | `k` 外层 + 行交换 + 局部 scale | O(n³) | `dense_matrix.cpp:1435-1477` |
| FFLU | `fraction_free_LU` | Bareiss 变体，返回「不是真正 LU」的紧凑矩阵 | O(n³) | `dense_matrix.cpp:1367-1386` |
| FFLDU | `fraction_free_LDU` | Zhou–Jeffrey 无分数 LDU | O(n³) | `dense_matrix.cpp:1502-1544` |
| QR | `QR` | Gram–Schmidt，**每步 `expand()`** | O(n³) 且表达式爆炸 | `dense_matrix.cpp:1548-1599` |
| Cholesky | `cholesky` | 标量公式，`pow(·, 1/2)` | O(n³) | `dense_matrix.cpp:1641-1671` |
| 特征多项式 | `char_poly` → `berkowitz` | Berkowitz 无除法算法（`expand` 在每步） | O(n⁴) | `dense_matrix.cpp:1758-1853` |
| rank | `rank()` | **`throw NotImplementedError`** | — | `dense_matrix.cpp:75-78` |
| 正定判定 | `is_positive_definite` | 对角占优 shortcut → 对称化 → 无主元消元 | O(n³) | `dense_matrix.cpp:266-326` |

Bareiss 核心（`dense_matrix.cpp:1727-1748`，注意除数用的是 **上一轮主元**）：

```
for k in 0..n-2:
    if B[k][k] == 0:                       # 只处理精确零，不做数值选主元
        swap first row i>k with B[i][k] != 0; sign *= -1
        if none: return 0
    for i in k+1..n-1:
        for j in k+1..n-1:
            d = B[k][k]*B[i][j] - B[i][k]*B[k][j]
            if k > 0: d = d / B[k-1][k-1]   # 精确除法（多项式环上封闭）
            B[i][j] = d
return sign * B[n-1][n-1]
```

**稀疏**（`CSRMatrix`：`p_`(行指针) / `j_`(列索引) / `x_`(值)，`matrix.h:529-535`）：
- `get(i,j)` 在该行内二分，O(log nnz_row)（`sparse_matrix.cpp:91-115`）。
- `set(i,j,e)` 二分定位后 `vector::insert` / `erase`，并 **O(nrows) 更新 `p_`** → 单点写入 O(nrows + nnz_row)（`sparse_matrix.cpp:117-162`）。
- 矩阵乘 `csr_matmat_pass1`（算 nnz，`mask` 去重 O(ncols)）/ `pass2`（Gustavson：`sums` 是 **O(ncols) 稠密 SPA**，`next` 是链表，`add`/`mul` 逐项符号运算），`sparse_matrix.cpp:534-621`。
- `csr_sum_duplicates/csr_sort_indices/csr_has_canonical_format`：CSR 规范化（`sparse_matrix.cpp:339-442`）。
- **`rank/det/inv/LU/LU_solve/FFLU/FFLDU/QR/cholesky/add_matrix/mul_matrix` 全部 `NotImplementedError`**（`sparse_matrix.cpp:177-200,298-337`）→ 稀疏矩阵只能做 `matmat` 和逐元素运算，没有稀疏分解。

### 4.9 级数（Series）

- `SeriesBase<Poly, Coeff, Series>` 持有 `const Poly p_`、`const std::string var_`、`const unsigned degree_`（`series.h:28-38`）。
- 截断：**乘法时丢弃** `exp >= prec` 的项（`UnivariateSeries::mul`，`series_generic.cpp:79-94`），系数合并用 `std::map<int, Expression>`。
- 求逆：若 `ldeg!=0` 先乘 `x^{-ldeg}`，再做 **Newton 迭代** `p ← p·(2 - p·s)`，精度按 `step_list` 倍增（`series.h:199-222`）：

```
step_list(prec):  # series.h:179-197，结果缓存在函数级 static
    steps = [2, ...]；tprec = prec
    while tprec > 4: tprec = 2 + tprec/2; steps.push_front(tprec)
    steps.push_front(2); steps.push_back(prec)
    # 例如 prec=16 → [2, 4, 10, 16]
```

- 开方 `series_nthroot` 用同类 Newton 迭代（`series.h:243-282`）。
- 反演 `series_reverse` 是逐阶 `r -= x^i·[x^i]S(r)/a`，O(prec²) 次多项式复合（`series.h:224-241`）。
- 超越函数的级数：先算导数级数再积分（`series_atan`，`series.h:284-312`）；通用 `Function` 用 **O(prec) 次符号求导 + subs + expand**（`series_visitor.h:104-128`）——这条路径极慢且无缓存。
- 缓存：**只有** `step_list` 的最后一个 `prec`（`series.h:181-187`）。没有系数级缓存、没有 `Series` 的 hash consing。
- 选择后端：有 Piranha 时用 `UPSeriesPiranha`，否则有 FLINT 时用 `URatPSeriesFlint`，再否则 `UnivariateSeries`（`series.cpp:19-60`）。`prec==0` 直接返回零级数（`series.cpp:25-27`）。

### 4.10 CSE（`cse.cpp`）

两阶段（SymPy 的 `cse` 移植）：

1. `opt_cse`（`cse.cpp:403-417`）
   - `OptsCSEVisitor` 遍历：收集所有 `Add` 到 `set_basic adds`、`Mul` 到 `muls`，并把「负系数 Mul」「负指数 Pow」重写成 `mul(-1,·)`/`pow(base,-exp)` 形式写入 `opt_subs`（`cse.cpp:310-392`）。
   - `match_common_args("add"/"mul", ...)`（`cse.cpp:201-308`）：`FuncArgTracker` 维护 `arg→func` 与 `func→arg` 两个 `std::set` 双向索引（`cse.cpp:15-182`），用「交集计数 ≥2」找候选，再把公共子集提成 `function_symbol("add", args)`。复杂度约 O(F·A·log) 且伴随大量 set 操作与分配。
2. `tree_cse`（`cse.cpp:494-544`）
   - `find_repeated`：`unordered/set_basic seen_subexp` 记录出现过的节点；第二次出现即加入 `to_eliminate`；**Symbol 加入 `excluded_symbols`** 以免新符号撞名。
   - `RebuildVisitor`（继承 `TransformVisitor`）自底向上重建；命中 `to_eliminate` 就分配新符号 `x0, x1, ...` 并压入 `replacements`（`cse.cpp:439-474`）。
   - 顺序：`replacements` 是**按发现顺序**（自底向上），因此天然满足「被引用的中间量先算」→ 可直接线性化。

### 4.11 代码生成三条路径

**(a) `lambda_double.h`：闭包树（解释执行）**
- `apply(Basic)` 递归构造 `std::function<T(const T*)>`；`Add` 的每个项把已有 `tmp` 包一层 `[=](x){ return tmp(x) + t1(x)*t2(x); }`（`lambda_double.h:156-166`），`Mul` 类似（`lambda_double.h:168-180`）。
- 生成的是一棵**深嵌套闭包树**：调用一次 = 逐层间接调用，无内联、无指令缓存友好性、无 SIMD。
- CSE 模式下：`cse()` 先把输出拆成中间量，中间闭包存 `cse_intermediate_fns`，`call()` 里先算中间量再算输出（`lambda_double.h:60-110`）。`cse_intermediate_results` 是 visitor 的成员 → **同一 visitor 不可并发 `call()`**。
- 符号查找是**线性扫描 `symbols`**（`lambda_double.h:112-128`）→ O(#symbols)/次。

**(b) `llvm_double.cpp`：IR → 机器码**
- `init(inputs, outputs, symbolic_cse, opt_level=3)`（`llvm_double.cpp:146-314`）：
  - 生成签名 `void symengine_func(const double* in, double* out)`，参数 `ReadOnly`/`NoCapture`/`NoUnwind`（`llvm_double.cpp:111-144`）。
  - 每个输入先 `CreateGEP + CreateLoad` 一次并缓存 `symbol_ptrs`（`llvm_double.cpp:196-208`）。
  - `symbolic_cse=true` 时先跑 `SymEngine::cse()`，用 `replacement_symbol_ptrs` 把替换符号映射到已算好的 `llvm::Value*`（`llvm_double.cpp:214-226`）——**这是全库唯一把符号 CSE 与代码生成接起来的路径**。
  - FastMathFlags：`allowReassoc + noSignedZeros + allowContract`，**不设** `noNaNs/noInfs/afn`（`llvm_double.cpp:188-194`）→ 保留 IEEE 语义，也限制了重排/向量化空间。
  - 优化：`buildFunctionSimplificationPipeline(O3)`，且仅当 `opt_level>2` 才追加 `SLPVectorizerPass + InstCombinePass`（`llvm_double.cpp:283-296`）。
  - 代码生成：`llvm::orc::SimpleCompiler` → 目标文件字节 → `membuffer`；随后 `LLJIT` 加载并 `lookup("symengine_func")` 得到函数指针（`llvm_double.cpp:301-313,909-940`）。`dumps()/loads()` 直接序列化这段目标码（`llvm_double.cpp:895-907`）。
- `Mul`/`Add` 节点里的 `apply()` 是 **codegen 期** 的递归，同一个 `llvm::Value*` 若被两个父节点引用会被共享（因为 `bvisit(Symbol)` 返回缓存的 load，`bvisit(Add/Mul)` 每次新建）→ 天然获得部分 CSE（仅限 Symbol 的 load 与 `symbolic_cse` 的替换点）。
- 注意 `bvisit(const Mul&)` 用的仍是 `x.get_args()`（`llvm_double.cpp:423-436`）→ **在 codegen 期**会为每个非 1 指数新建 `Pow` 节点（一次性开销，可接受）。

**(c) `printers/codegen.cpp`：文本打印（无 kernel 骨架）**
- `CudaCodePrinter : C99CodePrinter`（`codegen.h:106-119`），只覆盖 `Integer/Constant/NaN/Infty` 的打印；`E → exp(1.0)`、`pi → acos(-1.0)`（`codegen.cpp:478-511`）。
- `MetalCodePrinter` 只支持 Float/Half，Double 直接抛异常（`codegen.cpp:513-521`）；`fmax/fmin` 用二分归约打印（`codegen.cpp:577-585`）。
- **没有** `__global__`/`threadIdx`/`dim3` 包装，没有 buffer 声明，没有 CSE，没有循环生成。`cudacode()` 只返回一个**表达式字符串**（`codegen.cpp:686-690`）。
- `cwrapper` 暴露 `basic_str_cudacode` 等（`cwrapper.cpp:753-763`），本质是 `IMPLEMENT_STR_CONVERSION` 宏包一层 `char*`。

### 4.12 `eval_double` 的三条实现

头文件注释自己列出（`eval_double.h:14-19`）：

1. `eval_double`：`EvalRealDoubleVisitorFinal`，`Basic` 有**第二个重载** `accept(EvalRealDoubleVisitorFinal&)` 直接调 `bvisit`，绕开一次虚表跳转（`eval_double.cpp:419-425,766-774`；声明在 `basic-methods.inc:1-5`）。**最快**。
2. `eval_double_visitor_pattern`：普通双重分发。
3. `eval_double_single_dispatch`：`TypeID → std::function` 函数表（`eval_double.cpp:469-758`）。

但即使是路径 1，`Add`/`Mul` 的实现仍是 `for (auto &p : x.get_args())`（`eval_double.cpp:55-69`）：
- `Add::get_args()` 为每项 `Add::from_dict(zero, {{k,v}})`（`add.cpp:397-414`）→ 可能 new 一个 `Mul`；
- `Mul::get_args()` 为每个非 1 指数 `make_rcp<const Pow>`（`mul.cpp:517-534`）→ **每次求值 new 一个 Pow**。
- 加上 `vec_basic` 本身的堆分配，一次 `eval_double` 的分配量 ≈ 节点数。

## 5. 无状态数据流图与 CPU/GPU 切分

### 5.1 表达式构造 + 求值

```
                    ┌──────────────────────────────────────────────────────────┐
  input Expr ──────►│ add() / mul() / pow()                                    │
                    │ [CPU-控制] 虚调用 is_a<T> · 哈希查找 · 每项 malloc       │
                    │   Add: unordered_map node(≈32B)+bucket                   │
                    │   Mul: RB node(≈48B)，O(log n) 次 hash 比较              │
                    │   RCP inc/dec（默认非原子）                              │
                    └───────────────┬──────────────────────────────────────────┘
                                    │ 规范 DAG（指针图，无共享、无驻留）
                                    ▼
                    ┌──────────────────────────────────────────────────────────┐
                    │ 遍历层（所有下游共享）                                    │
                    │ [CPU-控制] accept(Visitor&) 虚分发 + get_args() 分配向量  │
                    │   递归（无显式栈、无深度上限）                            │
                    └───┬───────────────┬────────────────┬───────────────┬─────┘
                        │               │                │               │
             ┌──────────▼─────┐ ┌───────▼───────┐ ┌──────▼──────┐ ┌──────▼────────┐
             │ eval_double    │ │ lambda_double │ │ llvm_double │ │ printers      │
             │ [CPU-控制]     │ │ [CPU-控制]    │ │ [CPU-控制]  │ │ [CPU-控制]    │
             │ 标量递归       │ │ 闭包树        │ │ 生成 IR     │ │ C99/CUDA/Metal│
             │ 每次求值重建   │ │ 间接调用      │ │ O3+SLP      │ │ 纯文本        │
             │ Pow 节点       │ │ 无 SIMD       │ │ [CPU-SIMD]  │ │ 无 CSE/无骨架 │
             └────────────────┘ └───────────────┘ └──────┬──────┘ └──────┬────────┘
                                                          │               │
                                              ┌───────────▼─────┐  ┌──────▼──────────────┐
                                              │ ORC LLJIT       │  │ 用户自己写 kernel   │
                                              │ [CPU-控制]      │  │ [传输] Host→Device  │
                                              │ 机器码函数指针   │  │ alloc+memcpy(kernel  │
                                              └─────────────────┘  │ 参数/buffer 布局)   │
                                                                    └──────┬──────────────┘
                                                                           ▼
                                                              [GPU-数据并行] 批量求值
                                                              （库本身不提供；只有
                                                               打印出来的标量表达式）
```

**可整段搬到 shader 的**：已经过 `cse()` 线性化的标量表达式求值（每个输出独立、无分支）→ 但 SymEngine 只给出 **文本**，kernel 包装/内存搬运/批量调度全部缺失（`codegen.cpp:686-696`）。
**必须留在 CPU 的**：一切规范化（哈希容器 + malloc + 虚调用 + 引用计数），以及任何会新建 `Pow`/`Mul` 的遍历（`get_args()`）。

### 5.2 矩阵求解

```
 RCP<Basic> 元素矩阵
        │
        ▼
 ┌───────────────────────────────┐
 │ DenseMatrix (row-major m_)    │  [CPU-控制] get/set O(1)
 └───┬───────────┬───────────┬───┘
     │           │           │
  det(n)      inv(n)      LU_solve
     │           │           │
 ┌───▼──────────────────────────────────────────────────────────────────┐
 │ [CPU-控制] 三重循环（i/j/k），每次迭代都是一次完整表达式运算：       │
 │   mul → sub → div → 每个都走 §4.1 的 Eager 规范化 + 堆分配           │
 │   Bareiss：d = (piv*B[i][j] - B[i][k]*B[k][j]) / prev_piv           │
 │   无选主元（只处理精确 0），无 block，无并行                         │
 └───┬──────────────────────────────────────────────────────────────────┘
     │
     ├── det   : n=1,2,3 显式公式；三角矩阵走对角乘；否则 O(n³) Bareiss
     ├── inv   : eye() RHS + pivoted_LU + n 次前代/回代  → O(n³)
     ├── solve : LU + 前代 + 回代
     └── rank  : NotImplementedError        ← 实际缺口
     │
 ┌───▼──────────────────────────────────────────────────────────────────┐
 │ [GPU-数据并行] 可搬：Bareiss 内层 (i,j) 双循环（系数为 Z_p / f64 时）│
 │   同一轮 k 内所有 d(i,j) 互不依赖 → 天然二维并行；每轮需要一次同步  │
 │ [GPU-数据并行] 可搬：csr_matmat_pass1 的 mask 去重（每行独立）        │
 │ [CPU-控制] 必须留：div 的精确性（Bareiss 要求精确除法）、行交换决策、│
 │   CSR 的 sum_duplicates、以及所有 RCP/哈希容器操作                    │
 └──────────────────────────────────────────────────────────────────────┘
```

### 5.3 稀疏 matmul 的 SPA

```
for i in rows:                          [CPU-控制] 行循环（可并行到 GPU 的 block/行）
    head=-2; length=0                   [CPU-控制] 链表头
    for jj in A.p_[i]..A.p_[i+1]:       [GPU-数据并行] 每行内稀疏长度不同 → 需 work-stealing/前缀和
        for kk in B.p_[j]..B.p_[j+1]:   [GPU-数据并行] 访存 B.j_/B.x_ 间接，随机
            sums[k] += v * B.x_[kk]     [CPU-SIMD] 若系数化为机器字，可 gather/scatter
    for each touched k: emit nonzero    [CPU-控制] 判零、压缩
```

Zym 若要 GPU 化，必须把 `sums[]` 的「哈希/链表 SPA」换成**排序 + 归并**（`(row,col)` 键的基数排序），并把系数从 `RCP<Basic>` 换成定长数值域表示。SymEngine 的 `csr_matmat_pass2` 是最接近可移植形状的代码（`sparse_matrix.cpp:570-621`），但它每个非零都要 `add/mul` 两个 `RCP<Basic>`。

## 6. 可复用常数、素数表与魔数

| 用途 | 值 | 位宽 | 来源 | 备注 |
|---|---|---|---|---|
| `hash_combine` 混合常数 | `0x9e3779b9` | 64-bit 算术里的 **32-bit** 黄金比例常数 | `symengine/basic-inl.h:71-76` | `seed ^= v + 0x9e3779b9 + (seed<<6) + (seed>>2)`；boost 风格，但常数未扩成 64-bit |
| 哈希种子（Add） | `SYMENGINE_ADD` = **16** | 32-bit enum | `add.cpp:74`；`type_codes.inc`（全特性构建计数） | 构建选项会平移该值 |
| 哈希种子（Mul） | `SYMENGINE_MUL` = **15** | 同上 | `mul.cpp:80` | |
| 哈希种子（Pow） | `SYMENGINE_POW` = **17** | 同上 | `pow.cpp:66` | |
| 哈希种子（Symbol） | `0`（不加类型种子） | — | `symbol.cpp:12-14` | 仅按字符 `hash_combine` |
| 哈希种子（Rational） | `SYMENGINE_RATIONAL` = **1** | — | `rational.cpp:155-158` | 只取分子/分母的低 64 位 |
| `Integer::__hash__` | `(uint64)mp_get_ui(i) * sign` | 低 64 bit | `integer.cpp:9-14` | **无混合**：`hash(n)=n`（n 在 64-bit 内）；`Integer(0)` 的 hash 为 0 = 缓存哨兵 |
| `RealDouble::__hash__` | 类型种子 + `double` 的位模式 | 64 | `real_double.cpp:18-23`；`basic-inl.h:85-93` | union 取位 |
| 素数筛初值 | `{2,3,5,7,11,13,17,19,23,29}`（10 个） | — | `prime_sieve.cpp:21` | 后续用 sqrt(limit) 试除扩展 |
| 筛默认大小 | `32*1024*8` = **262144 bits**（32 KiB × 8） | — | `prime_sieve.cpp:26` | `set_sieve_size(size)` 单位是 KiB（`*1024*8`） |
| 迭代/试除阈值 | `steps = 10000`（某连分数/CF 函数默认） | — | `ntheory.cpp:317` | 具体函数未细读 |
| 小素数暴力阈值 | `p < 10000` | — | `ntheory.cpp:952` | 「brute force is faster」 |
| 级数精度倍增 | `while (tprec > 4) tprec = 2 + tprec/2`，序列从 2 起 | — | `series.h:189-196` | 例：prec=16 → `[2,4,10,16]` |
| LLVM 默认优化级 | `opt_level = 3` | — | `llvm_double.h:59-62` | `>2` 才加 SLP + InstCombine（`llvm_double.cpp:291-294`） |
| LLVM FastMath | `allowReassoc, noSignedZeros, allowContract` | — | `llvm_double.cpp:188-194` | 保留 NaN/Inf；不开 `afn` |
| `latex` 打印上限 | `max_rows=20, max_cols=12` | — | `printers.h:27-29` | 仅打印保护 |
| 类型总数 | `TypeID_Count = 122` | — | `type_codes.inc`（122 行） | 全特性构建 |
| 常量单例数 | **40 个**（`zero`/`one`/`I`/`pi`/`E`/`Inf`/`Nan`/`i2..i5`/`sq2..sq5`/`C0..C6`/`mC0..mC6`/`boolTrue`/`boolFalse`） | — | `constants.cpp:52-92`（`DEFINE_CONSTANTS`） | 唯一「驻留」形式 |

**未找到**：NTT/Fourier 素数、Montgomery 常数、CRT/Hensel/Zippel 相关阈值、小素数表之外的模运算参数。SymEngine 不做模算法加速（`rg "montgomery|crt|hensel|zippel"` 无命中）。

## 7. 对 Zym 的可操作建议

### 7.1 可直接照搬的设计

1. **`Basic` 头部布局**：`op: u8 + flags: u8 + n_children: u16 + hash: u32 + first: u32`＝ 12B/节点（相比 SymEngine 的 32B + 每项一个堆节点，密度提升 >4×）。hash 用 `u32` 并要求非零（避免 SymEngine 的 `Integer(0)` 哨兵退化）：

```rust
#[repr(C)]
pub struct Node {
    pub op: OpCode,        // u8
    pub flags: u8,         // exact/negative/commutative...
    pub nchild: u16,       // 子节点数 / 项数
    pub hash: u32,         // 0 = 未计算
    pub first: NodeId,     // u32，子节点区间起点
}

#[repr(C)]
pub struct Arena {
    nodes: Vec<Node>,
    children: Vec<NodeId>,       // 扁平子索引池
    terms: Vec<(NodeId, NodeId)>,// Add/Mul 的 (term, coeff) 或 (base, exp)
}
```

2. **`RCP` 的 `use_count()==1` 优化**（`add.cpp:155-177`）在 Rust 里可直接用 `Rc::get_mut`/`Arc::get_mut` 表达，不需要 `const_cast`。

3. **CSE 的两阶段结构**（`opt_cse` → `tree_cse`，`cse.cpp`）是纯图算法，不依赖 SymEngine 具体节点，可直接移植；`FuncArgTracker` 的双向索引用 `Vec<u32>` + 排序数组即可向量化。

4. **`step_list` 的倍增策略**（`series.h:179-197`）可直接照搬，但把 static 改成显式传入的 `&mut Scratch`（避免全局可变状态）。

5. **`det_bareis` 的内层变换**（`dense_matrix.cpp:1739-1747`）是 GPU 化的最佳候选：同一轮内 `(i,j)` 完全独立，只需在每轮之间同步 `B[k][k]`/`B[k-1][k-1]`。

### 7.2 必须避开的坑（附源码证据）

| 坑 | 证据 | 后果 |
|---|---|---|
| Add 用哈希表、Mul 用红黑树 | `add.h:31`、`mul.h:77-78` | 两套迭代顺序；`Add::__hash__` 必须用 xor 才能顺序无关（`add.cpp:75-80`），`Mul` 则顺序敏感 → 无法统一成一种规范序列化 |
| 规范顺序 = hash 顺序 | `basic.h:228-238` | 打印/序列化顺序随构建选项（TypeID 种子）漂移，不可复现 |
| `Add::compare` 复制两个字典 | `add.cpp:122-124` | 最坏 O(N log N) + 2N 分配；源码自带 TODO |
| `get_args()` 按值返回且会新建节点 | `add.cpp:397-414`、`mul.cpp:517-534`、`eval_double.cpp:55-69` | 求值路径每次都在堆上重建 `Pow` |
| `Basic::hash_` 惰性写、默认非原子 | `basic.h:104-108`、`basic-inl.h:7-11` | 默认构建下多线程共享表达式是 UB |
| `use_count()==1` 偷字典 | `add.cpp:155-177` | 依赖精确引用计数；换成 arena/GC 后语义失效 |
| 递归析构 + 递归遍历，无栈保护 | `visitor.cpp:19-31`、`symengine_rcp.h:144-148` | 深表达式直接栈溢出 |
| `Integer::__hash__` 无混合 | `integer.cpp:9-14` | 小整数 hash = 自身 → 若用于哈希价键会与 bucket 索引强相关；`0` 触发哨兵重算 |
| `Symbol` 不驻留、字符串比较 | `symbol.h:87-90`、`symbol.cpp:10-30` | 相同符号多份副本；`eq` O(L) |
| `step_list` 函数级 static | `series.h:181` | 多线程 `series()` 竞态 |
| `lambda_double` 的 `call()` 写共享成员 | `lambda_double.h:99-110,27` | 同一 visitor 不可并发调用 |
| 稀疏矩阵没有分解 | `sparse_matrix.cpp:177-200,298-337` | 稀疏 LU/求逆/行列式全部缺失，不能作为 baseline |
| `DenseMatrix::rank()` 未实现 | `dense_matrix.cpp:75-78` | 同上 |
| 展开无阈值 | `expand.cpp:275-355` | `(x+y+...)**n` 直接爆炸 |

### 7.3 若要 GPU 化，第一步改什么

1. **先换系数表示**：把 `RCP<const Number>` 换成 `enum Coeff { F64(f64), Zp { p: u32, x: u32 }, BigInt(u32 slot) }`，否则任何 kernel 都无法访问系数（SymEngine 的系数是堆上多态对象）。
2. **把 Add/Mul 的项从哈希/树改成「有序 run」**：`Vec<(TermId, CoeffId)>` 按稠密变量序（`var_index * 2^exp_bits`）排序，乘法 = 前缀和 + 基数排序 + 归并；这正好对应 `csr_matmat_pass1/pass2` 的形状（`sparse_matrix.cpp:534-621`），但去掉了每步的 `RCP` 运算。
3. **把 CSE 变成 DAG → 拓扑序指令流**（`cse.cpp:494-544` 的 `replacements` 已经是拓扑序），每个指令是定长 `(op, dst, src1, src2, imm)`，可直接作为 shader 的 `ComputeBuffer`。
4. **瓶颈预判**：CPU 侧 90% 时间会花在 §4.1 的规范化（malloc + 虚调用 + 哈希查找）；GPU 侧唯一有意义的大规模内核是「稀疏多项式乘法」和「Bareiss 的一轮消元」，其余（行交换、精确除法、判零）必须留 CPU。

## 8. 未解问题与源码缺口

1. **所有 `sizeof` 均为静态推断**：本机无 `g++`/GMP 头文件，无法编译 `sizeof` 验证。`Basic` 的 32B 依赖 Itanium ABI 的 vptr 布局与 libstdc++ 容器大小（`unordered_map`=56、`map`=48），MSVC/libc++ 下会不同。
2. **`dict_add_term_expand` 在 v0.15.0 中不存在**（`rg` 全仓无命中）。任务描述里提到的这个名字可能来自旧版本/其他库；本报告以实际的 `Add::dict_add_term` / `coef_dict_add_term` / `Mul::dict_add_term_new` 为准。
3. **未跑任何基准**：所有复杂度是源码结构推断，未经计时验证（BRIEF 要求不跑耗时构建）。
4. **Bareiss 的「精确除法」**：源码用通用 `div()`（`dense_matrix.cpp:1744`），对多项式环是精确的，但对含有理函数/浮点的条目并不保证；源码没有断言 `d % prev_piv == 0`。
5. **`is_positive_definite` 的无主元消元**（`dense_matrix.cpp:283-298`）在非正定矩阵上不做行交换 → 可能得到错误结果（未验证，仅从代码结构看无 pivot 逻辑）。
6. **`funcs` 的 `SYMENGINE_ASSERT` 在 Release 全部消失**（`symengine_assert.h:43-46`），所以 `Add/Mul` 构造时不做任何验证；任何上游 bug 都会静默产生非规范树。
7. **线程安全语义未定义**：`WITH_SYMENGINE_THREAD_SAFE` 只把 refcount/hash 变原子，`use_count()==1` 分支被关掉（`add.cpp:155`），但没有文档说明「共享同一 `RCP` 副本」是否安全。
8. **LLVM 路径依赖 LLVM 版本宏**（`llvm_double.cpp:48-73` 覆盖 9..22+），实际生成的 IR 是否真被 SLP 向量化未能确认（需要 `-Rpass` 或 objdump）。
9. **`series` 后端选择**（Piranha/FLINT/Generic）依赖 `needs_symbolic_constants`（`series.cpp:12-17`）；该判断的精确代价未细读。
10. **`cwrapper` 不是代码生成**：它只是 C ABI 包装（`basic` = 8B 指针数组，`cwrapper.h:61-101`），与 §7 的「指令流」无关，容易误读。
