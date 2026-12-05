//! 8-byte POD expression nodes and the parallel cold metadata table.
//!
//! Layout (see `docs/design.md` §2.1):
//!
//! ```text
//! Node8 (8 bytes, repr(C), Pod)
//! bit 63..56   55..48      47..32          31..0
//! +-----------+-----------+--------------+------------------+
//! | op: u8    | flags: u8 | arity: u16   | payload: u32     |
//! +-----------+-----------+--------------+------------------+
//! ```
//!
//! `ExprId` carries the region in bit 31: 0 = `BaseRegion`, 1 = `ScratchRegion`.

use bytemuck::{Pod, Zeroable};

pub const MAX_FLAT_ARITY: usize = 131_072;

/// Sentinel stored in `Node8::arity` for nodes with more than 65534 children.
pub const WIDE_ARITY: u16 = 0xFFFF;

/// Expression handle: bit 31 selects the region, bits 30..0 are the index.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Pod, Zeroable)]
pub struct ExprId(pub u32);

impl ExprId {
    pub const SCRATCH_BIT: u32 = 1 << 31;
    pub const INDEX_MASK: u32 = !Self::SCRATCH_BIT;

    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);

    #[inline(always)]
    pub const fn new_base(idx: u32) -> Self {
        debug_assert!(idx <= Self::INDEX_MASK);
        Self(idx)
    }

    #[inline(always)]
    pub const fn new_scratch(idx: u32) -> Self {
        debug_assert!(idx <= Self::INDEX_MASK);
        Self(idx | Self::SCRATCH_BIT)
    }

    #[inline(always)]
    pub const fn is_scratch(self) -> bool {
        (self.0 & Self::SCRATCH_BIT) != 0
    }

    #[inline(always)]
    pub const fn is_base(self) -> bool {
        !self.is_scratch()
    }

    #[inline(always)]
    pub const fn index(self) -> usize {
        (self.0 & Self::INDEX_MASK) as usize
    }

    #[inline(always)]
    pub const fn with_region(self, scratch: bool) -> Self {
        if scratch {
            Self::new_scratch(self.index() as u32)
        } else {
            Self::new_base(self.index() as u32)
        }
    }
}

const _: () = assert!(std::mem::size_of::<ExprId>() == 4);
const _: () = assert!(std::mem::align_of::<ExprId>() == 4);

/// Operator opcode. The numeric order is load-bearing: constants (`Int`/`Rat`)
/// must sort before variables and composite nodes in commutative `Add`/`Mul`.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Op {
    Zero = 0,
    Int = 1,
    Rat = 2,
    Sym = 3,
    Add = 4,
    Mul = 5,
    Pow = 6,
    Fun = 7,
    /// Semantic extension node. The side-table entry [`ExtNode`] is stored at
    /// `payload` in the region's `ext` vector; `arity` is the number of child
    /// ids stored at `children[ext.first_child .. ext.first_child + arity]`.
    Ext = 8,
}

impl Op {
    #[inline(always)]
    pub const fn from_u8(v: u8) -> Self {
        if v < 8 {
            // SAFETY: `Op` is `repr(u8)` with contiguous discriminants 0..=7.
            unsafe { std::mem::transmute::<u8, Op>(v) }
        } else {
            Self::Ext
        }
    }

    #[inline(always)]
    pub const fn is_leaf(self) -> bool {
        matches!(self, Self::Zero | Self::Int | Self::Rat | Self::Sym)
    }

    #[inline(always)]
    pub const fn is_commutative(self) -> bool {
        matches!(self, Self::Add | Self::Mul)
    }
}

