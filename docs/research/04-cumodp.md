# CUMODP 2.0 (2017-05-30) — 有限域 FFT、子结果式链与多变量→一元分解的 CUDA 卸载

> 所有 `path:line` 均相对 `/home/todd/Code/cumodp-2.0`，源码为 C99 / C++（`.cu` 由 nvcc 驱动）。
> 本文只做静态阅读：未修改任何源码、未构建、未运行 GPU。凡源码不能确认处标「未证实」，推断标 `[推断]`。
> 核心问题：CUMODP 把「多元 GCD / 结式」拆成 GPU 上数万个独立一元问题的真实代码路径是什么？哪些留在 CPU？常数与容量上限是多少？对 wgpu 哪些可搬、哪些不可搬？

---

## 0. 结论摘要（TL;DR）

1. **主路径是 30-bit 素域 + 32-bit 有符号字**：`sfixn` = `int`（`include/types.h:45-53`，`LINUXINTEL64` 分支），所有素数字段按有符号 32 位做 `(r>>31)&p` 型无分支归约（`include/defines.h:40-43`，`include/inlines.h:70-92`）。`include/primesFFT.h` 的 512 个素数全部落在 **[790331393, 962396161] ⊂ (2^29, 2^30)**，`v2(p-1) ∈ [15, 23]`（本报告用 Python 对表逐项验证）。因此「30/31-bit 素数」的准确回答是 **30-bit 素数、31-bit 符号位技巧、32-bit 字**。
2. **模乘有两套、且都不是「纯整数 Montgomery」一条路**：普通路径是 **double 倒数商（Barrett 风格浮点技巧）**（`include/inlines.h:96-122`）；FFT 内部另有针对 `p = c·2^n + 1` 的 **两乘法 Montgomery**（`include/montmulmod.h:52-105`，`MontMulMod_OPT2_AS_GENE` 在 `modpn/src/inlineFuncsOld.h:258-292`）。前者依赖 32 位有符号回绕（C 标准 UB，工程上依赖二补数），后者依赖 64 位乘积。
3. **GPU NTT 有三代实现，主路径是批量 Stockham**：①`ct_fft_mont.cu` 的三段张量积 Cooley–Tukey（源码自评 "highly inefficient. Kept as a historical copy"，`src/ct_fft_mont.cu:38-42`，每个 butterfly 现场 `fpow_mod` 算 twiddle，`src/ct_fft_mont.cu:589,693`）；②`stockham.cu`/`stockham_mont.cu` 的单向量 radix-2 Stockham，`2(k-1)+1` 个 kernel（`src/stockham.cu:413-434`）；③`list_stockham.cu` 的批量 `I_m ⊗ DFT_n`（`src/list_stockham.cu:595-630`），这是后文所有多元/结式路径的实际引擎。
4. **批量 Stockham 完全不用共享内存**：2013 年 Mar. 的改动把转置 kernel 的 shared copy 删掉，改为直拷 global（`src/list_stockham.cu:117-150`）。真正用 shared memory 的只有 4 处：`list_fft_kernel` 的 `extern __shared__`（≤ 4096 ints = 16 KiB，`src/ct_fft_mont.cu:411-441`，约束见 `include/ct_fft_mont.h:50-65`）、`transpose_ker` 的 `sfixn block[16][17]`（+1 行 padding 躲 bank conflict，注释自称比 naive 快 11×，`src/fft_aux.cu:382-386,433`）、`listPlainMulGpu` 的 `sM[2*Tmul]` = 2·512 ints = 4 KiB（`src/fastPolyEvaluation.cu:186-201`）、`mul` 的 `sA[1027]`（`src/opt_plain_mul.cu:167`，约束 `Tx*BLOCK ≤ 2^11`，`include/opt_plain_mul.h:48,61-63`）。
5. **block/thread 配置极其保守**：通用 FFT kernel 一律 128 线程（`E_THD=7`，`src/stockham.cu:51-57`，`src/list_stockham.cu:71-76`）；转置 16×16（`src/fft_aux.cu:378-379`）；子结果式 128（`src/subres_p.cu:1063-1075`）；GCD 480（`include/cudaGcd.h:53`）；除法 512（`include/cudaDiv.h:54-62`）；plain mul 512 或 256×4。grid 统一编码为 `bid = (blockIdx.y << 15) + blockIdx.x`，x 维被硬 clamp 到 2^15（`src/list_stockham.cu:284-305`，`src/fft_aux.cu:219-224`）。
6. **多变量→一元有两条路**：Kronecker 展平 `dims[i] = 2^ceil(log2(deg_i+1))`、`KN = ∏ dims`、`KE = Σ es`（`modpn/src/MPMMTS.c:1761-1786`）；若 `KE > p.Npow`（FFT 长度超过素数 2-adic 容量）或 `KN < 4`，改走真多维 FFT（逐维 1-D DFT + 维间显式转置，`modpn/src/MultiDFFT.c:225-320`，`modpn/src/MPMMTS.c:2072-2085`）。规模阈值 `MulCut = 42` 以下走朴素乘法（`modpn/src/MPMMTS.c:29,2181-2195`）。
7. **结式链是「每个求值点一个独立一元问题」的教科书实现**：粗粒度 `coarse_subres_uni_ker` 一个线程跑完一整条 Brown 链，线程数 = 像数 B（`src/subres.cu:399-412`）；工作区 `(dgP+1)·B`，输出 `B·d(d+1)/2`（`src/subres.cu:414-445`）。细粒度把伪除法按 B 个像并行（`list_poly_reduce_ker`，`src/subres_p.cu:404-441`），但**要求所有像的次数模式一致**，否则返回 `CUMODP_SUBRES_NON_REGULAR` 回退粗粒度（`src/subres_p.cu:1104-1106`，另见 `:1155`、`:1193`；`src/scube.cu:700-720`）。
8. **CPU/GPU 切分：GPU 只负责「批量求值 + 每像一元结式链 + 逐系数反 FFT」；多元 GCD / Hensel / 因式分解 / 解的组装全在 CPU modpn**。`src/modpn.cu` 对外只导出 4 类 API：一元 FFT、二元 FFT、一元 FFT 乘法、N=2/3 的结式链与 scube（`src/modpn.cu:181-311`）。一元 GCD 有 GPU 版 `gcdGPU`，但 `GPUsmart` 只在 `100 < deg < 30000` 区间启用它（另有两个无条件走 GPU 的调试入口）（`modpn/src/solve2.c:24-36,1093-1120`）；一元 FFT 乘法只在 `e1 ≥ 16`（65536 点）才上 GPU（`modpn/src/FMUL.c:1944`）。
9. **传输与同步是硬伤**：`src/` 下 114 处 `cudaThreadSynchronize`、254 处 `cudaMemcpy`、275 处 `cudaMalloc`、363 处 `<<<...>>>`（grep 统计）；没有 stream、没有 async copy、没有 kernel 融合。一次 d=59 的二元结式链（B = 8192）约 **82 次启动 + 80 次全同步 + 7 次分配 + 55.3 MiB 一次性 D→H**（按 `src/subres.cu:459-534` 的调用序列逐段统计，见 §5.4）。
10. **历史局限的根因是「稠密 C-Cube」表示**：`preFFTRep` 只存偏次数向量与一块 `∏(deg_i+1)` 的系数缓冲（`modpn/src/Types.h:199-214`），空间与**项数无关**；scube 只支持 `N = 2, 3`（`src/modpn.cu:372`，`modpn/src/IteratedResultant.c:798`）；子结果式链显存 `B·d(d+1)/2`，d=120 时已 907 MiB（本报告按公式计算），超出 2017 年 Kepler GTX 760 的 2 GiB 量级 —— 这正是测试机型号（`new_tests/*/test/testResults/Kepler-GTX_760`）。

---

## 1. 版本、源码地图与依赖

- 版本：`CUMODP 2.0`，`Release Date: 2017.05.30`（`README:1-5`）。`COPYRIGHT`/`gpl.txt` = GPLv3。
- 两个子库：
  - `src/` + `include/`：**CUDA 侧**（`.cu` kernel + host 驱动）。
  - `modpn/`：**CPU 侧**（C-Cube 多元多项式、多维 FFT、Hensel、RegularChains、bivariate solver），本身是 2009 年的 MODPN 库（`modpn/src/MPMMTS.c` 头注释 Copyright 2009）。
- 代码规模（`wc -l`）：

| 区域 | 行数 | 说明 |
| --- | --- | --- |
| `include/*.h`（不含 `.bak.dev` 与 dot 文件） | 6,339 | 大量 `__device__ __host__ __inline__` 实现直接写在头文件里 |
| `src/*.cu` + `src/*.c`（不含 `.bak.dev`、dot 文件） | 21,189 | CUDA kernel 与驱动 |
| `src/BigPrimeFieldFFT_{3,4}/*.cu` | 11,113 | 多字长（8×64 / 16×64 bit）素数域 NTT |
| `modpn/src/*.{c,h}` | 41,859 | CPU 侧多元库（`MPMMTS.c` 5,484 行，`UniHensel.c` 4,397 行，`MapleCConverter.c` 3,902 行） |
| `new_tests/**`（不含 `testResults`） | 4,509 | 每个子系统的可执行测试/基准 |

- 外部依赖：**只有 CUDA toolkit**（`INSTALL:14-42` 只要求 `nvcc`、`CUDA_PATH`、`LD_LIBRARY_PATH`）；测试可选 Maple（`INSTALL:60-66`）与 NTL（`new_tests/GCD/test_gcdNTL.c`）。**没有 GMP/MPFR/FLINT**：大整数全部是 `sfixn`/`ulongfixnum` 机器字（`include/types.h:29-105`）。
- 构建：`src/Makefile` 显式列出 `SOURCES`（`src/Makefile:53-92`），编译为 `libcumodp.so`（`src/Makefile:118-124`）。**注意：`src/subproduct_tree.cu` 不在 `SOURCES` 里**，`src/.list_fft_poly_mul.cu`、`src/.list_naive_poly_mul.cu` 是 dot 文件也不在 —— 三者是死代码（见 §8）。
- 本次实际阅读的文件（行号范围 = 全文或核心段）：

| 主题 | 文件 |
| --- | --- |
| 类型/常数 | `include/types.h:29-148`、`include/defines.h:27-49`、`include/primesFFT.h:27-89` |
| 域算术 | `include/inlines.h:27-560`、`include/montmulmod.h:31-142`、`modpn/src/inlineFuncs.h:70-105`、`modpn/src/inlineFuncsOld.h:240-360`、`modpn/src/FMUL.c:200-240,330-440,860-1000,1460-1520,1920-2000` |
| GPU NTT | `src/ct_fft_mont.cu:1-903`、`src/stockham.cu:1-761`、`src/stockham_mont.cu:25-542`、`src/list_stockham.cu:1-1961`、`src/fft_aux.cu:1-974`、`src/list_pointwise_mul.cu:40-200`、`src/list_inv_stockham.cu`、`src/ct_fft_has_jump.cu:25-120` |
| 子产品树/插值 | `src/subproduct_tree.cu:1-545`、`include/subproduct_tree.h:44-95`、`src/.list_fft_poly_mul.cu:1-250`、`src/fastPolyEvaluation.cu:1-1475`、`src/fastPolyInterpolation.cu:1-975`、`include/fastPolyEvaluation.h:25-72` |
| 结式链 | `src/subres.cu:1-613`、`src/subres_p.cu:1-1528`、`include/subres.h:27-90` |
| scube / 接口 | `src/scube.cu:1-1141`、`include/scube.h:41-256`、`src/modpn.cu:1-452`、`include/cumodp.h` |
| 一元 GCD/除法 | `src/cudaGcd.cu:25-605`、`include/cudaGcd.h:41-60`、`src/cudaDiv.cu:25-421`、`include/cudaDiv.h:41-70`、`src/naive_poly_mul.cu`、`src/opt_plain_mul.cu:160-250`、`include/opt_plain_mul.h:30-62` |
| 行列式 | `src/condensationFiniteField.cu:25-349`、`include/condensationFiniteField.h:25-90`、`src/condensationReal.cu:25-160`、`new_tests/DeterminantFiniteField/test_determinantFF.cu` |
| 多元/CPU 侧 | `modpn/src/Types.h:170-460,660-910`、`modpn/src/MultiDFFT.c:1-702`、`modpn/src/MPMMTS.c:25-2200,1730-1900,2030-2270`、`modpn/src/CONSTANTS.c:25-90`、`modpn/src/FINTERP.c:1780-1900`、`modpn/src/IteratedResultant.c:20-100,620-900,1260-1360`、`modpn/src/solve2.c:20-60,340-400,780-1130,2430-2700`、`modpn/src/bivariateSolver.c`、`new_tests/bivariateSolver/*` |
| CRT/Taylor（副产品） | `src/taylor_shift*.cu`、`src/ts_chinese_remainder.cu:25-260`、`include/taylor_shift_conf.h:27-60` |
| 多字长素数 NTT | `include/BigPrimeFieldFFT_{3,4}/bigPrimeField_P{3,4}.h` |

