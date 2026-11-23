# FLINT (3.7.0-dev, 0fc4cb1) — 核心算术、多元稀疏多项式与 FFT 源码调研

> 目标：为 Zym（Rust + Rayon + wgpu）提取可指导扁平 Arena、模算法与 GPU 卸载的硬事实。
> 约定：所有事实附 `path:line`；`[推断]` = 由源码结构推导但未编译/基准验证；`未找到` = 本源码树不存在。
> 版本：`VERSION` = `3.7.0-dev`；HEAD = `0fc4cb181`（PR #2957）。

## 0. 结论摘要（TL;DR）

1. **`fmpz` = 8 字节 `slong`**（`src/flint.h.in:450-451`），内联范围 **±(2^62−1)**：**62 数值位 + 2 位高位 tag**（`:468-478`）。负数为普通 two's-complement（tag `11`），非负 small 为 `00`，`01` = GMP `mpz` 指针；`10` 前缀不可表示。
2. **指针不是低位 tag**：`PTR_TO_COEFF(p)=(p>>2)|(1<<62)`、`COEFF_TO_PTR(x)=x<<2`（`:475-476`）。payload 在 bit61..0，tag 在 bit62；要求对象 **4 字节对齐**（GMP `__mpz_struct` 16 字节，天然满足）。
3. `fmpz` 的 `mpz` 由**线程本地页块 freelist** 管理：16 页/块、约 64 个 `__mpz_struct`、缓存上限 64 limbs；跨线程释放用 `_Atomic(int) count`，块空后整块 `flint_free`（`src/fmpz/link/fmpz_single.c:41-56,88-140,152-200`）。默认 link 为 `fmpz_single.c`（`configure.ac:1187-1196`）。
4. `nmod_t` = **24 字节** `{n,ninv,norm}`（`src/flint.h.in:442-448`）。`ninv` 由一次 `udiv_qrnnd(~n,~0,n<<norm)` 得到，`norm=clz(n)`（Möller–Granlund；`src/ulong_extras/preinvert_limb.c:45-56,148-155`）。一次 `nmod_mul` = 2 次 `mulhi` + 1 次低位乘 + 2 次条件修正（`src/nmod.h:166-181`）。
5. **单次 `nmod_mul` 不用 Montgomery**：它用 `NMOD_MUL_PRENORM`（归一化 Möller–Granlund）。Montgomery 以独立 `nmod_redc_ctx_t` 存在（`nred=-1/n mod 2^64`），用于固定乘数的向量标量乘（64-bit 模）、幂、开方、Miller–Rabin、因式分解、resultant（`src/nmod.h:521-637`；`src/nmod_vec/scalar.c:524-534,601`；`src/nmod/pow_impl.h:141-155`；`src/nmod/sqrt.c:520-560`；`src/ulong_extras/is_prime.c:222-270`；`src/ulong_extras/factor_pollard_brent.c:54-55`；`src/nmod_poly/resultant.c:27-36`）。
6. **Shoup 乘法存在**：`a_precomp=floor(a·B/n)`，`a·b mod n = a·b − hi(a_precomp·b)·n`（`src/ulong_extras.h:701-758`）；批量阈值 `FLINT_MULMOD_SHOUP_THRESHOLD`：Zen4/ARM64=0、Skylake=2、generic=10。
7. `fmpz_mod_ctx` 有 **4 条路径**：`bits<=64`（nmod）、`<=128`（2-limb Barrett，`ninv_limbs=floor(2^256/n)`）、`n=2^64` 特例、`bits>1280`（`fmpz_preinvn`）（`src/fmpz_mod/ctx.c:17-76`）。
8. **mpoly 指数**：所有 field **同宽 `bits`**，`nfields=nvars+(deg?1:0)`，field0 在最低位，`x_0` 在最高位；`N=ceil(nfields/floor(64/bits))`（`src/mpoly/ctx.c:45-53`；`src/mpoly/pack_vec.c:17-53`；`doc/src/algorithms/multivariate/representation.md:52-78`）。**不支持每变量不同位宽**；`bits>64` 时进入多字 mp 模式，指数可任意大（`src/mpoly.h:72-103`；`src/mpoly/exp_bits_required.c:20-48`）。
9. 单字模式下：加法 = 1 次 u64 加；比较 = 1 次带 mask 的无符号比较；整除 = 减法 + guard-bit mask；`max/min` 为无分支位技巧（`src/mpoly.h:331-340,342-374,375-419,770-885`）。
10. 乘法：Johnson heap **O(ℓ_Bℓ_C log min(ℓ_B,ℓ_C))**、内存 O(ℓ_B)；array **O(ℓ_Bℓ_C+D)**；`mul_dense` 即 **Kronecker 代换** + 一元乘法（`doc/src/algorithms/multivariate/multiplication.md:17-126,196-216`）。**mpoly 无 `mul_ks` 函数**（`rg -l mul_ks src/` 仅命中一元 `fmpz_poly`/`nmod_poly`/若干矩阵）。
11. FFT 两套：`src/fft/` = **Schönhage–Strassen over Z/(2^(wn)+1)**，`2^w` 是 `2n` 次单位根，无素数/Montgomery（`src/fft/README:132-145`）；`src/fft_small/` = **8 个固定 50-bit 素数上的 NTT**，首素数 `1108307720798209=63·2^44+1`（`src/fft_small/mpn_mul.c:69-79`；`src/fft_small/default_ctx.c:17`），模乘为 **浮点 double-double + 舍入商**（`src/machine_vectors.h:1014-1080`）。
12. 切 FFT（64-bit）：`mpn` 乘 `FLINT_FFT_SMALL_MUL_THRESHOLD`=240 limbs（Zen4；Intel 500；generic/ARM64 1000），否则 `FLINT_FFT_MUL_THRESHOLD`=32000（`src/mpn_extras/mul.c:41-56`；`src/mpn_extras/x86_64/zen4/flint-mparam.h:18-21`）；`nmod_poly` 按 `NMOD_BITS` 查 `fft_mul_tab[64]`，阈值 80–1326 项（`src/nmod_poly/mullow_fft_small.c:557-614`）。

## 1. 版本、源码地图与依赖

| 项 | 值 | 证据 |
|---|---|---|
| 版本 / commit | `3.7.0-dev` / `0fc4cb181` | `VERSION`；`git log -1` |
| `src/` 模块目录 | 333 | `ls src \| wc -l` |
| 核心 5 模块 LOC | 88,745 | `wc -l` |
| `fft_small` LOC | 15,951 | `wc -l` |

| 目录 | 内容 | 关键入口 |
|---|---|---|
| `src/fmpz.h`, `src/fmpz/` | 任意精度整数（62-bit 内联） | `fmpz_mul`, `_fmpz_promote`, `fmpz/link/*` |
| `src/fmpq/` | 有理数（2×fmpz） | `_fmpq_canonicalise` |
| `src/ulong_extras*` | 机器字数论 | `n_preinvert_limb`, `n_mulmod2_preinv` |
| `src/nmod*`, `src/nmod_mat/` | 单字模环/矩阵 | `nmod_mul`, `nmod_mat_mul` |
| `src/fmpz_mod/` | 任意模长模环 | `fmpz_mod_ctx_init` |
| `src/mpoly*` | 指数编码/堆/序 | `mpoly_ctx_init`, `mpoly_monomial_*` |
| `src/fmpz_mpoly/`, `src/nmod_mpoly/` | 稀疏多元多项式 | `fmpz_mpoly_mul`, `nmod_mpoly_mul` |
| `src/fmpz_poly/`, `src/nmod_poly/` | 一元多项式 | `_fmpz_poly_mulmid`, `_nmod_poly_mul` |
| `src/fft/`, `src/fft_small/` | 整数 FFT / 浮点 NTT | `flint_mpn_mul_fft_main`, `sd_fft_trunc` |
| `src/mpn_extras/` | 手写 mpn 内核 + 每架构调参 | `flint-mparam.h` |

