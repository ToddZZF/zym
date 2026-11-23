// Batched Stockham NTT stages, a workgroup-fused inner NTT, and a tiled
// transpose. The fp30_arith.wgsl definitions are prepended by the Rust side.
//
// All values are in Montgomery representation. `tw[j]` holds the Montgomery
// twiddle for column j of the current stage.

struct NttParams {
    n: u32,
    batches: u32,
    blocks: u32,
    half: u32,
    p: u32,
    r2: u32,
    rpow: u32,
    rnpow: u32,
    c: u32,
    npow: u32,
    r: u32,
    scale: u32,
    rows: u32,
    cols: u32,
    log_n: u32,
    w_n: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
    pad3: u32,
};

@group(0) @binding(0) var<storage, read> src: array<u32>;
@group(0) @binding(1) var<storage, read_write> dst: array<u32>;
@group(0) @binding(2) var<storage, read> tw: array<u32>;
@group(0) @binding(3) var<uniform> params: NttParams;
@group(0) @binding(4) var<storage, read> other: array<u32>;

var<workgroup> smem: array<u32, 2048>;
var<workgroup> tile: array<array<u32, 17>, 16>;

fn fp_ctx() -> FpCtx {
    return FpCtx(
        params.p,
        params.c,
        params.npow,
        params.rpow,
        params.r,
        params.rnpow,
        params.r2,
        0u,
    );
}

fn pow_mont(base: u32, exp: u32, fp: FpCtx) -> u32 {
    var acc = fp.r;
    var b = base;
    var e = exp;
    loop {
        if (e == 0u) {
            break;
        }
        if ((e & 1u) == 1u) {
            acc = mont_mul(acc, b, fp);
        }
        b = mont_mul(b, b, fp);
        e = e >> 1u;
    }
    return acc;
}

fn reverse_bits(x: u32, bits: u32) -> u32 {
    var v = x;
    var r = 0u;
    for (var i = 0u; i < bits; i = i + 1u) {
        r = (r << 1u) | (v & 1u);
        v = v >> 1u;
    }
    return r;
}

// Linear thread index for a possibly 2-D dispatch: the x dimension is capped
// at 65535 workgroups, so large batches spill into y.
fn flat_id(gid: vec3<u32>, nwg: vec3<u32>, per_wg: u32) -> u32 {
    return gid.x + gid.y * nwg.x * per_wg;
}

// One Stockham DIF stage for every batch: `total = batches * n / 2`.
@compute @workgroup_size(64)
fn stage(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    let n = params.n;
    let per_batch = n / 2u;
    let total = params.batches * per_batch;
    let idx = flat_id(gid, nwg, 64u);
    if (idx >= total) {
        return;
    }
    let batch = idx / per_batch;
    let k = idx % per_batch;
    let block = k / params.half;
    let j = k % params.half;
    let base_in = batch * n + block * 2u * params.half + j;
    let a = src[base_in];
    let b = src[base_in + params.half];
    let fp = fp_ctx();
    let base_out = batch * n + block * params.half + j;
    dst[base_out] = add_mod(a, b, params.p);
    dst[base_out + n / 2u] = fourier_reduction(sub_mod(a, b, params.p), tw[j], fp);
}

// Multiplies every value by `scale` (a Montgomery-represented inverse of n).
@compute @workgroup_size(256)
fn scale(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    let total = params.batches * params.n;
    let idx = flat_id(gid, nwg, 256u);
    if (idx >= total) {
        return;
    }
    let fp = fp_ctx();
    dst[idx] = fourier_reduction(src[idx], params.scale, fp);
}

// Pointwise Montgomery multiply: dst = src * other * R^-1. Used by the
// single-encoder convolution path.
@compute @workgroup_size(64)
fn pointwise(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    let total = params.batches * params.n;
    let idx = flat_id(gid, nwg, 64u);
    if (idx >= total) {
        return;
    }
    let fp = fp_ctx();
    dst[idx] = fourier_reduction(src[idx], other[idx], fp);
}