/// Semantic extension kinds stored in the per-region [`ExtNode`] side table.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExtKind {
    /// `sub` is a [`RelOp`]; children are `[lhs, rhs]`.
    Relation = 0,
    /// `sub` is a [`LogicOp`]; children are the operands.
    Logic = 1,
    /// `sub` is a [`SetOp`]; children depend on the set operation.
    Set = 2,
    Piecewise = 3,
    /// Inert integral `(body, var, [lower, upper])`.
    Integral = 4,
    /// Inert limit `(body, var, point, dir)`.
    Limit = 5,
    /// Inert sum `(body, var, lower, upper)`.
    Sum = 6,
    /// Inert product `(body, var, lower, upper)`.
    Product = 7,
    /// Formal root `RootOf(poly, index)`.
    RootOf = 8,
    /// Exact complex leaf, children `[re, im]` (or a numeric pair).
    Complex = 9,
    /// `f64` leaf; the bit pattern lives in `aux_lo | aux_hi << 32`.
    Float = 10,
    /// Mathematical constant; `sub` is a [`ConstId`].
    Const = 11,
    /// Special function; `sub` is a [`SpecialId`].
    Special = 12,
    /// Big-O order term for series work.
    Order = 13,
    /// Circuit parallel operator `z_1 || z_2 || ... || z_k`, `k >= 2`.
    ///
    /// Semantics: `1 / (1/z_1 + 1/z_2 + ... + 1/z_k)`.
    Parallel = 14,
    /// Arbitrary-precision float leaf; `aux_lo` indexes the owning region's
    /// `BigFloat` side table and `aux_hi` is its bit precision.
    BigFloat = 15,
}

impl ExtKind {
    /// Decodes a stored `u8`, clamping unknown values to [`ExtKind::Order`].
    #[inline(always)]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Relation,
            1 => Self::Logic,
            2 => Self::Set,
            3 => Self::Piecewise,
            4 => Self::Integral,
            5 => Self::Limit,
            6 => Self::Sum,
            7 => Self::Product,
            8 => Self::RootOf,
            9 => Self::Complex,
            10 => Self::Float,
            11 => Self::Const,
            12 => Self::Special,
            13 => Self::Order,
            14 => Self::Parallel,
            15 => Self::BigFloat,
            _ => Self::Order,
        }
    }

    #[inline(always)]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Relation => "relation",
            Self::Logic => "logic",
            Self::Set => "set",
            Self::Piecewise => "piecewise",
            Self::Integral => "integral",
            Self::Limit => "limit",
            Self::Sum => "sum",
            Self::Product => "product",
            Self::RootOf => "root_of",
            Self::Complex => "complex",
            Self::Float => "float",
            Self::Const => "const",
            Self::Special => "special",
            Self::Order => "order",
            Self::Parallel => "parallel",
            Self::BigFloat => "bigfloat",
        }
    }
}

/// Exact mathematical constants stored in [`ExtKind::Const`] nodes.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConstId {
    Pi = 0,
    E = 1,
    I = 2,
    Infinity = 3,
    NegInfinity = 4,
    NaN = 5,
    EulerGamma = 6,
    Catalan = 7,
    GoldenRatio = 8,
    /// Complex infinity (`zoo`): the projectively compactified point.
    Zoo = 9,
}

impl ConstId {
    pub const ALL: [ConstId; 10] = [
        Self::Pi,
        Self::E,
        Self::I,
        Self::Infinity,
        Self::NegInfinity,
        Self::NaN,
        Self::EulerGamma,
        Self::Catalan,
        Self::GoldenRatio,
        Self::Zoo,
    ];

    #[inline(always)]
    pub const fn from_u16(v: u16) -> Option<Self> {
        match v {
            0 => Some(Self::Pi),
            1 => Some(Self::E),
            2 => Some(Self::I),
            3 => Some(Self::Infinity),
            4 => Some(Self::NegInfinity),
            5 => Some(Self::NaN),
            6 => Some(Self::EulerGamma),
            7 => Some(Self::Catalan),
            8 => Some(Self::GoldenRatio),
            9 => Some(Self::Zoo),
            _ => None,
        }
    }

    /// Approximate `f64` value; `NaN` for constants without a scalar value.
    #[inline]
    pub fn to_f64(self) -> f64 {
        match self {
            Self::Pi => std::f64::consts::PI,
            Self::E => std::f64::consts::E,
            Self::Infinity => f64::INFINITY,
            Self::NegInfinity => f64::NEG_INFINITY,
            Self::NaN => f64::NAN,
            Self::EulerGamma => 0.577_215_664_901_532_9,
            Self::Catalan => 0.915_965_594_177_219_0,
            Self::GoldenRatio => 1.618_033_988_749_895,
            Self::I | Self::Zoo => f64::NAN,
        }
    }
}