依赖：**GMP**（`mpz`/`mpn`；`fmpz.h` 用 `#if defined(__GMP_H__)` 隐藏 GMP，`src/fmpz.h:29-41`，内部 `fmpz/inlines.c:15` 包含它）；**MPFR**（仅 `arf/arb/acb`）；**pthread**（线程池/freelist）；**BLAS** 可选。

本次阅读：`src/flint.h.in:60-200,430-492`；`fmpz.h:1-330`、`fmpz/{inlines,mul,add,set,preinvn}.c`、`fmpz/link/{single,reentrant,gc}.c`；`fmpq.h:1-80`、`fmpq/canonicalise.c`；`ulong_extras.h:240-760`、`ulong_extras/{preinvert_limb,mulmod_preinv,ll_mod_preinv}.c`；`nmod.h:1-940`、`nmod_types.h`、`nmod_mat/{h,init.c,mul.c,impl.h}`；`fmpz_mod_types.h`、`fmpz_mod/{ctx,mul,add}.c`；`mpoly_types.h`、`mpoly.h:40-920`、`mpoly/{ctx,get_cmpmask,gen_fields,exp_bits_required,pack_vec,unpack_vec,pack_monomials_tight,get_monomial,set_monomial,max_fields,heap_insert1,heap_pop1}.c`；`fmpz_mpoly/{mul,mul_johnson,mul_heap_threaded,mul_array,mul_array_threaded,mul_dense,mul_monomial}.c`；`nmod_mpoly/{mul,mul_johnson,mul_heap_threaded,mul_array}.c`；`fmpz_poly/{mul,mulmid,mulmid_KS,mul_KS,mul_SS}.c`；`nmod_poly/{mul,mul_KS,mul_KS2,mul_KS4,mullow_fft_small}.c`；`fft.h`、`fft/{README,fft_radix2,adjust,adjust_sqrt2,mulmod_2expp1,mul_fft_main,split_bits}.c`；`fft_small.h`、`fft_small/{default_ctx,impl.h,mulmod_satisfies_bounds,sd_fft_ctx,sd_fft,plan,mpn_mul,nmod_poly_mul}.c`、`butterflies.h`；`machine_vectors.h`；`mpn_extras/{mul.c,x86_64/zen4/flint-mparam.h,generic/flint-mparam.h}`；`doc/src/{fmpz_mpoly/index.md,mpoly/index.md,algorithms/multivariate/{representation,multiplication}.md}`。

## 2. 字节级内存布局

### 2.1 `fmpz`：62-bit 内联 + 高位 tag

```c
typedef slong fmpz;  typedef fmpz fmpz_t[1];        /* src/flint.h.in:450-451 */
typedef long long int slong;  typedef unsigned long long int ulong;  /* :90-96 */
#define SMALL_FMPZ_BITCOUNT_MAX (FLINT_BITS - 2)                     /* :468 */
#define COEFF_MAX ((WORD(1) << SMALL_FMPZ_BITCOUNT_MAX) - WORD(1))   /* :472 */
#define COEFF_MIN (-((WORD(1) << SMALL_FMPZ_BITCOUNT_MAX) - WORD(1))) /* :471 */
#define PTR_TO_COEFF(x) (((ulong)(x) >> 2) | (WORD(1) << (FLINT_BITS-2))) /* :475 */
#define COEFF_TO_PTR(x) ((mpz_ptr) ((ulong)(x) << 2))                     /* :476 */
#define COEFF_IS_MPZ(x) (((x) >> SMALL_FMPZ_BITCOUNT_MAX) == WORD(1))     /* :478 */
```

64-bit：`COEFF_MAX = 2^62−1 = 4611686018427387903`，`COEFF_MIN = −(2^62−1)`，`sizeof(fmpz)=8`（LP64；`flint.h.in:90-96`）。

```
fmpz (8 bytes)
bit  63 62 | 61 ......................................... 0
  +--------+-------------------------------------------+
  | 0   0  | value (62-bit 无符号)                       |  0 <= v <= 2^62-1
  +--------+-------------------------------------------+
  | 1   1  | value (62-bit two's complement)            |  -(2^62-1) <= v <= -1
  +--------+-------------------------------------------+
  | 0   1  | (mpz_ptr >> 2) (62-bit)                    |  *f = GMP __mpz_struct*
  +--------+-------------------------------------------+
  | 1   0  | 未使用                                      |
  +--------+-------------------------------------------+
```

- 负 small 的 tag 为 `11`：`11` 前缀覆盖 `[-2^62, -1]`，但 FLINT 的规范范围是 `[-(2^62-1), -1]`（`-2^62 = 0xC000000000000000` 是一个“洞”，API 的 set/neg 遇到它都走 promote，见 `src/fmpz.h:146-183`）。`10` 前缀对应 `[-2^63, -2^62-1]`，完全未使用。
- 指针编码：`p=0x...5670` → `p>>2=0x...159c` → tagged `0x4000...159c`；`COEFF_TO_PTR` 左移 2 位恢复，低 2 位补 0。**不是低位 tag**，要求 `p%4==0`。
- `mpz` 影子类型 `struct {int alloc; int size; nn_ptr ptr;}` = 16 字节，与 GMP `__mpz_struct` 逐字段同布局；`FMPZ_TO_ZZ(x)` 就是 `COEFF_TO_PTR`（`src/fmpz_types.h:22-31`）。这允许公共头不含 `gmp.h`。

**提升/降级**

| 操作 | 行为 | 证据 |
|---|---|---|
| `fmpz_init_set_ui/si` | 超区间 → `_fmpz_init_promote_*` | `src/fmpz.h:88-104` |
| `fmpz_set_si/ui/neg_ui` | 超区间 → `_fmpz_promote_*` | `:146-183` |
| `fmpz_mul`（small×small） | `smul_ppmm` 得 128-bit；`hi!=0` 直接建 2-limb `mpz` | `src/fmpz/mul.c:143-162`；`src/fmpz.h:200-231` |
| `fmpz_add`（small+small） | `c1+c2 ∈ [-2^63+2,2^63-2]` 不溢出，`fmpz_set_si` 自动决定 | `src/fmpz/add.c:15-33` |
| `_fmpz_demote_val` | `_mp_size∈{-1,0,1}` 且 `|v|<=COEFF_MAX` 时释放并写回 small | `src/fmpz/link/fmpz_single.c:246-270` |

### 2.2 `fmpq`

```c
typedef struct { fmpz num; fmpz den; } fmpq;   /* 16 bytes, align 8 */
```
规范形：`den>0`、`gcd(|num|,den)=1`、零为 `0/1`（`src/fmpq/canonicalise.c:16-45`）；`fmpq_init` 置 `{0,1}`（`src/fmpq.h:36-40`）。

### 2.3 `nmod_t`、`fmpz_mod_ctx`、`fmpz_preinvn`

```
nmod_t (24 B)         0        8        16
                      +--------+--------+--------+
                      |   n    |  ninv  |  norm  |
                      +--------+--------+--------+
fmpz_mod_ctx (112 B)  n(8) fxn(24) nmod_t(24) n_limbs[3](24) ninv_limbs[3](24) huge(8)
nmod_red3_precomp(40) qhi qlo b1 b2 nosub       nmod_redc_ctx(32) nmod_t + nred
fmpz_preinvn(24)      dinv ptr(8) n(8) norm(8)
```

