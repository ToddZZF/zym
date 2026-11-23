//! Direct compilation of rational polynomials and MNA transfer functions.
//!
//! Polynomials are lowered with **Horner's scheme**: a degree-`d` numerator or
//! denominator becomes `d` `FmaAcc` instructions (plus constant loads), which
//! is the minimal arithmetic for evaluating a univariate rational function.
//!
//! Multivariate polynomials use nested Horner (one accumulator level per
//! variable), so the same machinery serves `MPoly` inputs with `nvars >= 1`.

use std::collections::BTreeMap;

use zym_core::{Arena, Coeff8, ExprId, RegionKind};
use zym_poly::mpoly::MPoly;

use crate::interp::{eval_complex, Complex64};
use crate::ir::{CompileOptions, Compiler, FlatProgram};
use crate::JitError;

/// A rational transfer function `num(s) / den(s)` in `zym-jit` form.
///
/// Mirrors `zym_linalg::sparse::TransferFunction` without forcing the optional
/// `linalg` dependency on wasm32 builds.
#[derive(Clone, Debug)]
pub struct MnaTransferFunction {
    pub num: MPoly,
    pub den: MPoly,
}

impl MnaTransferFunction {
    pub fn new(num: MPoly, den: MPoly) -> Self {
        Self { num, den }
    }
}

/// Anything that exposes numerator/denominator `MPoly`s.
pub trait MnaTransfer {
    fn num(&self) -> &MPoly;
    fn den(&self) -> &MPoly;
}

impl MnaTransfer for MnaTransferFunction {
    fn num(&self) -> &MPoly {
        &self.num
    }
    fn den(&self) -> &MPoly {
        &self.den
    }
}

#[cfg(feature = "linalg")]
impl MnaTransfer for zym_linalg::TransferFunction {
    fn num(&self) -> &MPoly {
        &self.num
    }
    fn den(&self) -> &MPoly {
        &self.den
    }
}

/// A compiled rational polynomial plus its structural metadata.
#[derive(Clone, Debug)]
pub struct CompiledTransfer {
    pub program: FlatProgram,
    pub n_vars: usize,
    pub num_degree: u64,
    pub den_degree: u64,
}

/// Unpacks every term of `p` into `(exponent vector, coefficient)`.
fn unpack_terms(p: &MPoly) -> Vec<(Vec<u64>, Coeff8)> {
    let ctx = &p.ctx;
    let n = p.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push((ctx.unpack_vec(p.exps_of(i)), p.coeff_of(i)));
    }
    out
}

fn max_degree(terms: &[(Vec<u64>, Coeff8)]) -> u64 {
    terms
        .iter()
        .map(|(e, _)| e.iter().sum::<u64>())
        .max()
        .unwrap_or(0)
}

/// Nested Horner construction over `var`, returning the DAG root.
fn build_horner(
    arena: &Arena,
    terms: &[(Vec<u64>, Coeff8)],
    var: usize,
    nvars: usize,
    inputs: &[ExprId],
) -> ExprId {
    if var == nvars {
        // All exponents consumed: at most one term remains per monomial.
        let mut acc: Option<ExprId> = None;
        for (_, coeff) in terms {
            let leaf = arena.intern_int(RegionKind::Base, *coeff);
            acc = Some(match acc {
                Some(prev) => arena.add(RegionKind::Base, &[prev, leaf]),
                None => leaf,
            });
        }
        return acc.unwrap_or(ExprId::ZERO);
    }

    let mut groups: BTreeMap<u64, Vec<(Vec<u64>, Coeff8)>> = BTreeMap::new();
    for (exp, coeff) in terms {
        let mut rest = exp.clone();
        let deg = rest[var];
        rest[var] = 0;
        groups.entry(deg).or_default().push((rest, *coeff));
    }
    let max_deg = *groups.keys().next_back().unwrap_or(&0);
    let x = inputs[var];

    // Leading coefficient polynomial.
    let mut acc: Option<ExprId> = None;
    for deg in (0..=max_deg).rev() {
        let group_expr = match groups.get(&deg) {
            Some(group) => build_horner(arena, group, var + 1, nvars, inputs),
            None => continue,
        };
        acc = Some(match acc {
            None => group_expr,
            Some(prev) => {
                let scaled = arena.mul(RegionKind::Base, &[prev, x]);
                // The constant group (if any) becomes the FMA accumulator.
                arena.add(RegionKind::Base, &[group_expr, scaled])
            }
        });
    }
    acc.unwrap_or(ExprId::ZERO)
}

/// Compiles `num(s) / den(s)` with Horner's scheme.
///
/// The returned program has `2` outputs: numerator first, denominator second.
pub fn compile_rational_poly(
    num: &MPoly,
    den: &MPoly,
    arena: &Arena,
    opts: CompileOptions,
) -> Result<CompiledTransfer, JitError> {
    if num.ctx.nvars != den.ctx.nvars {
        return Err(JitError::UnsupportedOp {
            op: "numerator and denominator have different variable counts",
        });
    }
    let nvars = num.ctx.nvars;
    let num_terms = unpack_terms(num);
    let den_terms = unpack_terms(den);
    let inputs: Vec<ExprId> = (0..nvars)
        .map(|i| {
            let sym = arena.symbol(&format!("zym_jit_x{i}"));
            arena.intern_sym(RegionKind::Base, sym)
        })
        .collect();
    let num_expr = build_horner(arena, &num_terms, 0, nvars, &inputs);
    let den_expr = build_horner(arena, &den_terms, 0, nvars, &inputs);
    let program = Compiler::new(opts).compile(arena, &inputs, &[num_expr, den_expr])?;
    Ok(CompiledTransfer {
        program,
        n_vars: nvars,
        num_degree: max_degree(&num_terms),
        den_degree: max_degree(&den_terms),
    })
}