---

## 2. 字节级内存布局

### 2.1 标量与 Fourier 素数结构

```text
sfixn        (include/types.h:45-53, LINUXINTEL64)      4 bytes
bit 31                              0
+------------------------------------+
|  int32_t  (signed, 二补数)          |   域元素 ∈ [0,p), p < 2^30
+------------------------------------+

ulongfixnum  = long / uint64                             8 bytes   (include/types.h:48,50)

fprime_t     (include/types.h:110-118)                 24 bytes, align 4, 无 padding
+--------+--------+--------+--------+--------+--------+
|   p    |   c    |  npow  |  rpow  |   r    | rnpow  |   6 × int32
+--------+--------+--------+--------+--------+--------+
  p     : 素数
  c     : (p-1) >> npow        (奇数部分)
  npow  : v2(p-1)              (2-adic 容量，决定最大 FFT 长度 2^npow)
  rpow  : ceiling_log2(p)      (最小 2 的幂 > p)
  r     : 2^rpow mod p         (Montgomery 表示中的 "1")
  rnpow : rpow - npow
```

`p = 469762049 = 7·2^26 + 1` 的具体取值（由 `init_fourier_prime` 的公式 `include/inlines.h:493-504` 手算，并用 Python 校验）：

```text
p=469762049  npow=26  c=7  rpow=29  r=67108863 (=2^29-p)  rnpow=3
```

对应的 CPU 侧 `MONTP_OPT2_AS_GENE`（`modpn/src/Types.h:426-441`）是 **14 个 sfixn 字段 = 56 bytes**，另存：

```text
Base_Rpow = 32 - Rpow = 3      Base_Npow = 32 - Npow = 6
c_sft     = c << Npow = 7<<26 = 469762048 = p-1
N2_Rpow   = 2·Npow - Rpow = 23 Rmask = 2^29-1   R_Nmask = 2^3-1
c_pow     = 唯一使 2^c_pow+1 == c 的值，否则 0（对 c=7 无解 → 0）
Max_Root  = 2-Sylow 的生成元
R2BRsft   = (R^2 mod p) << Base_Rpow
```

源码：`modpn/src/FMUL.c:211-233`。

### 2.2 系数 `sfixn` 的三种「语义状态」（同一个 32-bit 字）

```text
normal:         [ 0 .. p )                          p < 2^30
Montgomery:     [ 0 .. p )  表示 a·R mod p，R = 2^rpow
pre-shifted:    [ 0 .. p·2^Base_Rpow ) = [0, 2^32)   b <<= Base_Rpow（CPU GENE 路径）
```

CPU 的 `MontMulMod_OPT2_AS_GENE` 约定**第二个操作数已经左移 `Base_Rpow`**（`modpn/src/inlineFuncsOld.h:258-268`），乘法内部用 `MulHiLoUnsigned` 取 64 位高低半，这是「省一次 64→32 截断」的技巧。

### 2.3 C-Cube（`preFFTRep`）——多元多项式的唯一编码

```text
preFFTRep  (modpn/src/Types.h:199-214)   LP64: 72 bytes
+------+------+--------+------+-------+------+-------+------+------+------+-------+--------+
|  N   | defN |bufSizs | cuts | accum | size |datasize|defSize|offset| data |tmpData|defData |
| int  | int  | sfixn* |sfixn*| sfixn*| int  |  int   |  int  | int  |sfixn*| sfixn*| sfixn* |
+------+------+--------+------+-------+------+-------+------+------+------+-------+--------+
   4      4       8       8       8      4      4        4      4      8      8       8

SIZ(poly) = ∏_{i=1..N} (BUSSZI(poly,i) + 1)        modpn/src/MPMMTS.c:1845-1860
accum[i]  = ∏_{j<i} (BUSSZI(j)+1)                  (行主序步长)
```

**关键事实：`size` 是偏次数的乘积，与稀疏度（项数）无关。** 这就是「稀疏多项式无法处理」的结构性原因（§4.4 再展开）。

### 2.4 `KroFFTRep`（Kronecker 展平的元数据）

```text
KroFFTRep (modpn/src/Types.h:289-300)   LP64: 64 bytes
N, M, es*, dims*, size, Defsize, accum*, datas**, KN, KE, KrootsPtr
        dims[i] = 2^{es[i]} = 2^{ceil(log2(resDeg_i+1))}
        SIZ = ∏ dims[i]   (= 展平后一维数组长度)
        KN  = ∏ dims[i]   (= 一元 FFT 长度)
        KE  = Σ  es[i]    (= log2 KN)
```

`InitKroFFTRep` 逐行构造：`modpn/src/MPMMTS.c:1761-1786`。

### 2.5 GPU 侧 scube 数据布局（子结果式链的转置存储）

`include/scube.h:41-75` 定义了两种布局；`src/scube.cu:132-150` 给出寻址公式：

```text
FINE   (次数模式在所有像上一致的紧凑布局)
  S = [ S_{w-1} | S_{w-2} | ... | S_0 ]，S_i 有 i+1 个分量，按「像」连续：
  addr(i,j; image) = B · (2w + i + 2)(w - i - 1)/2 + j + image·(i+1)

COARSE (退化布局，每个 S_i 固定 w 个槽)
  addr(i,j; image) = image · w(w+1)/2 + (2w + i + 2)(w - i - 1)/2 + j
```

ASCII（w = 4，B 个像；每格是一个 32-bit 系数）：

```text
FINE 布局下「一个像」的切片（i = 子结果式下标，j = 系数下标）:
   i=3: S30 S31 S32 S33       <- 4 个连续
   i=2: S20 S21 S22
   i=1: S10 S11
   i=0: S00                   <- 紧接着下一个像的 S30

整个 device 缓冲:  [image 0 的全部 S_i][image 1 的全部 S_i]...[image B-1]
总大小 = B · w(w+1)/2 words                          include/scube.h:156
```

插值一个系数 = 取出跨 B 个像的**一路同位置切片**（stride = i+1 或 w(w+1)/2），做一次长度 B 的逆 FFT：

```text
X[image] = S(i,j; image)                  extract_item_ker   src/scube.cu:988-1019
   |  inverse_stockham_dev(B, invW)       src/stockham.cu:462-477
   v
cf[0..B)  = 该系数的多项式（D→H 一次 B words）
```

### 2.6 共享内存布局（逐处给出）

| 位置 | 声明 | 大小 | 冲突处理 |
| --- | --- | --- | --- |
| `list_fft_kernel` (`src/ct_fft_mont.cu:410-441`) | `extern __shared__ sfixn W[]` | `nThread·m·4 B ≤ 2^12·4 = 16 KiB` | 装载用 `W[tid + i·nThread] = AA[tid + i·nThread]`（合并 global 访问）；[推断] 之后每线程读 `W + tid·m` 的连续 m 块，m=16/64 时会形成 8/16-way bank conflict，源码只声称 global 合并（`:421,435`），未处理 shared 冲突 |
| `transpose_ker` (`src/fft_aux.cu:430-453`) | `sfixn block[16][16+1]` | 17·16·4 = 1,088 B | **+1 行 padding** 躲列访问冲突；注释称 "up to 11x faster than the naive kernel"（`:383-384`） |
| `listPlainMulGpu` (`src/fastPolyEvaluation.cu:198-201`) | `sfixn sM[2*Tmul]` | 2·512·4 = 4 KiB | 每个乘法占固定 `4·length_poly-1` slot（`:187-195`），slot 间隔本身即 padding |
| `mul` (`src/opt_plain_mul.cu:165-170`) | `sfixn sA[T]; sfixn sB[BLOCK]` | T=256·4+3=1027 ints ≈ 4.1 KiB | 约束 `Tx·BLOCK ≤ 2^11`（`include/opt_plain_mul.h:48,61-63`） |
| `gcdGPU` (`src/cudaGcd.cu:212-215`) | `sA[3T], sB[3T], sAcommon[T], sBcommon[T]` | 8·480·4 = **15,360 B** | 刚好卡在 16 KiB 静态上限内；T=480 |
| `divGPU` (`src/cudaDiv.cu:161-166`) | `sA[t*s], sB[s+t*s], sAcommon[s], sBcommon[s]` | (1024+1536+512+512)·4 = **14,336 B** | T=512, s=512, t=2 |

`list_fft_kernel` 的装载代码与其后的向量切分（`src/ct_fft_mont.cu:422-431`）：

```text
for i in 0..m-1:  W[tid + i·nThread] = AA[tid + i·nThread]   // 合并访问；整体是恒等拷贝
gsnn_fft_ip(m, log2 m, W + tid·m, p, wm)                     // 每线程一个连续 m 块
```

### 2.7 一个常被忽略的布局事实：多次调用会重新上传常量内存

`__constant__` 变量（`src/ct_fft_mont.cu:47` 的 `fp`、`src/stockham_mont.cu:46` 的 `fp_d`、`src/list_stockham.cu:78-84` 的 `delta/deltaLow/halfn`）**每次调用都重新 `cudaMemcpyToSymbol`**（`src/list_stockham.cu:606-620`，`src/ct_fft_mont.cu:52-54`）。常量内存写入是设备级同步点，且这些变量实际上被当作「全局可变状态」使用（§3.3）。

---

## 3. 生命周期、不可变性与并发

### 3.1 分配策略：每次调用 malloc/free，无池化、无 arena

- 每个 API 调用都现做 `cudaMalloc`：`data_shuffle` 每次分配 `n·4 B` 临时区（`src/ct_fft_mont.cu:323-339`）；`list_stockham_dev` 每次分配 `m·n·4 B`（`src/list_stockham.cu:601`）；`stockham_dev` 每次分配 `Y_d`（`n·4 B`）与 `W_d`（`n/2·4 B`，`src/stockham.cu:417-421`）。
- 失败处理不一致：`coarse_subres_uni_dev` 检查 `cudaMalloc` 返回值并返回 `false`（`src/subres.cu:428-433`），而 `list_fft`/`list_butterfly` 完全不检查（`src/ct_fft_mont.cu:721,761`）。`src/modpn.cu:111-123 can_call_fftmul_uni` 与 `:139-173` 是唯一在**调用前**用 `totalGlobalMem` 预判的地方。
- 统计（`src/` 全目录 grep，不含 `.bak.dev` 与 dot 文件）：`cudaMalloc` 275 处、`cudaFree` 245 处、`cudaMemcpy` 254 处、`cudaThreadSynchronize` 114 处、`<<<>>>` 363 处。

### 3.2 生命周期：device 缓冲在函数栈上分配、函数返回即释放

典型形态（`src/subres.cu:459-534`，二元结式链）：

```text
cudaMalloc W        (2^{b-1} words, 根幂)
cudaMalloc P_d, P2_d (B·npy words each)
... 计算 ...
cudaFree(P2_d)
cudaMalloc Q_d, Q2_d (B·nqy words each)
...
cudaMalloc Sd        (B·d(d+1)/2 words)   <-- 峰值显存的主要项
cudaMemcpy(S, Sd, ...)                    <-- 一次性回传
cudaFree(P_d); cudaFree(Q_d); cudaFree(Sd)
```

