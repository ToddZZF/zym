// Sparse Fp30 polynomial multiplication:
//   pair_expand -> LSD radix sort over (key_lo, key_hi) -> segmented_reduce.
//
// Buffers are packed to stay within the WebGPU baseline limit of eight storage
// buffers per stage:
//   a_data = [coeffs | exp_lo | exp_hi]   (len_a each)
//   b_data = [coeffs | exp_lo | exp_hi]   (len_b each)
//   keys   = [lo | hi | val]              (pairs each)
//   out    = [lo | hi | val]
//   compact= [lo | hi | val]
//   hist   = [histogram(256) | offsets(256)]
//   count  = [nonzero_count]
//
// Coefficients arrive in Montgomery representation; `fourier_reduction` is the
// Montgomery product and the final compacted sum is converted back with
// `inv_frep`.

struct PolyParams {
    len_a: u32,
    len_b: u32,
    pairs: u32,
    p: u32,
    r2: u32,
    rpow: u32,
    rnpow: u32,
    c: u32,
    npow: u32,
    r: u32,
    shift: u32,
    key_word: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
    pad3: u32,
};

@group(0) @binding(0) var<storage, read> a_data: array<u32>;
@group(0) @binding(1) var<storage, read> b_data: array<u32>;
@group(0) @binding(2) var<storage, read_write> keys: array<u32>;
@group(0) @binding(3) var<storage, read_write> out: array<u32>;
@group(0) @binding(4) var<storage, read_write> compact: array<u32>;
@group(0) @binding(5) var<uniform> params: PolyParams;
@group(0) @binding(6) var<storage, read_write> hist: array<atomic<u32>, 512>;
@group(0) @binding(7) var<storage, read_write> nonzero_count: atomic<u32>;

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

fn selected_key(idx: u32) -> u32 {
    if (params.key_word == 0u) {
        return keys[idx];
    }
    return keys[params.pairs + idx];
}

@compute @workgroup_size(64)
fn pair_expand(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= params.pairs) {
        return;
    }
    let i = idx / params.len_b;
    let j = idx % params.len_b;
    let la = params.len_a;
    let lb = params.len_b;
    let a_lo = a_data[la + i];
    let b_lo = b_data[lb + j];
    let sum_lo = a_lo + b_lo;
    let carry = select(0u, 1u, sum_lo < a_lo);
    keys[idx] = sum_lo;
    keys[params.pairs + idx] =
        a_data[2u * la + i] + b_data[2u * lb + j] + carry;
    let fp = fp_ctx();
    keys[2u * params.pairs + idx] = fourier_reduction(a_data[i], b_data[j], fp);
}

@compute @workgroup_size(256)
fn radix_histogram(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= params.pairs) {
        return;
    }
    let digit = (selected_key(idx) >> params.shift) & 255u;
    atomicAdd(&hist[digit], 1u);
}

// Single-workgroup exclusive scan of the 256 histogram bins.
@compute @workgroup_size(256)
fn radix_prefix(@builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x == 0u) {
        var acc = 0u;
        for (var i = 0u; i < 256u; i = i + 1u) {
            let v = atomicLoad(&hist[i]);
            atomicStore(&hist[256u + i], acc);
            atomicStore(&hist[i], 0u);
            acc = acc + v;
        }
    }
}

@compute @workgroup_size(64)
fn radix_scatter(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= params.pairs) {
        return;
    }
    let digit = (selected_key(idx) >> params.shift) & 255u;
    let pos = atomicAdd(&hist[256u + digit], 1u);
    out[pos] = keys[idx];
    out[params.pairs + pos] = keys[params.pairs + idx];
    out[2u * params.pairs + pos] = keys[2u * params.pairs + idx];
}

// One thread per run start sums the run; nonzero sums are appended atomically.
@compute @workgroup_size(64)
fn segmented_reduce(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    let pairs = params.pairs;
    if (idx >= pairs) {
        return;
    }
    if (idx > 0u) {
        let same = (keys[idx] == keys[idx - 1u])
            && (keys[pairs + idx] == keys[pairs + idx - 1u]);
        if (same) {
            return;
        }
    }
    let fp = fp_ctx();
    var sum = 0u;
    var k = idx;
    loop {
        if (k >= pairs) {
            break;
        }
        if (k > idx) {
            let same = (keys[k] == keys[k - 1u])
                && (keys[pairs + k] == keys[pairs + k - 1u]);
            if (!same) {
                break;
            }
        }
        sum = add_mod(sum, keys[2u * pairs + k], params.p);
        k = k + 1u;
    }
    if (sum != 0u) {
        let pos = atomicAdd(&nonzero_count, 1u);
        compact[pos] = keys[idx];
        compact[pairs + pos] = keys[pairs + idx];
        compact[2u * pairs + pos] = inv_frep(sum, fp);
    }
}
