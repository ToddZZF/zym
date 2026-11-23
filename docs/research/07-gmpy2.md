# gmpy2 (v2.4.0a1-30-g48d73e8) — C-API 对象布局、对象池与零拷贝边界

调研对象：`/home/todd/Code/gmpy2`，HEAD `48d73e81fd8554f9f144ce0d85328e562edfffea`（2026-11-12），
`git describe` = `v2.4.0a1-30-g48d73e8`。版本号由 setuptools_scm 动态生成（`pyproject.toml:7`, `:51`），
源码里没有静态 `__version__` 字面量（`src/gmpy2.c:756` 通过 `imp.version('gmpy2')` 注入）。
本报告只做静态阅读，未编译、未运行测试；所有 sizeof 由 ABI 规则 + ctypes 复算得到（见 2.1 表），
源码外部（GMP/MPFR/MPC 内部实现、CPython 分配器）的结论一律标 `[外部]` 或 `[推断]`。

## 0. 结论摘要（TL;DR）

1. **对象把 GMP/MPFR 的头部结构按值内联**：`MPZ_Object = PyObject_HEAD(16) + mpz_t(16) + Py_hash_t(8) = 40 B`，
   `MPFR_Object = PyObject_HEAD + mpfr_t(32) + hash(8) + rc(4) + pad(4) = 64 B`（`src/gmpy2.h:122-151`）。
   只有 limb/mantissa 数组是**第二次**堆分配，通过 `_mp_d` 指针跳转。
2. **对象池是 5 条线程本地 LIFO 栈**（mpz/xmpz/mpq/mpfr/mpc），每条容量 **100**（PyPy 为 0），
   检索 `O(1)`、无锁、无原子操作，完全依赖 GIL/线程本地存储（`src/gmpy2.c:103-140`, `src/gmpy2_cache.c:43-47`）。
3. **入池条件按容量判定**：mpz/xmpz `_mp_alloc <= 64` limbs（512 B）；mpq 分子分母各 `<= 64` limbs（1 KiB）；
   mpfr/mpc 各 `_mpfr_prec <= 1024` bit（`src/gmpy2.c:108-109`, `src/gmpy2_cache.c:182-183, 446-448, 609-610, 889-891`）。
   入池时**不调用 `mpz_clear`**，因此 limb 缓冲区跨对象生命周期驻留，这是缓存真正的价值。
4. **缓存从不显式清空**：模块没有 `m_free`（`src/gmpy2.c:946-952`），`gmpy2.free_cache()` 只清 MPFR 全局缓存
   （方法表项在 `src/gmpy2.c:410`，实现在 `src/gmpy2_mpfr_misc.c:107-110`）。
   线程本地池在解释器退出时泄漏，上界 100 对象/类型/线程。
5. **Python int → mpz 永远不是零拷贝**：CPython 用 30-bit digit（4 B/位），GMP 用 64-bit limb（8 B/位），
   `mpz_import` 必须做一次基数重打包（`src/gmpy2_convert_gmp.c:57-60`）。`|x| < 2^63` 时有 `mpz_set_si` 快路径（`:66-70`）。
6. **mpz → Python int 消除了中间缓冲**：`PyLongWriter_Create` 直接拿到 PyLongObject 内部 digit 数组，`mpz_export` 写入其中
   （`src/gmpy2_convert_gmp.c:198-209`），但仍是一次 64→30 bit 拷贝；`mpz_fits_slong_p` 时走 `PyLong_FromLong`（`:189-191`）。
7. **真正的零拷贝窗口只有三处**：同类型 INCREF 返回自身（`src/gmpy2_convert_gmp.c:315-317`）、
   精度匹配的 mpfr→mpfr（`src/gmpy2_convert_mpfr.c:101-109`）、`xmpz.limbs_read()` 返回内部 limb 指针
   （`src/gmpy2_xmpz_limbs.c:33-41`）。但 `limbs_write/limbs_modify` 可能 realloc，指针不可持久化（`:43-85`）。
8. **GMP 分配器没有被重载**：全仓库 0 处 `mp_set_memory_functions`；GMP 用默认 `malloc/realloc/free`。
   GMP 的除零/溢出走 `SIGFPE` → `gmp_abort_handler` → `abort()`，不会抛 Python 异常（`src/gmpy2.c:528-543, 922`）。
9. **小对象临时缓冲走栈**：`ALLOC_THRESHOLD = 8192`，小于 8 KiB 用 `alloca`，否则 `malloc`
   （`src/gmpy2.h:340, 363-381`），仅用于 `gmpy2_convert.c` 与 `gmpy2_binary.c` 的序列化缓冲。
10. **热路径上每个非零 mpz 至少 2 次分配**：40 B 对象（pymalloc 48 B size class）[推断] + 8 B 起 limb（GMP malloc）[外部]，
    再加上 GMP 的分配器头，小整数 mpz 的堆占用约 80 B [估算]；缓存命中可把两次分配都降为 0。

## 1. 版本、源码地图与依赖

### 1.1 版本与依赖

| 项 | 值 | 证据 |
| --- | --- | --- |
| git HEAD | `48d73e81` (2026-11-12) | `git log -1` |
| 最近 tag | `v2.4.0a1-30-g48d73e8` | `git describe --tags` |
| Python | `>= 3.11` | `pyproject.toml:35`, `src/gmpy2.h:70-72` |
| GMP | 6.3+ 的特性被条件编译（错误处理） | `src/gmpy2.c:336, 531` |
| MPFR | `>= 4.1.0`，4.2 特性用 `MPFR_420` 门控 | `src/gmpy2.h:91-97` |
| MPC | `>= 1.2.1`，1.3 特性用 `MPC_130` 门控 | `src/gmpy2.h:99-105` |
| 链接库 | `mpc, mpfr, gmp, m` | `setup.py:63-66` |
| 构建形态 | 单编译单元：`gmpy2.c` `#include` 所有 `.c` | `src/gmpy2.c:165-244` |

单编译单元很重要：`src/gmpy2_cache.c` 里的 `GMPy_MPZ_New` 是 `static`，因此编译器可以内联到 141 个调用点
（`rg -o "GMPy_MPZ_New\(" src/*.c | wc -l` = 141），缓存命中路径没有函数调用开销。

### 1.2 代码规模

| 文件 | 行数 | 角色 |
| --- | --- | --- |
| `src/gmpy2.h` | 535 | 公开 C-API、对象 struct、常量 |
| `src/gmpy2.c` | 968 | 模块定义、全局池、类型注册、SIGFPE |
| `src/gmpy2_cache.c` / `gmpy2_cache.h` | 899 / 77 | 5 种类型的 New/NewInit/Dealloc |
| `src/gmpy2_convert.c` | 340 | 类型分派、字符串解析/格式化 |
| `src/gmpy2_convert_gmp.c` | 1301 | PyLong/mpz/mpq 互转 |
| `src/gmpy2_convert_mpfr.c` | 930 | mpfr/mpc 互转 |
| `src/gmpy2_xmpz_limbs.c` / `gmpy2_mpz_pack.c` | 100 / 247 | limbs 裸指针 API；`pack/unpack` 直写 `_mp_d` |
| `src/gmpy2_binary.c` | 1262 | 二进制序列化（跨进程/传输格式） |
| `src/gmpy2_hash.c` | 175 | 带缓存的哈希 |
| `src/pythoncapi_compat.h` | 2604 | 3.14 `PyLong_Export/Writer` 的兼容实现 |
| `src/*.c + src/*.h` 合计 | 37,377 | — |

### 1.3 本次实际阅读的区段

- `src/gmpy2.h`：全文 1-535（结构体 122-151，宏 305-393，C-API 表 194-303，导出侧 484-530）
- `src/gmpy2.c`：60-260，528-560，810-860，880-968；`src/gmpy2_cache.c`：全文 1-899；`gmpy2_cache.h`：1-77
- `src/gmpy2_convert.c`：全文 1-340；`gmpy2_convert_gmp.c`：1-240，300-470，590-860，1080-1301
  `gmpy2_convert_mpfr.c`：60-260；`gmpy2_convert_utils.c`：1-140
