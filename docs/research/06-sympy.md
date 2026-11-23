# SymPy (89ca05a, 2026-11-11) — 化简/求解/积分的数学启发式决策树、规则表与代价函数

> 调研范围：只抽“决策树 / 规则表 / 代价函数 / 阈值”，不分析 Python 对象实现开销，不抄大段 Python。
> 所有结论附 `path:line`（相对 `/home/todd/Code/sympy`）。推断标 `[推断]`；源码没有的标 `未找到`。
> 版本：`sympy/release.py` 走 git 分支（`git describe --match sympy-*`），HEAD = `89ca05a32822d0c320aa3e01fcb3e65446453250`（2026-11-11）。
> 本库无「版本号常数」可引用，报告以 commit 标识。

---

## 0. 结论摘要（TL;DR）

1. **Fu 不是不动点迭代，而是一次固定管线**：`fu()` 依次跑 `TR1 → RL1(8 级链) → TR2 → RL2(4 分支) → min(…, TR8∘TRmorrie, TR2i)`，每个组合子只执行一次，终止性由结构保证（`fu.py:1648-1666`）。
2. **Fu 的代价是二元字典序** `(L, count_ops)`：`L` = 三角函数原子个数，优先级高于运算数（`fu.py:1526-1538, 1578`）。因此“少一个 sin” 比“少十个乘法”更重要。
3. **`count_ops` 的权重极简且反直觉**：整数（`Rational` 且分母 1、分子正）计 **0**；`Pow` 无论指数多大一律计 **1**；`Add`/`Mul` 通常计 `n_args - 1`（有理分母/负号走 `DIV`/`NEG` 分支）；`x**-1` 计 1 个 `DIV`（`core/function.py:3345-3445`）。
4. **Fu 的 `FU` 字典注册 24 个名字**：`TR0..TR16`（17 个）+ `TR2i/TR10i/TR12i/TR111/TR22/TRmorrie`（6 个）+ `L`；另有未注册的 `TRpower`。组合子 `CTR1..CTR4, RL1, RL2`（`fu.py:1554-1575, 1711-1715`）。其中 `TR4` 只判 `arg/π` 的有理数分母 `q ∈ {1,2,3,4,6}`（`fu.py:288`）。
5. **trigsimp 默认 `matching` 是 45 条硬编码模式表**：15 条 division（前 14 条顺序敏感）+ 6 条 add + 12 条 identity + 12 条 artifacts，按 `Mul`/`Add` 分桶、首个命中即 `break`（`trigsimp.py:862-943, 1062-1091`）。
6. **trigsimp 的 `groebner` 路线把三角化简变成“有理函数模理想降总次数”**：理想固定含 `cos²+sin²-1`、`tan(nx)cos(nx)-sin(nx)`、倍角展开关系，域强制 `ZZ`，序默认 `grlex`（`trigsimp.py:228-250, 372`）。
7. **`solve` 是三级路由**：`Mul` 拆因子 → `solve_linear`（用微分判线性，`solvers.py:2219-2236`）→ 单生成元多项式 `roots()` → `unrad` → `_tsolve`（`solvers.py:1414-1745`）。
8. **多项式系统有 3 条路**：2×2 且每变量次数 ≤2 走 biquadratic（`polysys.py:91-98`）；否则 Groebner(lex) 零维递归回代（`polysys.py:296-350`）；非零维或基不足直接 `NotImplementedError`（`polysys.py:304-316`）。
9. **积分是固定顺序的降级阶梯**（5 个顶层分支 + 逐项最多 9 种方法）：Poly→Piecewise→常数→poly(x)→Risch→逐项 Add 拆解→有理函数→三角/δ/奇异函数→Risch 重试→heurisch→Meijer G→manual→展开重试（`integrals.py:1178-1395`）。
10. **全部阈值都是硬编码常数**：三角幂上限 4、`simplify` 膨胀比 1.7、manual 深度 100、Parts 的 `u` 计数 `>2` 即拒绝（实际允许 3 次）、heurisch `retries=3`、Risch 扩展塔 6 种 case。可直接整表移植到 Zym（见 §6）。

---

## 1. 版本、源码地图与依赖

- 语言/依赖：纯 Python；外部依赖仅 `mpmath`（`sympy/external/`），**不使用 GMP/MPFR/FLINT**。对比 Zym 目标：无原生整数层，全部 `Python int`。
- 代码规模：本报告涉及 14 个文件；其中完整/大段阅读的 11 个核心文件合计 24,342 行。

| 文件 | 行数 | 职责 |
| --- | --- | --- |
| `sympy/simplify/fu.py` | 2115 | Fu 三角变换算子表 + 组合图 + measure |
| `sympy/simplify/trigsimp.py` | 1338 | 模式表匹配、groebner 三角化简、`futrig` |
| `sympy/simplify/simplify.py` | 2214 | 总控 `simplify()`（ratio 阈值） |
| `sympy/core/function.py` | — | `count_ops` 代价函数（3269-3445） |
| `sympy/strategies/tree.py` | 130 | `greedy` / `treeapply` 组合子语义 |
| `sympy/solvers/solvers.py` | 3725 | `solve/_solve/_solve_system/_tsolve/solve_linear` |
| `sympy/solvers/solveset.py` | 4091 | `solveset/_solveset/_solve_trig/_transolve/nonlinsolve/substitution` |
| `sympy/solvers/polysys.py` | 873 | `solve_poly_system/solve_generic/solve_biquadratic` |
| `sympy/integrals/integrals.py` | — | `Integral._eval_integral` 降级阶梯（1060-1420） |
| `sympy/integrals/risch.py` | 1962 | 微分域塔、Risch 主流程 |
| `sympy/integrals/rde.py` | 896 | Risch 微分方程、次数上界 |
| `sympy/integrals/heurisch.py` | 781 | 并行 Risch（Poor Man's Integrator） |
| `sympy/integrals/meijerint.py` | 2191 | Meijer G 映射表与定积分 |
| `sympy/integrals/manualintegrate.py` | 4156 | 手动积分规则树（58 个 Rule 类，含 6 个抽象基类） |

实际阅读范围（行号区间）：

| 文件 | 已读区间 |
| --- | --- |
| `fu.py` | 1-2115（全文） |
| `trigsimp.py` | 29-424, 427-612, 614-712, 716-1338 |
| `simplify.py` | 437-800 |
| `core/function.py` | 3269-3445（`count_ops`） |
| `core/traversal.py` | 226-248（`bottom_up`） |
| `core/sorting.py` | 180-199（`_nodes`） |
| `core/cache.py` | 40-160 |
| `strategies/tree.py` | 1-120；`strategies/core.py` 134-153 |
| `solvers/solvers.py` | 393-1205, 1337-1772, 1790-2062, 2064-2247, 2664-2948 |
| `solvers/solveset.py` | 772-1160, 1243-1410, 1470-1610, 2138-2350, 3167-3250, 3330-3693, 3693-4091 |
| `solvers/polysys.py` | 37-360 |
| `integrals/integrals.py` | 760-900, 1060-1420, 1643-1700 |
| `integrals/risch.py` | 121-470, 560-750, 930-960, 1454-1760, 1807-1962 |
| `integrals/rde.py` | 321-470, 756-880 |
| `integrals/heurisch.py` | 45-100, 110-205, 206-296, 296-781 |
| `integrals/meijerint.py` | 78-305, 1470-1612, 1610-1780, 1781-2010, 2010-2080 |
| `integrals/manualintegrate.py` | 110-200, 1231-1420, 3740-4005 |

---

## 2. 字节级内存布局（按任务要求：不展开）

SymPy 是 Python 树结构，**不存在可移植的字节级布局**；本报告按任务要求不分析 Python 对象开销。只记录对 Zym 决策有影响的结构事实：

```
Basic (每个符号节点)
+--------------------------------------------------------------+
| _assumptions : dict/None      # 每个对象一份，默认 shared 对象 |
| _mhash       : int | None     # 惰性计算的哈希缓存             |
| _args        : tuple[Basic]   # 子节点，纯 Python 指针         |
+--------------------------------------------------------------+
                                 ↓ 无 arena、无 hash-consing
     sin(x) 与 sin(x) 是不同对象；判等靠结构化 __eq__/哈希，非整数 ID
     (basic.py:294-300；无 interning 逻辑 → 见 §3)
```

- 节点多样性：`Add`/`Mul` 是 n 元（`args` 长度可变），`Pow` 固定 2 元，`Function` 通常 1 元。`count_ops` 与 `L` 都直接遍历这棵树（`core/function.py:3346-3347`，`fu.py:1538`）。
- `_nodes(e)` 定义“Basic 节点数”（非运算数）：`Derivative` 特殊处理，其余 `_node_count`（`core/sorting.py:180-199`），是 `_futrig` 的第三级 tie-break。

**对 Zym 的直接含义**：SymPy 的所有启发式都建立在“可任意重排的 n 元 `Add`/`Mul` + 结构化比较”之上；Zym 的扁平 Arena 必须保留 (a) 子节点连续切片、(b) 有序子节点（`Add`/`Mul` 的 `args` 有规范顺序，`TR9/TR10i` 依赖 `ordered()`）、(c) 每个节点的函数头 opcode，否则规则表无法照搬。

---

## 3. 生命周期、不可变性与并发

- **不可变**：`Basic` 构造后 `_args` 不可改（`basic.py:294-300`）；`copy()` 对原子返回自身。所有变换都返回新树（`fu.py` 每个 `f(rv)` 都返回新对象）。
- **无引用计数/无 Arena/无 hash-consing**：`Basic.__new__` 只做 `object.__new__` + 字段赋值（`basic.py:294-300`），**没有**全局 intern 表。`未找到` 任何 interning/hash-consing 代码。
- **缓存**：`@cacheit` 是 `functools.lru_cache(maxsize=1000, typed=True)`；`SYMPY_CACHE_SIZE` 默认 `1000`，可设 `None`（无界）或 `0`（关闭）（`core/cache.py:46-49, 129-149`）。`trigsimp.__trigsimp` 带 `@cacheit`（`trigsimp.py:1046`），因此**同一表达式第二次化简可能直接命中缓存**，这会掩盖真实代价。
- **全局可变单例**（首次调用初始化，存在竞态）：
  - `_trigpat`（`trigsimp.py:861, 1051-1054`）
  - `_lookup_table`（`meijerint.py:1479-1481`）
  - `_bessel_table`（`heurisch.py:246, 262-264`）
- **并发**：全库单线程假设；无锁、无原子操作。`solve`/`integrate` 内部用 `set`/`dict` 迭代顺序（`heurisch.py:496-506` 明确注释 “non-determinism”——不同 `PYTHONHASHSEED` 可产生不同中间路径）。
- **Dummy 机制**：用 `Dummy()` 生成“新鲜符号”做替换/换元（`fu.py:2081-2087`，`solveset.py:1620-1622`，`risch.py:614-618`）；语义等价于 Zym 的 fresh-var 计数器。

**对 Zym 的启示**：所有查表结构必须在启动时**预热并只读**（否则多线程首次调用需加锁）；`Dummy` 可用全局原子计数器 + 分代编号实现；缓存命中率会显著改变“成本画像”，移植时不要以 SymPy 单次运行的耗时做对照。

---

## 4. 规范化与核心算法

### 4.1 Fu 三角变换完整规则图

#### 4.1.1 单条规则表（触发条件 → 输入/输出形态）

`bottom_up` 的语义：先子后父，逐节点应用 `F`（`core/traversal.py:226-248`）。表中 “粒度” 列：**N**=单节点局部；**S**=需要兄弟节点聚合（`Add`/`Mul` 内部）；**G**=整表达式代数运算（`normal/factor/expand`）。

