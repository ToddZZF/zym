第一阶段的落地质量非常高：零 C/C++ 依赖一次性通过 `wasm32-unknown-unknown` 检查，P0 缓存命中实现严格的 **0 次堆分配**，且 4 变量 Fateman 基准 $d=20$（$1.129 \times 10^8$ 次单项式乘对、产出 135,751 项）在 `Coeff8` 下跑出了 **210.37 ms（536.7 Mpair/s，折合每对仅 1.86 ns）** 的极高吞吐。

但在进入第二阶段（GPU 内核）之前，从 Agent 输出的基准数据和笔记中可以精准揪出 **3 个隐藏的性能倒挂与架构隐患**，必须在阶段二开头顺手修掉：

---

### 一、 第一阶段代码审计与三个必修隐患

#### 1. 性能倒挂诊断：为什么 `Nmod` (689.67 ms) 比 `Coeff8` (210.37 ms) 慢了 3.28 倍？

在 4 变量 Fateman $d=20$ 中，纯 64 位整数模算术 `Nmod` 不仅没有比带标签分支的 `Coeff8` 快，吞吐量反而从 536.7 Mpair/s 暴跌到 163.7 Mpair/s。原因出在两个地方：

* **内层循环过早取模**：Agent 在 `Nmod` 路径的内层乘加循环里，大概率对每一对单项式都调用了 `Nmod::mul(a, b)`（每次含 2 次 128-bit 乘法 + 移位 + 2 次条件减法）。而在 FLINT 的 `nmod_mpoly/mul_johnson.c` 和 `mul_array.c` 中，内层循环只做**不取模的原生乘法累加**（`(a as u128) * (b as u128)` 累加进 `Red3Acc` 三字累加器），**只在同一个输出单项式的所有乘对归并结束、准备写出结果时，才调用一次 `NMOD_RED3` 取模**！


* **路由缺失**：4 变量 $d=20$ 的稠密体积 $D = 41^4 = 2,825,761 \le 50,000,000$，且填充比 $D / (\ell_A \ell_B) \approx 0.025 < 10$，完美命中 `mul_array`（稠密数组 Scatter-Add）快路径。需要确认 `NmodMPoly` 是否同样实现了多线程 `mul_array` 延迟归约路径。修复这两点后，`Nmod` 在 $d=20$ 下应当压进 **100~130 ms**（反超 `Coeff8`）。



#### 2. 编码隐患：`Fun` 节点用 `flags` 高 4 位存 `FunKind` 只有 16 个槽位

Agent 提到因为 `Fun` 的 `payload` 存了 `children` 偏移，所以把 `FunKind` 塞进了 `flags: u8` 的高 4 位。4 bit 最多只能表示 16 个函数，到了阶段四（三角、双曲、反三角、指数、对数、特殊函数 `erf/gamma/bessel` 及用户自定义函数 $f(x,y)$）会立刻溢出。

* **零成本修复方案**：保留高 4 位的 `0..=14` 作为 15 个最高频内置一元函数（`Sin, Cos, Tan, Cot, Sec, Csc, Exp, Log, Sqrt, Abs, Sinh, Cosh, Tanh, Asin, Atan`）的 $O(1)$ 快路径；当高 4 位为 **`0xF`（扩展函数逃逸码）** 时，约定 `children[payload]` 存放函数名的 `ExprId(SymId)`，真正的函数参数从 `children[payload + 1 .. payload + 1 + arity]` 开始读取。这样既不增加 `Node8` 的 8 字节体积，又支持无限个自定义与特殊函数。



#### 3. 内存管理隐患：`BigArena` 缺乏与 `ScratchRegion` 联动的回收机制

Agent 指出跑 5 变量 Fateman 时 `BigArena` 跨轮次累积，需要测试代码手动清空。

* **修复方案**：在 `BigArena` 中加入 **水位线截断（Watermark / Scratch Arena）** 与 **64-limb 线程本地 Freelist**。当调用 `Arena::reset_scratch()` 时，自动将 `Scratch` 关联的大数槽位一键回滚，无需外部调用者手动干预。



---

### 二、 第二阶段（Phase 2）核心任务规划

第二阶段的目标是构建 **`crates/zym-gpu`** 与 **`crates/zym-poly/src/fft`**，打通 CPU 多核与 GPU (`wgpu` / WGSL) 的异构算力闭环：