即：所有中间结果要么回传主机，要么在同一函数内释放。**没有跨调用的 device 驻留**，唯一例外是 `scube_t`（`include/scube.h:77-125`）——它把 cube 常驻显存并在析构时释放（`include/scube.h:119-125`）。

### 3.3 并发与线程安全

- **全部是全局可变状态**：`__constant__ fprime_t fp`（`src/ct_fft_mont.cu:47`）、`delta/deltaLow/halfn`（`src/list_stockham.cu:78-84`）、`float detFFtime`（`include/condensationFiniteField.h:39`；定义为 `float detFFtime;` 在头文件里 → 每个 TU 一份，ODR 可疑）、`sfixn CUDA_TAG = 1`（`modpn/src/CONSTANTS.c:49`）、`PrimeError`/`Interrupted`（`modpn/src/MultiDFFT.c:202,240`，被内层递归读取）。
- 因此**库整体不可多线程调用**：两个线程同时调用 `list_stockham_dev` 会在 `cudaMemcpyToSymbol(delta, ...)` 上互相覆盖。源码没有任何锁、没有 per-thread context，`src/modpn.cu` 只支持 device 0（`src/modpn.cu:71-86` 注释 `// only support a single cuda device, device 0`）。
- 唯一的「容器」是 `scube_t::coeffs`（`std::map<pair<int,int>, const sfixn*>`，`include/scube.h:81-84`）作为插值缓存，无淘汰（`src/scube.cu:1062-1077`），因此同一系数只插值一次；但它也不是线程安全的。
- `polyBothInHostDev`（`modpn/src/Types.h:262-275`）设计了 host/device 双份与 `status` 脏标记，注释明说「As of today April 9, 2013, all polynomials are stored on CPU. So `polyInCuda *polyDev` is unused, we keep this pointer for future implementation.」（`modpn/src/Types.h:252-261`）——**驻留优化从未实现**。

---

## 4. 规范化与核心算法

### 4.0 规范化：本库没有「规范形式」

- **没有排序、没有去重、没有哈希驻留**：C-Cube 是稠密系数数组，零也是数据（`modpn/src/Types.h:199-214`）。多项式「相等」= 逐系数相减/比较，O(n) 且不建索引（`src/fft_aux.cu:825-832` 的 `is_the_same_poly_host`）。
- **次数是惰性收缩的**：`shrinkDeg(deg, poly, coefSiz)`（`modpn/src/utilityFunctions.h:189-199`）与 `shrinkDegUni`（`:220-227`）、GPU 侧 `shrink_deg_uni`（`include/unipoly.h:103`）只是从高往低跳过零首项，不改变数据布局；因此同一个多项式可以有两种「名义次数」。
- **首一化只在两个地方出现**：一元 GCD 的 `optionNormalize`（`src/cudaGcd.cu:405,540-560`，把结果除首项）与结式链的 Brown 归一化步骤（`src/subres.cu:311-320` 的 `scalar_mul(c, B, C)`）。其余路径不做 monic 规约。
- 全库唯一的哈希表是 `modpn/src/HashTable.h:66-73`（服务于 regular chain），`scube_t` 用的是**有序** `std::map`（`include/scube.h:83`）。所以没有 hash consing、没有 interning —— 这正是 Zym 可以引入扁平 Arena + 全局驻留的地方。

### 4.1 域算术（三条实现，全部无分支）

**加减**（`include/inlines.h:70-92`）：利用 `(r>>31)&p` 把负值补回 p。

```text
add_mod(a,b,p):  r = a+b; r -= p; r += (r>>31)&p; return r        # 2 add + 1 shr + 1 and
sub_mod(a,b,p):  r = a-b;        r += (r>>31)&p; return r
```

**double 倒数乘法**（`include/inlines.h:96-122`，GPU/CPU 通用，最常用）：

```text
mul_mod(a,b,p,ninv):                      # a,b ∈ [0,p), p < 2^30
    q   = (sfixn)( (double)a * (double)b * ninv )     # 截断取 floor 的近似
    res = a*b - q*p                                   # 32-bit 回绕，真实值 ∈ (-p, 2p)
    res += (res>>31)&p; res -= p; res += (res>>31)&p  # 两次条件修正
    return res
```

复杂度 1 次 double 乘 + 1 次 32×32 乘；**精度论证**：`a·b < 2^60`，double 相对误差 2^-53，商误差 < 2^-53·2^60/2^29 < 2^-22，故截断最多差 1，两次修正足以归一到 `[0,p)`。`a*b` 与 `q*p` 各自回绕但差值落在 int32 可表示区间内，因此**依赖二补数回绕**（`sfixn` = `int`，`include/types.h:47`）——C 标准 UB，Rust 侧必须写成 `wrapping_mul`。

**两乘法 Montgomery（Fourier 素数专用）**（`include/montmulmod.h:52-105`）：

```text
mul_hi_lo(h,l,k):        # 32×32→64，拆成 (x·y >> k, (x·y) & (2^k-1))
    pd = (u64)(u32)h * (u64)(u32)l
    h  = (s32)(pd >> k)
    l  = (s32)((u32)pd << (32-k) >> (32-k))

fourier_reduction(a,b,fp):       # 返回 a·b·R^{-1} mod p，R = 2^rpow
    (q1, r1) = mul_hi_lo(a, b, fp->rpow)         # q1 = ab quo R, r1 = ab mod R
    (q2, r2) = mul_hi_lo(r1, p-1, fp->rpow)      # 用 -1 mod p 的表示做第二次乘
    t    = q1 - q2
    x    = ((u32)r2 >> fp->rnpow) * fp->c        # 高位乘 c，低位右移 → q3
    t   += x
    t   += (t>>31) & p; t -= p; t += (t>>31) & p # (-p,2p) → [0,p)
```

成本：**2 次 64-bit 乘法 + 1 次 32-bit 乘法**，比 double 版多了 64-bit 乘，但不需要 double、也不需要预先算 `1/p`。`frep`/`inv_frep` 用 `mul_mod` 做 `a·r mod p` / `fourier_reduction(a,1)` 互转（`include/montmulmod.h:107-120`）。
CPU 侧的 `MontMulMod_OPT2_AS_GENE`（`modpn/src/inlineFuncsOld.h:258-292`）是同一技巧的预左移版本：`b` 已 `<< Base_Rpow`，内部 `q2 = c<<Npow`，`(u32)q2 >> Base_Npow` 后乘 `c`，最后同样两次条件修正。

**幂**：`fpow_mod`（`include/montmulmod.h:131-140`）在 Montgomery 表示下平方法；`pow_mod`（`include/inlines.h:182-221`）在普通表示下用 `mul_mod`。二者都是 O(log e) 次乘法。

### 4.2 批量 Stockham radix-2（后文所有多元路径的引擎）

数学分解（`src/stockham.cu:41-46`，`src/list_stockham.cu:57-63`）：

```text
I_m ⊗ DFT_n = ∏_{i=0}^{k-1}
      (I_m ⊗ DFT_2 ⊗ I_{2^{k-1}})
      (I_m ⊗ D_{2, 2^{k-i-1}} ⊗ I_{2^i})
      (I_m ⊗ L_2^{2^{k-i}} ⊗ I_{2^i})          n = 2^k
```

驱动伪代码（`src/list_stockham.cu:595-630`，`src/stockham.cu:413-453` 是 m=1 的特例）：

```text
list_stockham_dev(X, m, k, W, p):            # X: m 个长度 n=2^k 的向量，原地
    Y = cudaMalloc(m << k)
    memcpyToSymbol(delta, deltaLow, halfn)   # 3 次常量上传（全局状态！）
    list_butterfly_dev(Y, X, m, k, p)        # 第 0 级: I_m ⊗ DFT2 ⊗ I_{n/2}
    for i = k-2 downto 0:
        list_stride_transpose2_dev(X, Y, m, k, i)    # I_m ⊗ L_2^{2^{k-i}} ⊗ I_{2^i}
        list_stride_twiddle2_dev  (X, W, m, k, i, p) # I_m ⊗ D_{2,2^{k-i-1}} ⊗ I_{2^i}
        list_butterfly_dev(Y, X, m, k, p)            # I_m ⊗ DFT2 ⊗ I_{n/2}
    cudaMemcpy(X, Y, m·n, D2D)
    cudaFree(Y)
```

- **每个 stage 是 3 次 kernel launch，每次 launch 后一个 `cudaThreadSynchronize`**（`src/list_stockham.cu:302,481,571` 各自带同步）。总 launch = `3(k-1) + 1`。
- 每个 stage 读写整块 `m·n` 数据：transpose 读+写、twiddle 读+写、butterfly 读+写 ⇒ **每 stage 6·m·n 个 32-bit 访存**，总计约 `6(k-1)·m·n` word 的 global 流量 `[推断，由 3 个 kernel 的逐元素读写得出]`。
- thread 与数据的映射：128 线程处理 128 个连续元素，`bid = (blockIdx.y<<15)+blockIdx.x`，block 数 `m·2^{k-7}`，x 维 clamp 到 2^15（`src/list_stockham.cu:567-578`）。
- twiddle 用 `mul_mod(..., pinv)`（double 版，`src/list_stockham.cu:400,457`），butterfly 只用 `add_mod/sub_mod`（`src/list_stockham.cu:549-550`）。`W` 是长度 `n/2` 的预计算根幂表（`src/fft_aux.cu:87-132`）。

复杂度：`m·n·k/2` 个 butterfly（每个 1 乘 3 加减），即 **O(m n log n)** 次域运算；global 流量 **O(m n log n)**。

`list_stockham_dev` 的 m 可以不是 2 的幂（`src/list_stockham.cu:592` 注释 `:::Warning::: m could be a non-power of 2`），因为 m 只影响外层循环次数；真正要求 2 的幂的是 n。

### 4.3 Cooley–Tukey 三段张量积（历史实现，但对 wgpu 最有参考价值）

`src/ct_fft_mont.cu` 把一个 n-FFT 拆成三段，中间 m = 2^ell 的基 DFT 放在共享内存里做：

```text
tensor_mont_fft(n, k, A, wn, p, plan):                    src/ct_fft_mont.cu:804-821
    init_fourier_prime + cudaMemcpyToSymbol(fp)
    P0: data_shuffle(k, ell, A)        # (k-ell) 次 list_transpose2（每个都是 global→global）
    P1: list_fft(k, A, wn, p, nThread, ell)   # 每线程在 shared 里做一次 DFT_m
    P2: list_butterfly(k, ell, A, wn, p)      # (k-ell) 级 butterfly，on-the-fly twiddle
```

- P0 的 `list_transpose2`：`n` 个元素视为 `m` 个 `h×2` 矩阵转置，`128` 线程/块，`__shared__ sfixn block[256]`，`nBlock = n/256`（`src/ct_fft_mont.cu:265-292,142-169`）；`h > 128` 时切到 kernel_b（多块处理一个矩阵，`src/ct_fft_mont.cu:196-245`）。
- P1 的 `list_fft_kernel`：**唯一的动态共享内存**，`extern __shared__ sfixn W[]`，每线程 `gsnn_fft_ip(m, log2 m, W + tid*m, p, wm)`（`src/ct_fft_mont.cu:411-441`）。`gsnn_fft_ip` = Gentleman–Sande 原地 + bit-reversal（`include/inlines.h:520-558`）。
- P2 的 `list_butterfly_kernel_a/b`：**每个线程用 `fpow_mod(wi, rval, &fp)` 现算 twiddle**（`src/ct_fft_mont.cu:589,693`），即每 butterfly 额外 O(log n) 次 Montgomery 乘 → 总计 **O(n log² n)** 次乘法。这就是源码自评 inefficient 的量化原因。
- `plan` 的合法性被硬编码为 6 条（`include/ct_fft_mont.h:50-65`）：

```text
n 是 2 的幂; n ≥ 256; nThread ≤ 512; m ≥ 2^4;
n ≥ nThread·m;  nThread·m ≤ 4096;  nThread·18 ≤ 8192 (寄存器约束)
默认: nThread = 16, ell = 4  (include/ct_fft_mont.h:45-48)
```