| 算子 | path:line | 触发条件 | 输入 → 输出 | 粒度 |
| --- | --- | --- | --- | --- |
| `TR0` | `fu.py:33-39` | 无条件 | `rv.normal().factor().expand()`：有理式通分/因式/展开 | G |
| `TR1` | `fu.py:42-63` | `isinstance(rv, sec/csc)` | `sec(a)→1/cos(a)`；`csc(a)→1/sin(a)` | N |
| `TR2` | `fu.py:66-93` | `isinstance(rv, tan/cot)` | `tan(a)→sin(a)/cos(a)`；`cot(a)→cos(a)/sin(a)` | N |
| `TR2i` | `fu.py:96-209` | `rv.is_Mul`；分子分母都不是原子；指数为整数或底为正 | `sin^a/cos^a → tan^a`；`sin/(1+cos) → tan(x/2)`（`half=True`）；`cos^a/sin^a → tan^-a`；`(1+cos)/sin → tan(x/2)^-a` | S |
| `TR3` | `fu.py:212-258` | `TrigonometricFunction`；`signsimp(arg)` 后满足 `π/4 < arg < π/2`（两个 `is_positive` 均为 `True`） | `signsimp` 归符号；再按互补映射 `{cos↔sin, tan↔cot, sec↔csc}`，`arg → π/2 - arg` | N |
| `TR4` | `fu.py:261-290` | `arg/π` 为 `Rational` 且分母 `q ∈ {1,2,3,4,6}` | 重新求值 `x.func(x.args[0].func(*args))`，即由数值内核给出特殊角值 | N |
| `_TR56` | `fu.py:293-354` | `rv.is_Pow`，`base.func == f`，指数实、非负、`≤ max`、`≠ 1` | 指数 2 → `h(g(arg)^2)`；奇指数 → `f(arg)·h(g(arg)^2)^(e//2)`；`e=4` → `h^2`；`pow=True` 时要求 `perfect_power(e)` | N |
| `TR5` | `fu.py:357-375` | `_TR56(rv, sin, cos, 1-x, max=4, pow=False)` | `sin²→1-cos²`（及高次） | N |
| `TR6` | `fu.py:378-396` | 同上，`cos→sin` | `cos²→1-sin²` | N |
| `TR7` | `fu.py:399-420` | `Pow(cos, 2)` 且指数恰为 2 | `cos(x)² → (1+cos(2x))/2` | N |
| `TR8` | `fu.py:423-495` | `Mul`，或 `Pow(cos/sin)` 且指数整或底正 | 积化和差：`sin·cos→(sin(a+b)+sin(a-b))/2`；`cos·cos→(cos(a+b)+cos(a-b))/2`；`sin·sin→(-cos(a+b)+cos(a-b))/2`；`first=True` 时分子分母分别处理 | S |
| `TR9` | `fu.py:498-589` | `rv.is_Add` | 和差化积：`cos a + cos b → 2cos((a+b)/2)cos((a-b)/2)`；`sin a ± sin b` 对应公式；需要 `trig_split` 找到同函数 | S |
| `TR10` | `fu.py:592-636` | `func ∈ {sin, cos}` 且 `arg.is_Add` | `sin(a+b)→sin a cos b+cos a sin b`；`cos(a+b)→cos a cos b−sin a sin b`；递归剥离 | N/S |
| `TR10i` | `fu.py:639-764` | `rv.is_Add` | `cos a cos b ± sin a sin b → cos(a∓b)`；`cos a sin b ± sin a cos b → sin(a±b)`；`trig_split(two=True)`；额外 `√3:1` 配对修复循环 | S |
| `TR11` | `fu.py:767-844` | `cos/sin`；无 `base` 时要求首项有理系数分子为偶数；有 `base` 时匹配 `f(2*base)` | `sin(2x)→2 sin x cos x`；`cos(2x)→cos²x−sin²x`；可迭代到 `x/3` 等 | N |
| `_TR11` | `fu.py:847-905` | 分子/分母中 `sin` 参数与另一侧 `sin/cos` 的半角匹配 | 找到 `arg/2` 后交给 `TR11(rv, half)`；用于 `sin(x/3)/cos(x/6) → 2 sin(x/6)` | S |
| `TR12` | `fu.py:908-940` | `func == tan` 且 `arg.is_Add` | `tan(a+b)→(tan a+tan b)/(1−tan a tan b)`；递归 | N/S |
| `TR12i` | `fu.py:943-1063` | `Add/Mul/Pow`；分母含 `g·(tan a·tan b − 1)` | 反向合并：`(tan a+tan b)/(tan a tan b−1) → -tan(a+b)`；按 `as_f_sign_1` 提取符号/系数 | S |
| `TR13` | `fu.py:1066-1110` | `Mul` 且 `tan` 或 `cot` 至少出现 2 次 | `tan a·tan b → 1 − tan a/tan(a+b) − tan b/tan(a+b)`；`cot` 对应加号形式 | S |
| `TRmorrie` | `fu.py:1113-1229` | `Mul`；收集同参数 `a` 的 `cos(co·a)^e`，系数排序后存在长度 >1 的倍增链 `co, 2co, 4co…` | `∏ cos(2^k x) → sin(2^n x)/(2^n sin x)`；多重指数取 `min(coss[key])` | S |
| `TR14` | `fu.py:1232-1350` | `Mul`；因子可写成 `g·(f ± 1)`，`f ∈ {cos,sin}`；指数相等（同为数字或同一符号）且符号相反 | `(cos x−1)(cos x+1) → -sin²x`；`(sin x−1)(sin x+1) → -cos²x`；`other` 因子保留 | S |
| `TR15` | `fu.py:1353-1383` | `Pow(sin, e)`；奇指数递归到 `e+1` 后除以 `base` | `sin^-2 → 1+cot²`（对 `1/rv` 调 `_TR56`，`h=1+x`） | N |
| `TR16` | `fu.py:1386-1416` | `Pow(cos, e)` | `cos^-2 → 1+tan²` | N |
| `TR111` | `fu.py:1419-1448` | `Pow` 且（底正 或 指数为负整数） | `tan^-i→cot^i`；`sin^-i→csc^i`；`cos^-i→sec^i` | N |
| `TR22` | `fu.py:1451-1477` | `Pow` 且底为 `tan/cot` | `tan²→sec²−1`；`cot²→csc²−1` | N |
| `TRpower` | `fu.py:1480-1523` | `Pow(sin/cos, n)`，`n` 正整数 | `sin^n`/`cos^n` 展开为 `Σ binomial(n,k)·cos/sin((n−2k)x)`，偶次补 `2^-n·C(n,n/2)` | N |
| `L` | `fu.py:1526-1538` | 恒等 | `S(rv.count(TrigonometricFunction))`，只数三角原子 | N |
| `TR2i`/`_TR11` 辅助 | `fu.py:1733-1965` | `trig_split`/`as_f_sign_1` 用 `Factors` 求 gcd 与符号 | 不是规则，是匹配器 | — |

#### 4.1.2 组合子与执行顺序（重点）

组合子的语义来自 `sympy/strategies/tree.py`：

- `tuple` → `chain`：**顺序执行**（无选择），`(f,g)` 等价 `lambda x: g(f(x))`（`tree.py:105-112`）。
- `list` → `minimize`：对每个分支求值，`min(key=objective)`，**贪心、无前瞻**（`tree.py:105-112`，`strategies/core.py:134-153`）。

```
CTR1 = [(TR5, TR0), (TR6, TR0), identity]                      # fu.py:1554
CTR2 = (TR11, [(TR5, TR0), (TR6, TR0), TR0])                   # fu.py:1556
CTR3 = [(TRmorrie, TR8, TR0), (TRmorrie, TR8, TR10i, TR0), identity]   # fu.py:1558
CTR4 = [(TR4, TR10i), identity]                                # fu.py:1560
RL1  = (TR4, TR3, TR4, TR12, TR4, TR13, TR4, TR0)              # 8 级链, fu.py:1562
RL2  = [ (TR4, TR3, TR10, TR4, TR3, TR11),                     # 分支 1: 6 级
         (TR5, TR7, TR11, TR4),                                # 分支 2: 4 级
         (CTR3, CTR1, TR9, CTR2, TR4, TR9, TR9, CTR4),         # 分支 3: 8 级
         identity ]                                            # 分支 4: 空
                                                               # fu.py:1570-1575
```

`fu()` 主流程（`fu.py:1578-1666`）：

```
def fu(rv, measure=(L(x), x.count_ops())):
    fRL1 = greedy(RL1, measure); fRL2 = greedy(RL2, measure)
    rv = sympify(rv)
    if not Expr: return rv.func(*[fu(a) for a in rv.args])     # 非 Expr 递归
    rv = TR1(rv)                                               # sec/csc 必消
    if rv.has(tan, cot):
        rv1 = fRL1(rv)
        if measure(rv1) < measure(rv): rv = rv1                 # 严格更优才接受
        if rv.has(tan, cot): rv = TR2(rv)                       # tan→sin/cos
    if rv.has(sin, cos):
        rv1 = fRL2(rv)
        rv2 = TR8(TRmorrie(rv1))
        rv = min([was, rv, rv1, rv2], key=measure)              # 4 候选
    return min(TR2i(rv), rv, key=measure)                       # 最终二选一
```

关键性质：

- **顶层门控是 `has(tan,cot)` / `has(sin,cos)`**（`fu.py:1656, 1662`）。这两个 `has` 是整树扫描，但在 Zym 中可用“每节点 feature bitmask + 自底向上 OR”变成 O(1)。
- **`min` 的键是元组**，Python 元组比较是字典序：先比 `L`（三角原子数），再比 `count_ops`。**不存在加权和**。
- **平局取先出现者**（`min` 语义）：`min([was, rv, rv1, rv2])` 中 `was` 在最前，因此“无改进”时保留原式；`min(TR2i(rv), rv)` 中 `TR2i` 优先。Zym 若并行求值候选，必须显式定义同样的稳定 tie-break，否则结果不可复现。
- **终止性**：`RL1`/`RL2` 是有限链，`CTR` 是有限选择；`fu` 只调用它们**一次**。单条规则内部的递归（`TR8` 末尾 `TR8(expand_mul(...))`、`TR9/TR10i` 的 `do` 递归、`TR11` 递归）都以“三角因子数减少”或“指数减半”为递减量 `[推断]`——源码没有显式终止证明。
- **`TR9/TR10i` 的复杂度是 O(n²)**：多于 2 项时双重循环尝试所有配对（`fu.py:545-559`，`fu.py:677-691`），每次命中后重建 `Add` 并递归。这是 Fu 的最坏热点。
- **`greedy` 无前瞻**：在 `([a,b], c)` 中选 a/b 时不看 c（`tree.py:105-110` 文档明确）。因此 Fu 不是全局最优，只是分层贪心。

#### 4.1.3 `measure` / `count_ops` 的精确定义与权重

`count_ops(expr, visual=False)`（`core/function.py:3269-3445`）是一个**显式栈的后序累加**，权重规则如下（源码行号见括号）：

| 节点形态 | 计数 | 证据 |
| --- | --- | --- |
| `Rational` = `p/q` | `p<0` 加 1 `NEG`；`q≠1` 加 1 `DIV`；**`p>0,q=1` 计 0** | `3364-3373` |
| `Integer`（正） | **0**（整数是“免费”的） | 同上 |
| `Mul` | 前导负号 1 `NEG`；`fraction()` 后分子为整数 → 1 `DIV`（负再 `NEG`）；分母非 1 → 1 `DIV`；否则 `len(args)-1` 个 `MUL` | `3374-3391` |
| `Add` | 每个非首项 1 `ADD` 或 `SUB`；全负再加 1 `NEG`；首项负折成 `SUB-ADD` | `3392-3409` |
| `Pow(base, -1)` | 1 `DIV`，然后递归 base | `3410-3413` |
| `E` | 1 `EXP` | `3414-3416` |
| `Pow(E, exp)` | 1 `EXP` + 递归 exp | `3417-3420` |
| 其他 `Pow` / `Function` / `Derivative` / `Integral` / `Sum` | **1**（按名字计，不看指数大小、不看函数元数） | `3421-3430` |
| `Add`/`Mul`/`LatticeOp` 的 n 元 | `n-1`（与上面 Add/Mul 分支互斥，属兜底） | `3431-3435` |
| `Symbol`/`Number` | 0 | 递归穿过 |

由此得到的实际代价（可直接作为 Zym 的默认权重表）：

```
x + 1                -> 1 ADD                       = 1
2*x + 3              -> 1 MUL + 1 ADD               = 2   # 常数 2、3 计 0
sin(x)*x + sin(x)**2 -> ADD + MUL + POW + 2*SIN     = 5   (docstring 3313)
x**100               -> 1 POW                       = 1   # 指数大小无关
1/x/y                -> DIV + MUL                   = 2   (docstring 3320-3321)
(1+a+b**2)           -> 2*ADD + POW                 = 3   (docstring 3303-3304)
```

