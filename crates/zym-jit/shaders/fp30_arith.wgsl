// 30-bit Fourier-prime arithmetic. Baseline WGSL has no u64/f64, so products
// are formed with four 16-bit limb multiplications and reduced with the
// two-multiplication Fourier/Montgomery reduction used by CUMODP.
//
// All values in the pipelines are kept in Montgomery representation
// (x = v * 2^rpow mod p); `fourier_reduction(a, b)` is the Montgomery product.

struct FpCtx {
    p: u32,
    c: u32,
    npow: u32,
    rpow: u32,
    r: u32,
    rnpow: u32,
    // r2 = 2^(2*rpow) mod p, used by frep().
    r2: u32,
    _pad: u32,
};

fn add_mod(a: u32, b: u32, p: u32) -> u32 {
    let r = a + b - p;
    let mask = 0u - (r >> 31u);
    return r + (mask & p);
}

fn sub_mod(a: u32, b: u32, p: u32) -> u32 {
    let r = a - b;
    let mask = 0u - (r >> 31u);
    return r + (mask & p);
}

fn mul_hi_lo_16(a: u32, b: u32) -> vec2<u32> {
    let a0 = a & 0xffffu;
    let a1 = a >> 16u;
    let b0 = b & 0xffffu;
    let b1 = b >> 16u;
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 16u) + (p01 & 0xffffu) + (p10 & 0xffffu);
    let lo = (p00 & 0xffffu) | (mid << 16u);
    let hi = p11 + (p01 >> 16u) + (p10 >> 16u) + (mid >> 16u);
    return vec2<u32>(hi, lo);
}

// Splits a*b at bit k (0 < k < 32): (floor(a*b / 2^k), (a*b) mod 2^k).
fn mul_hi_lo_shift(a: u32, b: u32, k: u32) -> vec2<u32> {
    let hl = mul_hi_lo_16(a, b);
    let q = (hl.y >> k) | (hl.x << (32u - k));
    let r = hl.y & ((1u << k) - 1u);
    return vec2<u32>(q, r);
}

// a * b * 2^(-rpow) mod p, matching zym-core::coeff::fp30.
fn fourier_reduction(a: u32, b: u32, fp: FpCtx) -> u32 {
    let qr1 = mul_hi_lo_shift(a, b, fp.rpow);
    let qr2 = mul_hi_lo_shift(qr1.y, fp.p - 1u, fp.rpow);
    var t = qr1.x - qr2.x;
    let x = (qr2.y >> fp.rnpow) * fp.c;
    t = t + x;
    t = t + ((0u - (t >> 31u)) & fp.p);
    t = t - fp.p;
    t = t + ((0u - (t >> 31u)) & fp.p);
    return t;
}

// Montgomery multiplication (values already scaled by R).
fn mont_mul(a: u32, b: u32, fp: FpCtx) -> u32 {
    return fourier_reduction(a, b, fp);
}

// Convert a normal value into Montgomery representation: a * R mod p.
fn frep(a: u32, fp: FpCtx) -> u32 {
    // fourier_reduction(a, R^2) = a * R^2 * R^-1 = a * R.
    return fourier_reduction(a, fp.r2, fp);
}

// Convert out of Montgomery representation: a * R^-1 mod p.
fn inv_frep(a: u32, fp: FpCtx) -> u32 {
    return fourier_reduction(a, 1u, fp);
}