`fmpz_mod_ctx` 的 4 条路径见 §0 第 7 条；结构定义 `src/fmpz_mod_types.h:21-32`，初始化 `src/fmpz_mod/ctx.c:17-76`，`ninv_limbs = floor(2^(4·FLINT_BITS)/n)`（`:55-63`）。`nmod_red3_precomp_struct` 见 `src/nmod.h:203-211`，`nmod_redc_ctx_struct` 见 `:622-637`，`fmpz_preinvn_struct {nn_ptr dinv; slong n; flint_bitcnt_t norm;}` 见 `src/fmpz_types.h:44-51`。

### 2.4 容器尺寸（LP64，按源码字段复算）

| 类型 | 字段 | sizeof | 证据 |
|---|---|---|---|
| `nmod_mat_struct` | `entries,r,c,stride,nmod_t mod` | **56** | `src/nmod_types.h:19-30` |
| `nmod_poly_struct` | `coeffs,alloc,length,nmod_t mod` | **48** | `:32-40` |
| `nmod_mpoly_struct` | `coeffs,exps,length,bits,coeffs_alloc,exps_alloc` | **48** | `:66-75` |
| `fmpz_mpoly_struct` | `coeffs,exps,alloc,length,bits` | **40** | `src/fmpz_types.h:107-115` |
| `mpoly_ctx_struct` | 见 2.5 | **608** | `src/mpoly_types.h:33-42` |
| `dot_params_t` | `method,pow2_precomp` | **16** | `src/nmod_types.h:122-125` |

`nmod_mat` 行主序：`entries[i*stride+j]`，`stride>=c`，`calloc(r*stride)`（`src/nmod_mat.h:30`；`src/nmod_mat/init.c:19-37`）。无分块/打包。

### 2.5 `mpoly_ctx_struct` 与指数向量布局

```c
typedef struct {
    slong nvars; slong nfields; ordering_t ord; int deg; int rev;
    slong lut_words_per_exp[FLINT_BITS];        /* [64] */
    unsigned char lut_fix_bits[FLINT_BITS];     /* [64] */
} mpoly_ctx_struct;                             /* src/mpoly_types.h:33-42 */
```

`mpoly_ctx_init`：`nfields = nvars + deg`；`lut_words_per_exp[b-1] = (nfields-1)/(64/b)+1`；`lut_fix_bits[b-1]` 取“同字数下最大 b”（`src/mpoly/ctx.c:17-63`）。`MPOLY_MIN_BITS=8`（`src/mpoly_types.h:23`）。3 变量 LEX 在 64-bit 下 `b=21`，2 变量 `b=32`（`doc/.../representation.md:72-78`）。

**sp（单字）模式**：每个字装 `m=floor(64/b)` 个 field，field 不跨字，`N=ceil(k/m)`。field 编号：LEX/DEGLEX `field(n-1-i)=e_i`，DEGREVLEX `field(i)=e_i`；度序额外 `field(n)=Σe_i`（`src/mpoly/gen_fields.c:18-38`；`src/mpoly/set_monomial.c:19-44`；`doc/src/fmpz_mpoly/index.md:56-58`）。

```
例: nvars=3, ORD_DEGLEX, nfields=4, 需 10 bit -> fix_bits -> b=16, N=1
63      48 47      32 31      16 15       0
+----------+----------+----------+----------+
|  deg     |   x_0    |   x_1    |   x_2    |   (field3..field0)
+----------+----------+----------+----------+
```

（LEX 无 degree 时从高到低为 `x_0,x_1,x_2`；DEGREVLEX 时 `field(i)=e_i` 且 degree 仍在最高 field。）

**mp 模式**：`bits>64 && bits%64==0`，每 field 占 `bits/64` 字，`N=nfields·bits/64`（`src/mpoly.h:72-77`；`representation.md:82-85`）。溢出不会抛错：`Abits = 1+bitcount(max_fields)` 再 `mpoly_fix_bits`，超过 64 自动变 mp（`src/fmpz_mpoly/mul_johnson.c:471-475`）；`max_fields` 是 `fmpz`，故指数无上限。

**多项式对象**：

```
fmpz_mpoly (40 B 头)
  coeffs: [c0][c1]...[c_{L-1}]           (L*8 B, SoA)
  exps:   [e0_0..e0_{N-1}][e1_0..]...    (L*N*8 B, 定长 stride)
  alloc, length=L, bits=b
```

`nmod_mpoly` 同构，`coeffs` 为 `ulong*`（`src/nmod_types.h:66-75`）。上传 GPU 只需两次 `memcpy`，无指针追逐。

## 3. 生命周期、不可变性与并发

- `fmpz` 值语义：`fmpz_t` 是 1 元数组，赋值复制 8 字节；大数时复制 tagged 指针会双重释放，故 API 用 `fmpz_set`/`fmpz_init_set` 深拷贝（`src/fmpz.h:72-86`）。`init` 只置 0，`clear` 只在 big 时释放（`:59-60`）。
- **默认分配器**（`fmpz_single.c`）：TLS freelist + 16 页块；页头存 `{_Atomic int count; pthread_t thread; void *address}`；跨线程释放走原子计数，块空后整块 free；`_mp_alloc>64` 时缩回 2 limbs（`:41-56,88-140,152-220`）。small 路径零原子。
- `mpoly`：手工 `malloc/realloc`，无 GC/引用计数/hash-consing；`_fmpz_mpoly_fit_length` 至少 **2×** 扩容（`src/fmpz_mpoly/fit_length.c:15-24`）；缩短时对尾部 `_fmpz_demote`（`:38-45`）。
- 线程池：`thread_limit = min(ℓ_B,ℓ_C)/512`（`src/fmpz_mpoly/mul.c:256,318`；`nmod_mpoly/mul.c:155,217`）；`ndivs=4*nthreads`，`divs[i].lower=((i+1)/ndivs)^2·ℓ_Bℓ_C`（`src/fmpz_mpoly/mul_heap_threaded.c:658,680-686`；`nmod_mpoly/mul_heap_threaded.c:605,626-632`），worker 用 `base->idx` 原子取任务，结果按 division 顺序 `memcpy` 拼接。
- `fft_small::mpn_ctx_t` 是 **TLS**（`src/fft_small/default_ctx.c:15`）；`sd_fft_ctx` 的 `w2tab_depth` 是 `_Atomic`，`sd_fft_ctx_fit_depth` relaxed load，不足才加锁扩容（`src/fft_small.h:264-274`；`src/fft_small/sd_fft_ctx.c:156-220`）。`nmod_poly_mul` 在多素数时按素数并行（`src/fft_small/nmod_poly_mul.c:675-690`）。
- `nmod_mat` 无共享状态，纯函数；`fmpz_mod` 上下文只读。

## 4. 规范化与核心算法

### 4.1 机器字模乘

**Möller–Granlund（主路径）**：

```c
ulong n_mulmod2_preinv(ulong a, ulong b, ulong n, ulong ninv) {
    umul_ppmm(p1, p2, a, b);
    return n_ll_mod_preinv(p1, p2, n, ninv);
}                                                   /* src/ulong_extras.h:519-531 */
```
`n_ll_mod_preinv`：`q1:q0 = ninv*u1 + u1:u0; r = u0-(q1+1)*n; if(r>q0) r+=n; return r<n?r>>norm:(r-n)>>norm`（`src/ulong_extras/ll_mod_preinv.c:28-71`）。2 次 `umul_ppmm`（`a*b`、`ninv*p_hi`）+ 1 次低位乘 `(q1+1)*n` + 2 次条件修正。

`nmod_mul` 先归一化：`NMOD_MUL_PRENORM(res, a, b<<mod.norm, mod)`（`src/nmod.h:346-353`，宏 `:166-181`）。`n_preinvert_limb` 一次 `udiv_qrnnd(~n,~0,n<<norm)`（`src/ulong_extras/preinvert_limb.c:45-56,148-155`）。