1. **修复 Phase 1 的 3 个遗留点**（让 `NmodMPoly` 在 Fateman $d=20$ 上反超 `Coeff8`）。
2. **CPU 端快速 NTT 内核 (`crates/zym-poly/src/fft/`)**：
* 实现 30-bit 素数（`Fp30`）与 50-bit 素数（对齐 FLINT `fft_small` 的 8 个素数）的截断 Stockham / Cooley-Tukey 正逆 NTT 与 Kronecker 多元卷积，既作为 CPU 超大规模稠密乘法引擎，又作为 GPU 内核的对拍黄金标准。




3. **GPU 设备上下文与常驻显存池 (`crates/zym-gpu/src/{context,buffer_pool}.rs`)**：
* 管理 `wgpu::Device` / `Queue`，支持硬件适配器探测与软件回退（若在无独立显卡的容器内，自动启用 Vulkan Lavapipe / GL 回退或优雅跳过硬件测试）。
* 实现按 2 的幂分桶的 **常驻显存池（`DeviceBufferPool`）**，消灭 CUMODP 每次调用执行 275 次 `cudaMalloc` 的开销。




4. **WGSL 核心着色器与单 Command Encoder 批管线 (`crates/zym-gpu/shaders/`)**：
* **`fp30_arith.wgsl`**：无分支模加减 + 16-bit limb `mul_hi_lo_16` + 两乘法 Fourier Montgomery 归约（零 `u64`/`f64` 依赖，兼容所有 WebGPU 基线设备）。


* **`stockham_ntt.wgsl`**：Workgroup 共享内存融合蝶形核（单 Workgroup 在 `var<workgroup> smem: array<u32, 2048>` 内一次跑完前 10~11 级蝶形，砍掉 80% 全局显存读写）+ `tile[16][17]` 无 Bank Conflict 矩阵转置核 + 批量 `I_m ⊗ DFT_n` 外层蝶形核。


* **`poly_mul_radix.wgsl`**：GPU 稀疏多项式乘法三段式管线（`pair_expand` 物化乘对 $\rightarrow$ 64-bit 指数键基数排序 $\rightarrow$ `segmented_reduce` 同类项模 $p$ 归约 + 前缀和去零）。


* **`nmod_gemm.wgsl`**：批量 `(prime, row, col)` 三维模矩阵乘法与 LU 消元内层行更新核（为阶段三的多模线性代数铺路）。





---

### 三、 直接发给 AI Agent 的第二阶段指令（Prompt）

将以下 Markdown 内容直接发给你的 AI Agent 执行：