### 4.4 多变量 → 一元

**Kronecker 展平**（`modpn/src/MPMMTS.c:1761-1786`）：

```text
InitKroFFTRep(kPtr, resDgs, N, M, pPtr):
    for j = 1..N:
        ES[j]   = ceil_log2(resDgs[j] + 1)
        DIMS[j] = 1 << ES[j]
        SIZ    *= DIMS[j]
        CUM[j]  = ∏_{t<j} DIMS[t]
    KN = ∏ DIMS[j];  KE = Σ ES[j]
```

`fromtofftRepMultiD`（`modpn/src/MultiDFFT.c:188-210`）按 `(ccum, rccum)` 两组 stride 做递归拷贝，把 C-Cube 的行主序压成 `KN` 长的一维数组；乘积后再反向 `fromtofftRepMultiD` 把一维数组还原成 cube（`modpn/src/MPMMTS.c:2085,2097`）。

**两条路的决策**（`modpn/src/MPMMTS.c:2067-2129`）：

```text
mulPoly_FFT(...):
    switcher = (KE > pPtr->Npow)                  # FFT 长度超过素数的 2-adic 容量
    fromtofftRepMultiD(P -> datas0); fromtofftRepMultiD(Q -> datas1)
    if switcher or KN < 4:  fftMultiD_test(...)   # 真多维 FFT
    else:                   EX_KN_Mont_FFTMul_OPT2_AS_GENE_1(KN, KE, ..., kdg1, kdg2)
                            # 一元 FFT，长度 KN
    fromtofftRepMultiD(datas0 -> R)
```

真多维 FFT（`modpn/src/MultiDFFT.c:225-320`）的结构是「逐维 1-D DFT + 维间显式转置」：

```text
for i = 1..N:
    multi_mat_transpose(N, n, i, dims, coeffs)      # 把第 i 维转到最内层
    for j = 0; j < n; j += dims[i]:
        EX_Mont_DFT_OPT2_AS_GENE_1(dims[i], es[i], roots, coeffs+j)
    swap(dims[1], dims[i])
PairwiseMul(n, coeffs1, coeffs2)
（逆变换同上，顺序相反）
```

**为什么「不能处理稀疏」——三条独立证据**：

1. 数据结构：`getDenseSiz` 直接返回 `(deg+1)·CUMI`，只看偏次数（`modpn/src/MPMMTS.c:82-96`），从不看支撑集；`SIZ(poly) = ∏(deg_i+1)`（`modpn/src/MPMMTS.c:1845-1860`）。一个 `x^100 + 1` 的二元多项式占 `101·1 = 101` 个 word，但 `x^100·y^100 + 1` 占 `101·101 = 10201` 个，几乎全是 0。
2. 乘法路径：即使 `MulCut=42` 以下走 `plainMultiDMul`，它也是三层嵌套遍历**全部** `(deg_i+1)` 组合（`modpn/src/MultiDFFT.c:88-110` 的 `decomposePoly/decomposePoly2`），没有跳零分支。
3. 完全没有稀疏表示：全库唯一和 sparse 有关的代码是测试用的 `randomSparsePoly`（`modpn/src/MPMMTS.c:1578`）和 Maple 导出用的 `DensePoly2SparseMonos`（`modpn/src/MapleCConverter.c:331-361`）——都是把稠密数据**导出成**稀疏项列表，反向 import 不存在。

**固定变量数**：`scube_t` 的构造函数只接受 N=2 或 N=3（`src/modpn.cu:372` 的 `assert(N == 2 || N == 3)`，`src/scube.cu:111` 的 `init3`），`CUFFT` 结式链入口直接 `if (N != 2 && N != 3) return NULL;`（`modpn/src/IteratedResultant.c:797-798`）。

### 4.5 子产品树（subproduct tree）与求值/插值

结构：k 个点 → 深度 k-1 的完全二叉树，层 i 有 `2^{k-i}` 个次数 `2^{i-1}` 的多项式。层大小与总大小（`include/subproduct_tree.h:51-70`）：

```text
get_subtree_size(k)  = Σ_{i=1}^{k-1} (2^{i-1}+1)·2^{k-i}     ≈ (k-1)·2^k
get_layer_size(k,i)  = (2^{i-1}+1)·2^{k-i}
get_polylength(i)    = 2^{i-1}+1
```

Python 计算的实际占用：

```text
k=10  n=1024     treesize=5,630        (5.5 n)   0.02 MiB
k=16  n=65536    treesize=557,054      (8.5 n)   2.1  MiB
k=20  n=1048576  treesize=11,010,046   (10.5 n)  42.0 MiB
k=24  n=16777216 treesize=209,715,198  (12.5 n)  800  MiB
```

构建：逐层两两相乘，`length_poly ≤ 2^8` 用朴素/共享内存乘法，否则用 FFT（`src/subproduct_tree.cu:69-116`）。FFT 分支把**整层**打包成一个扁平数组，用一次 `list_stockham_dev` 批量做 `2^{k-i-1}` 次乘法（`src/.list_fft_poly_mul.cu:124-162`）——但该文件是死代码（§8）。

当前编译进库的实现在 `src/fastPolyEvaluation.cu` / `src/fastPolyInterpolation.cu`：

- `MAX_LEVEL 27`（`include/fastPolyEvaluation.h:45`）→ 点数上限 `2^27 = 134M`（实际受显存限制远小于此）。
- `Tmax = 512, Tinv = 16, Tdiv = 128, Tmul = 512`（`include/fastPolyEvaluation.h:55-58`）。
- `plainMulLimit = 8`：第 8 层以下用朴素乘法，以上用 FFT（`include/fastPolyEvaluation.h:64-71`）。
- 求值 = 子产品树 + 逐层「除以子产品树」的余数下降（`src/fastPolyEvaluation.cu:930`（`listPlainCudaDiv`）与 `:1053`（`PlainCudaDiv`））；插值 = 导数 + 部分分式 + 逐层上推（`src/fastPolyInterpolation.cu:341-560` 的 `computeC/derivate/addToLeading/pointwiseMulHalf`）。
- 全局共享内存限制写在代码里：`__shared__ sfixn shared[2 * Tmul]`（`src/fastPolyInterpolation.cu:247`），且 `Tmul >= 2*polyLength`（`:232`）。

### 4.6 子结果式链（Brown 算法）：粗粒度 = 一像一线程

Brown 算法伪代码（源码以 Maple 语法写在 `src/subres.cu:64-97`），C++ 设备实现（`src/subres.cu:271-330`）：

```text
subres_chain_uni_tri(S, dgP, P, dgQ, Q, p, pinv, W):
    s = lc(Q)^(dgP-dgQ);  w = dgQ
    A = Q; d = dgQ
    B = S;  negate_prem_poly_uni(dgP, P, dgQ, Q, B)     # B = prem(P, -Q)
    e = shrink_deg_uni(w-1, B)
    loop:
        if e == 0 and B[0] == 0: return
        delta = d - e
        if delta > 1:
            c = (B[e]/s)^(delta-1)
            C = S + (w+e+2)(w-e-1)/2 ; scalar_mul(c, B, C)   # S_e
        else: C = B
        if e == 0: return
        T = S + (w+e+1)(w-e)/2 ; negate_prem_poly_uni(d, A, e, B, T)   # S_{e-1}
        c = 1/(s^delta · A[d]) ; scalar_mul_ip(c, T)
        A = C; d = e; s = C[e]; B = T; e = shrink_deg_uni(e-1, T)
```

单像复杂度：`d` 次伪除法，第 j 次 O(j²) 次域运算 ⇒ **O(d³)**；空间 `d(d+1)/2`。

**粗粒度并行**（`src/subres.cu:399-445`）：

```text
__global__ void coarse_subres_uni_ker(S, sz, dgP, P, dgQ, Q, p, pinv, W)
{
    tid = (blockIdx.y<<15 + blockIdx.x)*blockDim.x + threadIdx.x;   // 一个线程 = 一个求值像
    subres_chain_uni_tri(S + tid*sz, dgP, P + tid*(dgP+1), dgQ, Q + tid*(dgQ+1), p, pinv,
                         W + tid*(dgP+1));
}
```

- 线程数 = B（像数），`nthds = 128`，`nBlks = B/128`（`:414-445`）。
- 每线程工作区 `dgP+1` 个 word，总计 `(dgP+1)·B`（`:428-433`）。
- 输出每线程 `sz = dQ(dQ+1)/2` 个 word，总计 `B·sz`。
- **这就是「把多变量 GCD/结式拆成成千上万个独立一元问题」的实现位置**：B 个像彼此零依赖，粒度 = 一条完整 Brown 链（O(d³)），同步 = 每像一次 kernel launch 的边界。

`grep` 证据：`src/subres_p.cu:29-36` 明确讨论了这个粒度选择：

> "it is bad to let one thread compute a subresultant chain independently, due to the unflavored data access pattern. Threads inside a thread block should be working cooperatively on the same subresultant chain."

因此有了第二种实现。

### 4.7 细粒度：把伪除法本身按像并行

核心 kernel（`src/subres_p.cu:404-441`）：

```text
__global__ void list_poly_reduce_ker(LH, dF, LF, dG, LG, p, pinv)
{
    tid = (blockIdx.x + (blockIdx.y<<10))*blockDim.x + threadIdx.x;  // (像, 系数) 展开成一维
    qtid = tid / dF;      // 哪个像
    rtid = tid % dF;      // 哪个系数
    a = F[dF]; b = G[dG];                 // 首项系数
    u = F[rtid]; v = (rtid>=dgap ? G[rtid-dgap] : 0);
    H[rtid] = a*v - u*b                    // 每个 (像,系数) 独立，无分支
}
```

驱动（`src/subres_p.cu:1063-1237`）：

```text
fine_subres_uni_dev(S, Bd, dgP, LP, dgQ, LQ, p):
    buffer = cudaMalloc(2·Bd·dgP + Bd + 1)         # 双缓冲 + 度数向量 + 标志
    list_neg_prem_dev(Bd, S, dgP, LP, dgQ, LQ)     # 第一个子结果式
    ldeg = 每个像的次数; has_same_val_dev -> 一致性标志
    if 不一致: return CUMODP_SUBRES_NON_REGULAR
    e = get_dev_val(ldeg)                         # 公共次数（一个 D→H 标量！）
    if e == -1: return SUCCESS                    # 全是零
    if d > e+1: list_def_to_reg_subres2_dev(...)  # 补出退化位置的 S_e
    LT = S 尾部; list_next_subres_dev(...)        # 算 S_{e-1}
    loop:
        ldeg = ...; has_same_val_dev; if 不一致 return NON_REGULAR
        e = get_dev_val(ldeg)                     # 每个子结果式一次 D→H 标量
        ...
```

`list_next_subres_dev`（`:1029-1050`）的循环体是 `for i = d-1 downto e: list_poly_reduce_defective_dev(...)`，**每次循环一个 kernel launch**。因此：

- 依赖链长度 = `Σ_{e=d..1}(d-e) ≈ d²/2` 个串行 kernel；
- 每个 kernel 的并行度 = `B·d` 个独立线程；
- 总工作量 `O(B·d²)`，总 launch `O(d²)`。
- 每个子结果式之后要读回一个标量判断次数（`get_dev_val`，`:1037` 附近的 `cudaMemcpy`），即 **O(d) 次额外 D→H 小拷贝 + 全同步**。

一致性要求是硬约束：只要某个像的子结果式次数与其他像不同（即退化），整条 fine 路径作废，必须回退 coarse。`src/scube.cu:700-720` 处理这次回退。

### 4.8 三元情形

两个求值维 → `Bx·By` 个像，`sz` 同，只是求值用 2-D FFT：