- `_futrig` 用 5 元组 `Lops = (L(x), count_ops(x), _nodes(x), len(x.args), x.is_Add)`（`trigsimp.py:1271`）：第 3 级是 Basic 节点数（`core/sorting.py:180-199`），第 4 级是顶层元数，第 5 级是 `is_Add`（`False < True`，同等时偏向非 Add）。
- `simplify()` 的默认 `measure=count_ops`（`simplify.py:445`），并规定 `measure(结果) > ratio * measure(原式)` 时**回退原式**，`ratio=1.7`（`simplify.py:791`）。这是“允许最多膨胀 70%”的硬阈值。
- `exptrigsimp` 用 `min(*choices, key=count_ops)` 在 `e`、`rewrite(exp)`、`factor_terms`、`rewrite(sin)`、`rewrite(cos)` 之间选（`trigsimp.py:631-645`）。

#### 4.1.4 哪些 Fu 规则可批量匹配

按“匹配所需的上下文”分三类（这是 Zym 做 GPU 批处理的判据）：

| 类别 | 规则 | 理由 |
| --- | --- | --- |
| **A：单节点局部**（可完全数据并行） | `TR1, TR2, TR3, TR4, TR5, TR6, TR7, TR15, TR16, TR22, TR111, TR11, TRpower` | 只看 `rv.func`、`rv.exp`、`rv.base`，不依赖兄弟节点 |
| **A′：单节点但需幂字典** | `TR2i`（需要 `as_numer_denom()` 的幂合并） | 需要局部重建分子/分母，仍在单个 `Mul` 子树内 |
| **B：兄弟节点聚合** | `TR8, TR9, TR10, TR10i, TR12, TR12i, TR13, TR14, TRmorrie` | 需要遍历 `Add.args`/`Mul.args`、求 gcd、两两配对，天然串行/需 join |
| **C：整式代数** | `TR0, trig_split, as_f_sign_1` | 调用 `normal/factor/expand`、`Factors`，是全局多项式运算 |

只有 A/A′ 适合“一次扫描、每节点独立判定”；B 是 Rete/join 的候选；C 必须回落到 CPU 代数内核。

### 4.2 `trigsimp`：45 条模式表 + Groebner 路线

#### 4.2.1 方法分派表

`trigsimp(expr, method=...)` 的字典分派（`trigsimp.py:593-600`）：

| method | 实现 | 说明 |
| --- | --- | --- |
| `'matching'`（默认） | `futrig(x)` | Fu 子集 + 模式表，见 4.2.2 |
| `'fu'` | `fu(x, **opts)` | 完整 Fu 管线 |
| `'groebner'` | `groebnersimp(x, **opts)` | 见 4.2.3 |
| `'combined'` | `futrig(groebnersimp(x, polynomial=True, hints=[2, tan]))` | 先 groebner 再 matching |
| `'old'` | `trigsimp_old(x, **opts)` | 旧实现（`_trigsimp`） |

此外 `_trigsimp_inverse` 处理 `asin(sin(x))→x` 与 `atan2` 的象限（`trigsimp.py:430-461`）。

#### 4.2.2 `_trigpats()`：四张硬编码表

`a,b,c` 是 `Wild`，`d` 是非交换 `Wild`（`trigsimp.py:864-865`）。

**(1) `matchers_division`（15 条；前 14 条顺序敏感）**（`trigsimp.py:870-891`）

```
0: a*sin(b)**c/cos(b)**c      -> a*tan(b)**c          (ok1=sin(b), ok2=cos(b))
1: a*tan(b)**c*cos(b)**c      -> a*sin(b)**c
2: a*cot(b)**c*sin(b)**c      -> a*cos(b)**c
3: a*tan(b)**c/sin(b)**c      -> a/cos(b)**c
4: a*cot(b)**c/cos(b)**c      -> a/sin(b)**c
5: a*cot(b)**c*tan(b)**c      -> a
6: a*(cos(b)+1)**c*(cos(b)-1)**c -> a*(-sin(b)**2)**c
7: a*(sin(b)+1)**c*(sin(b)-1)**c -> a*(-cos(b)**2)**c
8..13: 同上模式的 sinh/cosh/tanh/coth 版本（ok1=ok2=S.One）
14: c*(tanh(a)+tanh(b))/(1+tanh(a)*tanh(b)) -> tanh(a+b)*c
```

顺序被 `_match_div_rewrite` 的索引硬编码依赖（`trigsimp.py:866-869` 注释 “DO NOT REORDER THE FIRST 14”）。`_match_div_rewrite` 是这张表的**快速路径**：不调用 `match`，直接按 `(f,g,rexp,h,rexph)` 做幂计数（`trigsimp.py:946-1035`），索引 6/7 被跳过（`1014`），索引 ≥14 返回 `None` 走通用 `match` 路径（`1033-1034`）。

**(2) `matchers_add`（6 条）**（`trigsimp.py:893-900`）

```
c*sin(a)*cos(b) + c*cos(a)*sin(b) + d -> sin(a+b)*c + d
c*cos(a)*cos(b) - c*sin(a)*sin(b) + d -> cos(a+b)*c + d
c*sin(a)*cos(b) - c*cos(a)*sin(b) + d -> sin(a-b)*c + d
c*cos(a)*cos(b) + c*sin(a)*sin(b) + d -> cos(a-b)*c + d
c*sinh(a)*cosh(b) + c*sinh(b)*cosh(a) + d -> sinh(a+b)*c + d
c*cosh(a)*cosh(b) + c*sinh(a)*sinh(b) + d -> cosh(a+b)*c + d
```

**(3) `matchers_identity`（12 条）**（`trigsimp.py:903-918`）

```
a*sin(b)**2 -> a - a*cos(b)**2        a*tan(b)**2 -> a*(1/cos(b))**2 - a
a*cot(b)**2 -> a*(1/sin(b))**2 - a
a*sin(b+c) -> a*(sin b cos c + sin c cos b)
a*cos(b+c) -> a*(cos b cos c - sin b sin c)
a*tan(b+c) -> a*((tan b + tan c)/(1 - tan b tan c))
+ 6 条 sinh/cosh/tanh/coth 对偶
```

**(4) `artifacts`（12 条，带回退函数标记）**（`trigsimp.py:922-939`）

```
a - a*cos(b)**2 + c      -> a*sin(b)**2 + c     (ex=cos)
a - a*(1/cos(b))**2 + c  -> -a*tan(b)**2 + c    (ex=cos)
a - a*(1/sin(b))**2 + c  -> -a*cot(b)**2 + c    (ex=sin)
+ cosh/sinh 对偶 3 条
+ 同样 6 条带非交换前缀 d 的版本
```

`artifacts` 是“反向修正”——因为 identity 规则可能把本来更简的 `sin²` 改坏（`trigsimp.py:920-921` 注释）。

#### 4.2.3 `__trigsimp` 的执行顺序与守卫

`__trigsimp(expr, deep=False)`（`trigsimp.py:1046-1173`）：

```
1. 若 expr.is_Mul:
     for i,(pattern,simp,ok1,ok2) in enumerate(matchers_division):
         if not _dotrig(expr, pattern): continue          # 廉价签名预过滤 (856-858)
         newexpr = _match_div_rewrite(expr, i)             # 快速路径
         if newexpr is not None:
             if newexpr != expr: expr = newexpr; break
             else: continue
         res = expr.match(pattern)                         # 通用路径
         if res and res.get(c, 0):
             if not res[c].is_integer:                     # 非整数指数
                 if not ok1.subs(res).is_positive: continue
                 if not ok2.subs(res).is_positive: continue
             if any(w.args[0] == res[b] for w in res[a].atoms(trig,hyper)): continue
             expr = simp.subs(res); break                  # 首个命中即停
2. 若 expr.is_Add:
     for term in args:
         term = _trigsimp(term, deep)
         for pattern,result in matchers_identity:
             res = term.match(pattern)
             if res is not None: term = result.subs(res); break
     if args 改变: expr = min(expr, expand(expr), key=count_ops)   # 1110-1111
     if 仍是 Add:
         for pattern,result in matchers_add:
             if not _dotrig(expr, pattern): continue
             expr = TR10i(expr)
             ... 含 hyper 时检查 d 中不出现 a/b 的三角函数 ...       # 1122-1125
3. artifacts 循环:
     用 Wild('a', exclude=[ex]) 重写 pattern，循环替换直到不动点/触发 guard:
        m[a_t]==0 或 -m[a_t] in m[c].args 或 m[a_t]+m[c]==0 -> break
        m[a_t]*m[d]+m[c]==0 -> break
4. 若仍有 trig:
     new = expr.rewrite(exp, deep)
     若 new 没引入新的 exp 原子 -> 接受（可用 factor 降低 count_ops）
```

关键点：

- `_dotrig(a,b)` 只比较 `func` 与是否含 trig/hyper（`trigsimp.py:856-858`），是一个**按 opcode 签名的廉价过滤**，在 Zym 中可做成 bitmask AND。
- division 表是**首命中即停**（`1091`），不是取最优；因此表的顺序就是优先级。
- identity 表**对每个 Add 项独立**匹配，匹配后立即替换（`1103-1107`），最后才用 `count_ops` 在“原式/展开式”之间二选一。
- `artifacts` 是唯一带**循环**的规则集（`while m and was != expr`），但用 2 个 `break` 守卫（内含 6 个子条件）防振荡（`1143-1152`）。

#### 4.2.4 `futrig` 的 30 级策略树

`_futrig(e)`（`trigsimp.py:1253-1316`）构造一棵 `[identity, (…30 个 stage…)]` 树，用 `greedy(tree, objective=Lops)` 求值（`1311`）。前 8 个 stage 与 Fu 论文的“降次/角规范化”顺序一致：

```
identity
( TR3,                          # 角规范化
  TR1,                          # sec/csc -> cos/sin
  TR12,                         # tan 和角展开
  _eapply(factor, trigs),
  TR2,                          # tan/cot -> sin/cos
  [identity, _eapply(_mexpand, trigs)],
  TR2i,                         # sin/cos 比 -> tan
  _eapply(lambda i: factor(i.normal()), trigs),
  TR14, TR5, TR10, TR11, _TR11, TR6, _eapply(factor),
  TR14, [identity, _mexpand],
  TR10i, TRmorrie, [identity, TR8],
  [identity, lambda x: TR2i(TR2(x))],
  [ _eapply(expand_mul, TR5(x)), _eapply(expand_mul, TR15(x)) ],
  [ _eapply(expand_mul, TR6(x)), _eapply(expand_mul, TR16(x)) ],
  TR111, [identity, TR2i], [identity, _eapply(expand_mul, TR22(x))],
  TR1, TR2, TR2i, [identity, _eapply(factor_terms, TR12(x))]
)
```

`futrig` 外层还对 Add 做“独立部分/活跃部分”切分（`_split_add`，`trigsimp.py:1177-1200`），并先用 `hyper_as_trig` 把双曲转三角、算完再转回（`1236-1245`）。

#### 4.2.5 Groebner 路线（trigsimp_groebner）

- 默认参数：`hints=[], quick=False, order="grlex", polynomial=False`（`trigsimp.py:29-30`）。
- 理论（源码注释 `134-206`）：把 f 写成生成元 `a,b,c,…` 的有理函数，模一个**几何素理想**降总次数；理想分三步构造：
  1. 每个“同参数组”加 `cos(x)²+sin(x)²−1`；
  2. `tan(nx)·cos(nx) − sin(nx)`；
  3. 组间加和角关系。
- `build_ideal` 只产出 3 类关系（`trigsimp.py:228-250`）：
  ```
  cos(x)**2 + sin(x)**2 - 1          (coeff==1 且 fn∈{cos,sin})
  cosh(x)**2 - sinh(x)**2 - 1
  tan(c*x)*cos(c*x) - sin(c*x)       (fn==tan)
  fn(c*x) - expand_trig(fn(c*y)).subs(y,x)   (c != 1)
  ```