/// Relation operator stored in [`ExtKind::Relation`]'s `sub` field.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelOp {
    Eq = 0,
    Ne = 1,
    Lt = 2,
    Le = 3,
    Gt = 4,
    Ge = 5,
}

impl RelOp {
    #[inline(always)]
    pub const fn from_u16(v: u16) -> Option<Self> {
        match v {
            0 => Some(Self::Eq),
            1 => Some(Self::Ne),
            2 => Some(Self::Lt),
            3 => Some(Self::Le),
            4 => Some(Self::Gt),
            5 => Some(Self::Ge),
            _ => None,
        }
    }

    /// Relation obtained by swapping both sides.
    #[inline(always)]
    pub const fn flip(self) -> Self {
        match self {
            Self::Eq => Self::Eq,
            Self::Ne => Self::Ne,
            Self::Lt => Self::Gt,
            Self::Le => Self::Ge,
            Self::Gt => Self::Lt,
            Self::Ge => Self::Le,
        }
    }

    /// Relation obtained by negating both sides.
    #[inline(always)]
    pub const fn negate(self) -> Self {
        match self {
            Self::Eq => Self::Ne,
            Self::Ne => Self::Eq,
            Self::Lt => Self::Ge,
            Self::Le => Self::Gt,
            Self::Gt => Self::Le,
            Self::Ge => Self::Lt,
        }
    }

    #[inline(always)]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Eq => "Eq",
            Self::Ne => "Ne",
            Self::Lt => "Lt",
            Self::Le => "Le",
            Self::Gt => "Gt",
            Self::Ge => "Ge",
        }
    }
}

/// Logic connective stored in [`ExtKind::Logic`]'s `sub` field.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogicOp {
    And = 0,
    Or = 1,
    Not = 2,
    Xor = 3,
    Implies = 4,
}

impl LogicOp {
    #[inline(always)]
    pub const fn from_u16(v: u16) -> Option<Self> {
        match v {
            0 => Some(Self::And),
            1 => Some(Self::Or),
            2 => Some(Self::Not),
            3 => Some(Self::Xor),
            4 => Some(Self::Implies),
            _ => None,
        }
    }
}

/// Set operation stored in [`ExtKind::Set`]'s `sub` field.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SetOp {
    Empty = 0,
    Universal = 1,
    FiniteSet = 2,
    Interval = 3,
    Union = 4,
    Intersection = 5,
    Complement = 6,
}

impl SetOp {
    #[inline(always)]
    pub const fn from_u16(v: u16) -> Option<Self> {
        match v {
            0 => Some(Self::Empty),
            1 => Some(Self::Universal),
            2 => Some(Self::FiniteSet),
            3 => Some(Self::Interval),
            4 => Some(Self::Union),
            5 => Some(Self::Intersection),
            6 => Some(Self::Complement),
            _ => None,
        }
    }

    /// `aux_lo` bit 0: interval left endpoint open; bit 1: right endpoint open.
    pub const INTERVAL_LEFT_OPEN: u32 = 1 << 0;
    pub const INTERVAL_RIGHT_OPEN: u32 = 1 << 1;
}

/// Special-function identifier stored in [`ExtKind::Special`]'s `sub` field.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpecialId {
    Gamma = 0,
    Beta = 1,
    Digamma = 2,
    PolyGamma = 3,
    Zeta = 4,
    Erf = 5,
    Erfc = 6,
    BesselJ = 7,
    BesselY = 8,
    BesselI = 9,
    BesselK = 10,
    AiryAi = 11,
    AiryBi = 12,
    LambertW = 13,
    Polylog = 14,
    Li2 = 15,
    LegendreP = 16,
    ChebyshevT = 17,
    HermiteH = 18,
    LaguerreL = 19,
    EllipticK = 20,
    EllipticE = 21,
    Hypergeometric = 22,
}