```text
expand_to_list_fft2_dev(npz, bx, by, P2_d, npx, npy, P_d)     src/fft_aux.cu:708-747
list_bivariate_stockham_dev(P2_d, npz, bx, Wx, by, Wy, p)      src/list_stockham.cu:1803-1852
transpose_dev(P_d, P2_d, Bx*By, npz)                          src/fft_aux.cu:552-596
coarse_subres_uni_dev(Sd, Bx*By, ...)                          src/subres.cu:580-608
```

`list_bivariate_stockham_dev` = 先对最内层做 `list_stockham_dev(..., m=2^em, k=en)`，再对第二维做 `ext_stockham_dev`（`src/list_stockham.cu:1161-1205` 的 `bivariate_stockham_dev` 是 m=1 版本）。

### 4.9 二元求解器（bivariate solver）

文档串直接引用论文（`modpn/src/solve2.c:2455-2474`）：

> "For Details, please see Marc Moreno Maza and Wei Pan, Solving Bivariate Polynomial Systems on a GPU, J. Phys.: Conf. Ser. 341 012022"

主流程（`modpn/src/solve2.c:2469-2700` + `:2100-2200`）：

```text
ModularSolve2(method, F1, F2, g, pPtr, rc):
    [CPU] shrink 次数；平凡情形（常数/全零/单变量）先行处理
    [CPU] 若是退化/非法初始式：随机线性变换 + 重试        (src/scube.cu:358-420)
    [GPU] SCUBE *S = EX_SubResultantChainSelect(method, F2, F1, 2, pPtr)   solve2.c:2125
            -> 内部: SubResultantChain_CUFFT (N=2/3) else CPU FFT else CPU subproduct tree
               modpn/src/IteratedResultant.c:1272-1330
    [CPU] S0 = EX_IthDthCoeff(0,0,S)  = 结式 R(x)          solve2.c:2132
    [CPU] 求 R 的根（Zp 上，递归调用 modular_solve2）
    [CPU/GPU] 对每个根 specialize y -> GCD/除法/CD -> regular chain
    [CPU] 递归处理 (A1,B1)...(Ae,Be)                       solve2.c:2560-2700
```

- **结式计算本身在 GPU，但求根、拆分、组装 regular chain 在 CPU**。
- 系数按需插值：`S(i,j)` 第一次被请求时才做逆 FFT + D→H（`src/scube.cu:1062-1139`），缓存进 `std::map`。
- `EX_SubResultantChainSelect` 的三级回退顺序是 CUDA-FFT → CPU-FFT → CPU-subproduct-tree（`modpn/src/IteratedResultant.c:1272-1330`），并且 `GPUsmart` 在 `BUSZSI(f1,i) ≤ 10` 时直接选 CPU（`ThresholdPg = 10`，`modpn/src/IteratedResultant.c:24,1283`）。
- `SubResultantChain_FFT` 内部原本有一条 GPU 快速路径，**已被整体注释掉**（`modpn/src/IteratedResultant.c:684-760`，`//#if defined(_cuda_modp_)` ... `//#endif`），说明实际部署中 GPU 快速路径不稳定，作者退回「CPU 求值 + 逐像计算」。

### 4.10 行列式：Dodgson 凝聚（无分数、无主元搜索）

`src/condensationFiniteField.cu:126-206` 的 `condensationFF` 就是 Bareiss/Dodgson 凝聚：

```text
每步:
  findingLFF  (1 个线程)  在首列找第一个非零行 i，记录 i，并把 1/a_{i,0} 乘进累积量
                          （用 Fermat: pow_mod(a, n-2, P)）        :209-233
  condensationFF (n²/BK 个线程)
      B[q][p] = ( a_{L,0} · A[q+1][p] - A[q+1][0] · a_{L,p+1} )  ...
      即 2×2 子式 / 上一步的主元，结果写回 (n-1)×(n-1)
n -= 1; 重复直到 n < 3                     :300-320
2×2 余子式在主板上算                          :318-320
```

固定的 host 规则写在头文件里：

```text
//RULES OF THUMB FOR THIS CODE:  NEVER NEVER NEVER MAKE BLOCK >= n
                                             include/condensationFiniteField.h:56-57
默认 BK=4, TH=128, BS=8（new_tests/DeterminantFiniteField/test_determinantFF.cu:70-71）
```

复杂度 O(n³) 域运算，但**串行深度 = n-1 次 `findingLFF` + `condensationFF` 的 launch 对**，每步都要用一次 Fermat 求逆（O(log p) 次乘法）。实数版 `condensationReal.cu` 用 `long double` 与同一凝聚法（`src/condensationReal.cu:25-160`）。

---

## 5. 无状态数据流图与 CPU/GPU 切分

### 5.1 图 A：批量 NTT + 多项式乘法（`list_stockham` 路径，最常用）

```text
                 host: dense coeffs (int32, p<2^30)
                            |
                            | [CPU-控制] e=ceil_log2(deg_out+1); n=2^e; 校验 e<=npow(p)
                            v
              [传输] H->D  cudaMemcpy(A_d, A, n*4B)             stockham.cu:482
                            |
                            v
   [GPU-数据并行] get_powers_binary: host 算前 2^10 个根幂, H->D 一次,
                  再 (e-10) 次 double_expand_ker 逐层翻倍          fft_aux.cu:87-132
                            |   (第 10 层起每次 launch + 无同步)
                            v
   [GPU-数据并行] list_stockham_dev(X, m, k, W, p):
        stage 0 : list_butterfly_ker        I_m ⊗ DFT2 ⊗ I_{n/2}   list_stockham.cu:526
        ---------- 重复 k-1 次 ----------
        [GPU] list_stride_transpose2[a|b]_ker   I_m ⊗ L ⊗ I        list_stockham.cu:109/191
        [GPU] list_stride_twiddle2[a|b]_ker     I_m ⊗ D ⊗ I        list_stockham.cu:373/418
        [GPU] list_butterfly_ker                                  list_stockham.cu:526
        [CPU-控制] cudaThreadSynchronize()                        (每个 kernel 后, :302/481/571)
        ---------- 结束 ----------
        [传输] D->D  cudaMemcpy(X, Y)                             list_stockham.cu:626
                            |
                            v
   [GPU-数据并行] list_pointwise_mul(L, ln, p, pinv) 每元素 1 mul_mod
                                                       list_pointwise_mul.cu:43-60
                            |
                            v
   [GPU-数据并行] list_stockham_dev(invW) + list_inv_mul_ker(×n^{-1})
                                                       list_inv_stockham.cu
                            |
                            v
              [传输] D->H  (或 list_shrink_after_invfft 后继续 D 上使用)
                                                       list_pointwise_mul.cu:182-198
```

Zym 可整段搬进 shader 的：**stage 0 到逆变换的全部 kernel**（无分支、规则访存、纯整数域运算）。
必须留 CPU 的：`primitive_root`（随机化 + `pow_mod`，`include/inlines.h:460-485`）、幂表预计算（含 host 段）、所有 `ceil_log2`/plan 校验、每个 kernel 的同步。

### 5.2 图 B：二元子结果式链（求值 → 每像一元 → 逐系数插值）

```text
      P, Q (bivariate, dense rdr)          [CPU-控制] 度数 npx,npy,nqx,nqy
               |                            B = hdeg·d2 + ldeg·d1 + 1
               |                            b = ceil_log2(B)          scube.cu:96-107
               v
   [传输] H->D  cudaMemcpy(P_d, P, npx*npy*4)                     subres.cu:471
               |
               v
   [GPU-数据并行] expand_to_list_fft_dev(npy, B, b, P2_d, npx, P_d)
                 —— 每行 padded 到 B，布局 (I)                      fft_aux.cu:350-372
               |
               v
   [GPU-数据并行] list_stockham_dev(P2_d, npy, b, W, p)
                 —— npy 个独立的 B-FFT（I_m ⊗ DFT_B）
               |
               v
   [GPU-数据并行] transpose_dev(P_d, P2_d, B, npy)
                 —— (npy × B) -> (B × npy)，布局 (II)              fft_aux.cu:552-596
               |    （Q 同样走一遍：expand + list_stockham + transpose）
               v
   [GPU-数据并行] 粗: coarse_subres_uni_ker: 一像一线程跑 Brown  subres.cu:399
                 细: fine_subres_uni_dev:  O(d²) 个 list_* kernel subres_p.cu:1063
                       |  每步 [传输] D->H 一个 int (公共次数)     subres_p.cu:1112
                       |  [CPU-控制] 次数一致性判定 / 退化处理
               v
   [传输] D->H  cudaMemcpy(S, Sd, B·d(d+1)/2·4B)   ← 最大的一笔   subres.cu:514
               |
               v
   [CPU-控制] modpn: 结式 R = S(0,0) -> 求根 -> 分裂 -> regular chains
               |
               +--> 需要某个系数 S(i,j) 时:
                     [传输] (无, 已在显存)  extract_item_dev       scube.cu:988
                     [GPU-数据并行] inverse_stockham_dev(B)         stockham.cu:462
                     [传输] D->H  B words (32 KiB @ B=8192)         scube.cu:1097
                     [CPU-SIMD] 可选的 inverse_translation1         scube.cu:1099-1108
```

### 5.3 图 C：Zym 视角的「哪一段可以整段搬 / 哪一段必须留 CPU」

```text
[CPU-控制] 度数/边界/B/plan 计算 · 根的选择与校验 · 退化重试 · CRT/重构
[CPU-SIMD] 幂表预计算（可向量化的 mul_mod 链）· 单变量小次数 GCD/除法（deg<=100）
[GPU-数据并行] expand/pad · 批量 NTT · 逐像一元 Brown 链 · 逐像伪除法 · 逐系数逆 NTT
[传输] P/Q 上传 · 根幂上传 · 每步次数标量回读 · 结式链回传 · 每系数回传
```

判定依据（源码证据）：

- 「一元问题粒度」在粗粒度下是**一整条 Brown 链**（`src/subres.cu:406`），在细粒度下是**一个系数**（`src/subres_p.cu:409-441`）。前者并行度 = B，后者并行度 = B·d。
- 依赖关系是：**B 个像完全独立；每个像内部 O(d²) 步严格串行**；跨变量维（三元情形）再乘一个 `By`（`src/subres.cu:580-608`）。
- `GPUsmart` 的边界说明「太小的多项式不值得上 GPU」：`ThresholdPg=10`（`modpn/src/IteratedResultant.c:24,1283`）、`MIN_SCUBE2_FFT_EXP=10` / `MIN_SCUBE3_FFT_EXP=6`（`src/modpn.cu:324-342`）、一元 GCD 的 `100/30000` 与 `2000..18000` 分层（`modpn/src/solve2.c:24-36`）。

### 5.4 一次二元粗粒度结式链的拷贝/同步账（d=59, B=8192）

按 `src/subres.cu:459-534` 的调用序列逐段统计（`[推断，基于源码行数展开]`）：

| 阶段 | kernel launch | 全同步 | 分配 | 传输 |
| --- | --- | --- | --- | --- |
| 根幂 `get_powers_binary` | 12-10 = 2 | 0 | 1 | H→D 1024 words |
| P: `expand_to_list_fft_dev` | 1 | 1 | 1 | — |
| P: `list_stockham_dev` | 3(13-1)+1 = 37 | 37 | 1 | D→D 8192·60 words |
| P: `transpose_dev` | 1 | 1 | 0 | — |
| Q: 同上（expand+stockham+transpose） | 39 | 39 | 0 | D→D 8192·60 words |
| `reset_vector_dev` | 1 | 1 | 0 | — |
| `coarse_subres_uni_dev` | 1 | 1 | 1 | — |
| 回传 S | 0 | 0 | 0 | **D→H 14,499,840 words = 55.3 MiB** |
| 合计 | **82** | **80** | **7** | H→D ≈ 30 KB, D2D ≈ 3.9 MiB, D→H 55.3 MiB |

若改走 fine 路径：kernel 数变成 `Σ(d-e) + 常数 ≈ 1800`，每步一个标量 D→H（`subres_p.cu:1112` 附近的 `get_dev_val`），即 **~1800 次全同步 + 1800 次 4-byte 回读**，而 cube 留在显存（55 MiB），后续每个系数再付 32 KiB。这是 CUMODP 在 2017 年硬件上「细粒度反而可能更慢」的核心原因，也解释了 `GPUsmart` 为何存在。