**Shoup（固定乘数）**：`a_precomp=floor(a·B/n)`（`udiv_qrnnd(a,0,n)` 或 `preinv`），`a·b−hi(a_precomp·b)·n`，一次条件减（`src/ulong_extras.h:701-758`）。`NMOD_CAN_USE_SHOUP = norm>0`（`src/nmod.h:135`）。用于 `nmod_vec/mat scalar_mul`、`nmod_poly_evaluate`（`src/nmod_vec/scalar.c:513,605`；`src/nmod_mat/scalar.c:111,188`；`src/nmod_poly/evaluate_nmod.c:228`）。

**Montgomery（固定乘数/长链路径）**：`nred=n_binvert(-n)`；`n_ll_redc(x)=(hi−lo)+(n&−(hi<lo))`（无分支，`src/nmod.h:595-603` 注释：gcc 14 把 if-else 编译为分支导致慢 2–4.7×）；`n_ll_redc_fast` 保持 `[0,2n)` lazy（`:553-617`）。使用点：`_nmod_vec_scalar_mul_nmod_redc`（64-bit 模且 `len>=8`，`src/nmod_vec/scalar.c:524-534,601`）、`nmod_pow`（`src/nmod/pow_impl.h:141-155`）、`nmod_sqrt`（`src/nmod/sqrt.c:520-560`）、`n_is_prime`（`src/ulong_extras/is_prime.c:222-270`）、`factor_pollard_brent`（`src/ulong_extras/factor_pollard_brent.c:54-55`）、`nmod_poly_resultant`（`src/nmod_poly/resultant.c:27-36`）。

**三字归约** `nmod_red3_precomp`：`qhi:qlo=floor(B^2/n)`（n<2^63，Barrett）或 `b1=B mod n, b2=B^2 mod n`（n≥2^63，fold）；`nosub` 预判能否省一次减（`src/nmod.h:199-250`；`src/ulong_extras.h:259-330`）。宏分层：`NMOD_RED`/`RED2`/`RED2_BOUNDED`/`RED3`/`RED3_BOUNDED`/`RED3_FOLD_FULLWORD`/`MUL_PRENORM`/`MUL_FULLWORD`（`src/nmod.h:31-197`）。

### 4.2 `fmpz_mod`

- `bits<=64`：`nmod_mul`；`n=2^64`：普通 64-bit 乘；`bits<=128`：`_fmpz_mod_mul2` 的 2-limb Barrett，`x=b·c(4字); z=(x>>64)·ninv(5字); q=(z>>192)·n(4字); x-=q;` 至多 2 次条件减（`src/fmpz_mod/mul.c:50-120`）。
- `bits<=128` 加法：`add_sssaaaaaa` 得 3 字，一次 `sub_dddmmmsss` 条件减（`src/fmpz_mod/add.c:44-66`）；`bits>128` 退化为 `fmpz_add` + 比较/减法（`:68-78`）。

### 4.3 单项式运算 = 整数运算

| 操作 | 实现 | 复杂度 | 证据 |
|---|---|---|---|
| `monomial_add/sub` | 逐字 `+/-`（guard bit 吸收，无进位传播） | O(N) | `src/mpoly.h:233-256` |
| `monomial_add_mp/sub_mp` | `__gmpn_add_n/sub_n` | O(N) | `:242-263` |
| `monomial_mul_ui(_mp)` | 逐字乘 / `__gmpn_mul_1` | O(N) | `:567-580` |
| `monomial_cmp` | **从最高字向下**比较 `(a[i]^mask[i])` | O(N)，通常 N=1 | `:871-885` |
| `monomial_cmp1` | 1 字 `(a^mask)` vs `(b^mask)` | O(1) | `:770-780` |
| `monomial_divides` | 逐字减 + `(diff & overflow_mask)!=0` 判负 | O(N) | `:406-419` |
| `monomial_divides_mp` | `mpn_sub_n` + 每 field 最高字符号位 | O(N) | `:436-452` |
| `monomial_max/min` | mask 位技巧，**无分支** | O(N) | `:342-374` |

`max` 的无分支写法（`src/mpoly.h:342-356`）：`s=mask+exp2-exp3; m=mask&s; m=m-(m>>(bits-1)); max=exp3+(s&m);`。`overflow_mask` 在每个 field 的最高位为 1（`:331-340`）。

**比较 mask**（`src/mpoly/get_cmpmask.c:14-42`）：LEX/DEGLEX 全 0；DEGREVLEX 除最高 degree field 外全 1。于是 `(a^mask)` 的无符号比较 = 先 degree 正序、再各变量逆序（revlex）。

```
DEGREVLEX, nvars=3, nfields=4, bits=16, N=1
cmpmask=0x0000_FFFF_FFFF_FFFF     a=[deg|x0|x1|x2]
cmp: 从 bit63 向下比较 (a^cmpmask) 与 (b^cmpmask)
```

### 4.4 乘法

**顶层调度**（`src/fmpz_mpoly/mul.c:210-345`；`src/nmod_mpoly/mul.c:120-260`）：

```
len 0 -> 0
B.len==1/C.len==1 -> mul_monomial                (仅 fmpz；nmod 无)
nvars==1 && bits<=64 -> _try_dense_univar -> _fmpz_poly_mul
max_fields 线性扫描 -> min<20 || max<50 -> Johnson heap
bits>64 -> 请求线程 -> Johnson/threaded heap
_try_dense -> mul_dense(Kronecker)
try_array -> mul_array(_threaded)
否则 -> mul_heap_threaded / mul_johnson
```

阈值：`max_bit_size = min(64/3+16,61) = 37`；`dense_size=Π(Bdeg_i+Cdeg_i+1)`，`dense_size>=2^37` 放弃；接受条件 `dense_size < product_count/128`（array 可用）或 `/32`（否则）（`src/fmpz_mpoly/mul.c:20-58`）。`_try_array_LEX`：`dense<=50,000,000 && dense/(ℓ_Bℓ_C)<10`；`_try_array_DEG`：`<=5,000,000` 且 `d^m/m!` 估计填充率 >10%（`:78-113`）。array 自身硬上限 `MAX_ARRAY_SIZE=300,000`、`MAX_LEX_SIZE=300`、`BLOCK=128`（`src/fmpz_mpoly/mul_array.c:26-28`；`nmod_mpoly/mul_array.c:21-23`）。

**Johnson heap**（`src/fmpz_mpoly/mul_johnson.c:27-230`；`nmod_mpoly/mul_johnson.c:20-130`）：

```
heap <- {(0,0), β0+γ0}
while heap 非空:
   m = 最大 key; 弹出同一 key 的整条链 (i,j)，累加 Σ b_i c_j
   对每个 (i,j):
     if i+1<ℓ_B && hind[i+1]==2j+1: insert (i+1,j)
     if j+1<ℓ_C && hind[i]&1 && (i==0 || hind[i-1]>=2(j+2)+1): insert (i,j+1)
   if 累加非零: append (m,Σ)
```

- 链式合并：同指数节点直接挂到 `heap[j].next`（`src/mpoly/heap_insert1.c:17-56`）；弹出为标准堆 sift（`src/mpoly/heap_pop1.c:15-42`）。
- 系数：`fmpz` 双方 small 时用 `smul_ppmm`+`add_sssaaaaaa` 的 **3 字有符号累加器**，最后 `fmpz_set_signed_uiuiui`；否则 `fmpz_addmul`（`mul_johnson.c:100-160`）。`nmod` 无条件 3 字累加 + 最后 `NMOD_RED3`（`nmod_mpoly/mul_johnson.c:75-105`）。
- 复杂度：**ℓ_Bℓ_C 次系数乘 + ≤ℓ_Bℓ_C·log2(ℓ_B+1) 次 key 比较 + O(ℓ_B) 额外内存**；总是交换使 `ℓ_B=min`（`doc/.../multiplication.md:110-126`）。