impl SpecialId {
    #[inline(always)]
    pub const fn from_u16(v: u16) -> Option<Self> {
        match v {
            0 => Some(Self::Gamma),
            1 => Some(Self::Beta),
            2 => Some(Self::Digamma),
            3 => Some(Self::PolyGamma),
            4 => Some(Self::Zeta),
            5 => Some(Self::Erf),
            6 => Some(Self::Erfc),
            7 => Some(Self::BesselJ),
            8 => Some(Self::BesselY),
            9 => Some(Self::BesselI),
            10 => Some(Self::BesselK),
            11 => Some(Self::AiryAi),
            12 => Some(Self::AiryBi),
            13 => Some(Self::LambertW),
            14 => Some(Self::Polylog),
            15 => Some(Self::Li2),
            16 => Some(Self::LegendreP),
            17 => Some(Self::ChebyshevT),
            18 => Some(Self::HermiteH),
            19 => Some(Self::LaguerreL),
            20 => Some(Self::EllipticK),
            21 => Some(Self::EllipticE),
            22 => Some(Self::Hypergeometric),
            _ => None,
        }
    }
}

/// SplitMix64 finalizer used for extension content keys.
#[inline(always)]
const fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Side-table record for an [`Op::Ext`] node.
///
/// The record itself is content addressed except for `first_child`, which is a
/// storage offset into the owning region's children stream and therefore never
/// participates in hashing or equality.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExtNode {
    pub kind: ExtKind,
    pub _pad: u8,
    pub sub: u16,
    /// Offset in the region children stream; ignored by content hashing.
    pub first_child: u32,
    /// Low 32 bits of the auxiliary payload (e.g. `f64` low half).
    pub aux_lo: u32,
    /// High 32 bits of the auxiliary payload (e.g. `f64` high half).
    pub aux_hi: u32,
}

const _: () = assert!(std::mem::size_of::<ExtNode>() == 16);

impl ExtNode {
    #[inline(always)]
    pub const fn new(kind: ExtKind, sub: u16, aux_lo: u32, aux_hi: u32) -> Self {
        Self {
            kind,
            _pad: 0,
            sub,
            first_child: 0,
            aux_lo,
            aux_hi,
        }
    }

    #[inline(always)]
    pub const fn aux_u64(self) -> u64 {
        (self.aux_lo as u64) | ((self.aux_hi as u64) << 32)
    }

    #[inline(always)]
    pub const fn with_aux_u64(kind: ExtKind, sub: u16, aux: u64) -> Self {
        Self::new(kind, sub, aux as u32, (aux >> 32) as u32)
    }

    #[inline(always)]
    pub const fn const_id(self) -> Option<ConstId> {
        if matches!(self.kind, ExtKind::Const) {
            ConstId::from_u16(self.sub)
        } else {
            None
        }
    }

    /// Deterministic 64-bit key over `(kind, sub, aux_lo, aux_hi)`.
    ///
    /// This is the payload folded into [`crate::Arena::compute_hash64`] for
    /// `Op::Ext` nodes; `first_child` is a storage offset and is excluded.
    #[inline(always)]
    pub const fn content_key(self) -> u64 {
        let mut h = 0x5A59_4D5F_4558_5430; // "ZYM_EXT0"
        h = mix64(h ^ self.kind as u64);
        h = mix64(h ^ self.sub as u64);
        h = mix64(h ^ self.aux_lo as u64);
        h = mix64(h ^ self.aux_hi as u64);
        h
    }

    /// Content-only equality key (ignores `first_child`).
    #[inline(always)]
    pub const fn content_eq(self, other: Self) -> bool {
        self.kind as u8 == other.kind as u8
            && self.sub == other.sub
            && self.aux_lo == other.aux_lo
            && self.aux_hi == other.aux_hi
    }
}

/// Per-node flag bits.
pub struct NodeFlags;
impl NodeFlags {
    pub const NONE: u8 = 0;
    /// `Add`/`Mul` child 0 is a non-trivial numeric coefficient.
    pub const HAS_COEFF: u8 = 1 << 0;
    /// Node is commutative (`Add`/`Mul`).
    pub const COMMUTATIVE: u8 = 1 << 1;
    /// `Pow` exponent is a small integer (and base is a symbol).
    pub const SMALL_INT_EXP: u8 = 1 << 2;
    /// Subtree contains no floating point values (always set in phase 1).
    pub const EXACT: u8 = 1 << 3;
    /// `Fun` nodes store their [`FunKind`] in the high nibble of `flags`.
    pub const FUN_KIND_SHIFT: u8 = 4;
    pub const FUN_KIND_MASK: u8 = 0xF0;
}