### 5.5 一元 GCD / 除法的 GPU 路径（以及它们何时回退 CPU）

`gcdGPU`（`src/cudaGcd.cu:201-380`）是**按系数区间分块 + 块内欧几里得**（`sA`/`sB` 各覆盖本块 2T 个系数，块间只通过 global `A/B` 与 `status` 交互）：

```text
__global__ void gcdGPU(A, B, status):
    if status[4] != -1 or blockIdx.x >= status[3]: return        // 活跃性判断
    __shared__ sA[3T], sB[3T], sAcommon[T], sBcommon[T]          // 15 KiB
    loop while selectedA >= 0:
        while selectedA == 1:   # A := A - factor*B；每线程管 1 个 common 系数 + 3 个 sA/sB 系数
            factor = sAcommon[startAcom]/sBcommon[startBcom]
            ... 三个 __syncthreads() ...
        while selectedA == 0: 对称
```

host 驱动（`src/cudaGcd.cu:404-605`）：

```text
for (i = n+m; i >= 0; i -= T) {                       // :506
    reduceNgcd<<<1,1>>>(Agpu, stateGpu);              // 只为了收缩首项
    reduceMgcd<<<1,1>>>(Bgpu, stateGpu);
    status4<<<1,1>>>(stateGpu); status3<<<1,1>>>(stateGpu); status5<<<1,1>>>(stateGpu);
    gcdGPU<<<numBlocksN, T>>>(Agpu, Bgpu, stateGpu);  // :518
}
```

即 **每次大循环 5 个 launch，其中 4 个是 1 线程的「控制 kernel」**，控制流靠 device 上的 `status[6]` 数组在 kernel 间传递。这是典型的「把 CPU 上的 while 改成 host 循环 + 微 kernel」的反模式。

回退 CPU 的三处硬编码（`modpn/src/solve2.c`）：

```text
isDividedWithCudaOption:  if CUDA_TAG==0 || method==CPU           -> CPU   :368
                          if dT<=100 || dF<=100                   -> CPU   :370
                          if dT>threshold_divHigh(40000)          -> CPU   :379
divCUDA:                  if dB<=100 || dA<=100                   -> CPU   :918
                          if dB<threshold_div(2000)               -> CPU   :920
                          if dA-dB>threshold_divDiff(200)         -> CPU   :923
                          
gcdCUDAStraight:          if dA<=100 || dB<=100                   -> CPU   :1014
gcdCUDA:                  if dA<=100 || dB<=100                   -> CPU   :1103
                          if dA>=threshold_gcdHigh(30000)         -> CPU   :1105
                          + 三层级窗口 2000-18000 / 5000-20000 / 10000-30000
```

而 `divCUDAStraight`（`:821-899`）与 `gcdCUDAStraight`（`:1004-1085`）是「不论大小一律 GPU」的调试版本。默认的 `bivariateSolver` 测试把 `myChoice = CPU`（`new_tests/bivariateSolver/bivariateSolver.c:57`），说明**默认路径其实没开 GPU GCD**。

FFT 乘法的 GPU 阈值（`modpn/src/FMUL.c:1944`）：

```text
if (CUDA_TAG && e1 >= 16 && can_call_fftmul_uni(degA, degB)) -> cumodp_fftmul_uni(...)
```

即 **FFT 长度 ≥ 2^16 = 65536 才走 GPU**；`can_call_fftmul_uni` 还要求 `2^floor_log2(mem/4) > B·4`（`src/modpn.cu:111-123`）。另一处同名调用在 `:1776-1796` 被完整注释掉（说明曾经有过更激进的阈值并被放弃）。

---

## 6. 可复用常数、素数表与魔数

| 用途 | 值 | 位宽 | 来源 | 备注 |
| --- | --- | --- | --- | --- |
| 机器字长常量 | `BITMOD=32, BASE=32, BASEHALF=16, BASE_1=31` | 32 | `include/defines.h:40-43` | `BASE_1` 用于 `(r>>31)&p` |
| `sfixn` | `int` | 32 signed | `include/types.h:45-53` | LINUXINTEL64 |
| `ulongfixnum` | `long`/`int64` | 64 | `include/types.h:48` | `mul_hi_lo` 用 |
| 默认素数（几乎全部测试） | **469762049** | 29 | `src/ct_fft_mont.cu:827`、`src/stockham.cu:666`、`src/subproduct_tree.cu:431,540`、`modpn/src/bivariateSolver.c:31`、`new_tests/DeterminantFiniteField/test_determinantFF.cu:70` | = 7·2^26+1；npow=26 → 最大 FFT 2^26 |
| 其它测试素数 | 257, 65537, 12289, 7681, 7340033 | 8–23 | `src/ct_fft_mont.cu:828-832`、`src/stockham.cu:619,644` | 小素数仅用于正确性测试 |
| GPU 素数表 | 512 个素数 ∈ [790331393, 962396161] | 30 | `include/primesFFT.h:32-85` | `NS=512`；`v2(p-1)` 分布：15→246 个, 16→125, 17→62, 18→37, 19→18, 20→14, 21→5, 22→3, 23→2；最大 FFT **2^23 = 8388608** |
| 具体 2^23 素数 | 897581057 = 107·2^23+1；880803841 = 105·2^23+1 | 30 | `include/primesFFT.h`（表内） | 表内最长 FFT 的两项 |
| modpn FP 表 | 100 个素数 ∈ [7340033, 962592769] | 23–30 | `modpn/src/CONSTANTS.c:36-48` | `v2(p-1)` 20..26；最大 FFT **2^26**（469762049） |
| `v2(p-1)=26` 的素数 | 469762049 (47 号元素) | 29 | `modpn/src/CONSTANTS.c:36-48` | 唯一 26 |
| `v2(p-1)=25/24` | 167772161=5·2^25+1；754974721=45·2^24+1 | 28/30 | 同上 | |
| Montgomery 参数 (p=469762049) | `rpow=29, npow=26, c=7, r=67108863, rnpow=3` | 32 | 由 `include/inlines.h:493-504` 手算 | `c_sft = p-1` |
| CPU GENE 参数 | `Base_Rpow=3, Base_Npow=6, N2_Rpow=23, c_pow=0` | 32 | `modpn/src/FMUL.c:211-233` | `c_pow=0` 表示无 `p=2^k+1` 特化 |
| FFT 长度上限 | `2^npow`（代码检查 `e1 > pPtr->Npow` → `PrimeError`） | — | `modpn/src/FMUL.c:1785`、`modpn/src/FMUL.c:1937`、`modpn/src/FMUL.c:342-345` | 超过即置 `Interrupted=1` |
| GPU FFT plan 约束 | `n≥256, nThread≤512, m≥16, nThread·m≤4096, nThread·18≤8192` | — | `include/ct_fft_mont.h:57-65` | 默认 `(nThread=16, ell=4)`；`main` 用 `(16,6)`（`src/ct_fft_mont.cu:864`） |
| 共享内存预算 | 2^14 bytes = 2^12 ints | — | `src/ct_fft_mont.cu:66-67,375` | 注释明说 |
| 一元 FFT-mul 的 GPU 切入阈值 | `2^8 = 256`（host 函数在此之下**静默返回**，不计算！） | — | `src/stockham.cu:545,572-576` | 调用者必须自己保证 n≥256 |
| 一元 FFT-mul 的 CPU 端 GPU 阈值 | `e1 ≥ 16` | — | `modpn/src/FMUL.c:1944` | |
| 粗/细乘法阈值 | `MulCut = 42` | — | `modpn/src/MPMMTS.c:29` | 项数 < 42 走 `plainMultiDMul` |
| 其它 modpn 阈值 | `DivCut1=146, DivCut2=5, DivCut3=3, DivCutN=2, UniGcdCut=500` | — | `modpn/src/MPMMTS.c:29-33` | |
| 子产品树 FFT 阈值 | `length_poly <= 2^8` 用朴素乘 | — | `src/subproduct_tree.cu:69-70` | |
| 快速求值层限 | `MAX_LEVEL 27` | — | `include/fastPolyEvaluation.h:45` | |
| 快速求值 block | `Tmax=512, Tinv=16, Tdiv=128, Tmul=512` | — | `include/fastPolyEvaluation.h:55-58` | |
| 系数并行宽度 | `W = 4` | — | `include/fastPolyEvaluation.h:64` | 一线程管 4 个系数 |
| 快速路径阈值 | `plainMulLimit = 8` | — | `include/fastPolyEvaluation.h:71` | 层号 > 8 用 FFT |
| 通用 FFT block | 128 (`E_THD=7`) | — | `src/stockham.cu:51-57`、`src/list_stockham.cu:71-76` | |
| 转置 block/tile | 16×16，共享 `[16][17]` | — | `src/fft_aux.cu:378-379,433` | +1 padding |
| grid x 上限 | `2^15 = 32768` | — | `src/list_stockham.cu:290-293`、`src/fft_aux.cu:221`、`src/stockham.cu:176-177` | 注释 "2^15 = 32768 < 65535" |
| 子结果式 block | 128 | — | `src/subres.cu:414-417`、`src/subres_p.cu:443-450` | DEBUG 时 4 |
| GCD block | `T = 480` | — | `include/cudaGcd.h:53` | 共享 15 KiB |
| 除法 block | `T=512, s=512, t=2` | — | `include/cudaDiv.h:54-62` | 共享 14 KiB |
| plain mul block | `BLOCK=4, Tx=256, T=1027` | — | `include/opt_plain_mul.h:61-63` | `Tx·BLOCK ≤ 2^11` |
| pointwise/shrink block | `N_TREAD = 512` | — | `include/list_pointwise_mul.h:43` | |
| scube GPU 最小 FFT 指数 | `MIN_SCUBE2_FFT_EXP=10, MIN_SCUBE3_FFT_EXP=6` | — | `src/modpn.cu:326-327` | 太小则返回 NULL 退回 CPU |
| `GPUsmart` 小多项式阈值 | `ThresholdPg = 10` | — | `modpn/src/IteratedResultant.c:24` | |
| GCD 分层阈值 | `1000/30000`, `2000/40000`, `200/2000`, `2000-18000`, `5000-20000`, `10000-30000` | — | `modpn/src/solve2.c:24-36` | |
| 显存预判系数 | `mem/4 > 1.3 · maxmem_subres(...)` | — | `src/modpn.cu:151,172` | |
| 内存占用公式 | `B(1+d1) + B(1+d2) + B·d2(d2+1)/2 + 2B·d1 + B + 2` words | — | `src/modpn.cu:126-134` | |
| LCG（杂用随机） | `1664525`, `1013904223` | 32 | `include/inlines.h:269-289` | Numerical Recipes |
| 多字长素数 NTT (P3) | `COEFFICIENT_SIZE=8`(8×64b), `TILE=16`, `BLOCK=256`, `GRID=64`, `MAX_DIM=2^30` | — | `include/BigPrimeFieldFFT_3/bigPrimeField_P3.h:51,70,76,91,95,98,457` | `R=9223372054034644992` |
| 多字长素数 NTT (P4) | `COEFFICIENT_SIZE=16`, `TILE=32`, `R=4611686087146864640` | — | `include/BigPrimeFieldFFT_4/bigPrimeField_P4.h:41,43,58,66,70,595` | 素数本身未在源码给出（见 §8） |
| CRT block | `NB_THREADS=512`, `T_CHN=32` | — | `include/taylor_shift_conf.h:38,41` | |

---

## 7. 对 Zym（wgpu）的可操作建议

### 7.1 直接可行的映射