- 类型与 slots：`gmpy2_mpz.c` / `gmpy2_mpq.c` / `gmpy2_mpfr.c` / `gmpy2_mpc.c` / `gmpy2_xmpz.c`
- `src/gmpy2_mpz_misc.c`：1990-2210；`gmpy2_mpz_pack.c`：30-200；`gmpy2_binary.c`：230-480
- `src/gmpy2_hash.c`：30-120；`gmpy2_xmpz_limbs.c`：全文；`gmpy2_context.h`：40-104；`gmpy2_context.c`：60-100
- `src/pythoncapi_compat.h`：1640-1835
- 外部：`gmp.h`（GMP 6.3.0，conda 包）、`mpfr.h`（4.2.1）、`mpc.h`（1.3.1）的 struct 定义

## 2. 字节级内存布局

### 2.1 底层第三方结构（64-bit LP64，x86-64 SysV ABI）

| 类型 | 定义 | 字段偏移 | sizeof | align |
| --- | --- | --- | --- | --- |
| `__mpz_struct` / `mpz_t[1]` | `int _mp_alloc; int _mp_size; mp_limb_t *_mp_d;` | 0 / 4 / 8 | **16** | 8 |
| `__mpq_struct` / `mpq_t[1]` | `__mpz_struct _mp_num; __mpz_struct _mp_den;` | 0 / 16 | **32** | 8 |
| `__mpfr_struct` / `mpfr_t[1]` | `mpfr_prec_t _mpfr_prec(8); mpfr_sign_t _mpfr_sign(4); mpfr_exp_t _mpfr_exp(8); mp_limb_t *_mpfr_d(8);` | 0 / 8 / **16（含 4 B padding）** / 24 | **32** | 8 |
| `__mpc_struct` / `mpc_t[1]` | `mpfr_t re; mpfr_t im;` | 0 / 32 | **64** | 8 |
| `__gmp_randstate_struct` | `mpz_t _mp_seed(16); gmp_randalg_t _mp_alg(4); pad(4); union _mp_algdata(8)` | 0 / 16 / 24 | **32** | 8 |
| `mp_limb_t` | `unsigned long` | — | **8** | 8 |
| `GMP_LIMB_BITS` / `GMP_NAIL_BITS` | 64 / 0 | — | — | — |

证据：`gmp.h:151-159`（mpz）、`:180-184`（mpq）、`mpfr.h:232-237`（mpfr）、`mpc.h:112-116`（mpc）、
`gmp.h:44-47`（limb/nail）、`gmp.h:213-220`（randstate）。
**注意 `_mpfr_struct` 的 4 B padding**：`_mpfr_sign` 是 `int`（4 B），后接 8 B 对齐的 `_mpfr_exp`，
所以 32 B 的结构里有 4 B 是纯填充；这解释了 `MPFR_Object` 的 64 B（而不是 60 B）。

### 2.2 五个 Python 对象（本库真正定义的类型）

```
MPZ_Object (40 B, align 8)                      src/gmpy2.h:122-126
 off  0        8        16       20       24       32       40
     +--------+--------+--------+--------+--------+--------+
     |refcnt 8|ob_type8|alloc  4|size   4| _mp_d 8|hash   8|
     +--------+--------+--------+--------+--------+--------+
     |------- PyObject_HEAD --------|------- mpz_t z -------|hash_cache

     _mp_d ──► [ limb0 | limb1 | ... | limb(n-1) ]  n = |_mp_size| 个 8 B limb，LSB 在前
               ^ 第二块独立堆内存（GMP malloc），符号在 _mp_size 里（sign-magnitude）

XMPZ_Object (32 B, align 8)                     src/gmpy2.h:128-131
 off  0        8        16       20       24       32
     +--------+--------+--------+--------+--------+
     |refcnt 8|ob_type8|alloc  4|size   4| _mp_d 8|
     +--------+--------+--------+--------+--------+
     （无 hash_cache：可变对象不能缓存哈希）

MPQ_Object (56 B, align 8)                      src/gmpy2.h:133-137
 off  0        8        16       20       24       32       40       48       56
     +--------+--------+--------+--------+--------+--------+--------+--------+
     |refcnt 8|ob_type8|n_alloc4|n_size 4|n_d    8|d_alloc4|d_size 4|d_d    8|hash 8|
     +--------+--------+--------+--------+--------+--------+--------+--------+
     |---- HEAD ----|-------- mpq_t q = {num, den} (32 B) -------|hash_cache

MPFR_Object (64 B, align 8)                     src/gmpy2.h:139-144
 off  0       8       16        24       28       32       40       48       56  60  64
     +-------+-------+---------+--------+--------+--------+--------+--------+---+---+
     |rcnt 8 |type 8 |prec   8 |sign  4|pad 4   |exp    8|_mpfr_d8|hash   8|rc4|pad|
     +-------+-------+---------+--------+--------+--------+--------+--------+---+---+
     |--HEAD--|---------------- mpfr_t f (32 B) --------|---hash---|-rc-|

MPC_Object (96 B, align 8)                      src/gmpy2.h:146-151
 off  0       8       16                               48                80      88  96
     +-------+-------+-------------------------------+-----------------+-------+---+
     |rcnt 8 |type 8 |      mpfr_t re (32 B)         |  mpfr_t im (32B)|hash 8 |rc4|pad
     +-------+-------+-------------------------------+-----------------+-------+---+
     |--HEAD--|-------------- mpc_t c (64 B) ------------------------|hash

RandomState_Object (48 B, align 8)   |refcnt|ob_type| gmp_randstate_t(32B) |   src/gmpy2.h:153-156
CTXT_Object  |refcnt|ob_type| gmpy_context(~72 B) | PyObject *token |        src/gmpy2.h:181-185
```

sizeof 复核（ctypes 按同 ABI 复算，`c_ssize_t/c_long/c_int/POINTER(c_ulong)`）：

| 结构 | 计算 | sizeof | align |
| --- | --- | --- | --- |
| `MPZ_Object` | 16+16+8 | **40** | 8 |
| `XMPZ_Object` | 16+16 | **32** | 8 |
| `MPQ_Object` | 16+32+8 | **56** | 8 |
| `MPFR_Object` | 16+32+8+4 → 圆整 | **64** | 8 |
| `MPC_Object` | 16+64+8+4 → 圆整 | **96** | 8 |
| `RandomState_Object` | 16+32 | **48** | 8 |

源码侧交叉验证：`__sizeof__` 直接返回 `sizeof(MPZ_Object) + _mp_alloc*sizeof(mp_limb_t)`
（`src/gmpy2_mpz_misc.c:2198-2202`）、`sizeof(XMPZ_Object)+...`（`src/gmpy2_xmpz_misc.c:535-539`）、
`sizeof(MPFR_Object)+ceil(prec/mp_bits_per_limb)*sizeof(mp_limb_t)`（`src/gmpy2_mpfr_misc.c:764-767`）、
mpc 两路相加（`src/gmpy2_mpc_misc.c:478-483`）。
注意 doc 明说"deleted mpz objects are reused and may or may not be resized"（`src/gmpy2_mpz_misc.c:2190-2193`）——
即 `__sizeof__` 报告的是**容量**而非当前值长度。

### 2.3 指针跳转次数与缓存行

一次 `mpz` 算术需要几次访存：

```
Python 变量 ──► MPZ_Object[0..39]
                  ├─ +0  refcnt/type（-1 次解引用，INCREF 时）
                  ├─ +16 _mp_alloc/_mp_size（与 _mp_d 同一 16 B 块）
                  └─ +24 _mp_d ──► limb 数组（第二次解引用）
```

- 对象头与 `mpz_t` 全部落在 `[0,32)` 的 32 B 内，一个 64 B 缓存行能覆盖除了 `hash_cache` 外的全部头部。
- 对象由 `PyObject_New` 分配（`src/gmpy2_cache.c:49`），走 CPython pymalloc：40 B 请求落到 48 B size class [推断：CPython obmalloc 的 16 B 对齐 size class]。
  48 B 步长相对 64 B 缓存行的相位每 4 个对象循环一次（0,48,32,16），其中 2/4 个对象会跨行
  → 4 个连续 mpz 对象约需 6 条缓存行而非 4 条，**1.5× 行流量** [估算]。
- limb 数组与对象头分离，意味着一次二元运算至少触碰 3 个不同地址区（result 头、x 头+x.limbs、y 头+y.limbs），
  无法在 L1 里做顺序预取；这正是 Zym 想用扁平 arena 消除的模式（`docs/design.md:18-21`）。

