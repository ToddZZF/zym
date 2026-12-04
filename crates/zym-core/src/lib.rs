//! Zym core: 8-byte POD expression arena, deterministic hash-consing,
//! 62-bit tagged coefficients, CPU modular arithmetic, and explicit-stack DAG
//! traversals.
//!
//! Architectural invariants enforced in this crate:
//!
//! * Zero C/C++ FFI: big integers are backed by pure-Rust `malachite-nz`.
//! * Exact byte layouts (`Node8 == 8`, `ExprId == 4`, `Coeff8 == 8`,
//!   `Slot8 == 8`, `NodeMeta == 16`, `Nmod == 56`, `FourierPrime == 24`,
//!   `align_of::<Shard>() == 128`).
//! * Canonical `Add`/`Mul` children are ordered by `(op, hash64, structural)`,
//!   never by raw `ExprId`.
//! * Cache-hit `add`/`mul` perform no heap allocation; all traversals use
//!   explicit heap stacks.

pub mod arena;
pub mod assumptions;
pub mod canonical;
pub mod coeff;
pub mod intern;
pub mod mp;
pub mod node;
pub mod parallel;
pub mod primes;
pub mod serial_par;
pub mod simd;
pub mod sort;
pub mod stage;
pub mod symbol;
pub mod visitor;

pub use arena::{
    private_arena, Arena, ChunkedVec, PrivateArenaGuard, RegionKind, RegionStorage, ScratchScope,
};
pub use assumptions::{AssumptionError, Assumptions, Predicate, Tri};
pub use coeff::bigint::{BigArena, BigId, BigVal};
pub use coeff::fp30::{
    fourier_reduction, mul_hi_lo_16, mul_hi_lo_shift, FourierPrime, Fp30, FOURIER_PRIMES,
    PRIME_469762049, PRIME_754974721, PRIME_998244353,
};
pub use coeff::nmod::{Nmod, Red3Acc};
pub use coeff::reduce_i64_mod;
pub use coeff::Coeff8;
pub use intern::{Shard, ShardedIndex, Slot8};
pub use mp::{
    asin as bf_asin, atan as bf_atan, atan2 as bf_atan2, cos as bf_cos, cosh as bf_cosh,
    cot as bf_cot, csc as bf_csc, dps_to_prec, euler_e, evalf_mp, evalf_mp_with_root_eval,
    exp as bf_exp, ln as bf_ln, ln2, pi, prec_to_dps, sec as bf_sec, sin as bf_sin,
    sin_cos as bf_sin_cos, sinh as bf_sinh, tan as bf_tan, tanh as bf_tanh, BigComplex, BigFloat,
    BigFloatVal, MpError,
};
pub use node::{
    ConstId, ExprId, ExtKind, ExtNode, FeatFlags, FunKind, LogicOp, Node8, NodeFlags, NodeMeta, Op,
    RelOp, SetOp, SpecialId, MAX_FLAT_ARITY, WIDE_ARITY,
};
pub use parallel::{configured_num_threads, for_each, map};
pub use simd::SimdMode;
pub use stage::{dump_stage_trace, timer, StageTimer};
pub use symbol::{FunctionId, SymbolAttributes, SymbolData, SymbolId, SymbolTable};
pub use visitor::{VisitError, MAX_EXPR_DEPTH};

/// Compile-time verification of every layout red line.
mod layout_asserts {
    use super::*;

    const _: () = assert!(std::mem::size_of::<Node8>() == 8);
    const _: () = assert!(std::mem::size_of::<ExprId>() == 4);
    const _: () = assert!(std::mem::size_of::<Coeff8>() == 8);
    const _: () = assert!(std::mem::size_of::<Slot8>() == 8);
    const _: () = assert!(std::mem::size_of::<NodeMeta>() == 16);
    const _: () = assert!(std::mem::size_of::<Nmod>() == 56);
    const _: () = assert!(std::mem::size_of::<FourierPrime>() == 24);
    const _: () = assert!(std::mem::size_of::<BigId>() == 4);
    const _: () = assert!(std::mem::size_of::<SymbolId>() == 4);
    const _: () = assert!(std::mem::align_of::<Shard>() == 128);
}
