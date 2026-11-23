# Zym 参考库源码调研 · 共享规范

本目录是 Zym（CPU+GPU 异构符号引擎）的参考库源码调研报告集合。所有报告必须服务于一个目标：
**从现有 CAS 的源码中提取可指导 Zym 扁平 Arena、Hash Consing、模算法与 GPU 卸载的硬事实，而不是复述 API 文档。**

## 0. 背景（先读）

- 必读：`/home/todd/Code/zym/docs/design.md`
- 参考库源码根目录：`/home/todd/Code/{symbolica,flint,cumodp-2.0,symengine,sympy,gmpy2,alkahest}`
- 目标平台：Rust 核心 + Rayon + `wgpu`/WebGPU；CPU 负责控制流/模式匹配，GPU 负责规则化的大规模代数计算。

## 1. 统一报告模板（每份报告必须包含）

```
# <库名> (<版本/commit>) — <聚焦主题>

## 0. 结论摘要（TL;DR）
- 5~10 条，直接给数字/结论，不写空话。

## 1. 版本、源码地图与依赖
- 版本、关键目录、代码规模、外部依赖（GMP/MPFR/FLINT/LLVM...）。
- 列出本次实际阅读的文件（带行号范围）。

## 2. 字节级内存布局
- 精确到 bit/byte：字段宽度、对齐、padding、`sizeof`、tag 位。
- 必须给出 ASCII 布局图，例如：
  ```
  fmpz (8 bytes)
  bit 63          62..0
  +---------------+-----------------------+
  | small flag    | immediate value       |
  +---------------+-----------------------+
  ```
- 每个结论后附 `path:line` 证据；无法从源码确认的写“未证实”，不要猜。

## 3. 生命周期、不可变性与并发
- 分配/释放、引用计数、Arena/GC、Hash Consing/Interning、分片锁、线程本地结构。
- 多线程下哪些操作有原子开销、哪些可无锁读。

## 4. 规范化与核心算法
- 触发时机（Eager/Lazy）、容器选择、全序比较的复杂度。
- 关键算法伪代码（无状态、接近可直接实现的程度），标注复杂度。
- 多项式编码、乘法/归并、GCD/因式分解、矩阵消元的实际代码路径。

## 5. 无状态数据流图与 CPU/GPU 切分
- 用 Mermaid 或 ASCII 画数据流；每一步标注：
  - `[CPU-控制]` 分支/哈希/动态分配/递归
  - `[CPU-SIMD]` 可向量化但仍在 CPU
  - `[GPU-数据并行]` 无分支、规则访存、可大批量
  - `[传输]` Host↔Device 边界
- 明确指出“哪一步是 Zym 可以整段搬到 shader 的”，以及“哪一步必须留在 CPU”。

## 6. 可复用常数、素数表与魔数
- 表格：用途 | 值 | 位宽 | 来源 `path:line` | 备注（原根、Montgomery 参数、NTT 最大长度）。
- 包括但不限于：NTT/Fourier 素数、Montgomery 常数、`FLINT_BITS` 相关阈值、哈希种子/乘法常数、小素数表。
- 没有则明确写“本库未使用/未找到”。

## 7. 对 Zym 的可操作建议
- 可直接照搬的设计（给出 Rust 类型/结构体草案）。
- 必须避开的坑（附源码证据）。
- 若要 GPU 化，第一步应该改什么、瓶颈预判是什么。

## 8. 未解问题与源码缺口
- 没读到/依赖外部仓库/需要跑基准才能确认的点。
```

## 2. 质量要求

1. **证据优先**：任何“它用了 X”都要有 `path:line`；优先引用结构体定义、宏、构造函数、核心循环。
2. **数字优先**：字节数、bit 数、阈值、素数、复杂度、缓存行数。禁止“比较快/比较大”这类描述。
3. **区分事实与推断**：推断必须标 `[推断]`；源码没有的标 `未找到`。
4. **不要被高层数学规则带偏**：SymPy 报告只抽“决策树/规则表/代价函数”，不抄 Python 实现细节。
5. **不要修改参考库源码**；只写自己的报告文件。
6. **不要运行耗时构建/测试**；静态阅读为主。可用 `rg`、`sed`、`nm`、`python -c` 做轻量验证。
7. 报告用中文写，标识符/类型名/源码引用保持英文。目标长度：每份 300~800 行，信息密度高。

## 3. 通用爆破命令

```bash
rg -n "struct |class |enum |typedef struct" <dir>
rg -n "hash|intern|canonical|sort|dedup" <dir>
rg -n "malloc|alloc|free|arena|pool" <dir>
rg -n "mod|prime|montgomery|crt|hensel|zippel|brown|bareiss|dixon" <dir>
rg -n "fft|ntt|root|primitive" <dir>
```

## 4. 交付

- 每份报告写入本目录，文件名由任务指定。
- 最终回复只需：报告路径 + 5~10 条最重要的发现 + 未能确认的问题。