**array**：按 `x_0` 指数切片，每 slice 为稠密数组（下标由 `mpoly_pack_monomials_tight` 的 Horner 混合基数得到，`src/mpoly/pack_monomials_tight.c:14-32`）；内核三重循环分块（`mul_array.c:40-70`），内层 `D[exp2[i]+exp3[j]] += c2*c3`；`nmod` 按上界选 1/2/3 字累加器并在输出时 `NMOD_RED`/`NMOD_RED3`（`src/nmod_mpoly/mul_array.c:257-320`）。复杂度 **O(ℓ_Bℓ_C+D)**。

**dense = Kronecker**：`fmpz_mpoly_mul_dense` 转 `fmpz_mpolyd_t`，索引 `off=e_{n-1}+d_{n-1}(e_{n-2}+...)`，再调 `_fmpz_poly_mul`（`src/fmpz_mpoly/mul_dense.c:60-200`；`doc/.../multiplication.md:196-216`）。**mpoly 没有 `mul_ks` 函数**；显式 KS 只在一元：`_nmod_poly_mul_KS`（`mul_KS.c`）、`KS2`（在 `±2^b` 求值，`mul_KS2.c:14-30`）、`KS4`（在 `±2^b,±2^-b` 求值，`mul_KS4.c:14-45`）；`fmpz_poly` 的 KS 位宽 `bits=bits1+bits2+ceil(log2 len)+sign`（`src/fmpz_poly/mulmid_KS.c:141`）。

**多线程**：`ndivs=4t`，按输出秩 `((i+1)/ndivs)^2·ℓ_Bℓ_C` 切出 `[start,end)` 阶梯条带；每 division 对每行取连续列区间，受限 heap；最后按序拼接（`src/fmpz_mpoly/mul_heap_threaded.c:444-760`；`nmod_mpoly/mul_heap_threaded.c:440-700`）。array_threaded 按主变量 `x_0` 的指数切 chunk，按工作量降序动态分配（`src/fmpz_mpoly/mul_array_threaded.c:222-330`）。

### 4.5 FFT / NTT

**`src/fft/`（Schönhage–Strassen）**：环 `p=2^(wn)+1`，`2^w` 是 `2n` 次根；系数存 `l+1` limbs，“最高 limb 存进位”，加减不立即模 `p`（`src/fft/README:132-150`）。蝶形 `[a,b]->[a+b,z^i(a-b)]`，`z^i` 用“位移+limb 偏移+环绕”（`src/fft/fft_radix2.c:11-45`；`src/fft/adjust.c:11-35`）；非 2 幂长度用 truncated FFT + sqrt2（`adjust_sqrt2.c:11-65`）；MFA 做 R×C 矩阵分解（`README:171-190`）。入口 `flint_mpn_mul_fft_main`：`depth=6,w=1`，`depth<11` 用 `mul_truncate_sqrt2`，否则 `mul_mfa_truncate_sqrt2`（`src/fft/mul_fft_main.c:18-82`）。`fft_mulmod_2expp1` 在 `limbs<=128` 走 basecase，否则 Nussbaumer（`src/fft/mulmod_2expp1.c:183-205`）；`fft_adjust_limbs` 将 limbs 向上取整到 `2^(depth1+1)` 的倍数（`:207-230`）。**无显式最大长度**；`FFT_N_NUM=19` 表覆盖 depth 12..30，超出用表尾（`:192`）。

**`src/fft_small/`（固定素数浮点 NTT）**：8 个 50-bit 素数（源码直接列出，`src/fft_small/mpn_mul.c:69-79`；由 `next_fft_number` 逐次下降并测素（主分支 `p-2^(v2(p-1)+1)`；位宽下降/2-valuation 下降时另有两条规则，见 `mpn_mul.c:1004-1020`；上下文构造 `:1080-1100`））：

| i | p | bits | v2(p-1) | i | p | bits | v2(p-1) |
|---|---|---|---|---|---|---|---|
|0|1108307720798209|50|44|4|699289395265537|50|42|
|1|659706976665601|50|43|5|1022545813831681|50|41|
|2|1086317488242689|50|42|6|1013749720809473|50|41|
|3|910395627798529|50|42|7|868614185943041|50|41|

- 原根：`primitive_2power_root = n_quadratic_nonresidue(p)^((p-1)>>v)`（`src/fft_small/sd_fft_ctx.c:34-40`）；twiddle `w2tab[k]` 存 `2^(k+1)` 次根（`fft_small.h:130-205`）。
- **最大长度**：`depth<=SD_FFT_CTX_W2TAB_SIZE=40` 且 `depth<=v2(p-1)`，故单素数最大 `2^40 ≈ 1.10e12` 点（`fft_small.h:206`；`mulmod_satisfies_bounds.c:289-310`）。
- **模乘**：浮点 Barrett，不是 Montgomery：`h=a*b; q=round(h/n); l=fma(a,b,-h); return fma(-q,n,h)+l`（`src/machine_vectors.h:1023-1040`）。`mulmod_fast` 用 `vroundpd` 或 magic `1.5·2^52`（`:905-945,1064-1080`）。正确性由 `fft_small_mulmod_satisfies_bounds` 建上下文时检查（`src/fft_small/mulmod_satisfies_bounds.c:130-306`；`sd_fft_ctx.c:60-64` 抛错）。
- **SIMD**：`vec2n=__m128i`、`vec4n=__m256i`、`vec4d=__m256d`、`vec8d=2×__m256d`、`vec8dz=__m512d`（`machine_vectors.h:77-98`）；`vec4d_mulmod` 由宏生成（`:1023-1040`），`VEC_SZ=4`（`fft_small.h:386`）；NEON/generic 同接口（`machine_vectors.h:1962-1990`）。
- **plan**：`np=1` 若模数等于内置素数（`fft_small/impl.h:21-38`）；直接 FFT 需素数、`bits>=20`、`bn>=100`、`p-1` 有足够 2-valuation（`plan.c:350-380`）；否则按 `prod_primes(np)>=len_bound·2^prod_bits` 递增 np≤8（`plan.c:381-410`）；mpn 路径优先 two-prime（`FLINT_MPN_MUL_NP2_MAX_AN=40000`，`plan.c:466-490`；`fft_small.h:483`）。

**何时切 FFT**：

| 层次 | 条件 | 证据 |
|---|---|---|
| `mpn` 整数乘 | `yn>=FLINT_FFT_SMALL_MUL_THRESHOLD`（Zen4 240/Intel 500/generic 1000）或非平衡 `xn+yn>2T && 3yn>T` | `src/mpn_extras/mul.c:41-56`；`zen4/flint-mparam.h:18` |
| 无 fft_small | `FLINT_FFT_MUL_THRESHOLD=32000` limbs | `mul.c:52-55`；`zen4:21` |
| `nmod_poly_mul` | `len>=370`（小模数）或 `cutoff_len>=fft_mul_tab[bits-1]` | `src/nmod_poly/mul.c:27-42`；`mullow_fft_small.c:578-614` |
| `fmpz_poly` | 最终 `_mulmid_KS` vs `_mulmid_SS`，SS 仅在特定带 | `src/fmpz_poly/mulmid.c:561-583` |

## 5. 无状态数据流图与 CPU/GPU 切分

### 5.1 `fmpz_mpoly_mul`（CPU 绑定）

```
B,C (coeffs[], exps[L*N])
   | max_fields 线性扫描 + fmpz max                     [CPU-控制]
   v
 min/max/bits 判定                                      [CPU-控制]
   +-- nvars==1 & bits<=64 -> dense_univar -> _fmpz_poly_mul   [CPU-控制+GMP]
   +-- dense 估计 -> mul_dense (KS) -> GMP/FFT           [CPU-控制+GMP]
   +-- try_array  -> mul_array(_threaded)                [CPU-控制 + 内层 scatter]
   +-- else       -> mul_heap_threaded / johnson         [CPU-控制 必须]
```