// Standalone workgroup-fused transform for n <= 2048: one workgroup per batch
// loads the row into shared memory, applies the bit reversal and every stage.
@compute @workgroup_size(256)
fn fused_ntt_whole(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let n = params.n;
    let batch = wid.x;
    if (n > 2048u || batch >= params.batches) {
        return;
    }
    let fp = fp_ctx();
    let base = batch * n;
    for (var i = lid.x; i < n; i = i + 256u) {
        smem[i] = src[base + i];
    }
    workgroupBarrier();

    // Bit-reversal permutation.
    for (var i = lid.x; i < n; i = i + 256u) {
        let r = reverse_bits(i, params.log_n);
        if (i < r) {
            let t = smem[i];
            smem[i] = smem[r];
            smem[r] = t;
        }
    }
    workgroupBarrier();

    // Decimation-in-time butterflies.
    var len = 2u;
    loop {
        if (len > n) {
            break;
        }
        let half = len / 2u;
        let wlen = pow_mont(params.w_n, n / len, fp);
        for (var k = lid.x; k < n / 2u; k = k + 256u) {
            let block = k / half;
            let j = k % half;
            let i0 = block * len + j;
            let i1 = i0 + half;
            let w = pow_mont(wlen, j, fp);
            let u = smem[i0];
            let v = mont_mul(smem[i1], w, fp);
            smem[i0] = add_mod(u, v, params.p);
            smem[i1] = sub_mod(u, v, params.p);
        }
        workgroupBarrier();
        len = len * 2u;
    }

    for (var i = lid.x; i < n; i = i + 256u) {
        dst[base + i] = smem[i];
    }
}

// Bit-reversal permutation for the DIT path (src -> dst).
@compute @workgroup_size(64)
fn bit_reverse(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    let total = params.batches * params.n;
    let idx = flat_id(gid, nwg, 64u);
    if (idx >= total) {
        return;
    }
    let batch = idx / params.n;
    let i = idx % params.n;
    dst[idx] = src[batch * params.n + reverse_bits(i, params.log_n)];
}

// DIT inner stages after the global bit reversal: one workgroup per segment
// of size n <= 2048 executes stages len = 2..n in shared memory. This is the
// fused kernel used for the inner stages of large transforms.
@compute @workgroup_size(256)
fn fused_ntt(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let n = params.n;
    let batch = wid.x;
    if (n > 2048u || batch >= params.batches) {
        return;
    }
    let base = batch * n;
    let fp = fp_ctx();
    for (var i = lid.x; i < n; i = i + 256u) {
        smem[i] = dst[base + i];
    }
    workgroupBarrier();
    var len = 2u;
    loop {
        if (len > n) {
            break;
        }
        let half = len / 2u;
        let off = len / 2u - 1u;
        for (var k = lid.x; k < n / 2u; k = k + 256u) {
            let block = k / half;
            let j = k % half;
            let i0 = block * len + j;
            let i1 = i0 + half;
            let u = smem[i0];
            let v = mont_mul(smem[i1], tw[off + j], fp);
            smem[i0] = add_mod(u, v, params.p);
            smem[i1] = sub_mod(u, v, params.p);
        }
        workgroupBarrier();
        len = len * 2u;
    }
    for (var i = lid.x; i < n; i = i + 256u) {
        dst[base + i] = smem[i];
    }
}

// One outer DIT stage (len > 2048) applied in place across the whole batch.
@compute @workgroup_size(64)
fn dit_stage(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    let total = params.batches * (params.n / 2u);
    let idx = flat_id(gid, nwg, 64u);
    if (idx >= total) {
        return;
    }
    let batch = idx / (params.n / 2u);
    let k = idx % (params.n / 2u);
    let half = params.half;
    let block = k / half;
    let j = k % half;
    let i0 = batch * params.n + block * 2u * half + j;
    let i1 = i0 + half;
    let fp = fp_ctx();
    let u = dst[i0];
    let v = mont_mul(dst[i1], tw[j], fp);
    dst[i0] = add_mod(u, v, params.p);
    dst[i1] = sub_mod(u, v, params.p);
}

// In-place N^-1 scaling for the DIT path.
@compute @workgroup_size(256)
fn dit_scale(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
) {
    let total = params.batches * params.n;
    let idx = flat_id(gid, nwg, 256u);
    if (idx >= total) {
        return;
    }
    let fp = fp_ctx();
    dst[idx] = fourier_reduction(dst[idx], params.scale, fp);
}

// 16x16 tiled transpose with a +1 padded shared-memory row to avoid bank
// conflicts. `src` is rows x cols; `dst` is cols x rows.
@compute @workgroup_size(16, 16)
fn transpose_16x16(
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let rows = params.rows;
    let cols = params.cols;
    let x = wid.x * 16u + lid.x;
    let y = wid.y * 16u + lid.y;
    if (x < cols && y < rows) {
        tile[lid.y][lid.x] = src[y * cols + x];
    }
    workgroupBarrier();
    // Output element (original column, original row) lives at
    // dst[col * rows + row].
    let out_row = wid.x * 16u + lid.y;
    let out_col = wid.y * 16u + lid.x;
    if (out_row < cols && out_col < rows) {
        dst[out_row * rows + out_col] = tile[lid.x][lid.y];
    }
}