| CUMODP 构造 | wgpu / WGSL 对应 | 可行性 |
| --- | --- | --- |
| radix-2 Stockham 三 kernel/stage | 3 个 compute pipeline，storage buffer ping-pong | **直接可行**，但要合并 stage（见 7.3） |
| `__shared__ sfixn block[256]`（1 KiB） | `var<workgroup> blk: array<u32, 256>` | 可行（WebGPU 基线 `maxComputeWorkgroupStorageSize` ≥ 16 KiB） |
| `transpose_ker` 的 `[16][17]` padding | `array<u32, 272>` + 手算 `y*17+x` | 可行，是**必须照抄**的 bank-conflict 技巧 |
| `bid = (blockIdx.y<<15)+blockIdx.x` 的 grid 压平 | `@builtin(workgroup_id)` + uniform 里的 `gridDim` | 可行，改成 `id.y * dimX + id.x` |
| `fourier_reduction`（两乘法 Montgomery） | 需要 32×32→64 的 hi/lo | **需替代实现**：用 16-bit limb（4 次 `u32` 乘）或 `packed_4x8_integer_dot_product` 扩展；详见 7.2 |
| `mul_mod` 的 double 倒数 | **不可用**（WGSL 基线无 f64） | 必须换整数 Barrett/Montgomery |
| `add_mod/sub_mod` 的 `(r>>31)&p` | `let t = r >> 31u; r + (t & p)` 在 u32 上等价（`r` 是 u32 的差值，高位为 1 当且仅当借位） | 可行，注意用 `u32` 而非 `i32`（WGSL 的 `>>` 对 i32 是算术右移，也可用，但两个补语义要显式） |
| 每像一元 Brown 链（粗粒度） | 1 invocation = 1 像，`local_size_x = 128`，每 invocation 串行 O(d³) | 可行（这是**最适合先搬**的部分：无分支跳跃、纯局部数组） |
| 细粒度 `list_poly_reduce_ker` | 1 invocation = 1 (像,系数) | 可行，但依赖链 O(d²) 次 dispatch，WebGPU 的 dispatch 开销更大 |
| `extract_item_dev` + 逆 FFT 的逐系数插值 | 每系数一个 encode/dispatch 批次 | 可行，但应改为「一次 dispatch 插值所有需要的系数」 |

### 7.2 CUDA 专属、必须替代的构造

| CUDA 构造 | CUMODP 用法 | wgpu 替代 |
| --- | --- | --- |
| `__syncthreads()` | 每个 stage 一次；`gcdGPU`/`divGPU` 在**数据依赖的分支循环内部**调用 | `workgroupBarrier()`；但 WGSL 要求**uniform control flow**，因此 `gcdGPU` 那种 `if (status[4]==-1)` 包住含 barrier 的循环**无法直接移植** → 必须把「活跃块判断」提到 dispatch 层，或把整个 gcd 改成单 invocation |
| `extern __shared__` 动态共享内存 | `list_fft_kernel` 的 `W[nThread*m]`（≤ 4096 ints） | WGSL 无动态 workgroup 数组：改为编译期固定上限 `array<u32, 4096>` + uniform 里的 `m/nThread`，或用 `override` 常量生成若干特化 pipeline |
| 64-bit 整数乘（`unsigned long long`） | `mul_hi_lo`、`MontMulMod_*` | WGSL 基线无 u64。**方案 A**：16-bit limb 分解（`a=a0+a1·2^16`，4 次 16×16→32），成本 4 mul + 若干 add；**方案 B**：用 `packed_4x8_integer_dot_product`（可选特性）做 8-bit limb 点积；**方案 C**：改用 2 个 30-bit 素数的 CRT（每素数只需 16-bit limb 的 Montgomery） |
| `double`（f64） | `mul_mod` 的商估计、`pinv` 预计算 | WGSL 基线只有 f32。f32 尾数 24 bit，`a·b`（60 bit）无法精确 → **double 技巧不可移植**，这是 Zym 必须放弃 CUMODP 模乘路径的硬原因 |
| `__constant__` + `cudaMemcpyToSymbol` | 每次调用上传 `fprime_t`、`delta`、`halfn` | uniform buffer / push constants；但要**去掉「每次调用重传」的模式**，改为 per-pipeline 静态特化（WGSL 的 `override`） |
| `cudaThreadSynchronize()` | 每个 kernel 后一次（114 处） | WebGPU 的 queue 语义天然异步；**应利用这一点**：把整条 `I_m ⊗ DFT_n` 的 `2(k-1)+1` 个 pass 排进一个 command encoder，一次 submit，只在最后 map buffer |
| `atomicMax`（`right_nonzero_ind_ker`） | 求最右非零下标 | `atomicMax(&u32)` 在 WGSL 可用（`atomic<u32>`），可行 |
| warp shuffle / cooperative groups | **CUMODP 完全没用**（grep `__shfl` 与 `cooperative_groups` 均无命中） | 无需替代 —— 这是好消息：CUMODP 的并行模型是「一线程一数据」，与 WebGPU 的 invocation 模型同构 |
| `__device__` 函数跨 TU（`inline` 技巧） | `include/inlines.h:36-65` 的注释解释为何全写成 `inline` | WGSL 无此问题（单 module），但要注意 WGSL 没有递归、没有函数指针 |

### 7.3 批量 NTT 在 WebGPU 上的瓶颈预判

**结论：带宽受限，不是算力受限。** 定量模型（以 `list_stockham` 的 pass 结构为准）：

```text
一次批量 NTT: M 个长度 N=2^k 的变换
  butterfly 数  = M·N·k/2
  global 流量   = M·N·4B × 2 × (2(k-1)+1)     # 每 stage 读+写；stage 数 = 2(k-1)+1 个 kernel
                ≈ 8·M·N·(2k-1) bytes
  等效算术强度  ≈ (k/2·(1 mul + 3 add)) / (8·(2k-1) B) ≈ 0.06–0.1 FLOP/B  [推断]
```

代入 WebGPU 典型值（集成 GPU，50 GB/s；dispatch 与 ALU 充裕）：

```text
M·N = 2^22 (4M 个点), k = 20:
  流量  = 2^22 × 8 × 39  = 1.31 GB
  时间  ≈ 1.31 GB / 50 GB/s ≈ 26 ms
  计算  = 4.2e7 butterfly × ~10 ALU ≈ 4.2e8 ops → 亚毫秒级
```

也就是说 **算术强度 < 0.1 FLOP/B，完全被 HBM/统一内存带宽钉死**。三条对策，按性价比排序：

1. **减少 pass 数**：把 radix-2 换成 radix-2^r（r=3..5），单个 workgroup 在 shared memory 里做 r 级，global 流量从 `8·M·N·(2k-1)` 降到 `8·M·N·(2k/r)`。CUMODP 的 `ct_fft_mont` 的 P0/P1/P2 结构（`data_shuffle` + shared 内 DFT_m + 少量 butterfly）正是这个思路，只是它的 P1 用了一线程一向量、没有协作，浪费了 shared 带宽。Zym 应做的是「workgroup 协作完成 2^r 点的基 DFT」。
2. **合并 batch 维**：`I_m ⊗ DFT_n` 的 m 维天然正交（`src/list_stockham.cu:57-63`），可以把 m 映射到 `workgroup_id.y`，让每个 workgroup 只处理一个向量，减少 index 计算（CUMODP 用 `squo = bid >> delta[0]` 做这个除法，`src/list_stockham.cu:141-146`）。
3. **模乘降到 2 个 16-bit 乘**：若把素数限制在 `p < 2^15` 或改用 2 个 15-bit 素数的 CRT，Montgomery 可以用 16-bit limb 实现，避免 4 次乘。代价是 FFT 长度受 `v2(p-1)` 限制更严（15-bit 素数只能给 2^12 级 FFT）。折中：`p < 2^30` 但用 16-bit limb 做 4 次乘（成本约 4 mul + 6 add），比 u64 模拟便宜且可移植。

**次要瓶颈**：
- `list_pointwise_mul` 的每个元素一次 dispatch（`src/list_pointwise_mul.cu:43-60`）在 WebGPU 上无问题，但要把 `ln`（步长）放到 uniform，避免每次特化。
- 「每系数一次逆 FFT」（`src/scube.cu:1079-1139`）在 WebGPU 上是重复的 compute pass，应合并为「一次 dispatch 插值 k 个系数」（每个 workgroup 一个系数）。

### 7.4 可直接照抄的 Rust / WGSL 类型草案

```rust
// 30-bit 素数域的一个元素；语义：值 ∈ [0, p)，p < 2^30
// 注意：不能直接映射 CUMODP 的 i32 回绕，必须显式 wrapping
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(transparent)]
pub struct Fp30(pub u32);

// GPU uniform：与 CUMODP 的 fprime_t 一一对应（24 B，可放进 uniform 的 padding 规则）
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FourierPrime {
    pub p: u32,      // 素数
    pub c: u32,      // (p-1) >> npow
    pub npow: u32,   // v2(p-1)
    pub rpow: u32,   // ceil_log2(p)
    pub r: u32,      // 2^rpow mod p
    pub rnpow: u32,  // rpow - npow
}

// 批量 NTT 的 plan（替代 uni_mont_fft_plan，include/ct_fft_mont.h:33-69）
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BatchNttPlan {
    pub n: u32,          // 2^k
    pub batch: u32,      // m，可为任意正整数
    pub log_n: u32,      // k
    pub radix_log: u32,  // r：workgroup 内一次做 2^r 级
    pub n_workgroups: u32,
}

// 子结果式链的「像」布局（照抄 include/scube.h:41-75 的 FINE）
// 一个像 = d(d+1)/2 个 u32，地址公式见 scube.cu:132-150
#[repr(C)]
pub struct SubresCubeLayout {
    pub ldeg: u32,       // w
    pub n_images: u32,   // B
    pub coeff_size: u32, // B（每个系数的多项式长度）
}
```

WGSL 侧对应的关键片段（`fourier_reduction` 的 16-bit 化，示意）：

```wgsl
// 32x32 -> (hi, lo)，全部用 u32 的 16-bit limb
fn mul_hi_lo_16(a: u32, b: u32) -> vec2<u32> {
    let a0 = a & 0xffffu; let a1 = a >> 16u;
    let b0 = b & 0xffffu; let b1 = b >> 16u;
    let p00 = a0 * b0;                 // <= (2^16-1)^2
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 16u) + (p01 & 0xffffu) + (p10 & 0xffffu);   // 注意进位
    let lo  = (p00 & 0xffffu) | (mid << 16u);
    let hi  = p11 + (p01 >> 16u) + (p10 >> 16u) + (mid >> 16u);
    return vec2<u32>(hi, lo);
}
```

（实现时 `mid` 可能溢出 32 位，需要再做一次进位处理；这里只示意「4 次 16×16 乘」的结构。）

### 7.5 必须避开的坑（附源码证据）

1. **不要在 kernel 里做 `pow_mod` 求逆**：`findingLFF` 每个凝聚步都做一次 Fermat 求逆（`src/condensationFiniteField.cu:221`），`inv_mod` 是扩展欧几里得（`include/inlines.h:162-167`），在 GPU 上分支极深。Zym 应批量求逆（Montgomery 批量技巧）或把求逆留在 CPU。
2. **不要照抄 `gcdGPU` 的控制流**：`status[]` 数组 + 4 个 1 线程 kernel + 分支内的 `__syncthreads()`（`src/cudaGcd.cu:201-380,506-520`）在 WGSL 里**编译不过**（非 uniform barrier），性能也极差（每步 5 次 launch）。
3. **不要照抄「每调用一次 cudaMalloc」**：275 处 `cudaMalloc`（§3.1）。Zym 应预分配 arena，把 `B`、`d` 等尺寸做成 pipeline 特化。
4. **注意 `list_poly_reduce_ker` 的 `blockIdx.y << 10`**（`src/subres_p.cu:410`）：这里假设 `gridDim.x == 1024`，但调用方允许把 x clamp 到 2^15（`src/fft_aux.cu:221` 的模式），一旦 clamp 会算错 `bid`。Zym 必须用显式 `gridDim.x` 传参。
5. **注意 `stockham_poly_mul_host` 在 `n < 2^8` 时静默返回、不写结果**（`src/stockham.cu:572-576`）。这是「cutoff 静默失败」的经典反模式；Zym 应返回 `Result::TooSmall`。
6. **注意 `inv_powers_of_roots` 的逐变量 D→H 往返**（`src/fft_aux.cu:173-182`：`cudaMemcpy(&w, W+1, 1 word, D2H)` 然后 host 重算整表再上传）。Zym 应在 GPU 上做 `inv_mod` 或一次性上传逆根。