`fmpz` 系数会触发 `_fmpz_promote`/freelist，内层累加**不可**搬 GPU；只有 `nmod` 系数可以。

### 5.2 `nmod_mpoly` array 路径（可 GPU 化）

```
[传输 H2D] expsB/expsC (u64), coeffsB/coeffsC
   |
   v
for each output slice Pi:                              [CPU-控制] (Al+Bl-1 个)
   zero D[array_size]                                  [GPU-数据并行]
   for i+j=Pi: for a in slice i: for b in slice j:
       off = pack(expA[a]+expB[b])                     [GPU-数据并行]
       D[off] += cA[a]*cB[b]                           [GPU-数据并行] atomicAdd
   scan D -> nonzero terms                             [GPU-数据并行] prefix-sum
   |
   v
[传输 D2H]
```

`nmod` 内层（`src/nmod_mpoly/mul_array.c:27-125`）是纯整数乘加，唯一分支 `if (coeff!=0)` 可谓词化；`off=exp2[i]+exp3[j]`（或 `2*(...)`）是纯加法。

### 5.3 `fft_small` NTT（GPU 迁移首选）

```
a[], b[] (mod n)
   | plan: np,offset,depth,ztrunc                        [CPU-控制]
   v
import/split: bits-bit chunk -> double mod p_i           [CPU-SIMD]
   | [传输 H2D]（若 GPU）
   v
forward NTT: 每层 block 独立，radix-2/4 butterfly
  + 256 项 block + 4x4 寄存器 basecase                   [CPU-SIMD] [GPU-数据并行]
   v
pointwise: out[i]=a[i]*b[i]*m_i mod p_i                  [GPU-数据并行]
   v
inverse NTT（DIF，按层独立）                              [GPU-数据并行]
   v
export/CRT: Garner + 多字进位链                           [CPU-控制]
   | [传输 D2H]
   v
z[] (ulong limbs)
```

**无分支、可整段搬 GPU**：

1. NTT 层内循环：`sd_fft_trunc` 的每层是定长 `for block`/`for j`，`MOTH_J_IS_Z` vs `_NZ` 是编译期选择（`butterflies.h:60-90`），运行时无数据相关分支；所有 lane 同一 `mulmod`。
2. pointwise multiply：纯 elementwise（`fft_small.h:290-293`）。
3. `nmod_mat` dot：`NMOD_RED3` 全为 `umul_ppmm`/`add_ssaaaa`/条件减（`src/nmod.h:94-100`；`src/nmod_mat/mul.c:82-160`）。
4. monomial add/sub/divides/max/min：字级 mask 运算（§4.3）。
5. dense array 内层 `D[off]+=...`，仅外层 `if (coeff!=0)` 需谓词。

**必须留 CPU**：Johnson heap（pop/push/链遍历 + `hind` 状态）；算法选择（`_try_dense/_try_array`）；稀疏输出扫描/规范化（`append_array_*`、`_fmpz_mpoly_set_length`、fmpz 升降级）；CRT/Garner 进位链；任何 `fmpz` 大数运算；`fft/` 的跨 limb 环绕（`mpn_mul_2expmod_2expp1`）。

**可直传显存的数据**：`fmpz` small 数组（8 B/项，但建议拆成 `SmallArray<i64>` + `BigId`）；`nmod_mpoly.coeffs`（8 B/项）；`exps`（N*8 B/项，N 固定）；`nmod_mat.entries`（r*stride*8，连续）；`fft_small` 的 double 缓冲（8 B/点，4096 B 对齐）。

## 6. 可复用常数、素数表与魔数

### 6.1 fmpz / 字长

| 用途 | 值 | 位宽 | 来源 | 备注 |
|---|---|---|---|---|
| small 数值位 | 62 | — | `src/flint.h.in:468` | `FLINT_BITS-2` |
| `COEFF_MAX/MIN` | `±(2^62-1)` | 62 | `:471-472` | |
| mpz tag | bit62=1,bit63=0 (`01`) | 2 | `:475-478` | 高位 tag |
| 指针右移 | 2 | — | `:475-476` | 4 字节对齐 |
| `MPZ_MIN_ALLOC` | 2 limbs | — | `:481` | |
| `FLINT_MPZ_MAX_CACHE_LIMBS` | 64 | — | `fmpz/link/fmpz_single.c:44` | 超出缩回 2 |
| `PAGES_PER_BLOCK` / `MPZ_BLOCK` | 16 / 64 | — | `:52 / :55` | 64 KiB 块 |

### 6.2 nmod / fmpz_mod

| 用途 | 值 | 来源 | 备注 |
|---|---|---|---|
| `nmod_t` | 24 B `{n,ninv,norm}` | `src/flint.h.in:442-448` | |
| `norm` | `clz(n)` | `src/ulong_extras/preinvert_limb.c:148-155` | |
| `ninv` | `floor((B^2−1−nB)/(n·2^norm))`（norm=0 时即 `floor((B^2−1)/n)−B`） | `:45-56` | Möller–Granlund |
| `flint_invert_limb_tab` | 256×u16 (`2^19-3·2^8`) | `:21-42` | 64-bit |
| `rec_word_tab`（32-bit） | 512×u16 (`2^24-2^14+2^9`) | `:70-104` | |
| `NMOD_CAN_USE_SHOUP` | `norm>0` | `src/nmod.h:135` | |
| `NMOD_IS_HALFLIMB` | `n<=2^32` | `:136` | |
| `NMOD_CAN_USE_MUL_BOUNDED` | `norm∈[2,61]` | `:430-431` | |
| `NMOD_CAN_USE_FMMA_BOUNDED` | `norm∈[3,61]` | `:432-433` | |
| Shoup 阈值 | Zen4/ARM64 0，Skylake 2，generic 10 | `zen4:42`,`skylake:42`,`generic:40` | `FLINT_MULMOD_SHOUP_THRESHOLD` |
| Shoup 预计算 | Zen4 0（硬件除法），ARM64 1 | `zen4:48`,`arm64:51` | `PREINV` |
| Montgomery `nred` | `-1/n mod 2^64` | `src/nmod.h:630-636` | `n_binvert(-n)` |
| `nmod_red3_precomp` | 40 B | `:203-211` | |
| `nmod_redc_ctx` | 32 B | `:622-637` | |
| fmpz_mod 单字 | `bits<=64` | `src/fmpz_mod/ctx.c:36-42` | nmod |
| fmpz_mod 双字 | `bits<=128` | `:43-64` | `ninv=floor(2^256/n)` |
| `2^64` 特例 | `n_limbs={0,1,0}` | `:47-53` | |
| `preinvn` | `bits>1280` | `:65-70` | |
| `FMPQ_RECONSTRUCT_HGCD_CUTOFF` | 500 | `src/fmpq.h:29` | |

### 6.3 nmod_mat（Zen4）

| 参数 | 值 | 来源 |
|---|---|---|
| `SIMD_MIN_DIM` | 8 | `zen4/flint-mparam.h:132` |
| `SIMD_STRASSEN_CUTOFF` | 320 | `:135` |
| `U52_MIN_BITS` / `U52_LO_MAX_BITS` | 32 / 26 | `:136-137` |
| `K52_MIN_BITS` | 33 | `:138` |
| `FP50_MAX_BITS` | 50 | `:139` |
| `BLAS_1PASS_CUTOFF` / `_MT` | 0 / 0（关闭） | `:133-134` |
| `U52_MIN_K` | 12 | `:157` |
| `FP50_U32_MIN_K/MAX_K` | 1/3 | `:148-149` |
| `ROWS_U64_MIN_COLS` | 6 | `src/nmod_mat/impl.h:119` |
| tiny 上限 | 8 | `src/nmod_mat/mul.c:55-60,171-174` |
| u8 路径 | `n<=255 && min_dim>=8` | `:272` |