- `analyse_gens`：`allfuncs = {sin,cos,tan,sinh,cosh,tanh}`（`275`）；按参数 `x0` 分组，取系数有理 gcd 作基（`307-308`）；hint 为数字 `n` 时把 `sin(kx),cos(kx),k≤n` 全部加入（`315`），`tan` 自动展开为 `sin/cos`（`318-322`）。
- 强制 `domain=ZZ`（`372`）；若 `gens` 为空直接返回原式（`370-371`）。
- 有自由生成元时，按单项式逐项 `ratsimpmodprime`（`380-413`）；否则整式一次 `ratsimpmodprime`（`422-424`）。

复杂度来源：`hints=[n]` 会把生成元数的上界放大到 `6n+|gens|`，Groebner 基的中间项数快速增长（源码 `92-93` 注释 “can quickly become expensive”）。

### 4.3 solvers 路由：输入分类 → 算法选择

#### 4.3.1 顶层 `solve()` 预处理流水线

`solve(f, *symbols)`（`solvers.py:393`）在真正求解前的固定步骤（全部是“输入分类”）：

```
1. bare_f = not iterable(f)                                  # 875
2. symbols 缺省: 取 f 的自由符号并按 canonical ordered() 排序   # 920-930
3. Eq/Ne 规范化: Eq -> lhs-rhs; bool 边情形特判                # 946-971
4. 若 fi.is_Relational -> reduce_inequalities(...) 直接返回    # 973-980
5. Poly -> as_expr; 含符号的双曲函数 -> rewrite(exp)            # 983-990
6. 矩阵 -> 展开成方程组 (bare_f=False)                          # 992-999
7. 实/虚部拆分: 若所有自由符号 real/imaginary -> as_real_imag,
   且不引入新的 re/im/arg/atan2 -> 拆成 2 个方程                # 1002-1013
8. Abs/Min/Max -> Piecewise; arg -> atan2/atan 重写             # 1021-1046
9. 出现 re(s)/im(s) -> 加辅助方程 s = re(s)+I*im(s)             # 1049-1066
10. 非 Symbol 目标 -> recast_to_symbols（Dummy 替换）           # 1064
11. 过滤与求解目标无关的方程（常数/零方程特殊处理）              # 1069-1117
12. 屏蔽不可逆对象（Derivative/Integral/...）-> Dummy           # 1120-1138
13. Float -> nsimplify(rational=True)                           # 1141-1148
14. 记录分母 _denominators                                      # 1151
15. 含目标符号的 Piecewise -> piecewise_fold                    # 1158-1164
16. 多三角参数: Add 参数用 TR10 展开; 其余 ≤2 个用 TR11 降倍角   # 1166-1186
17. bare_f -> _solve(单方程); 否则 _solve_system(方程组)         # 1191-1197
```

其中第 16 步是**由三角方程特殊性驱动的预处理**：`targs` 数 >1 时，`Add` 角度用 `TR10` 展开，`other` 少于等于 2 个时用 `TR11` 把倍角降到公共 `base`（`1166-1186`）。

#### 4.3.2 `_solve()` 单方程决策树

```
_solve(f, *symbols)                                          # solvers.py:1337
│
├─ len(symbols) != 1:
│    对每个 s 先 solve_linear(f,[s]); 成功则收; 否则进 nonlin 列表
│    再对 nonlin 逐个递归 _solve; 依赖已解符号的解丢弃        # 1348-1398
│
└─ 单变量:
   ├─ f.is_Mul: 对每个因子 _vsolve，并剔除使分母/其它因子非有限的解  # 1414-1435
   ├─ f.is_Piecewise: 逐段求解 + 条件判定                     # 1437-1480
   └─ else:
      ├─ solve_linear(f) → f_num, sol                          # 1484
      │    f_num==0 或 sol==NaN → []; f_num 是 Symbol → 直接返回 # 1485-1491
      ├─ 单一 Add 生成元: spart = gen.as_independent(x)[1].as_base_exp()[0]
      │    若 spart == x → Poly(f_num, spart)                  # 1493-1505
      ├─ Poly(f_num)；GeneratorsNeeded 时先 simplify 再重试      # 1519-1528
      ├─ gens = [g for g in poly.gens if g.has(symbol)]        # 1530
      │
      ├─ len(gens) > 1:
      │   ├─ 若 bases 不同或指数分母 !=1:
      │   │    ├─ 纯三角多生成元:
      │   │    │    sin^p = cos^p 特判 → TR2i(a/b)+1 的分子     # 1566-1584
      │   │    │    否则 newf = TR1(f_num).rewrite(tan)         # 1586
      │   │    ├─ 单函数替换: 最浅函数 f1 -> Dummy t, 解出再反代 # 1599-1610
      │   │    └─ 否则 msg='multiple generators'                # 1612-1613
      │   └─ 同 base 不同幂 (exp(x), exp(-x)):
      │        用 u=base, t=Dummy 换元; 含 Pow/exp 时先展开指数   # 1615-1640
      │
      └─ len(gens) == 1:
          poly = Poly(f_num, gens[0], composite=True)           # 1651
          if not tsolve_pass:
              deg = poly.degree()
              soln = roots(poly, cubics,quartics,quintics)      # 1660
              if sum(soln.values()) < deg:                      # 1661
                  soln = poly.all_roots()   # RootOf 兜底         # 1668
              else: soln = list(soln.keys())
              if 生成元 != symbol: _vsolve 反代; 失败则落到 _tsolve # 1686-1693
              if len(soln) > 2: 关闭 simplify 标志               # 1697-1705
   ├─ 兜底 1: unrad（去根式），带 cov 时反代                     # 1711-1735
   └─ 兜底 2: _tsolve(f_num, symbol)                            # 1737-1745
```

`solve_linear` 的线性判定（`solvers.py:2219-2236`）值得单独记：

```
for xi in sorted(symbols, key=default_sort_key):
    newn = n.subs(derivs[xi])
    dnewn_dxi = newn.diff(xi)
    if dnewn_dxi and (not free or any(dnewn_dxi.diff(s) for s in free) or free == symbols):
        if xi not in dnewn_dxi.free_symbols:
            vi = -1/dnewn_dxi * newn.subs(xi, 0)
            若 vi 不使任何分母为 0 -> 返回 (xi, vi)
```

即：**对 `x` 求一次导，若导数不含 `x`，则线性**——不需要展开或收集项。

#### 4.3.3 `_solve_system()` 方程组决策树

```
_solve_system(exprs, symbols)                                # solvers.py:1790
├─ 无 symbols: 用 Dummy 检验恒等式                             # 1798-1802
├─ _split: 用"共享符号"建边 -> connected_components 切分       # 1804-1818
│    多个连通分量 -> 各自递归，解做笛卡尔积                    # 1819-1838
├─ 对每个方程:
│    dens += _simple_dens; i,d = _invert(g, *symbols); g = d-i  # 1849-1856
│    poly = g.as_poly(*symbols, extension=True)                # 1861
│    poly 成功 -> polys; 失败 -> failed                        # 1863-1866
├─ 若 all(p.is_linear):
│    建 (n × m+1) 增广矩阵 -> solve_linear_system / minsolve   # 1869-1892
├─ 否则:
│    ├─ len(symbols) > len(polys):
│    │    for syms in subsets(free, min(len(free), len(polys))):
│    │        solve_poly_system(polys, *syms)                  # 1895-1922
│    └─ 否则 solve_poly_system(polys, *symbols)                # 1925-1931
├─ 若 failed 非空: 逐个方程挑"最容易解"的符号
│    排序键: (ep.degree(), len(LC.free_symbols ∩ legal), len(LC.free_symbols),
│             default_sort_key(sym))                          # 1950-1957
│    方程按 len(_ok_syms(eq)) 升序                             # 1966
│    对每个 s 调 _vsolve; 与已知解冲突则丢弃                    # 1994-2025
└─ 收尾: 分母检查、非线性才做 checksol                          # 2052-2058
```

关键阈值/条件：

- **线性判定**：`poly.is_linear`（每个变量次数 ≤1）。
- **欠定系统**：`len(symbols) > len(polys)` 时枚举大小为 `len(polys)` 的符号子集（`1901`），即“用方程数个变量求解，其余留作参数”。
- **零维要求**：`solve_generic` 要求 `len(basis) >= len(gens)` 且恰有 1 个单变量多项式，否则 `NotImplementedError`（`polysys.py:304-350`）。
- **求解顺序**：优先解“次数低、系数含目标符号少”的变量（`1950-1957`），这是纯启发式，无理论保证。

#### 4.3.4 `_tsolve()` 超越方程决策树（按 `lhs` 形态分派）

```
_tsolve(eq, sym)                                             # solvers.py:2675
├─ 循环保护: flags['tsolve_saw'] 里出现过该 eq -> None         # 2703-2708
├─ rhs,lhs = _invert(eq, sym); lhs==sym -> [rhs]              # 2710-2713
├─ lhs.is_Mul 且 rhs>0 且 rhs 不含 sym:
│    所有底数正且指数实 -> 两边取 log: Σ e*log(b) = log(rhs)    # 2720-2729
├─ lhs.is_Add:
│    f = factor(powdenest(lhs-rhs)); 若为 Mul -> _vsolve        # 2730-2735
│    否则 logcombine(force=True); 若 log 数变化:
│        单个 log -> 解 arg = exp(rhs)                          # 2737-2741
├─ lhs.is_Pow:
│    指数整数且 lhs-rhs != eq -> _vsolve                        # 2744-2746
│    sym 不在指数 -> base = rhs**(1/exp)                        # 2748-2749
│    a**g(x) == 0 -> 解 base 且排除 g=0 的点                    # 2756-2760
│    底不含 sym:
│        底==0; 同底 -> 指数相等; 不同底 -> exp(log b*e)=exp(log rhs) # 2763-2775
│        nsimplify 猜有理指数 n/d, 若 b**n==rhs**d 则补解       # 2789-2797
│    底含 sym (f**g == c):
│        logform = g*log(f)-log(c) -> _vsolve 候选              # 2800-2807
│        rhs==1: 解 g=0, f=1, f=-1 三支并 checksol              # 2811-2815
│        rhs 有理: 枚举 rhs.p 的因子 d 与 rhs.q 的因子 s，
│                 若 rhs.p == d**e 且 s**e == rhs.q 则加候选     # 2816-2826
│        rhs 无理: sqrtdenest 后按 base/exp 配对                # 2827-2834
├─ lhs.is_Function 且 1 元:
│    multi_inverses 表: {sin: (asin(x), π-asin(x)),
│                        cos: (acos(x), 2π-acos(x))}           # 2664-2667, 2843-2849
│    LambertW -> 解 arg = rhs*exp(rhs)                          # 2850-2851
├─ 任意 lhs: rewrite(exp) 后若变化 -> _vsolve                   # 2853-2856
├─ Lambert 模式: 取 log 里 sym 的幂 spow, sym**spow -> Dummy u  # 2867-2878
│    _filtered_gens -> 只保留 exp/log/幂基 -> _solve_lambert    # 2880-2898
│    失败且恰好 2 个生成元 -> bivariate_type 再试               # 2911-2923
└─ posify 强正化后再解一次                                      # 2929-2946
```

`multi_inverses` 只有 `sin` 和 `cos` 两项（`solvers.py:2664-2667`），这是“三角多解”的唯一硬编码表；`tan` 等由 `rewrite(exp)` 兜底。

#### 4.3.5 `solveset` 单方程与 `nonlinsolve` 系统

`_solveset`（`solveset.py:1243-1405`）的**纯集合语义**分派：

```
_solveset(f, symbol, domain)
├─ f 恒真 -> domain; f 与 symbol 无关 -> EmptySet / 条件集     # 1273-1287
├─ f.is_Mul 且所有因子有限 -> Union(各因子解)                  # 1288-1296
├─ 三角/双曲函数类方程(参数线性) -> _solve_trig                # 1297-1299
├─ arg -> 交 Re>0 与 Im=0                                      # 1300-1303
├─ Piecewise -> 逐段在子域内求解并并集                          # 1304-1310
├─ Eq -> Eq 转 f=0 递归                                        # 1311-1313
├─ 关系式 -> solve_univariate_inequality; 失败 -> ConditionSet # 1314-1321
├─ 模方程 -> _solve_modular                                    # 1322-1323
└─ 其余: lhs,rhs = _invert(f,0)
   ├─ lhs==symbol -> rhs 集合
   ├─ rhs 是 FiniteSet: 对每个 rhs:
   │    unrad -> _solve_radical; Abs -> _solve_abs;
   │    否则 _solve_as_rational; 若仍 ConditionSet -> _transolve;
   │    _transolve 仍失败 -> 尝试 factor，按因子拆 Union           # 1334-1365
   └─ 否则 ConditionSet
结尾: 若是 ConditionSet 且分母含 symbol -> 解分子 - 解分母         # 1369-1379
```