```markdown
# Task: Zym Phase 2 — Phase 1 Optimization Fixes, CPU NTT, and `zym-gpu` (WGSL Compute Pipelines)

Great job on Phase 1! Before building `crates/zym-gpu`, we first need to fix 3 performance/architectural issues discovered in the Phase 1 benchmarks, and then implement the CPU NTT and `wgpu` WGSL compute pipelines[cite: 1].

---

## Part A: Phase 1.5 Mandatory Fixes (Do This First)

### 1. Fix the `NmodMPoly` Performance Inversion (Currently 3.3x slower than `Coeff8`)
In the 4-variable Fateman benchmark ($d=20$), `Coeff8` took **210.37 ms** (536.7 Mpair/s) while `Nmod` took **689.67 ms** (163.7 Mpair/s). `Nmod` (64-bit modular integers) MUST be faster than tagged `Coeff8`!
- **Root Cause 1 (Per-pair modular reduction)**: In `NmodMPoly` multiplication (both Johnson heap and array scatter-add), do NOT call `Nmod::mul(a, b)` on every pair `(i, j)`. Following FLINT (`nmod_mpoly/mul_johnson.c` and `mul_array.c`[cite: 3]), compute the **unreduced** 128-bit product `(a as u128) * (b as u128)`, accumulate into `Red3Acc` (`[u64; 3]`, or a single `u128` when `max_terms * (n - 1)^2 < u128::MAX`), and perform the modular reduction (`NMOD_RED3` / `u128 % n`) **ONLY ONCE per output monomial** when emitting the final coefficient[cite: 3, 4]!
- **Root Cause 2 (Missing Fast Path / Threading in `NmodMPoly`)**: Ensure `NmodMPoly::mul` uses the exact same router as `MPoly::mul`—specifically, routing 4-var Fateman ($D = 41^4 = 2,825,761 \le 50,000,000$, $D / (\ell_A \ell_B) < 10$) to a **Tight Mixed-Radix Array Scatter-Add (`mul_array_nmod`)** with unreduced `u128` / `Red3Acc` accumulation and Rayon parallel slice chunks, as well as the `4t`-division threaded heap fallback[cite: 3].
- **Target**: `Nmod` on 4-var Fateman $d=20$ must drop from `689 ms` to **< 150 ms** (faster than `Coeff8`).

### 2. Remove the 16-Function Limit on `Op::Fun`
Currently, `FunKind` is stored in the high nibble (4 bits) of `Node8.flags`, limiting Zym to 16 functions.
- **Fix**: Keep high nibble values `0..=14` as fast-path IDs for the 15 most common built-in unary functions (`Sin, Cos, Tan, Cot, Sec, Csc, Exp, Log, Sqrt, Abs, Sinh, Cosh, Tanh, Asin, Atan`).
- Reserve high nibble `0xF` (`FUN_CUSTOM_ESCAPE`) to mean: `children[payload]` stores `ExprId(fun_sym_id)` (the symbol ID of the function name), and the actual `arity` arguments are stored at `children[payload + 1 .. payload + 1 + arity]`[cite: 1, 2]. Update `Arena::children(id)`, `fun()`, and `compute_hash64` accordingly so `Node8` remains 8 bytes while supporting unlimited user/special functions[cite: 1, 2].

### 3. Automatic `BigArena` Reclamation on `reset_scratch()`
- Separate `BigArena` into `base_big: BigArena` and `scratch_big: BigArena` (or maintain a watermark index + a thread-local 64-limb LIFO freelist following FLINT `fmpz_single.c` / `gmpy2`[cite: 3, 8]).
- When `Arena::promote_to_base` is called, promote any `Scratch` `BigId`s to `base_big`. When `Arena::reset_scratch()` is called, automatically clear `scratch_big` in $O(1)$[cite: 1, 9].

---

## Part B: CPU Fast NTT & Kronecker Multiplication (`crates/zym-poly/src/fft/`)

Read `docs/research/02-flint-core.md` (§4.5 & §6.5) and `docs/research/04-cumodp.md` (§4.1–4.4)[cite: 3, 5]:
1. **`fft/primes.rs`**:
   - Define the 6 standard 30-bit NTT primes (`998244353`, `1004535809`, `469762049`, `167772161`, `754974721`, `897581057`) with their primitive roots and `FourierPrime` parameters[cite: 1, 5].
   - Define FLINT `fft_small`'s 8 50-bit primes (`1108307720798209`, `659706976665601`, etc., `02-flint-core.md` §4.5)[cite: 1, 3].
2. **`fft/ntt30.rs`**:
   - Implement CPU radix-2 / radix-4 Stockham and in-place Cooley-Tukey forward/inverse NTT over `Fp30`, plus batched 1D NTT (`I_m ⊗ DFT_n`)[cite: 5].
   - Implement univariate and Kronecker-flattened multivariate polynomial convolution over `Fp30`[cite: 3, 5].

---

## Part C: `crates/zym-gpu` — `wgpu` Context, Persistent Buffer Pool & WGSL Kernels

Uncomment `"crates/zym-gpu"` in the root `Cargo.toml` and add `wgpu` and `pollster` to `[workspace.dependencies]`.
Read `docs/research/00-synthesis.md` (§3.3–3.4) and `docs/research/04-cumodp.md` (§2, §4, §5, §7)[cite: 1, 5].

### 1. Architectural Rules for `zym-gpu`
- **Single Command Encoder Discipline**: CUMODP suffered from 114 `cudaThreadSynchronize()` calls and 254 `cudaMemcpy` calls[cite: 1, 5]. In `zym-gpu`, an entire multi-stage algorithm (e.g., all stages of a batched Stockham NTT, or `pair_expand -> radix_sort -> segmented_reduce`) MUST be recorded into a **single `wgpu::CommandEncoder`** and submitted in **one `queue.submit()`**, with only a single `map_async` readback at the very end[cite: 1, 5].
- **Persistent Buffer Pool (`buffer_pool.rs`)**: Cache `wgpu::Buffer` objects by power-of-two size classes and usage flags (`STORAGE | COPY_SRC | COPY_DST`). Never call `device.create_buffer` on every operation once warmed up[cite: 5, 9].
- **Graceful Headless/Fallback Support (`context.rs`)**: Request `wgpu::Backends::all()`. If no hardware GPU is found, try `request_adapter` with `force_fallback_adapter: true`. Also provide a **CPU-emulated execution path** mirroring the exact WGSL kernel semantics so all `zym-gpu` pipeline tests can be 100% verified even in a headless environment without a Vulkan/DX12 driver.

### 2. Required WGSL Shaders (`crates/zym-gpu/shaders/`)
1. **`fp30_arith.wgsl`** (Included or prepended to arithmetic shaders):
   - Baseline WGSL has NO `u64` and NO `f64`[cite: 1, 5].
   - Implement branchless `add_mod(a, b, p)` and `sub_mod(a, b, p)` using sign-bit mask[cite: 5].
   - Implement `mul_hi_lo_16(a: u32, b: u32) -> vec2<u32>` (4 `u32` 16-bit limb multiplications) and two-multiplication `fourier_reduction(a: u32, b: u32, fp: FourierPrime) -> u32` matching `zym-core::coeff::fp30` bit-for-bit[cite: 5].
2. **`stockham_ntt.wgsl` (`batch_ntt.rs`)**:
   - **Workgroup-Fused Inner Kernel**: For stages where sub-transform size $\le 1024$ (or $2048$), load a contiguous segment into `var<workgroup> smem: array<u32, 2048>` (8 KiB < 16 KiB WebGPU minimum limit) and execute up to 10–11 butterfly stages in shared memory using `workgroupBarrier()` in uniform control flow, reducing global memory traffic by ~80%[cite: 1, 5].
   - **Conflict-Free Transpose Kernel**: Implement 16x16 tiled matrix transpose using `var<workgroup> tile: array<array<u32, 17>, 16>` (+1 padding to eliminate shared memory bank conflicts, `04-cumodp.md` §2.6)[cite: 5].
   - **Outer Butterfly & Twiddle Kernels**: For $N > 2048$, combine outer Stockham stages + pointwise multiplication + $N^{-1}$ scaling into a single command encoder submission[cite: 5].
3. **`poly_mul_radix.wgsl` (`poly_mul.rs`)**:
   - GPU sparse polynomial multiplication over `Fp30` (`O(ℓ_A ℓ_B)` pairs)[cite: 1]:
     - **Kernel 1 (`pair_expand`)**: Thread `(i, j)` computes 64-bit monomial exponent sum `key = vec2<u32>(lo, hi)` (using two `u32` words) and `val = fourier_reduction(coeff_a[i], coeff_b[j], fp)`[cite: 1, 5].
     - **Kernel 2 (`radix_sort`)**: Parallel radix sort over `(key, val)` pairs[cite: 1].
     - **Kernel 3 (`segmented_reduce`)**: Sum `val` modulo `p` for adjacent equal `key`s and compact non-zero terms[cite: 1].
4. **`nmod_gemm.wgsl` (`mat_mod.rs`)**:
   - Batched 3D modular matrix multiplication `(num_primes, M, K) x (num_primes, K, N) -> (num_primes, M, N)` using 16x16 workgroup tiles and delayed modular reduction[cite: 1, 3, 4].
   - Batched Gaussian elimination row-update inner kernel (`row[c] = sub_mod(row[c], mul_mod(factor, piv_row[c]))`) where the matrix stays **resident on the device** across pivot steps (avoiding Alkahest's per-pivot full-matrix D2H/H2D round-trip anti-pattern, `08-alkahest.md` §5.3)[cite: 1, 4, 9].

---

## Part D: Verification & Benchmarks

1. **Re-run `benches/p1_mpoly_mul.rs`**:
   - Show the before/after numbers for 4-variable Fateman $d=10, 15, 20$, confirming `Nmod` is now **faster** than `Coeff8`.
2. **New Tests (`crates/zym-gpu/tests/`)**:
   - **Bit-Exact CPU vs WGSL Equivalence**:
     - Test batched Stockham NTT + inverse NTT for $m \in \{1, 16, 64\}$, $n \in \{256, 1024, 65536\}$ over $p = 469762049$, verifying 100% bit-exact match with `zym-poly::fft::ntt30`[cite: 5].
     - Test GPU sparse polynomial multiplication (`pair_expand -> sort -> reduce`) against CPU Johnson heap multiplication on random sparse polynomials[cite: 1, 3].
     - Test batched modular matrix multiplication and resident LU row-elimination against CPU reference over 8 primes simultaneously[cite: 1, 4].
   - **Buffer Pool Reuse Test**: Run 50 consecutive NTT convolutions and assert that `DeviceBufferPool` allocates 0 new `wgpu::Buffer`s after iteration 1[cite: 5].
3. **`benches/p2_gpu_ntt_radix.rs`**:
   - Benchmark CPU vs GPU batched NTT (`64 x 65536` points), sparse polynomial multiplication, and batched `8 x 256 x 256` modular GEMM[cite: 1].

```

---

把这段指令发给 Agent 后，它会先修复 `Nmod` 在 Fateman $d=20$ 上的性能倒挂和 `Fun` 节点的 16 函数上限，接着把 CPU NTT 和 `zym-gpu` 的四大 WGSL 计算管线全部搭起来。等它跑出新的基准数据发给我，我们再一起验收！