## 3. 生命周期、不可变性与并发

### 3.1 类型槽位

| 类型 | tp_name | tp_basicsize | tp_dealloc | tp_flags | tp_new | 证据 |
| --- | --- | --- | --- | --- | --- | --- |
| mpz | `gmpy2.mpz` | `sizeof(MPZ_Object)`=40 | `GMPy_MPZ_Dealloc` | `Py_TPFLAGS_DEFAULT` | `GMPy_MPZ_NewInit` | `src/gmpy2_mpz.c:121-137` |
| xmpz | `gmpy2.xmpz` | 32 | `GMPy_XMPZ_Dealloc` | `Py_TPFLAGS_DEFAULT` | `GMPy_XMPZ_NewInit` | `src/gmpy2_xmpz.c:123-135` |
| mpq | `gmpy2.mpq` | 56 | `GMPy_MPQ_Dealloc` | `Py_TPFLAGS_DEFAULT` | `GMPy_MPQ_NewInit` | `src/gmpy2_mpq.c:98-110` |
| mpfr | `gmpy2.mpfr` | 64 | `GMPy_MPFR_Dealloc` | `Py_TPFLAGS_DEFAULT` | `GMPy_MPFR_NewInit` | `src/gmpy2_mpfr.c:179-191` |
| mpc | `gmpy2.mpc` | 96 | `GMPy_MPC_Dealloc` | `Py_TPFLAGS_DEFAULT` | `GMPy_MPC_NewInit` | `src/gmpy2_mpc.c:214-226` |

`Py_TPFLAGS_DEFAULT == 0` 的后果（关键）：
- **没有 `Py_TPFLAGS_HAVE_GC`** → 对象不被 GC 跟踪，也不参与循环检测；`tp_traverse/tp_clear` 全为空。
- **没有 `Py_TPFLAGS_BASETYPE`** → 不能子类化，`tp_basicsize` 不会被增大。
- **没有 weakref/dict 偏移** → 对象尾部无附加槽，40 B 就是全部。
- 对象里没有任何 `PyObject*` 字段，因此不存在"持有 Python 引用"的问题，`tp_dealloc` 不需要处理环。

由于 `PyObject_New` 直接使用 `PyObject_Malloc`，**不经过 `tp_alloc`**，
free 也必须用 `PyObject_Free`（`src/gmpy2_cache.c:188, 323, 454, 616, 897`），不能走 `tp_free`。

### 3.2 对象池（freelist）

```
gmpy_global  (thread-local)                          src/gmpy2.c:111-140
 +--------------------------------------------------------------+
 |  gmpympzcache [101 × 8 B]   in_gmpympzcache (int)             |
 |  gmpyxmpzcache[101 × 8 B]   in_gmpyxmpzcache (int)            |
 |  gmpympqcache [101 × 8 B]   in_gmpympqcache  (int)            |
 |  gmpympfrcache[101 × 8 B]   in_gmpympfrcache (int)            |
 |  gmpympccache [101 × 8 B]   in_gmpympccache  (int)            |
 +--------------------------------------------------------------+
   每线程 5 × 101 × 8 + 5 × 4 = 4040 + 20 → 4064 B（含 padding）[计算]
 sizeof(gmpy_global) ≈ 4 KiB，正好一个页的一半
```

- 数组长度是 `CACHE_SIZE + 1`（`src/gmpy2.c:112`），但入栈判据是 `< CACHE_SIZE`
  （`src/gmpy2_cache.c:182`），所以实际可用槽位 100，多出的 1 槽从未使用（无害的冗余）。
- 结构是**纯 LIFO 栈**，没有链表、没有 next 指针：空槽/占用完全由 `in_*cache` 计数器隐式表达。
  因此每缓存一个对象**零额外元数据**，代价是必须在数组里保存指针（8 B/槽）。

```
                      GMPy_MPZ_New()                     GMPy_MPZ_Dealloc()
                      src/gmpy2_cache.c:38-57            src/gmpy2_cache.c:179-190
   hit  ┌──────────────────────────────────────┐  ┌───────────────────────────────────┐
        │ if in_cache:                          │  │ if in_cache < 100 &&              │
        │   z = cache[--in_cache]               │  │    z->_mp_alloc <= 64:            │
        │   Py_INCREF(z)        # 0 ──► 1       │  │     cache[in_cache++] = self      │
        │   mpz_set_ui(z, 0)    # 保留 limb 容量│  │     (不 mpz_clear, 不 PyObject_Free)│
        └──────────────────────────────────────┘  └───────────────────────────────────┘
   miss │ else:                                 │      else:
        │   z = PyObject_New(MPZ_Object)  # 1次│        mpz_clear(self->z)   # 释放 limbs
        │   mpz_init(z)                   # 0次│        PyObject_Free(self)  # 释放 40 B
        └──────────────────────────────────────┘
  两个分支共同收尾： result->hash_cache = -1;   （:55）
```

关键语义（这四点决定了池的正确性与性能）：

1. **dealloc 时对象引用计数已经是 0**。代码不 INCREF 也不 DECREF，直接把 `self` 存进数组；
   取用时 `Py_INCREF` 复活。这是 CPython 允许的"tp_dealloc 中把内存挂到自有 freelist"的标准模式，
   前提是对象**未被 GC 跟踪、无 weakref、无 `__dict__`**（3.1 已证实）。
2. **入池后 limb 内存不归还 GMP**。判据直接读 `z->_mp_alloc`（`src/gmpy2_cache.c:183`），
   说明容量跨对象生命周期保留；命中时只 `mpz_set_ui(z,0)`（`:46`），把 `_mp_size` 置 0 而不收缩 `_mp_alloc`。
   下一个嵌在同数量级的 mpz 复用该对象时**完全不再分配**。
3. **mpq 是双判据**：`mpq_numref->_mp_alloc <= 64 && mpq_denref->_mp_alloc <= 64`（`:447-448`），
   mpq 单个对象最多驻留 1 KiB limb。
4. **mpfr 的复用可能重新分配**：命中路径调用 `mpfr_set_prec(result->f, bits)`（`src/gmpy2_cache.c:478`），
   精度不同时 MPFR 会 realloc 尾数区 [外部：MPFR 的 `mpfr_set_prec` 语义]。所以 mpfr 池只省对象头，
   不保证省尾数分配。mpc 更狠：精度不等时 `mpc_clear` + `mpc_init3`（`:646-648`），等于放弃复用缓冲。

常量对照（权威值在 `.c`，`.h` 里的是死代码）：

| 常量 | 值 | 定义处 | 使用处 | 状态 |
| --- | --- | --- | --- | --- |
| `CACHE_SIZE` | **100**（PyPy 0） | `src/gmpy2.c:103-107` | `src/gmpy2_cache.c:182, 317, 446, 609, 889` | 生效 |
| `MAX_CACHE_MPZ_LIMBS` | **64** limbs = 512 B | `src/gmpy2.c:108` | `src/gmpy2_cache.c:183, 318, 447-448` | 生效 |
| `MAX_CACHE_MPFR_BITS` | **1024** bit = 128 B 尾数 | `src/gmpy2.c:109` | `src/gmpy2_cache.c:610, 890-891` | 生效 |
| `MAX_CACHE_LIMBS` | 16384 | `src/gmpy2.h:357` | 无 | **未使用** |
| `MAX_CACHE` | 1000 | `src/gmpy2.h:361` | 无 | **未使用** |
| `ALLOC_THRESHOLD` | 8192 B | `src/gmpy2.h:340` | `src/gmpy2.h:365, 373`（经 TEMP_ALLOC） | 生效 |

`src/gmpy2.h:352-356` 的注释说"默认 128 words"，与生效值 64 limbs 不一致，是从旧版 options 结构遗留下来的陈旧注释。

**每线程池的驻留上界**（全部填满时）：

| 类型 | 对象字节 | limb/尾数字节 | 小计 |
| --- | --- | --- | --- |
| mpz | 100 × 40 = 4,000 | 100 × 512 = 51,200 | 55,200 |
| xmpz | 100 × 32 = 3,200 | 51,200 | 54,400 |
| mpq | 100 × 56 = 5,600 | 100 × 1024 = 102,400 | 108,000 |
| mpfr | 100 × 64 = 6,400 | 100 × 128 = 12,800 | 19,200 |
| mpc | 100 × 96 = 9,600 | 100 × 256 = 25,600 | 35,200 |
| **合计** | 28,800 | 243,200 | **≈ 272,000 B/线程** |

