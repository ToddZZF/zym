//! End-to-end circuit showcase: parse -> `fold_parallel` -> LaTeX -> symbolic
//! sensitivities -> fused compile -> 100k-point complex Bode sweep.
//!
//! Run with `cargo run --release -p zym --example circuit_bode`.
//!
//! The transfer function is the classic resistive divider loaded by a capacitor
//!
//! ```text
//!            gm * R1 * R2                             1
//!   H(s) = ---------------------- = gm * -----------------------------
//!          R1 + R2 + s*C*R1*R2              1/R1 + 1/R2 + s*C
//! ```
//!
//! i.e. `gm * (R1 || R2 || 1/(s*C))`: the parallel combination the circuit
//! simplifier should recover from the rational form.

use std::f64::consts::PI;
use std::time::Instant;

use zym::prelude::*;

fn main() {
    let ctx = Context::new();
    let syms = ctx.symbols("s R_1 R_2 C gm");
    let (s, r1, r2, c, gm) = (&syms[0], &syms[1], &syms[2], &syms[3], &syms[4]);

    // 1. Parse the raw rational transfer function in circuit mode.
    let h_raw = ctx
        .parse_circuit("gm * R_1 * R_2 / (R_1 + R_2 + s * C * R_1 * R_2)")
        .expect("the circuit expression parses");

    // 2. Fold it back into the parallel-of-branches circuit form.
    let h = h_raw.fold_parallel();
    println!("raw      : {}", h_raw.to_infix_circuit());
    println!("folded   : {}", h.to_infix_circuit());
    println!("latex    : {}", h.to_latex());
    println!(
        "circuit  : {} parallel node(s) folded",
        h.to_infix_circuit().matches("||").count()
    );

    // 3. Symbolic sensitivities: dH/dR1 and dH/dC.
    let dh_dr1 = h.diff(r1).simplify();
    let dh_dc = h.diff(c).simplify();
    println!("dH/dR_1  : {}", dh_dr1.to_infix());
    println!("dH/dC    : {}", dh_dc.to_infix());

    // 4. Compile all three outputs into one fused program: [s] per point,
    //    [R1, R2, C, gm] per sweep.
    let outputs = [h.clone(), dh_dr1.clone(), dh_dc.clone()];
    let params_exprs = [r1.clone(), r2.clone(), c.clone(), gm.clone()];
    let program = ctx
        .compile(&outputs, std::slice::from_ref(s), &params_exprs)
        .expect("the sweep compiles");
    println!(
        "program  : {} output(s), {} var(s), {} param(s), {} instruction(s)",
        program.num_outputs(),
        program.num_vars(),
        program.num_params(),
        program.num_instructions()
    );

    // 5. 100k-point logarithmic Bode sweep: s = j*2*pi*f, f = 1 kHz .. 10 MHz.
    const N: usize = 100_000;
    let f_lo = 1.0e3_f64;
    let f_hi = 1.0e7_f64;
    let (r1_v, r2_v, c_v, gm_v) = (1.0e3, 1.0e3, 1.0e-9, 2.0e-3);
    let params = [r1_v, r2_v, c_v, gm_v];

    let mut session = program.create_complex_session(N);
    {
        let plane = session.var_mut(0);
        for (k, point) in plane.iter_mut().enumerate() {
            let t = k as f64 / (N - 1) as f64;
            let f = f_lo * (f_hi / f_lo).powf(t);
            *point = [0.0, 2.0 * PI * f];
        }
    }

    // Warm-up (allocates the thread-local kernel scratch), then report the
    // minimum of five timed runs: WSL host scheduling can add >2x outliers to
    // a single sample, and "best of N" is the standard low-latency metric.
    session.run_params(&params).expect("the sweep runs");
    let mut elapsed = std::time::Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        session.run_params(&params).expect("the sweep runs");
        elapsed = elapsed.min(start.elapsed());
    }

    println!(
        "sweep    : {N} points x {} output(s) in {:.3} ms best-of-5 ({:.1} M point-outputs/s)",
        program.num_outputs(),
        elapsed.as_secs_f64() * 1e3,
        (N * program.num_outputs()) as f64 / elapsed.as_secs_f64() / 1e6
    );

    // 6. Sample points of the Bode plot.
    println!("\n     f (Hz)        |H| dB      phase (deg)");
    for k in [0, N / 4, N / 2, 3 * N / 4, N - 1] {
        let [re, im] = session.out(0)[k];
        let db = 20.0 * (re.hypot(im)).log10();
        let phase = im.atan2(re).to_degrees();
        let f = f_lo * (f_hi / f_lo).powf(k as f64 / (N - 1) as f64);
        println!("{f:12.3}  {db:12.6}  {phase:14.6}");
    }

    // 7. Verify every point against closed-form complex arithmetic.
    //
    //    D   = R1 + R2 + s*C*R1*R2
    //    H   = gm*R1*R2 / D
    //    dH/dR1 = gm*R2^2 / D^2
    //    dH/dC  = -gm*s*(R1*R2)^2 / D^2
    //    The third output is O(1e8) at high frequency, so the comparison uses
    //    a scale-relative error: an absolute 1e-13 bound would be below one
    //    ulp of the closed form itself.
    let rel = |got: [f64; 2], want: [f64; 2]| {
        let scale = want[0].abs().max(want[1].abs()).max(f64::MIN_POSITIVE);
        (got[0] - want[0]).abs().max((got[1] - want[1]).abs()) / scale
    };
    let mut worst = [0.0_f64; 3];
    let mut worst_k = 0usize;
    for k in 0..N {
        let t = k as f64 / (N - 1) as f64;
        let f = f_lo * (f_hi / f_lo).powf(t);
        let w = 2.0 * PI * f;
        // Complex arithmetic: (re, im) pairs.
        let d_re = r1_v + r2_v;
        let d_im = w * c_v * r1_v * r2_v;
        let den = d_re * d_re + d_im * d_im;
        let h_re = gm_v * r1_v * r2_v * d_re / den;
        let h_im = -gm_v * r1_v * r2_v * d_im / den;

        let num1 = gm_v * r2_v * r2_v;
        let d2_re = d_re * d_re - d_im * d_im;
        let d2_im = 2.0 * d_re * d_im;
        let d2 = d2_re * d2_re + d2_im * d2_im;
        let dr1_re = num1 * d2_re / d2;
        let dr1_im = -num1 * d2_im / d2;

        // -gm*s*(R1*R2)^2 / D^2 with s = jw -> -gm*jw*K / D^2, K = (R1*R2)^2.
        let kk = (r1_v * r2_v) * (r1_v * r2_v);
        // jw*K numerator: (0, w*K); times -gm: (0, -gm*w*K).
        let n_im = -gm_v * w * kk;
        // n / D^2 = n * conj(D^2) / |D^2|^2
        let dc_re = n_im * d2_im / d2;
        let dc_im = n_im * d2_re / d2;

        let got = |k_out: usize| session.out(k_out)[k];
        let errs = [
            rel(got(0), [h_re, h_im]),
            rel(got(1), [dr1_re, dr1_im]),
            rel(got(2), [dc_re, dc_im]),
        ];
        for (which, err) in errs.iter().enumerate() {
            if *err > worst[which] {
                worst[which] = *err;
                if which == 0 {
                    worst_k = k;
                }
            }
        }
    }
    println!(
        "\nmax relative error vs closed form: H {:.3e}, dH/dR1 {:.3e}, dH/dC {:.3e}",
        worst[0], worst[1], worst[2]
    );
    println!(
        "worst H point: {worst_k} (f = {:.3} Hz)",
        f_lo * (f_hi / f_lo).powf(worst_k as f64 / (N - 1) as f64)
    );
    let worst_rel = worst[0].max(worst[1]).max(worst[2]);
    assert!(
        worst_rel < 1e-13,
        "100k-point Bode sweep deviates from the closed form by {worst_rel:e} (relative)"
    );
    println!("OK: 100k-point sweep matches the closed form to < 1e-13 (relative)");
}