/// Flags for a `Fun` node, with the function kind packed into the high nibble.
#[inline(always)]
pub const fn fun_flags(kind: FunKind) -> u8 {
    NodeFlags::EXACT | (((kind as u32) as u8) << NodeFlags::FUN_KIND_SHIFT)
}

/// High-nibble escape value for user-defined functions. The node's child block
/// is physically `[ExprId(fun_sym_id), args...]`; `Node8::arity` is the argument
/// count and `payload` points at the function-symbol entry. The logical
/// `Arena::children_of` view deliberately hides that entry and returns `args`
/// only.
pub const FUN_CUSTOM_ESCAPE: u8 = 0xF;

#[inline(always)]
pub const fn is_custom_fun_flags(flags: u8) -> bool {
    (flags & NodeFlags::FUN_KIND_MASK) >> NodeFlags::FUN_KIND_SHIFT == FUN_CUSTOM_ESCAPE
}

#[inline(always)]
pub const fn fun_kind_from_flags(flags: u8) -> Option<FunKind> {
    if is_custom_fun_flags(flags) {
        return None;
    }
    FunKind::from_u32(((flags & NodeFlags::FUN_KIND_MASK) >> NodeFlags::FUN_KIND_SHIFT) as u32)
}

#[inline(always)]
pub const fn custom_fun_flags() -> u8 {
    NodeFlags::EXACT | (FUN_CUSTOM_ESCAPE << NodeFlags::FUN_KIND_SHIFT)
}

/// Aggregated feature bits stored in [`NodeMeta::feat_mask`].
pub struct FeatFlags;
impl FeatFlags {
    pub const HAS_SIN: u32 = 1 << 0;
    pub const HAS_COS: u32 = 1 << 1;
    pub const HAS_TAN: u32 = 1 << 2;
    pub const HAS_COT: u32 = 1 << 3;
    pub const HAS_SEC: u32 = 1 << 4;
    pub const HAS_CSC: u32 = 1 << 5;
    pub const HAS_EXP: u32 = 1 << 6;
    pub const HAS_LOG: u32 = 1 << 7;
    pub const HAS_SQRT: u32 = 1 << 8;
    pub const HAS_ABS: u32 = 1 << 9;
    pub const HAS_POW: u32 = 1 << 10;
    pub const HAS_ADD: u32 = 1 << 11;
    pub const HAS_MUL: u32 = 1 << 12;
    pub const HAS_FUN: u32 = 1 << 13;
    pub const HAS_SYM: u32 = 1 << 14;
    pub const HAS_RAT: u32 = 1 << 15;
    pub const HAS_SINH: u32 = 1 << 16;
    pub const HAS_COSH: u32 = 1 << 17;
    pub const HAS_TANH: u32 = 1 << 18;
    pub const HAS_ASIN: u32 = 1 << 19;
    pub const HAS_ATAN: u32 = 1 << 20;
    pub const HAS_CUSTOM_FUN: u32 = 1 << 21;
    /// Subtree contains at least one `Op::Ext` node.
    pub const HAS_EXT: u32 = 1 << 22;
    /// Subtree contains an exact complex leaf.
    pub const HAS_COMPLEX: u32 = 1 << 23;
    /// Subtree contains an `f64` leaf.
    pub const HAS_FLOAT: u32 = 1 << 24;
    /// Subtree contains a mathematical constant (`pi`, `e`, `I`, `oo`, ...).
    pub const HAS_CONST: u32 = 1 << 25;
    /// Subtree contains a relation (`=`, `<`, `<=`, ...).
    pub const HAS_RELATION: u32 = 1 << 26;
    /// Subtree contains a set expression (`Interval`, `Union`, ...).
    pub const HAS_SET: u32 = 1 << 27;
    /// Subtree contains a special function.
    pub const HAS_SPECIAL: u32 = 1 << 28;
    /// Subtree contains a circuit parallel node (`ExtKind::Parallel`).
    pub const HAS_PARALLEL: u32 = 1 << 29;
    /// Subtree contains a `Pow` whose exponent is not a positive integer
    /// constant (negative, fractional, or symbolic). Such a node can be a
    /// denominator after flattening, which the `as_numer_denom_flat` fast
    /// path must not skip.
    pub const HAS_NON_POS_INT_POW: u32 = 1 << 30;
    /// Subtree contains a `Mul` over an `Add` (or a `Pow` whose base is an
    /// `Add`/`Mul`/`Pow`). Such a node still needs one distribution pass to be
    /// canonical, so the `as_numer_denom_flat` O(1) bypass must not skip it.
    pub const HAS_UNEXPANDED: u32 = 1 << 31;