`_solve_trig`（`solveset.py:796-853`）的三级策略：

```
1. 统计 trivially 出现的三角/双曲函数:
   count==1 -> 直接 _invert 反演（唯一函数，可含多次出现）        # 807-824
   count>1  -> 令 y = 该函数, 解有理方程, 再对每个解反演           # 826-833
2. _solve_trig1: 重写为 exp
   - 每个三角参数对 symbol 的次数必须 ≤1，否则 _SolveTrig1Error   # 894-904
   - mu = lcm(分母系数) / gcd(分子系数)                          # 909
   - x -> mu*x; rewrite(exp); 令 y=exp(I*x) 或 exp(x)
   - 有理方程 g/h: solveset(g,y) - solveset(h,y)                 # 917-940
3. _solve_trig1 失败 -> _solve_trig2: tan(x/2) 半角
   - mu = 2*lcm(denominators)/gcd(numerators)                    # 992
   - rewrite(tan); expand_trig; 解有理方程
   - 若 deg(分母) > deg(分子), 补 tan=oo 的解                    # 1004-1006
```

`_solve_as_poly`（`solveset.py:1020-1085`）：

- 若 `f.is_polynomial(symbol)`：`roots(..., cubics=True, quartics=True, quintics=True, domain='EX')`；仅当 `degree <= sum(solns.values())` 才接受，否则 `poly.all_roots()`。
- 否则 `Poly(f)`：若只有 1 个含 symbol 的生成元，`composite=True` 后解生成元，再用 `invert_real/complex` 反代；多生成元 -> ConditionSet。

`_transolve`（`solveset.py:2138-2345`）：`lhs.is_Add` 时只查两类：`_is_exponential` → `_solve_exponential`；`_is_logarithmic` → `_solve_logarithm`（`2317-2333`）。这是“识别器 + 求解器”配对的可扩展设计（源码 docstring `2190-2290` 详细说明扩展步骤）。

`nonlinsolve`（`solveset.py:3862-4091`）的决策树：

```
nonlinsolve(system, *symbols)
├─ 单方程单变量 -> _solveset_work                            # 3888-3889
├─ _separate_poly_nonpoly:
│    每个方程: 收分母; Eq -> lhs-rhs; unrad 去根式;
│    as_numer_denom 后 as_poly(*symbols, extension=True)      # 3734-3768
├─ 若有多项式 -> _handle_poly:
│    grevlex 求基                                              # 3797
│    ├─ 1 ∈ basis -> 无解                                      # 3802-3806
│    ├─ zero-dimensional -> fglm('lex') -> solve_poly_system(strict=True)
│    │      成功 -> 直接得所有解; UnsolvableFactorError -> 返回 lex 基 # 3808-3831
│    └─ 正维 -> 直接 groebner(order='lex') 返回基给代入法       # 3834-3856
└─ remaining = poly_eqs + nonpolys
   ├─ 空 -> FiniteSet(解)                                     # 3871-3881
   └─ 非空 -> substitution(remaining, symbols, result=poly_sol, exclude=denoms)
        代入法: 方程按"未解符号数"排序, 对每个分支调用
        solveset_real 与 solveset_complex, 合并/去重; 若全部失败
        返回 ConditionSet                                       # 3167-3692
```

`substitution` 的排序键在 `3479-3481` 注释：“sort equations so the one with the fewest potential symbols appears first”。

### 4.4 integrals：固定降级阶梯与四条算法线

#### 4.4.1 `_eval_integral` 的顺序即优先级

`Integral._eval_integral`（`integrals.py:1060-1400`）文档列出 6 类方法（`1061-1150`），代码实现为 5 个顶层分支 + 逐项 9 种方法：

```
1.  若 f 是 Poly 且未强制其它方法 -> f.integrate(x)                # 1178-1181
2.  Piecewise -> piecewise_integrate                               # 1184-1185
3.  f 不含 x -> f*x                                                # 1189-1190
4.  f.as_poly(x) -> poly.integrate()                               # 1193-1195
5.  risch_integrate(f)（risch != False）:
    成功且无非初等部分 -> 返回; 有 i 时把 i 递归用非 Risch 方法       # 1197-1215
6.  把 f 拆成 Add 逐项处理（在 Risch 之后再拆，因为逐项启发式更强）  # 1230-1233
    每项:
    a. g == 1 -> coeff*x                                           # 1236-1238
    b. 含 O(x**n) -> 去 O 积分后再补阶                             # 1240-1258
    c. (a*x+b)**e 模式匹配 -> log 或幂公式                          # 1260-1279
    d. g.is_rational_function(x) -> ratint                         # 1284-1286
    e. trigintegrate(g)                                            # 1288-1293
    f. deltaintegrate / singularityintegrate                       # 1295-1307
    g. 再次 risch_integrate                                        # 1309-1320
    h. heurisch / heurisch_wrapper                                 # 1322-1336
    i. meijerint_indefinite                                        # 1339-1347
    j. manualintegrate; 若结果仍含 Integral 且非 manual-only,
       把剩余 Integral 递归交给其它方法                            # 1349-1375
    k. 全失败且只有一项 -> sincos_to_sum(f).expand() 后整体重试     # 1388-1394
7.  任一项失败 -> 返回 None（外层保持未求值 Integral）
```

**定积分**的额外前置（`integral.doit`，`integrals.py:809-880`）：

- `Abs/sign` 且边界实 -> 提前 `rewrite(Piecewise)`（`799-806`）；
- `Min/Max` -> Piecewise（`807-809`）；
- **仅当** `meijerg != False`、有 3 元限、两端点均 extended_real、且至少一端是 `±oo`、且不是 Poly 时，才先试 `meijerint_definite`（`858-871`）。

#### 4.4.2 Risch 主流程与微分域塔

**塔的构造**（`DifferentialExtension.__init__`，`risch.py:171-283`）：

```
if I in f.atoms(): rewrite_complex=True
    {sin,cos,cot,tan,sinh,cosh,coth,tanh} -> exp
    {asin,acos,acot,atan} -> log                                # 232-241
else:
    若出现任何三角/双曲/反三角 -> NotImplementedError             # 243-255
loop until newf 是 T 上的有理函数:
    _rewrite_exps_pows: 把 exp(a)**Rational 变成 exp(Rational*a)  # 279-283
        收集 exp / Pow / numpows / sympows
        sympow 且指数有理 -> "algebraic extension not supported"  # 355-357
        非 E 底幂 -> exp(exp*log(base)); is_deriv_k 判定能否留在域内 # 360-388
    _rewrite_logs: log(a**b) -> b*log(a)                          # 391-418
    if handle_first=='exp' 或 log 没有新扩展:
        _exp_part(exps); 返回 None 则整塔重来                      # 264-272
    if handle_first=='log' 或 exp 没有新扩展:
        _log_part(logs)                                          # 274-275
```

默认 `handle_first='log'`（`risch.py:171, 1808`），注释说明这是为了让外层尽量是 exp（`1818-1822`）。`_log_part` 内用 `is_deriv_k` 判断对数是否已是域内元素的导数（`587-591`），否则新增 `t` 并把 `D` 设为 `d(arg)/arg`（`600-618`）。

**case 判定**（`get_case`，`risch.py:938-955`）：

| 条件 | case |
| --- | --- |
| `d` 不含 `t` 且 `d == 1` | `base` |
| `d` 不含 `t` 且 `d != 1` | `primitive` |
| `d.rem(Poly(t,t)) == 0` | `exp` |
| `d.rem(Poly(1+t**2,t)) == 0` | `tan` |
| `deg_t(d) > 1` | `other_nonlinear` |
| 其余 | `other_linear` |

**主循环**（`risch_integrate`，`risch.py:1807-1962`）：

```
DE = DifferentialExtension(f, x, handle_first='log', dummy=True)
result = 0
for case in reversed(DE.cases):                  # 从最外层（最高）开始
    if fa,fd 都不含 t 且 case != 'base':
        DE.decrement_level(); fa,fd = frac_in(...); continue      # 1926-1930
    fa,fd = fa.cancel(fd)
    case == 'exp'       -> integrate_hyperexponential(fa,fd,DE)    # 1932-1933
    case == 'primitive' -> integrate_primitive(fa,fd,DE)          # 1934-1935
    case == 'base'      -> integrate(fa/fd, x, risch=False)        # 1936-1940
    else -> NotImplementedError("Only exponential and logarithmic")# 1941-1943
    result += ans
    if b: DE.decrement_level(); fa,fd = frac_in(i, DE.t)          # 1945-1948
    else: 返回 result + NonElementaryIntegral(i) 或 (result, i)    # 1949-1961
```

**`integrate_primitive` / `integrate_hyperexponential` 的共同骨架**（`risch.py:1503-1554, 1617-1683`）：

```
1. hermite_reduce(a,d,DE) -> g1,h,r        # 处理重根（Hermite 降阶）
2. residue_reduce(h0,h1,DE) -> g2,b       # 对数导数部分；b=False 表示有非初等残差
3. 若 b=False: 直接返回 (g1+g2, NonElementaryIntegral(...), False)
4. p = h - D(g2) + r
   - primitive: p 是 t 的多项式 -> integrate_primitive_polynomial
       while p 含 t:
           limited_integrate(lc(p), Dt) 求 q0 的两项
           p := p - D(q0); q += q0
   - exp: as_poly_1t(p,t,z) -> integrate_hyperexponential_polynomial
       返回 (qa, qd, b); 若 qd 无 x 且 conds='piecewise' 生成 Piecewise
5. 非初等 -> NonElementaryIntegral(cancel(i))
```

`integrate_hypertangent_polynomial`（`1685-1705`）：`polynomial_reduce` 后取 `r.nth(1)/(2*a)` 作为 `tan` 的系数，是 `tan` case 的专用公式。`integrate_nonlinear_no_specials`（`1707-1755`）：Hermite + residue 后若 `q2` 仍含 `t` 则 `b=False`。

#### 4.4.3 RDE：次数上界与分派阈值

`solve_poly_rde(b, cQ, n, DE)`（`rde.py:756-845`）的**四路分派**（Bronstein §6.5-6.6）：

| 条件 | 算法 |
| --- | --- |
| `b != 0` 且（`case=='base'` 或 `deg(b) > max(0, deg(d)-1)`） | `no_cancel_b_large`（参数版 `prde_no_cancel_b_large`） |
| （`b==0` 或 `deg(b) < deg(d)-1`）且（`case=='base'` 或 `deg(d) >= 2`） | `no_cancel_b_small`（递归降层） |
| `deg(d) >= 2` 且 `deg(b) == deg(d)-1` 且 `n > -LC(b)/LC(d)` | `no_cancel_equal` |
| 否则 | 消去：`cancel_exp`（exp）或 `cancel_primitive`（primitive）；其余 `NotImplementedError` |

`bound_degree`（`rde.py:321-450`）的**逐 case 公式**（`da=deg(a), db=deg(b), dc=deg(c), α=-LC(b)/LC(a)`）：

| case | 上界 n |
| --- | --- |
| `base` | `max(0, dc - max(db, da-1))`；若 `db==da-1` 且 `α∈Z`：`max(0, α, dc-db)` |
| `primitive` | `db>da → max(0, dc-db)`；否则 `max(0, dc-da+1)`；`db==da-1` 用 `limited_integrate` 提升；`db==da` 用 `is_log_deriv_k_t_radical_in_field` |
| `exp` | `max(0, dc - max(db, da))`；`da==db` 用 `parametric_log_deriv` 提升 |
| `tan`/`other_nonlinear` | `δ=deg(d), λ=LC(d), α/=λ`；`max(0, dc - max(da+δ-1, db))`；`db==da+δ-1` 且 α∈Z：`max(0, α, dc-db)` |
| `other_linear` | `NotImplementedError` |