即：一个空闲线程的 gmpy2 池最多吃 ~266 KiB。相对地，缓存命中节省的是**约 80 B/小对象 × 2 次 malloc** [估算]，
在百万次 `a+b` 的循环里这是把 malloc/free 完全移出热路径。

### 3.3 初始化与回收路径

- **初始化**：没有池初始化代码。`global` 是 `_Py_thread_local` 的静态零初始化对象（`src/gmpy2.c:134-140`），
  首次进入模块即有效；`in_*cache` 显式初始化为 0。锁/原子：**完全没有**。
- **回收**：**没有**。`PyModuleDef` 没有 `m_free`（`src/gmpy2.c:946-952`，只有 `m_name/m_doc/m_size/m_methods/m_slots`）。
  因此线程退出或解释器退出时，池中对象的 `mpz_clear`/`PyObject_Free` 都不会被调用 → 有界泄漏。
  设计上的取舍很明显：这些是"每个线程最多 100 个"的固定量，换取退出路径零工作。
- **多解释器**：`Py_mod_multiple_interpreters = Py_MOD_MULTIPLE_INTERPRETERS_NOT_SUPPORTED`（`src/gmpy2.c:931-934`），
  因为 `MPZ_Type` 等是编译期静态全局（`src/gmpy2_mpz.c:121`），无法 per-interpreter 复制。
- **free-threading**：默认 `Py_MOD_GIL_USED`（`src/gmpy2.c:935-937`）；仅当 `mpfr_buildopt_tls_p()` 为真时
  在 `PyInit_gmpy2` 里把 slot 改成 `Py_MOD_GIL_NOT_USED`（`src/gmpy2.c:950-962`）。即 3.13t 下能否无 GIL
  取决于链接的 MPFR 是否线程本地化。

### 3.4 并发：谁有原子开销、谁可无锁读

| 操作 | 原子/锁开销 | 依据 |
| --- | --- | --- |
| 池取/还（mpz/xmpz/mpq/mpfr/mpc） | **0**（线程本地数组，纯 load/store） | `src/gmpy2.c:134` 的 `_Thread_local` |
| 对象冷藏（refcnt 0→1） | 非原子 INCREF，需 GIL 或 3.13t 的 biased refcount | `src/gmpy2_cache.c:45` |
| 大数运算 | 可选释放 GIL（默认关） | `src/gmpy2_context.c:82`, `src/gmpy2_context.h:65-70` |
| 哈希缓存写入 | `self->hash_cache = hash` 无同步 | `src/gmpy2_hash.c:46` |
| xmpz 原地写 | 无同步，可变对象 | `src/gmpy2_xmpz_inplace.c:38-76` |
| MPFR/MPC 内部缓存（常量池） | MPFR 自己的全局锁；`mpfr_free_cache()` 全局清 | `src/gmpy2_mpfr_misc.c:107-110` |

GIL 释放是**上下文开关**而不是自动阈值：

```c
/* src/gmpy2_context.h:65-70 */
#define GMPY_MAYBE_BEGIN_ALLOW_THREADS(context) { \
        PyThreadState *_save; \
        _save = GET_THREAD_MODE(context) ? PyEval_SaveThread() : NULL;
#define GMPY_MAYBE_END_ALLOW_THREADS(context) \
        if (_save) PyEval_RestoreThread(_save); }
```

`allow_release_gil` 默认 0（`src/gmpy2_context.c:82`），必须显式 `gmpy2.get_context().allow_release_gil = True`。
**没有任何基于操作数大小的自动阈值**——这意味着默认配置下多线程无法并行跑大数乘法，对 Zym 的多线程设计是反面教材。

### 3.5 引用计数与异常安全审计

**正确的地方：**

- 转换函数统一的 `New`→失败→`Py_DECREF(result)`→`return NULL` 模式（例：`src/gmpy2_convert_gmp.c:129-140, 150-159`）。
- 借用 vs 新引用区分清楚：`GMPy_MPZ_From_Integer` 对已是 mpz 的输入 `Py_INCREF` 后返回（`:315-317`）。
- 写时复制（copy-on-write）借用：`GMPy_MPZ_From_IntegerWithTypeAndCopy` 在 `Py_REFCNT(result)==1` 时
  直接把对象当"独占"返回，否则 `mpz_set` 复制（`:414-436`）；mpq/mpfr/mpc 同构（`:1110-1132`, `:1185-1207`,
  `src/gmpy2_convert_mpc.c:486`, `src/gmpy2_convert_mpfr.c:457`）。这是"引用计数==1 即独占"的经典技巧。
- 错误路径上 `Py_XDECREF` 成对出现（`:420-423` 等）。

**确定存在的泄漏/崩溃点（HEAD 实际代码）：**

1. `src/gmpy2_mpz_pack.c:79-82`
   ```c
   if ((total_bits / lst_count) != nbits) {
       VALUE_ERROR("result too large to store in an 'mpz'");
       return NULL;              /* result 已在 :72 创建，未 DECREF → 泄漏 40 B + limb */
   }
   ```
   并且 `lst_count` 来自 `PyList_GET_SIZE`（`:76`），**空列表时 `0/0` 是整数除零**，
   在 C 里触发 SIGFPE，被 `gmp_abort_handler` 接住后 `abort()`（`src/gmpy2.c:528-543, 922`）。
   测试没有覆盖空列表（`test/test_mpz.py:221` 只测了负元素），这是静态阅读得出的潜在崩溃。
2. `src/gmpy2_mpz_misc.c:2159-2166`（`from_bytes`）
   ```c
   result = GMPy_MPZ_New(NULL);              /* :2155 */
   bytes = PyObject_Bytes(...);
   if (bytes == NULL) return NULL;           /* 泄漏 result */
   if (PyBytes_AsStringAndSize(...) == -1) return NULL;  /* 泄漏 result + bytes */
   ```
   对比 `mpz()` 构造路径的严谨写法（`src/gmpy2_cache.c:88-155` 每步都有 DECREF），
   说明"池化对象让泄漏在测试里不可见"——泄漏的 40 B 对象会被后续 `PyObject_New` 掩盖，
   只有在 `sys.getallocatedblocks()` 或 tracemalloc 下才暴露。

**失败模式：GMP 不会抛 Python 异常。** `mp_set_memory_functions` 从未被调用（全仓库 0 命中），
GMP 用默认 malloc；分配失败时 GMP 打印并 `abort()` [外部：GMP 的默认行为]。
`gmp_abort_handler` 只识别 `gmp_errno` 的除零/负数开方/溢出（`src/gmpy2.c:528-543`），
且用 `printf` 而不是 Python 的 stderr 抽象。

## 4. 规范化与核心算法

gmpy2 本身不做数学规范化（那是 GMP/MPFR 的职责），它做的是**类型规范化与表示转换**。
本节只抽对 Zym 有用的三条流水线。

### 4.1 类型分派（决策树，O(1) 但有常数）

```
GMPy_ObjectType(obj)                              src/gmpy2_convert.c:79-117
 1 MPZ_Check       (Py_TYPE == MPZ_Type)          ← 指针比较
 2 MPFR_Check
 3 MPC_Check
 4 MPQ_Check
 5 XMPZ_Check
 6 PyLong_Check
 7 PyFloat_Check
 8 PyComplex_Check
 9 IS_FRACTION(obj)  ← 比较 tp_name 字符串 "Fraction"（!）
10 HAS_MPC_CONVERSION  ← PyObject_HasAttr 类查找
11 HAS_MPFR_CONVERSION
12 HAS_MPQ_CONVERSION
13 HAS_MPZ_CONVERSION
14 UNKNOWN
```

复杂度：前 6 项是指针比较（每个 ~1-2 cycle），第 9 项开始有字符串/属性查找。
注释明确说"按最常见参数类型排序"（`:81-83`）。代价：一次二元运算至少 2 次分派（x、y 各一次），
比整数 tag 判断（1 次 load+cmp）贵一个数量级 [推断]。

### 4.2 Python int → mpz（输入方向：必然拷贝）

