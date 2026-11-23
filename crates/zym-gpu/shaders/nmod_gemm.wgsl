// Batched modular linear algebra over Montgomery-represented Fp30 values.
//
// `gemm` computes one prime's (M, K) x (K, N) -> (M, N) product with 16x16
// workgroup tiles. `normalize_row` and `lu_row_update` implement one pivot step
// of Gaussian elimination; the host encodes all pivot steps into one command
// encoder so the matrix never leaves the device.

struct MatParams {
    num_primes: u32,
    prime_index: u32,
    m: u32,
    k: u32,
    n: u32,
    p: u32,
    r2: u32,
    rpow: u32,
    rnpow: u32,
    c: u32,
    npow: u32,
    r: u32,
    pivot: u32,
    target_row: u32,
    pad0: u32,
    pad1: u32,
};

@group(0) @binding(0) var<storage, read> a_mat: array<u32>;
@group(0) @binding(1) var<storage, read> b_mat: array<u32>;
@group(0) @binding(2) var<storage, read_write> c_mat: array<u32>;
@group(0) @binding(3) var<uniform> params: MatParams;
@group(0) @binding(4) var<storage, read_write> pivot_values: array<u32>;
// Per prime: [swap_parity, singular_col + 1]; both zero when the matrix is
// non-singular and needs no swaps.
@group(0) @binding(5) var<storage, read_write> lu_state: array<u32>;

var<workgroup> tile_a: array<array<u32, 16>, 16>;
var<workgroup> tile_b: array<array<u32, 16>, 16>;
var<workgroup> pivot_row_shared: u32;
var<workgroup> pivot_value_shared: u32;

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

@compute @workgroup_size(16, 16)
fn gemm(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let prime = params.prime_index;
    let m = params.m;
    let k = params.k;
    let n = params.n;
    let row = wid.y * 16u + lid.y;
    let col = wid.x * 16u + lid.x;
    let a_base = prime * m * k;
    let b_base = prime * k * n;
    let c_base = prime * m * n;
    let fp = fp_ctx();
    var acc = 0u;

    var kk = 0u;
    loop {
        if (kk >= k) {
            break;
        }
        let a_col = kk + lid.x;
        if (row < m && a_col < k) {
            tile_a[lid.y][lid.x] = a_mat[a_base + row * k + a_col];
        } else {
            tile_a[lid.y][lid.x] = 0u;
        }
        let b_row = kk + lid.y;
        if (b_row < k && col < n) {
            tile_b[lid.y][lid.x] = b_mat[b_base + b_row * n + col];
        } else {
            tile_b[lid.y][lid.x] = 0u;
        }
        workgroupBarrier();
        for (var t = 0u; t < 16u; t = t + 1u) {
            acc = add_mod(acc, mont_mul(tile_a[lid.y][t], tile_b[t][lid.x], fp), params.p);
        }
        workgroupBarrier();
        kk = kk + 16u;
    }

    if (row < m && col < n) {
        c_mat[c_base + row * n + col] = inv_frep(acc, fp);
    }
}

// Partial-pivoting normalize step. Thread 0 scans column `pivot` for the first
// non-zero row, broadcasts it through workgroup memory, and the workgroup
// swaps the rows in place. A zero column records `singular_col + 1`; otherwise
// the pivot row is normalized and its normal residue is stored for det().
@compute @workgroup_size(64)
fn normalize_row(@builtin(local_invocation_id) lid: vec3<u32>) {
    let prime = params.prime_index;
    let n = params.n;
    let pivot = params.pivot;
    let fp = fp_ctx();
    let base = prime * params.m * n;

    if (lid.x == 0u) {
        var pr = pivot;
        var pv = 0u;
        loop {
            if (pr >= n) {
                break;
            }
            let v = c_mat[base + pr * n + pivot];
            if (v != 0u) {
                pv = v;
                break;
            }
            pr = pr + 1u;
        }
        pivot_row_shared = pr;
        pivot_value_shared = pv;
        if (pv == 0u) {
            lu_state[prime * 2u + 1u] = pivot + 1u;
        } else if (pr != pivot) {
            lu_state[prime * 2u] = lu_state[prime * 2u] ^ 1u;
        }
    }
    workgroupBarrier();

    let pv = pivot_value_shared;
    if (pv == 0u) {
        return;
    }
    let piv_row = pivot_row_shared;

    if (piv_row != pivot) {
        var c = lid.x;
        loop {
            if (c >= n) {
                break;
            }
            let top = c_mat[base + pivot * n + c];
            let other = c_mat[base + piv_row * n + c];
            c_mat[base + pivot * n + c] = other;
            c_mat[base + piv_row * n + c] = top;
            c = c + 64u;
        }
        workgroupBarrier();
    }

    // pv^{-1} * R in Montgomery representation.
    let inv_m = pow_mont(pv, params.p - 2u, fp);
    var col = lid.x;
    loop {
        if (col >= n) {
            break;
        }
        if (col == pivot) {
            pivot_values[prime * n + pivot] = inv_frep(pv, fp);
            pivot_values[(params.num_primes + prime) * n + pivot] = piv_row;
            c_mat[base + pivot * n + col] = fp.r;
        } else {
            c_mat[base + pivot * n + col] =
                mont_mul(c_mat[base + pivot * n + col], inv_m, fp);
        }
        col = col + 64u;
    }
}

// row[c] = row[c] - factor * pivot_row[c]; the pivot row is normalized.
@compute @workgroup_size(64)
fn lu_row_update(@builtin(global_invocation_id) gid: vec3<u32>) {
    let prime = params.prime_index;
    let col = gid.x;
    let n = params.n;
    if (col >= n) {
        return;
    }
    let fp = fp_ctx();
    let base = prime * params.m * n;
    let target_row = params.target_row;
    let pivot = params.pivot;
    let factor = c_mat[base + target_row * n + pivot];
    let piv = c_mat[base + pivot * n + col];
    c_mat[base + target_row * n + col] =
        sub_mod(c_mat[base + target_row * n + col], mont_mul(factor, piv, fp), params.p);
}