    /// Union of all six trig families.
    ///
    /// As a `RuleGate::req_feat_mask` this requires *every* trig family to be
    /// present (see [`FeatFlags::has_any`]); use `HAS_ANY_TRIG` together with
    /// `RuleGate::any_feat_mask` (or `has_any`) to test "contains any trig".
    pub const HAS_TRIG: u32 = Self::HAS_SIN
        | Self::HAS_COS
        | Self::HAS_TAN
        | Self::HAS_COT
        | Self::HAS_SEC
        | Self::HAS_CSC;
    /// The same mask as [`Self::HAS_TRIG`], named for the intended
    /// "at least one of these bits" semantics.
    pub const HAS_ANY_TRIG: u32 = Self::HAS_TRIG;
    /// Aggregate bit for the three hyperbolic functions, used to gate whole
    /// hyperbolic rule passes in `O(1)` without scanning the tree.
    pub const HAS_HYPER: u32 = Self::HAS_SINH | Self::HAS_COSH | Self::HAS_TANH;

    /// Whether a subtree feature mask contains *at least one* bit of `mask`.
    /// This is the safe way to gate on an aggregate such as
    /// [`Self::HAS_ANY_TRIG`] whose bits are alternatives, not requirements.
    #[inline(always)]
    pub const fn has_any(feat_mask: u32, mask: u32) -> bool {
        feat_mask & mask != 0
    }

    /// Whether a subtree feature mask contains *every* bit of `mask`.
    #[inline(always)]
    pub const fn has_all(feat_mask: u32, mask: u32) -> bool {
        feat_mask & mask == mask
    }
}

/// Function identifiers for `Op::Fun` nodes. Fixed numeric ids keep hashes
/// reproducible across arenas and processes.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FunKind {
    Sin = 0,
    Cos = 1,
    Tan = 2,
    Cot = 3,
    Sec = 4,
    Csc = 5,
    Exp = 6,
    Log = 7,
    Sqrt = 8,
    Abs = 9,
    Sinh = 10,
    Cosh = 11,
    Tanh = 12,
    Asin = 13,
    Atan = 14,
}

impl FunKind {
    pub const ALL: [FunKind; 15] = [
        FunKind::Sin,
        FunKind::Cos,
        FunKind::Tan,
        FunKind::Cot,
        FunKind::Sec,
        FunKind::Csc,
        FunKind::Exp,
        FunKind::Log,
        FunKind::Sqrt,
        FunKind::Abs,
        FunKind::Sinh,
        FunKind::Cosh,
        FunKind::Tanh,
        FunKind::Asin,
        FunKind::Atan,
    ];