```
mpz_set_PyLong(z, obj)                            src/gmpy2_convert_gmp.c:44-122
  layout = PyLong_GetNativeLayout()               :48   {bits_per_digit=30, digit_size=4,
                                                          order=-1, endianness=-1}
  PyLong_Export(obj, &e)                          :51
     ├─ e.digits == NULL  →  |value| < 2^63（i64 快路径）
     │     mpz_set_si(z, e.value)                 :69-70      1 次 limb 写，无重打包
     └─ e.digits != NULL  →  大整数
           mpz_import(z, e.ndigits, -1, 4, -1, 2, e.digits)   :57-60
           if e.negative: mpz_neg(z, z)                        :61-63  ← 第二趟 O(n)
           PyLong_FreeExport(&e)                               :64
```

- `PyLong_Export` 在 3.14+ 是官方 API（PEP 757），在 3.11–3.13 由 `pythoncapi_compat.h` 提供
  （门控：`#if PY_VERSION_HEX < 0x030E00A2 && !defined(PYPY_VERSION)`，`src/pythoncapi_compat.h:1664-1665`）。
  兼容实现**直接借出 `PyLongObject` 内部 digit 指针**并 `Py_NewRef` 保活（`:1766-1767`），
  所以连 3.11 上也没有中间缓冲——但这依赖 CPython 私有布局（`long_value.ob_digit`，`:1690-1696`）。
- `PyLong_GetNativeLayout()` 的兼容版写死 `PyLong_SHIFT`/`sizeof(digit)`（`:1719-1727`），
  64-bit CPython 上就是 **30 bit / 4 B / 小端 digit 序**。
- `mpz_import(..., 4, -1, 2, ...)` 的第 7 个参数 `nails = 32-30 = 2`：GMP 逐 32-bit 字清零高 2 位再拼接，
  即 **bit-shift 重打包**。复杂度 O(n) 次 32→64 位移位拼接；对 k bit 的数，GMP 侧需要 ceil(k/64) 个 limb，
  CPython 侧是 ceil(k/30) 个 digit，**digit 数比 limb 数多 2.13×**。
- PyPy 路径退化为十六进制字符串（`:84-121`），因为拿不到 digit 布局——这印证了"没有稳定 ABI 就只能走文本"。

**结论**：输入方向**不存在零拷贝**。能省的只是中间 buffer（直接读 CPython digit 数组）和小整数时的 1 次 limb 写。

### 4.3 mpz → Python int（输出方向：省中间 buffer，不省拷贝）

```
GMPy_PyLong_From_MPZ(obj)                        src/gmpy2_convert_gmp.c:186-224
  if mpz_fits_slong_p(z):                        :189
        return PyLong_FromLong(mpz_get_si(z))    :190      ← 小整数快路径：1 次 limb 读
  size = ceil(mpz_sizeinbase(z,2) / 30)          :195-196
  writer = PyLongWriter_Create(sign, size, &digits)   :198-199
        └─ 3.14+: 分配 PyLongObject 并返回其 digit 数组首地址
           兼容版: _PyLong_New(size) + 设置 lv_tag（pythoncapi_compat.h:1783-1800）
  mpz_export(digits, NULL, -1, 4, -1, 2, z)      :206-208   ← 写进 Python 对象内部
  return PyLongWriter_Finish(writer)             :209
```

- **一次拷贝，但目标就是最终对象的内存**，没有"临时 buffer → memcpy 进 PyLong"的第二步。
- 若值在 `[LONG_MIN, LONG_MAX]`，**完全不碰 limb 数组**，直接 `mpz_get_si`（读 `_mp_d[0]` + 符号）。
- 兼容版 `PyLongWriter_Finish` 还会做前导零归一化并返回 `0/1/-1` 单例（`pythoncapi_compat.h:1811-1830`），
  即小结果可能**连 PyLong 分配都省掉**。

### 4.4 mpz ↔ mpz / mpq / mpfr 的拷贝判定表

| 转换 | 是否拷贝 | 证据 |
| --- | --- | --- |
| `mpz` → `mpz` | 否，`Py_INCREF` 返回自身 | `src/gmpy2_convert_gmp.c:315-317` |
| `xmpz` → `mpz` | 是，`mpz_set` | `:563-572` |
| `mpz` → `xmpz` | 是，`mpz_set` | `:535-544` |
| `mpz` → `mpq` | 是，`mpq_set_z`（分母置 1，仍分配 den） | `:790-799` |
| `mpq` → `mpq` | 否（`From_Rational` 走 INCREF） | `src/gmpy2_convert_gmp.c:1137-1140` |
| `mpfr` → `mpfr`（精度匹配、无 subnormalize、指数安全） | **否**，INCREF 返回自身 | `src/gmpy2_convert_mpfr.c:101-109` |
| `mpz` → `mpfr` | 是，`mpfr_set_z`（拷贝+舍入） | `src/gmpy2_convert_mpfr.c:230-232` |
| `PyLong` → `mpfr`（可装入 long） | 否（不经 mpz），`mpfr_set_si` | `src/gmpy2_convert_mpfr.c:139-156` |
| `PyLong` → `mpq` | **两次分配**：先造临时 mpz，再 `mpq_set_z` | `src/gmpy2_convert_gmp.c:593-609` |

最后一行是值得 Zym 避开的形状：`mpq` 从 Python int 构造要 40 B(mpz) + 56 B(mpq) + 至少 3 个 limb（num/den）。

### 4.5 xmpz 的裸 limb 协议（唯一可外部读写的窗口）

```
limbs_read()   → mpz_limbs_read(z)   → const mp_limb_t*      src/gmpy2_xmpz_limbs.c:33-41
limbs_write(n) → mpz_limbs_write(z,n)→ mp_limb_t*（可 realloc） :43-64
limbs_modify(n)→ 同上，且保证前 n limb 内容保留                :66-85
limbs_finish(n)→ mpz_limbs_finish(z,n) 规范化 _mp_size         :87-99
num_limbs()    → mpz_size(z)                                  :27-33
```

把指针当 `PyLong` 返回给 Python（`PyLong_FromVoidPtr`）——这是"零拷贝口子"，但文档字符串自己写明
`limbs_write` **"destructive, may destroy the old value"**（`:43-53`）。GMP 允许 realloc，
所以指针**不能跨任何 GMP 调用持久化**。这对 Zym 是硬约束：**GMP 没有"外部 limb 缓冲"概念**，
`mpz_t` 的 `_mp_d` 只能指向 GMP 自己分配的内存。

### 4.6 哈希（规范化的一部分）

`GMPy_MPZ_Hash_Slot`（`src/gmpy2_hash.c:31-47`）：首次调用用
`mpn_mod_1(_mp_d, mpz_size(z), PyHASH_MODULUS)` 做 O(limbs) 取模（`:39`），负数取反（`:40-42`），
`-1` 重映射为 `-2`（`:43-45`），结果写入 `hash_cache`（`:46`），之后 O(1)。

- 哨兵是 **-1**（`src/gmpy2_cache.c:55`，`src/gmpy2_hash.c:35`），与 CPython `Py_hash_t` 的 -1 错误哨兵呼应。
- **哈希缓存只对不可变对象存在**：`XMPZ_Object` 没有 `hash_cache` 字段（`src/gmpy2.h:128-131`），
  xmpz 也没有 `tp_hash`（`src/gmpy2_xmpz.c:123-135`）→ 不可哈希。这是"可变性 → 不可哈希"的教科书处理。

### 4.7 算术快路径（决定分配次数）

```
GMPy_Integer_AddWithType                       src/gmpy2_add.c:41-135
  result = GMPy_MPZ_New(context)               :45          ← 池命中 = 0 分配
  if mpz + mpz:  mpz_add(result->z, x->z, y->z)             :82-86  纯 limb 循环
  if mpz + PyLong:
      long t = PyLong_AsLongAndOverflow(y,&err)             :104
      if !err: mpz_add_ui / mpz_sub_ui (无临时对象)          :107-112
      else:    mpz_set_PyLong(result->z,y); mpz_add(...)    :115-120
```

- 小整数加法的分配次数：**1 次**（结果对象，池命中则 0 次），`mpz_add_ui` 直接在 result 的 limb 上做进位。
- 通用路径 `mpz_add` 分配次数：结果对象 1 次 + 结果 limb（若容量不足）。
- 输入若是 Python int 且超出 long：多一次 `mpz_import` 重打包。