### 6.4 mpoly / 乘法

| 用途 | 值 | 来源 |
|---|---|---|
| `MPOLY_MIN_BITS` | 8 | `src/mpoly_types.h:23` |
| `MPOLY_NUM_ORDERINGS` | 3 | `:31` |
| 单字每字 field 数 | `floor(64/bits)` | `src/mpoly.h:62-70` |
| `_try_dense` `max_bit_size` | 37 | `src/fmpz_mpoly/mul.c:23` |
| dense 接受比 | `/128`（array 可用），`/32`（否则） | `:55,57` |
| `_try_array_LEX` 上限 / 填充率 | 50,000,000 / `<10` | `:80-81` |
| `_try_array_DEG` 上限 | 5,000,000 | `:111` |
| Johnson 小规模 | `min<20` 或 `max<50` | `:262`；nmod `:161` |
| `thread_limit` | `min/512`（自动），`min/16`（显式） | `:256`；`mul_heap_threaded.c:898` |
| division 数 / 秩 | `4t` / `((i+1)/ndivs)^2·ℓ_Bℓ_C` | `mul_heap_threaded.c:658,680-686`；nmod `:605,626-632` |
| heap 起始容量 | `len2+4` | `mul_johnson.c:48` |
| `BLOCK` / `MAX_ARRAY_SIZE` / `MAX_LEX_SIZE` | 128 / 300,000 / 300 | `mul_array.c:26-28`；nmod `:21-23` |
| nmod_poly classical | `len2<=5`；`3cutoff<2max(bits,10)` | `src/nmod_poly/mul.c:21,36` |
| nmod_poly KS / KS2 / KS4 | `cutoff·bits<800`；`cutoff·(bits+1)^2<100000`；else | `:38,40` |
| fmpz_poly toom_max 带 | `bsum>=3000`：16/12/10/8/6 | `src/fmpz_poly/mulmid.c:439-448` |
| fmpz_poly SS 带 | `bsum∈[1900,4400]`，`len2∈[16,512]` 等 | `:294-313` |
| fmpz_poly fft_small 入口 | `len2>=100`（截断）/`>=80`（完整） | `:316-330` |

### 6.5 fft / fft_small

| 用途 | 值 | 来源 |
|---|---|---|
| `fft_small` 对齐 | 4096 | `src/fft_small.h:18` |
| `LG_BLK_SZ` / `BLK_SZ` | 8 / 256 | `:37-38` |
| `W2TAB_INIT` / `W2TAB_SIZE` | 12 / 40（**max depth 40**） | `:205-206` |
| `MPN_CTX_NCRTS` / `VEC_SZ` | 8 / 4 | `:384,386` |
| `TWO_POWER_TAB_SIZE` | 256 | `:393` |
| `MUL_NP2_MAX_AN` | 40000 limbs | `:483` |
| `FFT_SMALL_MUL/SQR_THRESHOLD` | 240/400（Zen4），500/500（Intel），1000/1400（generic/ARM64） | `zen4:18-19`,`icelake:18-19`,`generic:17-18`,`arm64:17-18` |
| `FFT_MUL/SQR_THRESHOLD` | 32000 | `zen4:21-22` |
| `FFT_MULMOD_2EXPP1_CUTOFF` | 128 | `zen4:32` |
| `FFT_N_NUM` | 19 | `zen4:31` |
| `FFT_TAB`（Zen4） | `{{4,4},{4,3},{3,2},{2,2},{2,0}}` | `zen4:25-26` |
| `MULMOD_TAB`（Zen4） | `{4,4,4,4,4,3,3,3,3,2,2,3,3,2,2,2,2,1,1}` | `zen4:28-29` |
| `ROUND_USE_NATIVE` | Zen4/ARM64 1，Intel 0 | `zen4:40` |
| max transformed ring | 4 GiB（complex）/1 GiB | `src/mpn_extras/mul_complex.c:66-68` |
| `FFT_PRIME` / `M16/M17` | 1108307720798209 / `2^16,2^17` | `nmod_poly/mullow_fft_small.c:44,50-51` |
| `MAX_REPACK` | 23 | `:54` |
| `fft_mul_tab` | `1326,1326,1095,802,674,...` | `:557-561` |
| `fft_sqr_tab` | `1420,1420,1353,964,...` | `:563-567` |
| 整数 FFT 初值 | `depth=6,w=1,bits=(nw-depth-1)/2` | `src/fft/mul_fft_main.c:20-23` |
| magic round | `6755399441055744.0=1.5·2^52` | `src/machine_vectors.h:925,930` |
| double→int | `0x1.0p52` | `:634,802,880` |

### 6.6 筛法/素性

| 用途 | 值 | 来源 |
|---|---|---|
| `FLINT_NUM_PRIMES_SMALL` | 172 | `src/ulong_extras.h:802` |
| `FLINT_PRIMES_SMALL_CUTOFF` | 1030 | `:803` |
| `FLINT_PSEUDOSQUARES_CUTOFF` | 1000 | `:804` |
| `FLINT_PRIMES_TAB_DEFAULT_CUTOFF` | 1e6 | `:805` |
| `FLINT_PRIME_PI_ODD_LOOKUP_CUTOFF` | 311 | `:806` |
| `FLINT_SIEVE_SIZE` | 65536 | `:807` |
| `SMALL_ODDPRIME_LIMIT` / `WITNESS_BASE_HASH_SIZE` | 32768 / 32768 | `src/ulong_extras/is_prime.c:26-27` |

## 7. 对 Zym 的可操作建议

### 7.1 可照搬的 Rust 结构

```rust
/// 8 B，与 FLINT 同宽；Big 用 Arena 索引而非指针。
#[repr(transparent)] #[derive(Clone,Copy,PartialEq,Eq)]
pub struct Fmpz(u64);
const SMALL_BITS: u32 = 62;
const COEFF_MAX: i64 = (1i64 << SMALL_BITS) - 1;
impl Fmpz {
    #[inline] fn is_big(self) -> bool { (self.0 >> SMALL_BITS) == 1 }
    #[inline] fn small(self) -> Option<i64> { let s=self.0 as i64;
        if self.is_big() { None } else { Some(s) } }   // 00/11 都是 small
}
#[repr(C)] pub struct BigRef { pub len:u32, pub sign:i32, pub off:u32, pub cap:u32 } // 16 B
pub struct BigArena { limbs: Vec<u64>, refs: Vec<BigRef>, free: Vec<u32> }
```

```rust
#[repr(C)] #[derive(Clone,Copy)]
pub struct Nmod { pub n:u64, pub ninv:u64, pub norm:u8 }  // 24 B with padding
// shader 侧只需 n/ninv/norm（uniform 或 push constant）

#[repr(C)]
pub struct MPolyCtx { pub nvars:u16, pub nfields:u16, pub ord:u8,
    pub deg:bool, pub rev:bool, pub words_per_exp:[u8;64], pub fix_bits:[u8;64] }
```

- **不要**把 FLINT 的指针 tag 用于持久化/显存；用 `BigId`。
- **不要**做每变量混合位宽：统一 `bits` 已够（3 变量 `bits=21`）；混合会破坏“整数比较即序”。若确实要省内存，GPU 端统一用 `u32` 容器（`bits<=32` 的常见情形），`bits>32` 再切 `u64`。
- `bits` 应 per-Arena 固定（FLINT 是 per-poly，`src/fmpz_types.h:113`），否则每次乘法都要 `mpoly_repack_monomials`（`src/fmpz_mpoly/mul_johnson.c:471-500`）。

### 7.2 GPU 内核草案（单项式）