/// Compiles an MNA transfer function (`N(s)/D(s)`).
pub fn compile_mna_transfer<T: MnaTransfer + ?Sized>(
    tf: &T,
    arena: &Arena,
    opts: CompileOptions,
) -> Result<CompiledTransfer, JitError> {
    compile_rational_poly(tf.num(), tf.den(), arena, opts)
}

/// Concrete wrapper for `zym_linalg::sparse::TransferFunction`.
#[cfg(feature = "linalg")]
pub fn compile_linalg_transfer(
    tf: &zym_linalg::TransferFunction,
    arena: &Arena,
    opts: CompileOptions,
) -> Result<CompiledTransfer, JitError> {
    compile_mna_transfer(tf, arena, opts)
}

impl CompiledTransfer {
    /// Evaluates `H(z) = num(z) / den(z)` at one complex point (univariate).
    pub fn eval_complex(&self, z: Complex64) -> Result<Complex64, JitError> {
        if self.n_vars != 1 {
            return Err(JitError::UnsupportedOp {
                op: "complex transfer evaluation requires exactly one variable",
            });
        }
        let mut scratch = vec![[0.0f64; 2]; self.program.scratch_len()];
        let mut out = [[0.0f64; 2]; 2];
        let inputs = [z];
        eval_complex(&self.program, &inputs, &mut out, &mut scratch)?;
        Ok(complex_ratio(out[0], out[1]))
    }

    /// Evaluates `H(x)` at one real point (univariate).
    pub fn eval_real(&self, x: f64) -> Result<f64, JitError> {
        if self.n_vars != 1 {
            return Err(JitError::UnsupportedOp {
                op: "real transfer evaluation requires exactly one variable",
            });
        }
        let mut scratch = vec![0.0f64; self.program.scratch_len()];
        let mut out = [0.0f64; 2];
        crate::interp::eval_scalar(&self.program, &[x], &mut out, &mut scratch)?;
        Ok(out[0] / out[1])
    }

    /// Multi-point complex evaluation of the numerator and denominator.
    pub fn eval_complex_batch(&self, points: &[Complex64]) -> Result<Vec<Complex64>, JitError> {
        if self.n_vars != 1 {
            return Err(JitError::UnsupportedOp {
                op: "complex transfer evaluation requires exactly one variable",
            });
        }
        let n = points.len();
        let mut z_re = Vec::with_capacity(n);
        let mut z_im = Vec::with_capacity(n);
        for &z in points {
            z_re.push(z[0]);
            z_im.push(z[1]);
        }
        self.eval_complex_batch_soa(&z_re, &z_im)
    }

    /// Vectorized SoA complex evaluation of `num`/`den` followed by the
    /// complex ratio. This is the hot path behind [`eval_bode_sweep`].
    pub fn eval_complex_batch_soa(
        &self,
        z_re: &[f64],
        z_im: &[f64],
    ) -> Result<Vec<Complex64>, JitError> {
        if self.n_vars != 1 {
            return Err(JitError::UnsupportedOp {
                op: "complex transfer evaluation requires exactly one variable",
            });
        }
        let n = z_re.len();
        let mut num_re = vec![0.0f64; n];
        let mut num_im = vec![0.0f64; n];
        let mut den_re = vec![0.0f64; n];
        let mut den_im = vec![0.0f64; n];
        self.program.eval_complex_batch_soa(
            &[z_re],
            &[z_im],
            &mut [&mut num_re, &mut den_re],
            &mut [&mut num_im, &mut den_im],
        )?;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(complex_ratio(
                [num_re[i], num_im[i]],
                [den_re[i], den_im[i]],
            ));
        }
        Ok(out)
    }
}

fn complex_ratio(num: Complex64, den: Complex64) -> Complex64 {
    let mag = den[0].mul_add(den[0], den[1] * den[1]);
    if mag == 0.0 {
        if num[0] == 0.0 && num[1] == 0.0 {
            return [f64::NAN, f64::NAN];
        }
        return [f64::INFINITY, 0.0];
    }
    [
        num[0].mul_add(den[0], num[1] * den[1]) / mag,
        num[1].mul_add(den[0], -(num[0] * den[1])) / mag,
    ]
}

/// One-call Bode sweep: evaluates `H(j 2 pi f)` for every frequency in hertz.
pub fn eval_bode_sweep<T: MnaTransfer + ?Sized>(
    tf: &T,
    arena: &Arena,
    freqs_hz: &[f64],
) -> Result<Vec<Complex64>, JitError> {
    let compiled = compile_mna_transfer(tf, arena, CompileOptions::default())?;
    if compiled.n_vars != 1 {
        return Err(JitError::UnsupportedOp {
            op: "Bode sweep requires a univariate transfer function",
        });
    }
    let tau = std::f64::consts::TAU;
    let zeros = vec![0.0f64; freqs_hz.len()];
    let omegas: Vec<f64> = freqs_hz.iter().map(|&f| tau * f).collect();
    compiled.eval_complex_batch_soa(&zeros, &omegas)
}