### 4.8 `pack/unpack`：手工容量预留 + 直接写 `_mp_d`

这是全库最接近 Zym"系数缓冲区"需求的代码：

```
GMPy_MPZ_pack                                    src/gmpy2_mpz_pack.c:46-130
  result = GMPy_MPZ_New()                        :72
  mpz_set_ui(result->z, 0)                       :84
  mpz_setbit(result->z, total_bits + 2*64)       :85    ← 借 setbit 强制扩容到足够 limb
  for each item:
      tempx = GMPy_MPZ_From_Integer(...)         :94    ← 每个元素一次转换（池化）
      mpz_mul_2exp / mpz_add 累加到 temp          :103-104
      while tempx_bits >= 64:
          result->z->_mp_d[limb_count] = mpz_getlimbn(temp, i)   :110  ← 直写 GMP 内部数组
  result->z->_mp_d[limb_count] = mpz_getlimbn(temp, 0)          :125
  mpz_clrbit(result->z, total_bits + 128)        :126   ← 清哨兵位并触发规范化
```

注释直接称之为 "a devious trick"（`:31-36`）。
**对 Zym 的启示**：即使在 GMP 之上，只要你能确定容量，就可以绕过 API 直接写 limb 数组；
但代价是你必须自己维护 `_mp_size` 的一致性（这里借 `mpz_clrbit` 的副作用让 GMP 重新规范化）。

## 5. 无状态数据流图与 CPU/GPU 切分

### 5.1 单次 `a + b`（现状：全程 CPU）

```
 Python 层   a + b
    │
    ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ [CPU-控制] ① 类型分派  GMPy_ObjectType(a), GMPy_ObjectType(b)                │
│            ≤12 次指针比较/属性查找；无分配        convert.c:79-117           │
└──────────────────────────────────────────────────────────────────────────────┘
    │
    ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ [CPU-控制] ② 结果对象获取  GMPy_MPZ_New()                                     │
│            hit : cache[--n] → INCREF → mpz_set_ui(0)      0 次 malloc        │
│            miss: PyObject_New(40 B) + mpz_init            1 次 malloc(pymalloc)│
│                                                  cache.c:38-57               │
│ [CPU-控制] ②' 输入是 PyLong 时：PyLong_Export + mpz_import                   │
│            bit-shift 重打包 30→64 bit，O(n)                convert_gmp.c:57-60│
└──────────────────────────────────────────────────────────────────────────────┘
    │
    ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ [CPU-SIMD] ③ limb 级加法  mpz_add / mpz_add_ui                                │
│            GMP 内部：mpn_add_n 循环，逐 limb 进位；可用 AVX2/NEON            │
│            GIL 默认不释放（allow_release_gil=0）          add.c:82-86, 107-112│
└──────────────────────────────────────────────────────────────────────────────┘
    │
    ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ [CPU-控制] ④ Py_DECREF(临时输入) → 可能进池（0 次 free）   cache.c:179-190    │
│ [CPU-SIMD] ⑤ 结果 → Python int：fits_slong ? PyLong_FromLong（读 1 limb）     │
│            否则 PyLongWriter + mpz_export（30-bit 重打包） convert_gmp.c:189-209│
│ [CPU-控制] ⑥ 可选哈希缓存  mpn_mod_1，O(limbs)            hash.c:39            │
└──────────────────────────────────────────────────────────────────────────────┘
```

**可以整段搬到 shader 的**：只有 ③ 和 ⑤ 的数值部分（规则、无分支、按位置访存）。
**必须留在 CPU 的**：①②④⑥（指针追逐、refcount、malloc、类型判断）。
②′ 的 30→64 重打包是规则位运算，也可以放 GPU，但只在批量转换时有意义。

### 5.2 批量场景（Zym 目标形态：N 个同构 mpz 一起做模运算）

```
 host 侧系数表（SoA）                                    ═══ 传输边界 ═══
┌──────────────────────────────┐                 ┌───────────────────────────────┐
│ offsets: u32[N+1]            │                 │  wgpu::Buffer (storage,       │
│ lens:    u32[N]              │  [传输] ──────► │   read-only) 同一块内存或      │
│ signs:   i8[N]               │  create_buffer  │  copy_buffer_to_buffer        │
│ limbs:   u64[Σlen] (LSB 先)  │  _init / mmap   │                               │
└──────────────────────────────┘                 └───────────────────────────────┘
                                                              │
                                                              ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ [GPU-数据并行] 逐线程：lane = tid                                             │
│   for i in 0..k: t = a[lane][i] + b[lane][i] + carry                         │
│   carry 用 warp 内 prefix/sequential 处理；k 固定则完全无分支                  │
│   模乘：Montgomery（CIOS）或 Barrett，常数在 uniform 里                        │
└──────────────────────────────────────────────────────────────────────────────┘
                                                              │
                                                              ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ [传输] 结果 buffer → host（映射读或 copy）                                    │
│ [CPU-控制] 写回 offsets/lens/signs；只对**逃逸到 Python/需要打印**的对象     │
│            才做一次 PyLong 构造（convert_gmp.c:198）                          │
└──────────────────────────────────────────────────────────────────────────────┘
```

**判断规则（从 gmpy2 的代码反推）：**

| 阶段 | 归属 | 原因（源码证据） |
| --- | --- | --- |
| 类型分派、refcount、对象池 | CPU-控制 | `convert.c:79-117`, `cache.c:38-190` |
| 单个数的小规模加减 | CPU-SIMD | GMP 的 `mpn_add_n` 已是 SIMD 化（`add.c:82-86`） |
| N 个数的同构模运算 | GPU-数据并行 | 无分支、定长 stride、SoA 访存 |
| 30↔64 bit 重打包（批量） | GPU-数据并行 | `convert_gmp.c:57-60, 206-208` 是纯位运算 |
| 分配新 limb 缓冲 | CPU-控制（**必须**） | GMP 的 `_mp_d` 归 GMP 所有（`xmpz_limbs.c:44-63`） |
| 进位链跨 64-bit limb | GPU-数据并行但需小心 | 每个 lane 内串行，lane 间并行；k 越小越好 |

参考 gmpy2 自己的传输格式（可直接借用做 Host↔Device 序列化）：
`mpz` 二进制 = `[type=0x01][sign: 0/1/2][大端 magnitude bytes]`（`src/gmpy2_binary.c:233-243`），
零值只有 2 字节（`:255-262`）；`mpq` 在头部多 1 字节长度宽度标志（`:313-330`）。

## 6. 可复用常数、素数表与魔数