```wgsl
fn monomial_cmp(a: u32, b: u32, mask: u32) -> i32 {
    let x = a ^ mask; let y = b ^ mask;
    return select(select(0, -1, x < y), 1, x > y);
}
fn monomial_divides(a: u32, b: u32, overflow_mask: u32) -> bool {
    return ((a - b) & overflow_mask) == 0u;
}
```

多字时不要 early-exit（warp 发散）：从最高字向下遍历全部 N 个字，用 `decided` 标志累计首个不同字的符号；N 通常 1–4，无条件执行更便宜。

### 7.3 必须避开的坑

1. 不要假设 `nmod` 用 Montgomery（`nmod_mul` 是归一化 Möller–Granlund，`src/nmod.h:346-353`）；强套会多两次 `to/from_redc`。
2. `fmpz` 的 `+/*` 会分配：结果超 `2^62-1` 触发 `_fmpz_promote`（`src/fmpz/mul.c:143-162`）。GPU 端对 `fmpz` 只能“固定 3 字有符号累加器”，绝不能就地累加。
3. 度序的 `nfields=nvars+1`，忘记 degree field 会让 `N`/mask/比较全错（`src/mpoly/ctx.c:45`；`get_cmpmask.c:20-45`）。
4. 多线程 heap 按**输出秩**切，不是按行切；按行切会破坏拼接顺序（`doc/.../multiplication.md:190-200`）。
5. `fft_small` 不是任意 50-bit 素数都能用：约 1/900 的 50-bit 素数不满足浮点界（`src/fft_small/mulmod_satisfies_bounds.c:296-300` 注释）。Zym 应硬编码已验证的素数/自行验证。
6. `fmpz_mpoly_mul` 的 `A==B||A==C` 需临时对象（`src/fmpz_mpoly/mul_johnson.c:500-530`）；Rust API 建议 `fn mul(out:&mut Poly, a:&Poly, b:&Poly)`。

### 7.4 GPU 化第一步与瓶颈

**第一步：`nmod_poly_mul` 的单素数 NTT（batch）。** 数据是纯 `u64`，长度/素数已知，每层无数据相关分支（`src/fft_small/sd_fft.c:1-110`）；CPU 做 CRT 即可。瓶颈预判：`2^20` 点 × 8 B × 2（读写）× 20 层 ≈ 320 MiB 流量（H100 ~3 TB/s → ~0.1 ms），计算不是瓶颈；`u64 % p` 在 GPU 上 ~20–30 cycles，必须换 Barrett/Montgomery（3–5 次乘加/lane）；`2^k` stride 会银行冲突，需 padding/Stockham 布局。

**第二条：`nmod_mpoly` dense array scatter-add**（`src/nmod_mpoly/mul_array.c:27-125`），`atomicAdd` 或排序后 segmented reduction；收益依赖稀疏度（FLINT 仅在 `dense < ℓ_Bℓ_C/32` 时用 array）。

**不要先做**：Johnson heap、`fmpz` 大数、CRT 进位链。

## 8. 未解问题与源码缺口

1. `sizeof` 由 Python `ctypes` 按源码字段复算（LP64），未实际编译 FLINT；`mpoly_ctx_struct=608`、`fmpz_mod_ctx=112` 应以 `gcc -fdump` 复核。
2. `FLINT_BITS` 由 `configure` 写入 `flint-config.h`（模板 `src/flint-config.h.in:16` 只有 `#undef`）；本报告按 x86-64 = 64。
3. 8 个 fft_small 素数已由 `src/fft_small/mpn_mul.c:69-79` 直接确认；`v2(p-1)` 是复算值（未调用 FLINT 的 `n_is_prime`）。
4. `nmod_redc_ctx_t` 的使用范围：`nmod_vec` 标量乘（64-bit 模）、`pow`、`sqrt`、`n_is_prime`、`factor_pollard_brent`、`nmod_poly_resultant`，以及 `gr` 的 `GR_CTX_NMOD_REDC`（`src/gr.h:756`；`src/gr/nmod.c:262-267`）。泛型 `gr_mpoly` 是否走 Montgomery 未展开。
5. 本树无 `fmpz_mpoly_mul_KS`；因 shallow clone，无法确认旧版本是否存在；本报告只陈述 3.7.0-dev 的事实（Kronecker 由 `mul_dense` 承担）。
6. 整数 FFT 无显式最大长度；`FFT_N_NUM=19` 覆盖 depth 12..30，超出用表尾（`src/fft/mulmod_2expp1.c:192`），无最大深度断言。
7. `nmod_mat` 完整 fallback 决策树（`src/nmod_mat/mul.c` 约 600 行）只精读到 `:182-240`；表中阈值是 Zen4 的，其它架构未逐一列。
8. 所有性能阈值来自源码注释/`flint-mparam.h`，未跑基准；GPU 上未必最优。
9. `_fmpz_vec_sum_max_bits` 的 1/2/3-word 上界推导未展开（`src/fmpz_mpoly/mul_array.c`）。
10. `fft_small` 的 direct-FFT 路径只读到 `plan.c:350-380`；`sd_fft_ctx_init_prime` 对 `p>2^50` 的行为未测试。

---

### 附：关键位置速查

```
fmpz 表示       src/flint.h.in:450-478         fmpz 提升/降级  src/fmpz.h:47-231, inlines.c:20-70
fmpz 分配器     src/fmpz/link/fmpz_single.c:41-260                fmpq  src/flint.h.in:453-463
nmod_t          src/flint.h.in:442-448        n_preinvert     src/ulong_extras/preinvert_limb.c:45-56,148-165
n_mulmod2_preinv src/ulong_extras.h:519-531   n_ll_mod_preinv src/ulong_extras/ll_mod_preinv.c:28-71
Shoup           src/ulong_extras.h:701-758    Montgomery      src/nmod.h:521-637
NMOD_* 宏       src/nmod.h:31-197             nmod_red3       src/nmod.h:199-250
fmpz_mod_ctx    src/fmpz_mod_types.h:21-32, fmpz_mod/ctx.c:17-76  fmpz_mod_mul2  fmpz_mod/mul.c:50-120
mpoly_ctx       src/mpoly_types.h:33-42, mpoly/ctx.c:17-63      指数打包  mpoly.h:62-103, pack_vec.c:17-53
cmpmask         mpoly/get_cmpmask.c:14-46     单项式比较       mpoly.h:770-885
单项式加减/整除  mpoly.h:233-256,406-419      max/min         mpoly.h:342-374
heap            mpoly/heap_insert1.c:17-56, heap_pop1.c:15-42
fmpz_mpoly_mul  fmpz_mpoly/mul.c:210-345      mul_johnson     fmpz_mpoly/mul_johnson.c:20-596
mul_heap_threaded fmpz_mpoly/mul_heap_threaded.c:444-760        mul_array  fmpz_mpoly/mul_array.c:26-70
mul_dense       fmpz_mpoly/mul_dense.c:60-200  nmod_mpoly_mul  nmod_mpoly/mul.c:120-260
nmod_poly 调度   nmod_poly/mul.c:16-45        nmod_poly KS    nmod_poly/mul_KS2.c:14-30, KS4.c:14-45
fmpz_poly 调度   fmpz_poly/mulmid.c:296-583   fft/ 策略       src/fft/README:132-190
fft 入口        src/fft/mul_fft_main.c:18-82  fft_small 素数   src/fft_small/mpn_mul.c:69-79
fft_small 模乘   machine_vectors.h:1000-1080  fft_small 蝶形   fft_small/sd_fft.c:1-110, butterflies.h
fft_small plan  fft_small/plan.c:340-700      fft_small 常数   fft_small.h:18-38,205-206,384-393,483
mpn 阈值        mpn_extras/mul.c:41-56       架构调参        mpn_extras/x86_64/zen4/flint-mparam.h
文档（打包/序）  doc/.../representation.md:1-90   文档（乘法）  doc/.../multiplication.md:1-220
```