`rischDE`（`rde.py:847-880`）顺序：`weak_normalizer` → `normal_denom` → `special_denom` → `bound_degree` → `solve_poly_rde`。

#### 4.4.4 heurisch（并行 Risch）的启发式

`heurisch(f, x, rewrite=False, hints=None, retries=3)`（`heurisch.py:296-781`）：

```
0. 若 f 含 Abs/re/im/sign/Heaviside/DiracDelta/floor/ceiling/arg -> 直接放弃 # 384-386
1. 分离常数: indep, f = f.as_independent(x)                       # 391-394
2. rewritables = {(sin,cos,cot): tan, (sinh,cosh,coth): tanh}
   若 rewrite 或 f 含这些函数 -> 全部改写成 tan/tanh               # 396-409
3. terms = components(f, x)     # 函数、复合、非整数幂             # 45-95, 411
4. dcache = DiffCache(x)        # 导数缓存; Bessel 用差分表         # 248-294
5. hints == [] 时按函数形态自动加候选（li、sqrt(a*x²+b) 等）        # 414-481
6. terms 对求导封闭: terms |= components(diff(g))                  # 484-485
7. 把 terms 映射到符号 V，按类型分组、只做"类型间"排列组合         # 508-530
   找到 denom = lcm(所有导数分母) 且 f 在 V 上有理 -> break       # 532-540
   否则 rewrite=True 重试；再失败 -> None                          # 541-549
8. _splitter: 反复取 gcd(q, Dq) 与 gcd(q, q'(y)) 的商，拆出
   多项式部分与分母（对每个 V 变量）                                # 556-578
9. special 分母表（硬编码）:
   tan  -> 1 + tan²
   tanh -> 1 + tanh, 1 - tanh
   LambertW -> W 本身                                             # 580-591
10. a,b,c = total_degree(s), total_degree(P), total_degree(Q)      # 606-608
    A = _exponent(f); B = a + max(b,c)                            # 612-626
    _exponent(g): Pow 且有理非整数指数:
                    p>0 -> p+q-1; 否则 |p+q|
                  非原子且有 args -> max(_exponent(child))
                  否则 -> 1                                        # 612-624
    若 A>1 且 B>1: monoms = itermonomials(V, A+B-1+degree_offset)  # 628-629
    否则:          monoms = itermonomials(V, A+B+degree_offset)    # 630-631
11. 待定系数 poly_coeffs(A0..) 乘 monoms -> poly_part             # 633-638
12. 对 polys 做 factor_list；irreducibles 中的 x+I*y 对 -> atan，
    其余 -> log 项；生成 log_part / atan_part                      # 640-700
13. candidate = poly_part/poly_denom + Σ log + Σ atan              # 705
    h = F - D(candidate)/denom; raw_numer = h 的分子
    对 raw_numer 做系数环 K 的构造 (construct_domain)              # 707-740
    solve_lin_sys(numer.coeffs(), coeff_ring) 解线性方程组         # 743
14. 成功: candidate 反代; 失败且 retries>=0: 换排列重试            # 749-780
```

`_exponent` 的 `A+B-1` 是**启发式上界**，不是严格次数界（源码 `626` 无证明）；`retries=3`（`296`）控制重排列次数。

#### 4.4.5 Meijer G 映射策略

- **查表**：`_create_lookup_table` 按函数头类型建 `table[_mytype(formula, z)]`，每条 `(formula, terms, cond, hint)`（`meijerint.py:87-106`）。表项按 Prudnikov 卷 3 的节号组织：8.4.2（`Heaviside/(b+t)^a`）、8.4.3（`exp`）、8.4.4（`sinh/cosh`）、8.4.5（`sin/cos`）、8.4.6（`sinc`）、8.5.5（`log` 类）、8.4.11（`Ei`）、8.4.12（`Si/Ci`）、8.4.13（`Shi/Chi`、`expint`）、8.4.14（`erf/erfc/erfi`）、Fresnel、8.4.19-20（Bessel）（`120-305`）。
- **单 G 重写** `_rewrite_single`（`1470-1608`）：
  1. 查表命中且 `cond != False` → 返回 `[(C, s, G)]`；
  2. 未命中 → **递归 Mellin 变换**：`mellin_transform(f, x, s, integrator=my_integrator)`，再 `inverse_mellin_transform(..., as_meijerg=True)`；
  3. 失败且 `_is_analytic(f,x)` → 用 `f(a*x)` 做解析延拓再试（`1588-1600`）。
- **积的拆分** `_rewrite2`（`1624-1651`）：把 `Mul` 拆成两部分，排序键为
  `(max(#exponents), max(#functions), max(#splitting_points))`（升序），对 `(recursive in {False,True}) × parts` 做笛卡尔积，取第一个两半都能重写的拆分。
- **定积分** `_meijerint_definite_4`（`2010-2080`）：先试单 G（`_rewrite_saxena_1` + `_int0oo_1` + `_check_antecedents_1`），再试双 G（`_rewrite_saxena` + `_int0oo` + `_check_antecedents`）；条件用 `_condsimp` 化简。
- **积分前猜测展开** `_guess_expansion`（`1919-1949`）：按顺序尝试
  `original → expand_mul → expand → expand_trig+expand_mul → sincos_to_sum`（后者即 `TR8(expand_mul(TRpower(f)))`，`fu.py:2093-2115`）。
- **边界处理**（`1781-1917`）：`-oo..oo` 用 `_find_splitting_points` 找分裂点并对称拆分；一般区间平移到 `0..b`，并非 `oo` 时用 `exp(I*arg(b))` 旋转并与 `Heaviside(b-x)` 相乘再变到 `oo`。

#### 4.4.6 manualintegrate 的规则树

- 58 个 `Rule` 类（含 6 个抽象基类：`Rule/AtomicRule/TrigRule/HyperbolicRule/OrthogonalPolyRule/IRule`，`manualintegrate.py:110-1148`），分三类：`AtomicRule`（无子问题）、`Rule`（可含 substep）、`AlternativeRule`（并列多个候选）。
- 调度（`_build_strategy`，`manualintegrate.py:3929-4000`）：

```
do_one(
  special_function_rule,                    # erf/Bessel/... 特判
  switch(_integral_key, {                   # 按"头类型"分派 (3750-3758)
    Pow:   do_one(power_rule, trig_rule, trig_powers_products_rule,
                  inverse_trig_rule, quadratic_denom_rule,
                  sqrt_quadratic_rule, sqrt_fractional_linear_rule,
                  chebyshev_substitution_rule, euler_substitution_rule,
                  bioche_substitution),
    Symbol: power_rule,
    exp:    exp_rule,
    Add:    add_rule,
    Mul:    do_one(mul_rule, trig_powers_products_rule, heaviside_rule,
                   quadratic_denom_rule, sqrt_quadratic_rule,
                   sqrt_fractional_linear_rule, chebyshev_substitution_rule,
                   euler_substitution_rule, trig_cmplx_exp_rule,
                   trig_product_to_sum_rule, trig_poly_mul_rule,
                   bioche_substitution),
    Derivative: derivative_rule,
    TrigonometricFunction: trig_rule,
    Heaviside: heaviside_rule, DiracDelta: dirac_delta_rule,
    OrthogonalPolynomial: orthogonal_poly_rule, Number: constant_rule
  }),
  do_one(
    hyperbolic_rule,
    alternatives(                           # 最后的通用手段集合
      rewrites_rule, substitution_rule,
      (Mul|Pow) partial_fractions_rule, (Mul|Pow) cancel_rule,
      (Mul) combine_power_rule,
      (Mul|log|inverse_trig|special_error) parts_rule,
      (Mul|Pow) distribute_expand_rule,
      trig_expand_rule
    ),
    (Mul|Pow) nested_pow_rule
  ),
  fallback_rule
)
```

- `_integral_key`：符号不在被积函数 → `Number`；`Symbol`/`TrigonometricFunction`/`OrthogonalPolynomial` 优先，否则 `type(integrand)`（`3750-3758`）。这是**按 head opcode 的 switch**，正是 Zym 可编译成跳转表的结构。
- 循环/深度保护：`max_depth` 默认 **100**（`3819`），超限返回 `DontKnowRule`（`3861-3865`）；`_active` 集合防环（`3866-3868`）；同一 `u` 在分部积分中的计数 `> 2` 即拒绝（即实际允许 3 次，`3921-3925`）。
- 换元候选生成 `find_substitutions`（`1234-1335`）：
  - `possible_subterms` 按头类型给出候选：三角/双曲/反三角/exp/log/Heaviside → `args[0]`；正交多项式 → 特定参数；`Mul`/`Add` → 递归；`Pow` → 含符号的底/指数，整数指数还加 `base**d`（`d` 为 `primefactors(exp)` 中 `1<d<|exp|`）。
  - `exp_subterms`：对 `exp` 找出所有线性系数并加 `exp(gcd_list(coeffs)*x)`（`1281-1295`）。
  - `test_subterm`：若 `integrand/u'` 消去 `symbol` 则接受；对线性 `u` 允许反解 `symbol`（`1248-1275`）。
  - 最后 `results.sort(key=lambda sub: count_ops(sub[2]))`（`1334`）——**候选按化简后运算数升序**。

---

## 5. 无状态数据流图与 CPU/GPU 切分

### 5.1 总入口：一个表达式走哪条线

```
                         ┌───────────────────────────────┐
Expr ──► [CPU-控制] 分派器 │ has(trig)? has(exp/log)? is_Mul? │
                         │ is_Poly? is_Relational?        │
                         └───────┬───────────┬───────────┘
                                 │           │
              ┌──────────────────┘           └─────────────────┐
              ▼                                                ▼
   simplify/trigsimp 线                                  solve/integrate 线
   (规则重写, 见 5.2)                                    (决策树, 见 5.3/5.4)
```

分派依据（全部是 `has`/`is_*` 谓词，等价于“节点特征位”）：

| 谓词 | 使用点 |
| --- | --- |
| `rv.has(tan, cot)` / `rv.has(sin, cos)` | `fu.py:1656, 1662` |
| `expr.has(TrigonometricFunction, HyperbolicFunction)` | `simplify.py:736` |
| `expr.has(log)` / `CombinatorialFunction, gamma` / `Sum` / `Integral` / `Product` | `simplify.py:739-754` |
| `f.is_rational_function(x)` | `integrals.py:1284` |
| `f.is_polynomial(symbol)` | `solveset.py:1026` |
| `f.is_Relational` / `f.is_Mul` / `f.is_Piecewise` | `solveset.py:1288-1322` |

### 5.2 化简线（Fu / trigsimp）数据流

```
                       ┌────────────────────── Zym 目标管线 ──────────────────────┐
Expr DAG (arena)
  │
  ├─[CPU-控制] 一次元数据扫描 (也可 GPU)
  │    per-node: n_trig, n_ops, feature_mask(has_tan|has_cot|has_sin|has_cos|has_hyper)
  │    自底向上 OR/加法 ⇒ 根节点 O(1) 回答 has(...)
  │
  ├─[CPU-控制] 门控: has_tan? → RL1; has_sin/cos? → RL2; else 跳过
  │
  ├─[GPU-数据并行] 候选生成阶段（仅 A 类规则: TR1/2/3/4/5/6/7/15/16/22/111/11/TRpower）
  │    每节点读 opcode + exp/底函数 id + 有理数分母/分子
  │    守卫用 bitset/查表: exp∈(0,4]; q∈{1,2,3,4,6}; 指数奇偶
  │    → 输出 (node_id, rule_id) 候选流
  │
  ├─[传输] 候选流回传 host (u32×2/条); 通常 << 节点数, 可压缩
  │
  ├─[CPU-控制] 贪心选择 + 应用
  │    对每个候选计算局部 delta_cost [CPU-SIMD 可算]
  │    按 (n_trig, n_ops) 字典序取 min（稳定 tie-break: 原式优先, 规则 id 升序）
  │    rewrite 写回 arena + hash-consing 规范化
  │
  ├─[CPU-控制] B 类规则（TR8/9/10/10i/12/12i/13/14/TRmorrie）
  │    需要 Add/Mul 兄弟聚合: 先按 (|coeff|, free-symbol 元组) 分桶
  │    桶内 O(k²) 配对; k 通常很小 → 串行更快
  │
  ├─[CPU-控制] C 类: TR0 / trig_split / as_f_sign_1 / trigsimp_groebner
  │    normal/factor/expand/Groebner ⇒ 留在 CPU; 内部多项式乘法可下 GPU
  │
  └─[CPU-SIMD] 重新计算受影响子树的 (n_trig, n_ops) —— 增量，只回升到根
```