| 用途 | 值 | 位宽/单位 | 来源 | 备注 |
| --- | --- | --- | --- | --- |
| 每类型池容量 | 100 | 对象数 | `src/gmpy2.c:104` | PyPy 下为 0（`:105-106`） |
| 池数组长度 | `CACHE_SIZE+1` = 101 | 槽 | `src/gmpy2.c:112` | 实际只用 100（判据 `< CACHE_SIZE`） |
| mpz/xmpz 可缓存上限 | 64 | limbs (512 B) | `src/gmpy2.c:108` | 入池判据 `_mp_alloc <= 64` |
| mpq 可缓存上限 | 64 + 64 | limbs (1 KiB) | `src/gmpy2_cache.c:447-448` | 分子、分母分别判定 |
| mpfr 可缓存上限 | 1024 | bit (128 B 尾数) | `src/gmpy2.c:109` | `_mpfr_prec <= 1024` |
| mpc 可缓存上限 | 1024 + 1024 | bit | `src/gmpy2_cache.c:890-891` | 实部、虚部分别判定 |
| 死常量 | 16384 limbs / 1000 对象 | — | `src/gmpy2.h:357, 361` | 均无引用 |
| 栈分配阈值 | 8192 | B | `src/gmpy2.h:340` | `<` 用 alloca，`>=` 用 malloc（`:365-373`） |
| 上下文"未设置"哨兵 | -1 | int | `src/gmpy2.h:350` | `GMPY_DEFAULT`，用于 prec/round |
| 哈希哨兵 | -1 → 重映射 -2 | Py_hash_t | `src/gmpy2_hash.c:43-45` | 与 CPython 的 -1 错误哨兵对齐 |
| GMP limb 位宽 | 64 | bit | `gmp.h:44-45` [外部] | `GMP_NAIL_BITS=0` |
| CPython digit 位宽 | 30 | bit | `pythoncapi_compat.h:1719-1727` [外部] | `digit_size=4`，LSB 在前 |
| PyLong 导出大数阈值 | 2^63 | — | `pythoncapi_compat.h:1742-1758` [外部] | 超过则借出 digit 指针 |
| 默认 MPFR 精度 | `DBL_MANT_DIG` = 53 | bit | `src/gmpy2_context.c:64` | 可用 `gmpy2.get_context().precision` 改 |
| 16-bit IEEE 上下文 | prec 11, emax 16 | bit | `src/gmpy2_convert_gmp.c:242-245` | `_get_ieee_context` |
| 32-bit IEEE 上下文 | prec 24, emax 128 | bit | `:246-249` | 同上 |
| 64-bit IEEE 上下文 | prec 53, emax 1024 | bit | `:250-253` | 同上 |
| 128-bit IEEE 上下文 | prec 113, emax 16384 | bit | `:254-257` | 同上 |
| mpfr 最小精度 | `MPFR_PREC_MIN` = 2 | bit | `src/gmpy2_cache.c:470` [外部] | 构造时校验 |
| 数字串基数范围 | 2..62 | — | `src/gmpy2_cache.c:161` | base=0 时自动识别前缀 |
| mpc 字符串基数 | 2..36 | — | `src/gmpy2_cache.c:750` | 比 mpz/mpq/mpfr 更窄 |
| 二进制格式 tag | 1=mpz, 2=xmpz, 3=mpq, 4=mpfr, 5=mpc | u8 | `src/gmpy2_binary.c:233-241` | 第 2 字节是符号/类别 |
| 二进制符号编码 | 0=零,1=正,2=负 | u8 | `src/gmpy2_binary.c:241-243` | mpq/mpfr/mpc 复用 |
| 格式化额外空间 | `mpz_sizeinbase + 11` | B | `src/gmpy2_convert.c:286` | 10 B 固定开销 + 1 冗余 |
| 序列化 allow_release_gil 默认 | 0 | bool | `src/gmpy2_context.c:82` | 必须显式开启 |

本库未使用：素数表、Montgomery 常数、NTT/Fourier 素数、随机哈希种子。
`gmpy2_random.c` 用 GMP 的 `gmp_randstate_t`（Mersenne Twister 等由 GMP 提供），没有自定义魔数。
`gmpy2_mpz_prp.c` 的 Miller-Rabin 基组来自 GMP/固定集合，未在本报告展开。

## 7. 对 Zym 的可操作建议

### 7.1 可直接照搬的设计

**(a) 线程本地 LIFO 对象池，容量 100，按容量上限筛选。**

gmpy2 的三个决策都值得抄：LIFO（最热的对象最后放、最先取，缓存局部性最好）；
入池判据用**容量而非当前长度**（避免大缓冲长期驻留）；池满即 free（不做 LRU）。

```rust
// Zym: 线程本地的 limb 缓冲池，按 2 的幂分档，避免 mpz 的"一个尺寸通吃"
const BUCKETS: usize = 8;                  // 1, 2, 4, ..., 128 limbs
struct LimbPool {
    free: [Vec<Box<[u64]>>; BUCKETS],       // 每档容量上限 8 个（可调）
}
thread_local! { static POOL: RefCell<LimbPool> = ... }

#[inline]
fn take(need: usize) -> Box<[u64]> {
    let b = (need.max(1)).next_power_of_two().trailing_zeros() as usize;
    POOL.with(|p| p.borrow_mut().free[b].pop())
        .unwrap_or_else(|| vec![0u64; 1 << b].into_boxed_slice())
}
```

对应 gmpy2 的 `MAX_CACHE_MPZ_LIMBS=64` 与 `CACHE_SIZE=100`（`src/gmpy2.c:104-108`）：
**64 limb = 4096 bit 是"小对象"的经验分界**，超过就应该走 arena / 大对象堆。

**(b) 把 GMP struct 内联进句柄，句柄固定大小、可 memcpy。**

gmpy2 的 40 B 对象是"句柄 + 元数据"的典范：`{head, len, cap, ptr, hash}`。
Zym 若做 `Int` 句柄，建议 32 B：

```rust
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IntRef {
    tag: u64,        // bit0=sign, bit1=heap, bits2..15=len(limbs), 其余=arena chunk id
    ptr:  u64,       // 指向 arena 中 limb 起始；或 inline 时存前 8 字节
    hash: u64,       // gmpy2 的 hash_cache 思想；0 = 未计算
}
```
40 B → 32 B 的意义：32 B 恰好半个缓存行，两个句柄共享一行，比 gmpy2 的 48 B size class
（50% 跨行）少一半的行流量 [推断]。

**(c) 入库即"冻结"，出库才构造 Python 对象。**

gmpy2 的 `GMPy_MPZ_From_Integer` 直接 INCREF 返回（`convert_gmp.c:315-317`），
`GMPy_MPZ_From_IntegerWithTypeAndCopy` 用 `Py_REFCNT==1` 判断独占（`:414-436`）。
Rust 里对应的是 `Arc<T>` 的 `strong_count()==1` 判据，或者更彻底：**FFI 边界只传 arena index（u32）**，
Python 侧的 `#[pyclass]` 只持有一个 `u32` 和 `Arc<Arena>`，`__int__`/`__float__` 时才物化。

```rust
#[pyclass(frozen)]
struct PyInt { arena: Arc<Arena>, idx: u32 }   // 每次跨界 0 次 limb 分配
```

**(d) 借用 CPython 的"直接写目标"模式做序列化。**

`PyLongWriter_Create + mpz_export`（`convert_gmp.c:198-209`）和 `PyBytes_FromStringAndSize + mpn_get_str`
（`gmpy2_mpz_misc.c:2034-2043`）都是"先分配最终对象，再往里写"。Zym 输出到 `Vec<u8>` 时应使用
`Vec::spare_capacity_mut()` + 直接写，避免 `to_bytes()` 之后再 `extend_from_slice`。

**(e) 小的临时缓冲用栈，阈值 8 KiB。**

`TEMP_ALLOC` 的 8192 B 阈值（`gmpy2.h:340, 363-381`）在 2026 年的栈大小（Linux 8 MiB 默认）下仍然保守；
Rust 里对应 `smallvec::SmallVec<[u64; 64]>`（64 limb = 512 B 内联）——正好对齐 gmpy2 的小对象定义。

### 7.2 必须避开的坑（附证据）

1. **不要用"引用计数 0 驻留 freelist"以外的复活技巧。** gmpy2 能这么做，是因为 `tp_flags = Py_TPFLAGS_DEFAULT`
   且对象不含任何 `PyObject*`（`gmpy2_mpz.c:131`）。Rust 的 `Arc` 一旦 `strong_count` 归零，
   对象就不能再被"取回"而不违反 aliasing 规则；正确做法是**池里存 `Box<[u64]>` 缓冲**而不是存整个句柄。
2. **不要在线程本地池里缓存无界大小。** gmpy2 用 `_mp_alloc <= 64` 挡住大数（`gmpy2_cache.c:183`）；
   否则一个 1 Mbit 的数会永久占住线程栈式池。Zym 应按 2 的幂分档 + 每档容量上限。
3. **不要指望"转换零拷贝"。** `30 vs 64` 的位宽差（`pythoncapi_compat.h:1719-1727`）决定了
   PyLong↔limb 一定有一次位打包；把边界设计成"**一次批量转换**"（N 个系数一次打包）
   而不是"每个系数一次转换"，可以把 O(N) 次小拷贝合并成 1 次大拷贝 + 1 次 kernel launch。
4. **不要在没有显式开关的情况下指望并行。** gmpy2 的 GIL 释放默认关（`gmpy2_context.c:82`），
   即使开了也是**整个运算**释放，没有按操作数大小自适应的阈值。Zym 应该在调度器里
   按 `total_limbs * N` 设明确的 CPU/GPU 阈值。
5. **不要让失败路径持有所有权。** gmpy2 自己就有两处 `return NULL` 漏 DECREF
   （`gmpy2_mpz_pack.c:79-82`, `gmpy2_mpz_misc.c:2159-2166`）。Rust 里对应 `?` 早返回时
   `&mut Arena` 的借用可能未释放——用 `Arena::with_tmp(|t| t.push(...))` 的作用域式 API 避免。
