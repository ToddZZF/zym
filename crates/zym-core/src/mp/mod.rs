//! Pure-Rust arbitrary-precision floating point.
//!
//! Everything here is built on `malachite-nz` (`Integer`, `Natural`). There is
//! no C/C++ FFI, no global mutable precision, and no dependency outside the
//! existing workspace set, so the module compiles unchanged for
//! `wasm32-unknown-unknown`.

pub mod complex;
pub mod evalf;
pub mod float;
pub mod transcendental;

pub use complex::BigComplex;
pub use evalf::{evalf_mp, evalf_mp_with_root_eval};
pub use float::{dps_to_prec, prec_to_dps, BigFloat, BigFloatVal, MpError};
pub use transcendental::{
    asin, atan, atan2, cos, cosh, cot, csc, euler_e, exp, ln, ln2, pi, sec, sin, sin_cos, sinh,
    tan, tanh,
};