判据：**A 类可以整段搬到 shader**（每节点独立、守卫是范围/位集判断、无分配）；**B/C 必须留 CPU**（需要排序、gcd、两两配对、动态分配）。

### 5.3 求解线（solve / solveset）

```
方程/系统
  │
  ├─[CPU-控制] 预处理: Eq 规范化 / 实虚拆分 / Abs→Piecewise / re-im 辅助方程
  │              多三角参数 TR10/TR11 / Float→Rational
  │
  ├─[CPU-控制] 分类器（决策树，O(1) 谓词）
  │     单方程 ──► Mul? ─► 逐因子
  │               │
  │               ├─ solve_linear (微分判线性)
  │               ├─ 单生成元 Poly → roots()（deg≤4 闭式; deg≥5 仍先试因式分解，不足才 all_roots/RootOf）
  │               ├─ 多生成元: 纯三角 → tan 重写; 单函数 → Dummy 换元
  │               ├─ unrad → 去根式
  │               └─ _tsolve: Pow/Function/Lambert/bivariate/posify
  │
  │     方程组 ──► 共享符号连通分量切分
  │               ├─ 全线性 → 矩阵消元
  │               ├─ 全多项式 & 零维 → Groebner
  │               └─ 含非多项式 → 代入法 (solveset_real + solveset_complex)
  │
  ├─[GPU-数据并行] 以下子步骤可下 GPU（规则访存、无分支）
  │     • 线性系统增广矩阵消元 / Bareiss / 模素数线性代数
  │     • 多项式系统: 模 p Groebner 基（每个素数一个线程块），CRT 合并
  │     • roots() 的数值求根（多项式求值 + Newton/Durand-Kerner，多初值并行）
  │     • checksol 的批量候选验证（每个候选独立代入）
  │
  ├─[CPU-SIMD] 批量谓词: is_polynomial / degree / LC / 分母提取
  │
  └─[CPU-控制] 失败回退链: unrad → _tsolve → ConditionSet
                每个回退都要重建表达式 ⇒ 串行
```

### 5.4 积分线

```
integrand
  │
  ├─[CPU-控制] 快速分类: Poly? Piecewise? 不含 x? as_poly(x)?
  │
  ├─[CPU-控制] Risch: 建微分域塔 (exp/log only)
  │     get_case 6 分类 → integrate_primitive / integrate_hyperexponential
  │     内部: Hermite 降阶 → residue 分解 → polynomial RDE (degree bound)
  │     ⇒ 全程串行（依赖精确的域表示与次数）
  │
  ├─[GPU-数据并行] 以下可下 GPU
  │     • ratint 的部分分式/Lazard-Rioboo-Trager 中的多项式 gcd（模 p，多素数并行）
  │     • heurisch 的待定系数线性系统 solve_lin_sys（模 p + CRT）
  │     • Meijer G 查表: 表项对 (类型, 模式) 的批量匹配（每表项独立）
  │     • Meijer G 定积分的条件检查 _check_antecedents（纯不等式/符号判定）
  │     • manualintegrate 的候选生成 + count_ops 排序
  │
  ├─[CPU-控制] 降级阶梯选择（5 个顶层分支 + 逐项 9 种方法）+ 每级的成功/失败判定
  │
  └─[CPU-SIMD] 候选代价计算与排序（count_ops 是纯加法）
```

### 5.5 传输边界

- **最优边界**：只在“候选集”与“元数据”处传（每节点 `u32` opcode + `u16` flags + `u16` n_trig/n_ops），不要把 AST 整体来回搬。
- **必须回传的情形**：B/C 类规则产生的新子树需要 hash-consing 与规范化顺序，只有在 host 侧才知道 arena 的全局状态。
- **可留在 GPU 的情形**：`count_ops`/`L` 的整树归约；`TR4` 的“分母 ∈ {1,2,3,4,6}”位集查表；`_TR56` 的 `exp∈(0,4]` 范围判断；Meijer G 表项匹配。

---

## 6. 可复用常数、素数表与魔数

（本库无 NTT/素数表/Montgomery 常数；下表是“启发式参数与阈值”。）

| 用途 | 值 | 出处 | 备注 |
| --- | --- | --- | --- |
| 三角幂改写上限 `max` | `4` | `fu.py:357, 378, 1353, 1386, 1451`；比较在 `331` | `TR5/6/15/16/22` 默认 |
| `_TR56` 的 `pow` 模式 | `False` | `fu.py:357` 等 | `True` 时要求指数是完美幂 |
| 特殊角分母集 | `{1,2,3,4,6}` | `fu.py:288` | `arg/π` 的 `Rational.q` |
| Fu 最终候选数 | 4 | `fu.py:1665` | `was, rv, rv1, rv2` |
| Fu 组合子层数 | RL1=8, RL2=4 分支 | `fu.py:1562, 1570-1575` | `greedy` 逐层 min |
| `trig_split` 比值常数 | `√2, √3, 1/√3` | `fu.py:1901-1908` | 输出角 `π/4, π/3, π/6` |
| `simplify` 膨胀比 | `1.7` | `simplify.py:445, 791` | `measure(result) > 1.7*measure(orig)` 回退 |
| `_futrig` 目标元组 | `(L, count_ops, _nodes, len(args), is_Add)` | `trigsimp.py:1271` | 5 级字典序 |
| `trigsimp_groebner` 默认序 | `"grlex"` | `trigsimp.py:30` | `polynomial=False` |
| `trigsimp_groebner` 域 | `ZZ` | `trigsimp.py:372` | 强制，防止注入生成元 |
| hint 数字默认搜索阶 | `n=1` | `trigsimp.py:210` | `range(1, n+1)` 增广生成元 |
| `allfuncs` 集合大小 | 6 | `trigsimp.py:275` | `{sin,cos,tan,sinh,cosh,tanh}` |
| 模式表条数 | 15 + 6 + 12 + 12 = 45 | `trigsimp.py:870-939` | division/add/identity/artifacts；前 14 条 division 顺序敏感 |
| `solve` 根式兜底 | `unrad` 开关 `_unrad=True` | `solvers.py:1713` | 失败后进 `_tsolve` |
| 高次根简化阈值 | `len(soln) > 2` 关闭 simplify | `solvers.py:1697-1705` | 5 次以上根很长 |
| 求根开关 | `cubics/quartics/quintics=True` | `solvers.py:859, 1658`；`solveset.py:1028` | 默认全开 |
| 线性系统欠定枚举 | `subsets(free, min(len(free), len(polys)))` | `solvers.py:1901` | 组合爆炸点 |
| biquadratic 捷径 | 2 方程、2 生成元、`deg ≤ 2` | `polysys.py:91-98` | 否则 `solve_generic` |
| 零维判据 | `len(basis) >= len(gens)` 且 1 个单变量基 | `polysys.py:304-316` | 否则 NotImplemented |
| `nonlinsolve` 基序 | `grevlex` → `fglm('lex')` | `solveset.py:3797-3810` | 零维；正维直接 lex |
| 三角方程参数次数 | `degree ≤ 1` | `solveset.py:901, 979` | 否则换 tan/exp 失败 |
| 三角换元比例 | `μ = lcm(den)/gcd(num)` | `solveset.py:909` | `_solve_trig1` |
| 半角换元比例 | `μ = 2*lcm/gcd` | `solveset.py:992` | `_solve_trig2` |
| 根与次数比较 | `degree <= num_roots` | `solveset.py:1027-1030` | 否则 `all_roots` |
| 有理函数积分 | `ratint` | `integrals.py:1284` | 完全算法（Lazard-Rioboo-Trager） |
| Meijer 定积分触发 | 端点含 `±oo` 且 real | `integrals.py:858-868` | 否则走不定积分 |
| heurisch 重试 | `retries=3` | `heurisch.py:296, 110` | 重排列次数 |
| heurisch 单项式界 | `A+B-1`（A>1 且 B>1）否则 `A+B` | `heurisch.py:626-631` | `degree_offset=0` |
| heurisch `_exponent` | `Pow` 有理非整指数：`p>0 → p+q-1`，否则 `|p+q|`；非原子 → 子节点 max；否则 1 | `heurisch.py:612-624` | 启发式 |
| heurisch special 分母 | `1+tan²`、`1±tanh`、`LambertW` | `heurisch.py:585-590` | 硬编码 4 条 |
| manual 规则数 | 58 个 Rule 类（6 个抽象） | `manualintegrate.py:110-1148` | 3 类：Atomic/Rule/Alternative |
| manual 递归深度 | `max_depth=100` | `manualintegrate.py:3819, 3861` | 超限 → DontKnowRule |
| manual 分部 u 计数 | `> 2` 即拒绝（允许 3 次） | `manualintegrate.py:3921-3925` | 防循环 |
| manual 换元排序 | 按 `count_ops(结果)` 升序 | `manualintegrate.py:1334` | 最小代价优先 |
| Risch case 数 | 6 | `risch.py:938-955` | `exp/primitive/base/tan/other_linear/other_nonlinear` |
| RDE 分派阈值 | `deg(b) > max(0, deg(d)-1)` 等 4 路 | `rde.py:763-790` | 见 4.4.3 |
| `bound_degree` 常数 | 各 case 公式见 4.4.3 | `rde.py:358-445` | 含 `α` 整数判定 |
| `@cacheit` 默认容量 | 1000 | `core/cache.py:129-149` | `SYMPY_CACHE_SIZE` |
| `count_ops` 权重 | Int=0, Pow=1, Add/Mul=n-1, DIV/NEG/SUB=1, EXP=1 | `core/function.py:3364-3435` | 指数大小无关 |

---

## 7. 对 Zym 的可操作建议

### 7.1 把“规则表”编译成决策树 / 自动机 / Rete

**结论：Fu/trigsimp 的形状是“决策 DAG”，不是平坦规则集；照搬成 Rete 会亏。**

证据：`RL1/RL2/CTR*` 本身就是手写 DAG（`fu.py:1554-1575`）；`_trigpats` 是按 `Mul`/`Add` 分桶的 4 张表（`trigsimp.py:862-943`）；`manualintegrate` 是按 head opcode 的 `switch`（`manualintegrate.py:3943-3974`）。

建议的三层调度（与 §5.2 对应）：

```
Layer 1  策略 DAG（编译期常量）
         enum Strategy { Chain(&'static [Strategy]), Choose(&'static [Strategy]), Leaf(RuleId) }
         - Chain = 顺序执行（对应 Fu 的 tuple）
         - Choose = 求值后按 measure min（对应 Fu 的 list）
         - 每个 Choose 可以带 "先验剪枝": 若 measure 不可能改善则跳过
Layer 2  规则索引（运行期，按 opcode 分桶）
         buckets[opcode] -> &'static [RuleId]   # 类似 _trigpats 的四张表
         Rule { op: OpMask, guard: GuardId, action: ActionId, delta: i8, phase: u8 }
         GuardId 编译成:
           - RangeExp{min,max}          # _TR56: 0<e<=4
           - DenomSet{1,2,3,4,6}        # TR4
           - Parity{odd/even}           # TRpower
           - HasFunc{f}                 # TR1/TR2
           - PowerDictMatch{...}        # TR2i
Layer 3  多路 join（仅 B 类规则）
         对 Add/Mul 的 n 元兄弟，按键分桶后做小规模 join:
           bucket_key = (|coeff|, sorted free-symbol ids)   # 对应 process_common_addends
         Rete/半朴素求值只在这里值得做；k 通常 ≤ 8，线性扫描往往更快
```

**Rete 的取舍**：

