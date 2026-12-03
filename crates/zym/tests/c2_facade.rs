//! Batch C2 facade tests: exact-size parameter-grid parity against a
//! `SweepSession::run_params` loop.

use zym::prelude::*;

fn linspace(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| lo + (hi - lo) * i as f64 / (n - 1) as f64)
        .collect()
}

#[test]
fn param_grid_100x1024_matches_run_params_loop() {
    let ctx = Context::new();
    let s = ctx.symbol("s");
    let p0 = ctx.symbol("p0");
    let p1 = ctx.symbol("p1");
    let one = ctx.one();
    let h0 = one.clone() / (one.clone() + &s * &p0);
    let h1 = &p1 * &h0;
    let h2 = &p0 * &h0;
    let program = ctx
        .compile(&[h0, h1, h2], &[s.clone()], &[p0.clone(), p1.clone()])
        .unwrap();

    let n_freq = 1024usize;
    let n_corners = 100usize;
    let omegas = linspace(1.0, 1.0e5, n_freq);
    let s_re = vec![0.0f64; n_freq];
    let s_im = omegas.clone();

    // Reference: one `run_params` per corner on a 1024-point session.
    let mut session = program.create_complex_soa_session(n_freq);
    session.var_re_mut(0).copy_from_slice(&s_re);
    session.var_im_mut(0).copy_from_slice(&s_im);
    let mut ref_re = vec![vec![0.0f64; n_corners * n_freq]; 3];
    let mut ref_im = vec![vec![0.0f64; n_corners * n_freq]; 3];
    for corner in 0..n_corners {
        let p0v = 1.0e-4 * (corner + 1) as f64;
        let p1v = 1.0 + corner as f64;
        session.run_params(&[p0v, p1v]).unwrap();
        for k in 0..3 {
            let range = corner * n_freq..(corner + 1) * n_freq;
            ref_re[k][range.clone()].copy_from_slice(session.out_re(k));
            ref_im[k][range].copy_from_slice(session.out_im(k));
        }
    }

    // One Rust call over the whole 100 x 1024 x 3 grid.
    let grid: Vec<f64> = (0..n_corners)
        .flat_map(|c| [1.0e-4 * (c + 1) as f64, 1.0 + c as f64])
        .collect();
    let mut out_re = vec![vec![0.0f64; n_corners * n_freq]; 3];
    let mut out_im = vec![vec![0.0f64; n_corners * n_freq]; 3];
    {
        let mut re: Vec<&mut [f64]> = out_re.iter_mut().map(|v| v.as_mut_slice()).collect();
        let mut im: Vec<&mut [f64]> = out_im.iter_mut().map(|v| v.as_mut_slice()).collect();
        program
            .sweep_param_grid_complex_soa_into(
                &[s_re.as_slice()],
                &[s_im.as_slice()],
                &grid,
                n_corners,
                &mut re,
                &mut im,
            )
            .unwrap();
    }
    // Same kernel, so every point must match bit-for-bit.
    for k in 0..3 {
        for i in 0..n_corners * n_freq {
            assert_eq!(out_re[k][i], ref_re[k][i], "re output {k} point {i}");
            assert_eq!(out_im[k][i], ref_im[k][i], "im output {k} point {i}");
        }
    }
}