### 7.6 第一步应该改什么

按「收益/工作量」排序：

1. **把 `I_m ⊗ DFT_n` 做成单个 WGSL pipeline，radix-2^r，workgroup 协作**，pass 数从 `2k-1` 降到 `2k/r+1`。这是 7.3 的定量结论。
2. **定死素数集**：选 `p = 469762049 = 7·2^26+1`（CUMODP 的默认值，`v2` 最大、测试最充分），它给 Zym 2^26 的 FFT 长度，足够覆盖绝大多数一元/二元问题。
3. **实现 16-bit limb 的 Montgomery**（§7.2 方案 A），把 `fourier_reduction` 从 u64 改成 u32 路径。
4. **把子结果式链的粒度选择做成运行时策略**：B ≥ 某阈值（如 2^12）走粗粒度（一像一线程），B 小且 d 大走细粒度；一致性检查（`has_same_val_dev`）保留在 CPU。
5. **一切 D→H 改成 `map_async` + 批量**，只在必须做控制决策时回读（CUMODP 每步回读一个 int 的做法要避免）。

---

## 8. 未解问题与源码缺口

1. **未构建、未运行**：所有性能数字（本报告只给了内存占用与流量的静态计算）未经实测。`new_tests/*/test/testResults/Kepler-GTX_760/r1279|r1286/code/*.cu` 下有作者当年的生成代码与 profiler 报告（`profilerReport-r1279`），本报告未解析。
2. **`BigPrimeFieldFFT_3/4` 的大素数具体值未找到**：头文件只给了 `R`（Montgomery 常数）与 `R32bit=2147483652`（`include/BigPrimeFieldFFT_4/bigPrimeField_P4.h:41,53`），素数本身既不在 header 也不在 `generateData.cpp`（该文件用 `readVectorFromFile` 读数据）。`R = 4611686087146864640 = 2^62 + 2^36`，但 `R+1` 不是素数，无法反推（本报告用 Python 验证）。**未证实**。
3. **`subproduct_tree.cu` 与 `.list_fft_poly_mul.cu` 是死代码**：`src/Makefile:53-92` 的 `SOURCES` 不含 `subproduct_tree.cu`，且后者调用的 `list_fft_poly_mul_eff` 只定义在 dot 文件 `src/.list_fft_poly_mul.cu`；同理 `list_poly_mul_ker` 只定义在 `src/.list_naive_poly_mul.cu`。因此 `subproduct_tree_dev_eff` 的非 FFT 分支**无法链接**。当前活跃实现是 `src/fastPolyEvaluation.cu` / `src/fastPolyInterpolation.cu`。**（已由 Makefile 确认，但未实际尝试链接。）**
4. **`CUMODP_FFT_SIZE_TOO_LARGE` 等错误码从未被返回**：只在 `include/printing.h:193-198` 做字符串映射，`types.h:132-135` 声明后无使用。所以 CUMODP 的 FFT 参数错误是「静默失败 + 全局 `PrimeError` 标志」，不是返回值。
5. **原论文未在源码树内**：CPU 侧 Montgomery 技巧的注释说「Please see the JSC paper for details」（`modpn/src/inlineFuncsOld.h:252`），但 JSC 论文不在 `docs/`（无 doc 目录），无法核对公式出处。
6. **`get_dev_val` 的实现与同步语义**：`subres_p.cu` 里每次取标量都要 `cudaMemcpy` D→H，但该函数未在报告中逐行阅读；其具体调用次数（每子结果式一次 vs 每步一次）只按 `:1131` 附近的注释与调用序列推算，可能低估。
7. **`list_poly_reduce_ker` 的 `blockIdx.y << 10`（`src/subres_p.cu:410`）是否为真 bug** 未验证：若 `nBlks.x` 恒为 1024 的倍数则不影响；需要跑一次带大 d 的 fine 路径才能确认。
8. **`modpn/src/` 中大量函数（Hensel、RegularChains、`MapleCConverter`）与 GPU 的交互未逐行核对**：本报告只覆盖到 `solve2.c` 的调用点与 `IteratedResultant.c` 的三级回退。`UniHensel.c`（4,397 行）、`RegularGcd.c`、`Factorization.c` 是否在 GPU 路径上被调用，需进一步 grep 调用图确认（本报告只确认了 `ModularSolve2 → EX_SubResultantChainSelect → CUFFT` 这一条）。
9. **`condensationReal` 用 `long double` 与同一凝聚法**（`src/condensationReal.cu:25-160`），但 CPU/GPU 结果一致性、误差界未在源码中讨论；`new_tests/DeterminantReal` 只是基准。
10. **素数表的来源与校验**：`include/primesFFT.h` 的 512 个素数是否都是素数、是否都是 `p ≡ 1 mod 2^15`，本报告用 Python 的 Miller–Rabin 抽检了首尾若干项（均为素数），未全表验证；`modpn/src/CONSTANTS.c` 的 100 个素数同理。

---

## 附录 A：关键 kernel 签名速查

```c
/* ---- 批量 NTT ---- */
__global__ void list_stride_transpose2a_ker(sfixn *Y, const sfixn *X, sfixn k, sfixn i, sfixn ed, sfixn ed1);   // list_stockham.cu:109
__global__ void list_stride_transpose2b_ker(sfixn *Y, const sfixn *X, sfixn k, sfixn i, sfixn ed, sfixn ed1);   // list_stockham.cu:191
__global__ void list_stride_twiddle2a_ker(sfixn *X, const sfixn *W, sfixn k, sfixn i, sfixn p, double pinv);    // list_stockham.cu:373
__global__ void list_stride_twiddle2b_ker(sfixn *X, const sfixn *W, sfixn k, sfixn i, sfixn p, double pinv);    // list_stockham.cu:418
__global__ void list_butterfly_ker(sfixn *Y, const sfixn *X, sfixn k, sfixn p);                                // list_stockham.cu:526
void list_stockham_dev(sfixn *X, sfixn m, sfixn k, const sfixn *W, sfixn p);                                  // list_stockham.cu:595

/* ---- 单向量 Stockham ---- */
__global__ void butterfly_ker(sfixn *Y, const sfixn *X, sfixn k, sfixn p);                                    // stockham.cu:370
__global__ void stride_transpose2a_ker(sfixn *Y, const sfixn *X, sfixn k, sfixn i);                          // stockham.cu:76
__global__ void stride_twiddle2a_ker(sfixn *X, const sfixn *W, sfixn k, sfixn i, sfixn p, double pinv);        // stockham.cu:276
void stockham_dev(sfixn *X_d, sfixn n, sfixn k, sfixn w, sfixn p);                                           // stockham.cu:413

/* ---- 张量积 Cooley-Tukey（历史） ---- */
__global__ void list_transpose2_kernel_a(sfixn *odata, const sfixn *idata, sfixn h);                          // ct_fft_mont.cu:143
__global__ void list_transpose2_kernel_b(sfixn *odata, const sfixn *idata, sfixn h);                          // ct_fft_mont.cu:196
__global__ void list_fft_kernel(sfixn n, sfixn *A, sfixn wm, sfixn p, int m, int nThread);                    // ct_fft_mont.cu:411
__global__ void list_butterfly_kernel_a(sfixn k, sfixn q, sfixn *odata, const sfixn *idata, sfixn wi, sfixn p);// ct_fft_mont.cu:576
__global__ void list_butterfly_kernel_b(sfixn k, sfixn q, sfixn *odata, const sfixn *idata, sfixn wi, sfixn p);// ct_fft_mont.cu:677
void tensor_mont_fft(sfixn n, sfixn k, sfixn *A, sfixn wn, sfixn p, const uni_mont_fft_plan &plan);           // ct_fft_mont.cu:804

/* ---- 结式链 ---- */
__global__ void coarse_subres_uni_ker(sfixn *S, sfixn sz, sfixn dgP, const sfixn *P, sfixn dgQ,
                                      const sfixn *Q, sfixn p, double pinv, sfixn *W);                      // subres.cu:399
bool coarse_subres_uni_dev(sfixn *S, sfixn B, sfixn dgP, const sfixn *P, sfixn dgQ, const sfixn *Q, sfixn p);// subres.cu:414
cumodp_err fine_subres_uni_dev(sfixn *S, sfixn Bd, sfixn dgP, const sfixn *LP,
                               sfixn dgQ, const sfixn *LQ, sfixn p);                                        // subres_p.cu:1063
sfixn subres_chain2_coarse_host(sfixn *S, sfixn B, sfixn w, sfixn npx, sfixn npy, const sfixn *P,
                                sfixn nqx, sfixn nqy, const sfixn *Q, sfixn p);                             // subres.cu:459
sfixn subres_chain2_fine_host  (sfixn *S, sfixn B, sfixn w, sfixn npx, sfixn npy, const sfixn *P,
                                sfixn nqx, sfixn nqy, const sfixn *Q, sfixn p);                             // subres_p.cu:1241

/* ---- 一元 GCD / 除法 ---- */
__global__ void gcdGPU(sfixn *A, sfixn *B, sfixn *status);                                                   // cudaGcd.cu:201
float gcdPrimeField(sfixn *Dgcd, sfixn *A, sfixn *B, sfixn *G, sfixn n, sfixn m, sfixn p, sfixn opt);         // cudaGcd.cu:404
__global__ void divGPU(sfixn *A, sfixn *B, sfixn *status, sfixn *Q, sfixn *R);                               // cudaDiv.cu:150
float divPrimeField(sfixn *A, sfixn *B, sfixn *R, sfixn *Q, sfixn n, sfixn m, sfixn p);                       // cudaDiv.cu:294

/* ---- 行列式 ---- */
__global__ void condensationFF(int *Aa, int *Bb, int *L, size_t n, int P, int BK);                           // condensationFiniteField.cu:126
__global__ void findingLFF(int *A, int *B, int *C, size_t n, int P);                                         // condensationFiniteField.cu:209
int detFF(int *A, int n, int P, int BK, int TH, int BS, int verbose);                                        // condensationFiniteField.cu:266
```

## 附录 B：一次二元结式链的完整调用链（含文件/行）

```text
用户 (modpn)
  ModularSolve2                                    modpn/src/solve2.c:2469
    EX_SubResultantChainSelect                     modpn/src/IteratedResultant.c:1272
      SubResultantChain_CUFFT  [N=2|3, _cuda_modp_] modpn/src/IteratedResultant.c:791
        InitCuDftChain(scube_t)                    src/modpn.cu:319
        build_cuda_scube -> scube_t::build_scube_data2/3
                                                   src/scube.cu:579 / :733
          fill_roots -> get_powers_of_roots        src/fft_aux.cu:151
          is_valid_fft_grid2 -> stockham_dev + has_zero_in_vector
                                                   src/scube.cu:184 / src/fft_aux.cu:768
          [可选] list_translation1（随机平移重试 5 次）
                                                   src/scube.cu:600-635
          expand_to_list_fft_dev                   src/fft_aux.cu:361
          list_stockham_dev                        src/list_stockham.cu:595
          transpose_dev                            src/fft_aux.cu:552
          fine_subres_uni_dev  [优先]              src/subres_p.cu:1063
             list_neg_prem_dev                     src/subres_p.cu:553
             list_deg_dev / has_same_val_dev       src/subres_p.cu:211 / :287
             list_next_subres_dev                  src/subres_p.cu:1029
                list_poly_reduce_defective_dev     src/subres_p.cu:513
                list_next_subres_scale2_dev        src/subres_p.cu:870
          [失败] coarse_subres_uni_dev             src/subres.cu:414
        extract_item_dev + inverse_stockham_dev    src/scube.cu:988 / src/stockham.cu:462
    EX_IthDthCoeff(0,0,S) = 结式                   modpn/src/solve2.c:2132
    [CPU] 求根 / 分裂 / 递归                        modpn/src/solve2.c:2560-2700
```
