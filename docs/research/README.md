# Zym 参考库源码调研

本目录是 Zym（CPU+GPU 异构符号引擎）的参考库源码级调研成果。目标不是复述 API，而是提取 **字节级布局、核心算法数据流、CPU/GPU 切分、可复用常数**，直接指导 Zym 的 Arena、Hash Consing、多项式编码、模算法与 JIT 设计。

## 阅读顺序

1. **[`00-synthesis.md`](00-synthesis.md)** — 横向综合报告：六维对比、Zym 目标节点布局、多项式/模算法/线代流水线、ADR、常数总表、实施路线。**先读这一份。**
2. 按需读 8 份分库报告（每份都按统一模板：TL;DR / 源码地图 / 字节布局 / 生命周期 / 算法 / CPU-GPU 数据流 / 常数表 / 对 Zym 建议 / 未解问题）。

| 报告 | 聚焦 |
|---|---|
| [`01-symbolica.md`](01-symbolica.md) | Atom 字节树（1 B header、内联整数）、State/符号驻留、AC 匹配状态机、SSA/CSE/SymJIT、CUDA 导出、Wasm 大数替换 |
| [`02-flint-core.md`](02-flint-core.md) | `fmpz` 62-bit tag、`nmod_t` 预计算逆元、mpoly 位打包（guard bit）、Johnson/array/dense 乘法、`fft_small` 素数 |
| [`03-flint-modular.md`](03-flint-modular.md) | 多变量 GCD 决策树、Zippel/Brown/Hensel、`fmpz_mat` 的 Bareiss/多模/Dixon、CRT/有理重构、GPU 第一刀 |
| [`04-cumodp.md`](04-cumodp.md) | GPU 30-bit 素域 NTT、批量 Stockham、子结果式链、Kronecker、传输/同步反例、wgpu 移植清单 |
| [`05-symengine.md`](05-symengine.md) | `Basic` 32 B 布局、Add `unordered_map`/Mul `std::map`、RCP、递归 Visitor、Bareiss/LU、CSE/LLVM |
| [`06-sympy.md`](06-sympy.md) | Fu 三角规则图、`count_ops` 代价函数、solve 路由决策树、Risch/heurisch/Meijer G 积分阶梯、规则 GPU 分类 |
| [`07-gmpy2.md`](07-gmpy2.md) | Python C-API 对象布局、每线程 100 槽对象池、Python int↔GMP 重打包、零拷贝边界、FFI 教训 |
| [`08-alkahest.md`](08-alkahest.md) | append-only hash-consed `ExprPool`、72 B owning 节点、分片锁、e-graph、Cranelift/LLVM/NVPTX、零拷贝真相 |

## 最重要的结论

- **没有现成库同时满足“扁平 8–16 B 节点 + 全局 Hash Consing + GPU-ready”。** Symbolica 紧凑但每 Atom 一次 `Vec<u8>`；alkahest 有 arena 但节点 72 B、无回收；FLINT 内核强但无 AST/GPU；CUMODP 有 GPU NTT 但只支持稠密。
- **Zym 节点建议 8 B POD**：`op:u8 + flags:u8 + arity:u16 + payload:u32`，children 放独立 `u32` 数组；系数 8 B tagged + BigInt 侧表。
- **多项式照抄 FLINT 的统一 field 宽 + guard bit 打包**：`bits<=64` 时乘法=字加法、比较=整数比较；CPU 用 Johnson heap，GPU 用 pair→radix sort→segmented reduce。
- **模算法是 GPU 黄金路径**：CPU 保留算法选择/主元/探针/CRT/重构，GPU 跑“每素数独立”的批量 NTT、poly GCD、nmod 矩阵。
- **线代阈值直接照抄 FLINT**（det 5/25/60；solve 3/15/多模/Dixon）；FLINT 没有稀疏矩阵/AMD，这是 Zym 的差异化机会。
- **匹配/规范化/调度留 CPU**；GPU 只做 `count_ops`/feature mask/候选打分等批量归约。

## 证据等级与限制

- 所有承重结论附 `path:line`；每份报告 120–232 处引用。
- `[推断]`：由源码字段顺序 + ABI 静态推算的 `sizeof`/分配次数，未编译验证。
- `[未证实]`：源码注释/文档声称但未跑基准或未读到实现。
- 本次调研**未运行任何构建/基准**；所有性能判断是静态分析或带宽模型，需要在目标硬件上复测。
- 设计文档提到的 GiNaC/Nemo 不在本地源码列表，未做源码级调研；Nemo 的代数内核即 FLINT/Antic 封装。

## 共享规范

[`BRIEF.md`](BRIEF.md) 定义了统一报告模板、质量要求与 `rg` 爆破命令，后续新增参考库时沿用。