    #[inline(always)]
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Sin),
            1 => Some(Self::Cos),
            2 => Some(Self::Tan),
            3 => Some(Self::Cot),
            4 => Some(Self::Sec),
            5 => Some(Self::Csc),
            6 => Some(Self::Exp),
            7 => Some(Self::Log),
            8 => Some(Self::Sqrt),
            9 => Some(Self::Abs),
            10 => Some(Self::Sinh),
            11 => Some(Self::Cosh),
            12 => Some(Self::Tanh),
            13 => Some(Self::Asin),
            14 => Some(Self::Atan),
            _ => None,
        }
    }

    #[inline(always)]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Tan => "tan",
            Self::Cot => "cot",
            Self::Sec => "sec",
            Self::Csc => "csc",
            Self::Exp => "exp",
            Self::Log => "log",
            Self::Sqrt => "sqrt",
            Self::Abs => "abs",
            Self::Sinh => "sinh",
            Self::Cosh => "cosh",
            Self::Tanh => "tanh",
            Self::Asin => "asin",
            Self::Atan => "atan",
        }
    }

    #[inline(always)]
    pub const fn is_trig(self) -> bool {
        matches!(
            self,
            Self::Sin | Self::Cos | Self::Tan | Self::Cot | Self::Sec | Self::Csc
        )
    }

    #[inline(always)]
    pub const fn is_hyper(self) -> bool {
        matches!(self, Self::Sinh | Self::Cosh | Self::Tanh)
    }

    #[inline(always)]
    pub const fn is_inverse_trig(self) -> bool {
        matches!(self, Self::Asin | Self::Atan)
    }

    #[inline(always)]
    pub const fn feat_bit(self) -> u32 {
        match self {
            Self::Sin => FeatFlags::HAS_SIN,
            Self::Cos => FeatFlags::HAS_COS,
            Self::Tan => FeatFlags::HAS_TAN,
            Self::Cot => FeatFlags::HAS_COT,
            Self::Sec => FeatFlags::HAS_SEC,
            Self::Csc => FeatFlags::HAS_CSC,
            Self::Exp => FeatFlags::HAS_EXP,
            Self::Log => FeatFlags::HAS_LOG,
            Self::Sqrt => FeatFlags::HAS_SQRT,
            Self::Abs => FeatFlags::HAS_ABS,
            Self::Sinh => FeatFlags::HAS_SINH,
            Self::Cosh => FeatFlags::HAS_COSH,
            Self::Tanh => FeatFlags::HAS_TANH,
            Self::Asin => FeatFlags::HAS_ASIN,
            Self::Atan => FeatFlags::HAS_ATAN,
        }
    }
}

/// 8-byte fixed-size POD node: one 64-byte cache line holds exactly 8 nodes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct Node8 {
    /// Leaves: side-table index (`Int`/`Rat` coefficient, `Sym` id, `Fun` kind).
    /// Composite nodes: index of the first child in the children array.
    pub payload: u32,
    /// 0 = leaf; 1..=65534 = child count; 0xFFFF = wide node whose real length
    /// is stored at `children[payload]`.
    pub arity: u16,
    pub flags: u8,
    pub op: u8,
}

const _: () = assert!(std::mem::size_of::<Node8>() == 8);

impl Node8 {
    #[inline(always)]
    pub const fn leaf(op: Op, flags: u8, payload: u32) -> Self {
        Self {
            payload,
            arity: 0,
            flags,
            op: op as u8,
        }
    }

    #[inline(always)]
    pub const fn composite(op: Op, flags: u8, payload: u32, arity: u16) -> Self {
        Self {
            payload,
            arity,
            flags,
            op: op as u8,
        }
    }

    #[inline(always)]
    pub const fn op(self) -> Op {
        Op::from_u8(self.op)
    }

    #[inline(always)]
    pub const fn is_leaf(self) -> bool {
        self.arity == 0
    }

    #[inline(always)]
    pub const fn is_wide(self) -> bool {
        self.arity == WIDE_ARITY
    }

    /// Number of children, using `wide_len` for wide nodes.
    #[inline(always)]
    pub const fn child_count(self, wide_len: usize) -> usize {
        if self.arity == 0 {
            0
        } else if self.arity == WIDE_ARITY {
            wide_len
        } else {
            self.arity as usize
        }
    }
}

/// Parallel SoA cold metadata (CPU-only; never uploaded to the GPU).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct NodeMeta {
    /// Content hash used for O(1) canonical comparison and cross-process
    /// reproducibility. Depends on child *hashes*, never on `ExprId`.
    pub hash64: u64,
    /// Bottom-up OR of feature bits.
    pub feat_mask: u32,
    /// Count of trigonometric function atoms in the subtree (Fu `L(x)`).
    pub n_trig: u16,
    /// Saturated SymPy `count_ops` cost of the subtree.
    pub n_ops: u16,
}

const _: () = assert!(std::mem::size_of::<NodeMeta>() == 16);
const _: () = assert!(std::mem::align_of::<NodeMeta>() == 8);

impl NodeMeta {
    #[inline(always)]
    pub const fn new(hash64: u64, feat_mask: u32, n_trig: u16, n_ops: u16) -> Self {
        Self {
            hash64,
            feat_mask,
            n_trig,
            n_ops,
        }
    }
}