6. **不要用可变对象做哈希键。** gmpy2 的 `xmpz` 没有 `hash_cache` 也没有 `tp_hash`
   （`gmpy2.h:128-131`, `gmpy2_xmpz.c:123-135`）。Zym 的 `xmpz` 等价物（原地累加器）必须是 `!Hash`、
   `!Eq`-by-value 之外的另一种键。

### 7.3 若要 GPU 化，第一步应该改什么

**第一步：把"系数"从 `mpz_t` 里剥出来，做成 SoA + 定长 stride 的 arena**，而不是先写 shader。

理由（全部来自 gmpy2 的源码结构）：
- gmpy2 的每一次运算都要过 `_mp_d` 间接寻址 + `_mp_size` 判符号（`gmpy2.h:122-126`），
  这在 GPU 上是典型的"非合并访存 + 分支"。SoA（signs/lens/data 三条数组）能让同一个 warp 的
  32 个 lane 连续读 32 个 limb。
- 定长 stride（例如 64 limb = 512 B，取自 `MAX_CACHE_MPZ_LIMBS`）可以用 `array<u64, 64>` 的
  `storage` buffer，索引 `tid*64 + i` 完全可预测；变长则必须用 `offsets` 二级索引，
  每个 lane 的起点不同，合并度下降。

```rust
// 定长 stride 的 GPU 友好系数表
const STRIDE_LIMBS: usize = 64;      // 4096 bit；来自 gmpy2 的 64-limb 分界
#[repr(C)]
struct CoeffTable {
    signs:  Vec<i8>,                 // N 个
    lens:   Vec<u16>,                // N 个（<= 64）
    data:   Vec<u64>,                // N * 64，行主序，LSB 在行首
}
// wgsl:
// @group(0) @binding(0) var<storage, read> a: array<u64>;
// @group(0) @binding(1) var<storage, read_write> c: array<u64>;
// 每 lane: let base = tid * 64u; for (var i=0u; i<64u; i++) { ... }
```

**GPU 化后的 bottleneck 预判（按影响排序）：**

1. **进位链**：64-bit limb 加法/乘法的进位必须在一个 lane 内串行（`k` 次迭代），
   所以 k 越大越不划算；k <= 8（512 bit）时 GPU 才能压过 CPU 单核 [推断]。
2. **传输**：`wgpu` 的 storage buffer 需要 4 B 对齐、`copy_buffer_to_buffer` 的 offset 需要
   `COPY_BUFFER_ALIGNMENT`(4) / `min_storage_buffer_offset_alignment`(通常 256) 对齐。
   gmpy2 的二进制序列化格式（`gmpy2_binary.c:232-243`）是**变长**的，
   上传前必须重排成定长 stride —— 这一步本身是 O(N*64) 的，和 kernel 同量级。
3. **小对象比例**：如果 90% 的系数 <= 2 limb，GPU 的 64-stride 布局会浪费 97% 带宽；
   这时应该按 8/16/64 limb 分三档 buffer，或者干脆留在 CPU。
4. **分配**：GPU 侧不能做 `malloc`。所有缓冲必须在 host 侧预分配（`wgpu::Buffer` 一次建好），
   这反过来要求 Zym 的 arena 是**预分配 + 索引空闲表**（类似 gmpy2 的固定 100 槽，但用 u32 free list
   而不是指针数组，节省 4 B/槽）。

**零拷贝可行的条件（严格版）：**

| 条件 | gmpy2 是否满足 | Zym 应如何 |
| --- | --- | --- |
| limb 位宽与字节序一致（64-bit，LSB-first） | GMP 满足（`gmp.h:44-45`） | 固定 `u64` + `to_le()` |
| 符号与幅值分离 | GMP 满足（`_mp_size` 有符号） | `signs: Vec<i8>` + `data` |
| 缓冲区所有权稳定（不被 realloc） | **不满足**（`xmpz.limbs_write` 可 realloc，`gmpy2_xmpz_limbs.c:43-64`） | arena 里分配，句柄只存 index |
| 读者不修改（immutable snapshot） | mpz 满足，xmpz **不满足** | 入库即 freeze，`!Sync` 的累加器另走 `&mut` |
| 映射内存可被设备访问 | 无此概念 | `wgpu::Buffer` + `MAP_WRITE`/`MAP_READ`，或统一内存架构下直接 `mapped_at_creation` |

**结论**：GMP 的 `mpz_t` 永远无法"零拷贝借给 GPU"，因为 `_mp_d` 的所有权在 GMP 手里，
且 `mpz_limbs_*` 的指针不保证稳定。Zym 必须**自己拥有 limb 内存**；GMP 只能作为 CPU 侧的
"慢路径/参考实现"，通过一次显式拷贝与 arena 交换数据。

## 8. 未解问题与源码缺口

1. **GMP 原始实现未读**：`mpz_init` 是否把 `_mp_d` 指向静态 dummy limb（GMP 6.3 的实现细节）、
   GMP 的 limb 分配增长策略（`mpz_realloc` 的倍数）、`mpn_mod_1`/`mpn_add_n` 的 SIMD 程度，
   均来自 [外部] 知识，本仓库只有调用点。要用精确数字（例如"首次非零赋值 1 次 malloc"）需读 GMP 源码。
2. **`sizeof` 未经编译验证**：本机无 `gcc`/`cc`（`which gcc` 为空），
   所有 sizeof 由 ABI 规则 + ctypes 复算；若目标平台是 Windows LLP64（`long` 4 B），
   `mpfr_t` 的 `_mpfr_exp` 与 `mpfr_prec_t` 宽度会变，`MPFR_Object` 的布局随之改变。
   gmpy2 自己在 `src/gmpy2.c:563-566` 断言 `sizeof(mpfr_prec_t) == sizeof(long)`，
   所以 Windows 上 `mpfr_prec_t` 实际是 `long long`（8 B）而 `long` 是 4 B 时该断言会失败——
   需要确认 MSVC 构建的 MPFR 头文件配置 [未确认]。
3. **`MAX_CACHE_LIMBS=16384` / `MAX_CACHE=1000` 是否是历史遗留**：`.h` 中无引用，`.c` 中用的是
   另一组常量；`docs/history.rst:38` 提到 issue 511 修复过 mpfr/mpc 缓存泄漏，
   但当前 `.c` 已经是新实现。未确认是否有意保留给外部 C-API 使用者。
4. **`pack([])` 的行为**：静态阅读认为 `gmpy2_mpz_pack.c:79` 的 `total_bits / lst_count`
   在空列表时除零 → SIGFPE → `abort()`；未实际运行验证（无构建环境）。
5. **`from_bytes` 的泄漏**（`gmpy2_mpz_misc.c:2159-2166`）：未用 tracemalloc 验证；
   需要构建后跑 `sys.getallocatedblocks()` 循环才能确认量级。
6. **`mpz_limbs_write` 的 realloc 语义**：本报告依据 gmpy2 的 docstring（`gmpy2_xmpz_limbs.c:43-53`
   的 "WARNING: this operation is destructive"）与 GMP 手册语义，
   未读 GMP 的 `mpz/limbs.c` 实现确认。
7. **性能量级未测**：缓存命中 vs 未命中的实际耗时、每线程池的 RSS 占用、30→64 bit 重打包的
   吞吐（GB/s），都需要基准测试。本报告里的 1.5× 缓存行、80 B/对象、2.13× digit 膨胀
   都是算术推算，不是实测。
8. **free-threading 路径未验证**：`mpfr_buildopt_tls_p()` 在常见 Linux 发行版 MPFR 上返回什么，
   决定了 3.13t 下 `Py_MOD_GIL_NOT_USED` 是否生效（`src/gmpy2.c:950-962`）。未查证。
9. **未读的部分**：`gmpy2_pow.c`、`gmpy2_divmod.c`、`gmpy_mpz_prp.c`、`gmpy_mpz_lucas.c`、
   `gmpy2_mpmath.c`、`gmpy2_random.c`（与"布局/池/转换"主题相关性低；PRP 的 Miller-Rabin 基组与
   Lucas 阈值可能对 Zym 模算法有用，留待后续）。

*静态阅读，未修改 `/home/todd/Code/gmpy2`，未执行构建/测试。*