// ---------------------------------------------------------------------------
// Two-dispatch four-step (Bailey) NTT for large lengths
//
// N = C * R, input row-major a[x]. The first factor transform runs along the
// "row" direction of a C x R reinterpretation of the linear array:
//
//   pass1 (grid C x batches): workgroup (c2, batch) loads the C points
//     a[r1*R + c2], runs a fused length-C DFT (root omega^R), multiplies by the
//     four-step twiddle omega^(c2*p), and writes the transposed layout
//     T[p*R + c2].
//   pass2 (grid R x batches): workgroup (p, batch) loads the R contiguous
//     points T[p*R + c2], runs a fused length-R DFT (root omega^C), applies the
//     inverse N^-1 scaling, and writes natural order k = p + C*q at
//     [q*C + p].
//
// Exactly two dispatches and no bit-reversal pass; the shared-memory DIT
// handles the permutation. Twiddles: `tw[0..N)` holds omega^(c2*p) at
// [c2*C + p]; stage tables for lengths C and R follow at params.pad0 /
// params.pad1 in the fused layout (stage len occupies [len/2-1, len-1)).

@compute @workgroup_size(256)
fn four_step_pass1(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let rows = params.rows;
    let cols = params.cols;
    let batch = wid.y;
    let c2 = wid.x;
    let base = batch * rows * cols;
    let fp = fp_ctx();
    for (var r1 = lid.x; r1 < rows; r1 = r1 + 256u) {
        smem[r1] = src[base + r1 * cols + c2];
    }
    workgroupBarrier();
    for (var i = lid.x; i < rows; i = i + 256u) {
        let rev = reverse_bits(i, params.log_n);
        if (i < rev) {
            let t = smem[i];
            smem[i] = smem[rev];
            smem[rev] = t;
        }
    }
    workgroupBarrier();
    var len = 2u;
    loop {
        if (len > rows) {
            break;
        }
        let half = len / 2u;
        let off = params.pad0 + len / 2u - 1u;
        for (var k = lid.x; k < rows / 2u; k = k + 256u) {
            let block = k / half;
            let j = k % half;
            let i0 = block * len + j;
            let i1 = i0 + half;
            let u = smem[i0];
            let v = mont_mul(smem[i1], tw[off + j], fp);
            smem[i0] = add_mod(u, v, params.p);
            smem[i1] = sub_mod(u, v, params.p);
        }
        workgroupBarrier();
        len = len * 2u;
    }
    for (var p = lid.x; p < rows; p = p + 256u) {
        smem[p] = mont_mul(smem[p], tw[c2 * rows + p], fp);
    }
    workgroupBarrier();
    for (var p = lid.x; p < rows; p = p + 256u) {
        dst[base + p * cols + c2] = smem[p];
    }
}

@compute @workgroup_size(256)
fn four_step_pass2(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let rows = params.rows;
    let cols = params.cols;
    let batch = wid.y;
    let p = wid.x;
    let base = batch * rows * cols;
    let fp = fp_ctx();
    for (var c2 = lid.x; c2 < cols; c2 = c2 + 256u) {
        smem[c2] = src[base + p * cols + c2];
    }
    workgroupBarrier();
    for (var i = lid.x; i < cols; i = i + 256u) {
        let rev = reverse_bits(i, params.log_n);
        if (i < rev) {
            let t = smem[i];
            smem[i] = smem[rev];
            smem[rev] = t;
        }
    }
    workgroupBarrier();
    var len = 2u;
    loop {
        if (len > cols) {
            break;
        }
        let half = len / 2u;
        let off = params.pad0 + len / 2u - 1u;
        for (var k = lid.x; k < cols / 2u; k = k + 256u) {
            let block = k / half;
            let j = k % half;
            let i0 = block * len + j;
            let i1 = i0 + half;
            let u = smem[i0];
            let v = mont_mul(smem[i1], tw[off + j], fp);
            smem[i0] = add_mod(u, v, params.p);
            smem[i1] = sub_mod(u, v, params.p);
        }
        workgroupBarrier();
        len = len * 2u;
    }
    for (var q = lid.x; q < cols; q = q + 256u) {
        var v = smem[q];
        if (params.scale != 0u) {
            v = fourier_reduction(v, params.scale, fp);
        }
        dst[base + q * rows + p] = v;
    }
}

@compute @workgroup_size(16, 16)
fn batch_transpose_16x16(
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let rows = params.rows;
    let cols = params.cols;
    let batch = wid.z;
    let base = batch * rows * cols;
    let x = wid.x * 16u + lid.x;
    let y = wid.y * 16u + lid.y;
    if (x < cols && y < rows) {
        tile[lid.y][lid.x] = src[base + y * cols + x];
    }
    workgroupBarrier();
    let out_row = wid.x * 16u + lid.y;
    let out_col = wid.y * 16u + lid.x;
    if (out_row < cols && out_col < rows) {
        dst[base + out_row * rows + out_col] = tile[lid.x][lid.y];
    }
}