- 值得用：`TR8/TR9/TR10i/TR13/TR14/TRmorrie` 这类“同层多因子配对/计数”的规则（需要维护 alpha/beta memory，跨轮增量更新）。
- 不值得用：`TR1/2/3/4/5/6/7/15/16/22/111` 等单节点规则——Rete 的 join 开销远大于一次 opcode 查表。
- E-Graph 饱和：SymPy **没有** E-Graph（`未找到`）。Zym 若用 E-Graph，可以跳出 Fu 的“一次管线”，但必须给每个 e-class 维护 `(n_trig, n_ops)` 才能复用 Fu 的代价语义；否则提取阶段会和 SymPy 输出不一致。

### 7.2 哪些规则适合 GPU 批量匹配，哪些必须 CPU 串行

| 规则/步骤 | 归属 | 理由（源码证据） |
| --- | --- | --- |
| `count_ops` / `L` 整树归约 | **GPU-数据并行** | 纯后序加法，权重表小（`core/function.py:3345-3445`） |
| `has(tan,cot)` / `has(sin,cos)` 门控 | **GPU-数据并行 → CPU 读 1 bit** | 可预计算 feature mask；对应 `fu.py:1656,1662` |
| `TR1/TR2/TR3/TR4/TR5/TR6/TR7/TR15/TR16/TR22/TR111/TR11` | **GPU-数据并行** | 只读本节点 + 直接子节点；守卫是范围/位集（`fu.py:42-93, 212-290, 293-420, 1353-1448`） |
| `TRpower` | **GPU-数据并行（需小循环）** | 每个节点独立，但输出长度 = n/2 项；n 大时退化（`fu.py:1500-1523`） |
| `TR2i` | **CPU（或 GPU 的单子树核）** | 需要分子/分母幂字典的合并与重建（`fu.py:124-207`） |
| `TR8` | **CPU 串行（可 SIMD 加速配对）** | 需要按函数类型分组、配对、重建（`fu.py:459-493`） |
| `TR9` / `TR10i` | **CPU 串行** | O(n²) 两两尝试 + `trig_split` 的 `Factors` gcd（`fu.py:542-565, 674-697`） |
| `TR12i` / `TR13` / `TR14` / `TRmorrie` | **CPU 串行** | 需要 `factor`、`as_f_sign_1`、排序、计数（`fu.py:943-1063, 1066-1110, 1232-1350, 1113-1229`） |
| `TR0` / `trig_split` / `as_f_sign_1` | **CPU 串行（内部多项式可下 GPU）** | `normal/factor/expand/Factors`（`fu.py:33-39, 1733-1965`） |
| `trigsimp_groebner` | **CPU 控制 + GPU 多项式内核** | Buchberger 的选对/归约控制串行；S-多项式乘法/归约可批量（`trigsimp.py:372-424`） |
| `solve_linear` 的微分判线性 | **CPU-SIMD** | 每变量一次求导 + 是否含变量判断（`solvers.py:2219-2236`） |
| `roots()` 数值部分 | **GPU-数据并行** | 多初值/多根并行 `[推断]` |
| 线性系统消元 / 模 p 线性代数 | **GPU-数据并行** | `solve_linear_system` 的矩阵（`solvers.py:1869-1892`） |
| Groebner（模 p，多素数） | **GPU-数据并行** | 每个素数独立 `[推断]`，符号系数版本必须 CPU |
| `_tsolve` 全部分支 | **CPU 串行** | 依赖 `_invert` 的递归与表达式重建（`solvers.py:2710-2856`） |
| Risch 塔构造 / `get_case` / RDE | **CPU 串行** | 依赖域表示与精确次数（`risch.py:171-283, 938-955, 1807-1962`） |
| `ratint` / `heurisch` 的线性系统 | **CPU 控制 + GPU 内核** | 部分分式分解串行；待定系数线性系统可批量（`rationaltools.py:16-70`, `heurisch.py:743`） |
| Meijer G 查表匹配 | **GPU-数据并行** | 表项独立，按 head type 分桶（`meijerint.py:87-106, 1470-1608`） |
| Meijer G 条件检查 `_check_antecedents` | **CPU-SIMD/控制** | 大量符号不等式化简（`meijerint.py:770-1288`） |
| `manualintegrate` 候选生成 | **CPU-SIMD** | `possible_subterms` 递归 + `count_ops` 排序（`manualintegrate.py:1234-1335`） |

### 7.3 Rust 类型草案

```rust
// ---- 规则与策略 ----
#[repr(transparent)] #[derive(Copy, Clone, PartialEq, Eq, Hash)]
struct RuleId(u16);

#[derive(Copy, Clone)]
struct Rule {
    op: u16,          // opcode mask（Add/Mul/Pow/Function head）
    phase: u8,        // 0=规范化 1=三角 2=代数 3=收尾
    guard: GuardId,
    action: ActionId,
    delta: i8,        // 预估代价变化（仅用于剪枝，不做最终判定）
}

enum Strategy {
    Chain(&'static [Strategy]),
    Choose(&'static [Strategy]),   // min by Measure
    Leaf(RuleId),
}

// ---- 代价 ----
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Measure { trig: u32, ops: u32 }   // 字典序 = SymPy 的 (L, count_ops)

#[derive(Copy, Clone, Default)]
struct Feat {
    mask: u32,     // has_tan | has_cot | has_sin | has_cos | has_exp | has_log | has_hyper
    n_trig: u16,
    n_ops: u16,
}

// ---- 调度 ----
struct RuleEngine {
    buckets: [&'static [RuleId]; 64],   // 按 opcode 分桶
    strategies: &'static [Strategy],
    tie_break: TieBreak,                // 必须显式：OriginalFirst | RuleIdAsc | NodeIdAsc
}
```

GPU 侧的最小 kernel 集合：

1. `feat_reduce`: 每节点 `feat = merge(children) + local_weight(opcode)`；用共享内存做分段归约。
2. `candidate_scan`: 每节点读 `opcode` + `exp_num/den` + `base_func_id`，用 bitset 查 `buckets`，守卫用无分支查表（`q_table[6]`、`0 < e <= 4`），输出 `(node, rule)`。
3. `apply_local`: 对 A 类规则直接生成新节点（不改兄弟），输出 rewrite 记录，host 做 hash-consing 合并。
4. `cost_recompute`: 只重算受影响子树的 `Measure`。

### 7.4 必须避开的坑

1. **`count_ops` 把整数当 0 代价**（`core/function.py:3364-3372`）：`x + 1000000` 与 `x + 1` 同价；`1000000*x` 的系数也不计。Zym 若想惩罚大系数，需要额外项，否则会复现 SymPy 偏向“合并成大整数”的行为。
2. **`Pow` 一律 1 代价**（`core/function.py:3421-3429`）：`(x+1)**100` 比展开式便宜，因此 Fu/trigsimp 天然偏好保留高次幂；这与“展开后再化简”的直觉相反。
3. **`min` 的平局语义依赖参数顺序**（`fu.py:1658, 1665, 1666`）：并行求值候选后若用无序集合，结果会漂移。必须固定 `(原式, rv, rv1, rv2)` 的顺序。
4. **`has()` 在热路径上反复整树扫描**（`fu.py:1656/1662`，`trigsimp.py:1041`）：N 次规则 × M 个节点会变成 O(N·M)。Zym 必须缓存 feature mask。
5. **`@cacheit` 会掩盖代价**（`trigsimp.py:1046`）：基准测试若重复调用同一表达式，第二次几乎免费；不要据此判断算法优劣。
6. **`set` 迭代不确定性**（`heurisch.py:496-506` 明确注释）：Zym 的 heurisch 等价物必须用有序容器，否则结果不可复现。
7. **全局单例首次初始化竞态**（`trigsimp.py:1051-1054`、`meijerint.py:1479-1481`、`heurisch.py:262-264`）：必须启动时预热。
8. **Fu 不是不动点**（`fu.py:1648-1666`）：`fu(fu(x))` 可能继续化简；不要拿“Fu 一次结果”当 canonical form。
9. **`TR16` 的奇指数分支实际调用的是 `TR15`**（`fu.py:1407-1408`：`return TR15(rv.base**(e+1))/rv.base`），即 `cos` 的奇次幂被按 `sin→cot` 处理。这是源码层面的疑似笔误；Zym 照搬规则表时必须决定是“复刻行为”还是“修正为 cos→tan”。

### 7.5 GPU 化的第一步

**第一步：把 `count_ops` + `L` + feature mask 做成 arena 上的一个 pass。** 理由：

- 它是所有 `min(...)` 的输入（`fu.py:1658-1666`、`trigsimp.py:1110`、`simplify.py:791`、`solvers.py:2903`），
- 它是纯后序加法，无分支、无分配、天然分段归约，
- 一旦有了 per-node `Measure`，顶层 `has()` 门控就免费，
- 之后才可能把 A 类规则做成 GPU 候选扫描。

**瓶颈预判**：

- A 类规则的单节点改写会产生大量新节点，**hash-consing 的全局哈希表**会成为 host 侧瓶颈（比规则匹配更贵）`[推断]`。
- B 类规则（`TR9/TR10i`）在 Add 项数 > 8 时 O(n²) 爆炸，是 Fu 的真实热点；GPU 帮不上忙，应该做**分桶 + 只检查候选对**（`process_common_addends` 已经是这个思路，`fu.py:1669-1708`）。
- Risch/Groebner 的控制流分支密度极高，GPU 化收益为负；正确做法是只把内层多项式算术（乘法、gcd、线性代数）做成模 p 的 GPU kernel。

---

## 8. 未解问题与源码缺口

1. **`_solve_trig1` 的 `mu = lcm(den)/gcd(num)` 是否总能保证次数最小**：源码只注释 “This step is crucial to keep the degrees low”（`solveset.py:862-864`），没有证明；存在符号系数时还需要附加 `Ne(num,0) & Ne(den,0)` 条件（`solveset.py:936-943`）。
2. **`heirisch` 的 `A+B-1` 单项式界**：只有经验依据（`heurisch.py:626-631`），未找到证明；`degree_offset` 的调参策略未说明。
3. **`bound_degree` 的 `other_linear` case 完全未实现**（`rde.py:441-443`），`prde` 的若干消去 case 也未实现（`rde.py:804-820`），因此 Risch 的完整性只在 exp/log 子集成立。
4. **`trigsimp` 的 `artifacts` 循环收敛性**：只有 2 个 `break` 守卫（内含 6 个子条件，`trigsimp.py:1143-1152`），未见终止性证明；理论上存在振荡风险。
5. **Fu 的 `TR9/TR10i` 最坏复杂度未分析**：源码只注释 “all pairs must be checked”（`fu.py:530-537, 665-670`），无复杂度界。
6. **`_tsolve` 的 `rhs.is_Rational` 因子搜索**（`solvers.py:2816-2826`）只枚举 `rhs.p` 与 `rhs.q` 的因子，未覆盖非有理代数数；`rhs.is_irrational` 分支依赖 `sqrtdenest` 的能力（`2827-2834`）。
7. **`meijerint` 的 `_check_antecedents` 未逐条读完**（`meijerint.py:770-1288`，约 500 行），条件化简的完备性未确认；`_rewrite2` 的拆分排序只是启发式（`1636-1645`）。
8. **`manualintegrate` 只读了类表与调度**（`110-1148`, `3798-4005`），未逐条核对 58 个 Rule 的触发条件；`alternatives(..., branch=True)` 的分支爆炸未量化。
9. **未读**：`sympy/solvers/bivariate.py`（`bivariate_type` 的具体模式）、`sympy/solvers/decompogen.py`（`solve_decomposition`）、`sympy/integrals/meijerint_doc.py`（自动生成的表文档）、`sympy/integrals/trigonometry.py`（`trigintegrate` 的模式表）。
10. **未验证**：`count_ops` 对 `MatMul/MatAdd` 的真实行为（代码路径存在 `3392, 3376`，但未构造样例）；`_futrig` 中 `_eapply` 对非 Expr 参数的行为（`trigsimp.py:1319-1338`）。
11. **本库不存在**：Rete/MatchPy（`未找到`）、E-Graph（`未找到`）、GPU 后端（`未找到`）、hash-consing（`未找到`）、原生大整数（全部 `Python int`）。任何“SymPy 用 X 做批量匹配”的说法都不成立。
12. **未做基准**：所有“热点/瓶颈”判断均为静态推断（已标 `[推断]`），未运行 `sympy/benchmarks/`。
