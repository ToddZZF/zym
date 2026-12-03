//! Pure-Rust WebAssembly bytecode emitter for hot [`FlatProgram`] loops.
//!
//! The emitter writes the binary format by hand (LEB128 + standard opcodes),
//! so it adds no dependency and runs on every target (native unit tests can
//! validate the emitted modules too). The generated module imports the host
//! `WebAssembly.Memory` as `("e","m")`, only the `Math.*` helpers a program
//! actually needs as `("m", "<name>")`, and exports a single `"run"` function
//! that evaluates every point of a sweep directly from the session's pinned
//! linear-memory buffers.
//!
//! Value flow:
//!
//! * scalar mode maps every physical slot to `f64` local(s);
//! * `simd128` mode maps every slot to `f64x2` (`v128`) local(s), runs a
//!   2-point main loop and a scalar tail;
//! * loop-invariant instructions (constants, parameters and pure chains of
//!   them) are emitted once before the loop into immutable locals.

use crate::ir::{FlatProgram, Instr8, Opcode};
use crate::JitError;

/// Evaluation mode of the emitted kernel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WasmKernelMode {
    Real,
    ComplexSoa,
    ComplexAos,
}

/// Emitter configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WasmEmitConfig {
    pub mode: WasmKernelMode,
    /// Emit the 2-lane `f64x2` main loop plus scalar tail.
    pub simd128: bool,
}

/// Emitted module bytes and the `Math.*` imports it needs.
#[derive(Clone, Debug)]
pub struct EmittedWasm {
    pub bytes: Vec<u8>,
    pub math_imports: Vec<&'static str>,
}

// ---------------------------------------------------------------------------
// Wasm constants
// ---------------------------------------------------------------------------

const I32: u8 = 0x7F;
const F64: u8 = 0x7C;
const V128: u8 = 0x7B;

const OP_BLOCK: u8 = 0x02;
const OP_LOOP: u8 = 0x03;
const OP_IF: u8 = 0x04;
const OP_ELSE: u8 = 0x05;
const OP_END: u8 = 0x0B;
const OP_BR: u8 = 0x0C;
const OP_BR_IF: u8 = 0x0D;
const OP_CALL: u8 = 0x10;
const OP_LOCAL_GET: u8 = 0x20;
const OP_LOCAL_SET: u8 = 0x21;
const OP_I32_CONST: u8 = 0x41;
const OP_I32_ADD: u8 = 0x6A;
const OP_I32_MUL: u8 = 0x6C;
const OP_I32_GT_U: u8 = 0x4B;
const OP_I32_LT_U: u8 = 0x49;
const OP_I32_GE_U: u8 = 0x4F;
const OP_I32_OR: u8 = 0x72;
const OP_F64_LOAD: u8 = 0x2B;
const OP_F64_STORE: u8 = 0x39;
const OP_F64_CONST: u8 = 0x44;
const OP_F64_ADD: u8 = 0xA0;
const OP_F64_SUB: u8 = 0xA1;
const OP_F64_MUL: u8 = 0xA2;
const OP_F64_DIV: u8 = 0xA3;
const OP_F64_MAX: u8 = 0xA5;
const OP_F64_MIN: u8 = 0xA4;
const OP_F64_ABS: u8 = 0x99;
const OP_F64_SQRT: u8 = 0x9F;
const OP_F64_EQ: u8 = 0x61;
const OP_F64_LT: u8 = 0x63;
const OP_F64_GT: u8 = 0x64;

const S_V128_LOAD: u32 = 0x00;
const S_V128_STORE: u32 = 0x0B;
const S_I8X16_SHUFFLE: u32 = 0x0D;
const S_F64X2_SPLAT: u32 = 0x14;
const S_F64X2_EXTRACT_LANE: u32 = 0x21;
const S_F64X2_ABS: u32 = 0xEC;
const S_F64X2_NEG: u32 = 0xED;
const S_F64X2_SQRT: u32 = 0xEF;
const S_F64X2_ADD: u32 = 0xF0;
const S_F64X2_SUB: u32 = 0xF1;
const S_F64X2_MUL: u32 = 0xF2;
const S_F64X2_DIV: u32 = 0xF3;
const S_F64X2_PMAX: u32 = 0xF7;
const S_F64X2_GT: u32 = 0x4A;
const S_F64X2_LT: u32 = 0x49;
const S_V128_ANY_TRUE: u32 = 0x53;
const S_V128_OR: u32 = 0x50;

const MEMORY_MODULE: &str = "e";
const MEMORY_FIELD: &str = "m";
const MATH_MODULE: &str = "m";
const RUN_PARAMS: u32 = 8;

const RE_LANES: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 16, 17, 18, 19, 20, 21, 22, 23];
const IM_LANES: [u8; 16] = [8, 9, 10, 11, 12, 13, 14, 15, 24, 25, 26, 27, 28, 29, 30, 31];

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Emits a standalone Wasm module for `prog`.
///
/// Returns `Ok(None)` when the program uses an opcode this mode does not
/// support (the caller then keeps the W1 interpreter).
pub fn emit_wasm_module(
    prog: &FlatProgram,
    cfg: WasmEmitConfig,
) -> Result<Option<EmittedWasm>, JitError> {
    if !prog.fp30_consts.is_empty() {
        return Ok(None);
    }
    if !program_supported(prog, cfg.mode) {
        return Ok(None);
    }

    // Transcendental-heavy real sweeps are emitted as scalar kernels: the
    // imported `Math.*` call dominates, and a scalar body avoids extracting
    // and re-inserting lanes around every call.
    let has_function = prog
        .instrs
        .iter()
        .any(|ins| ins.op_kind().is_some_and(is_transcendental));
    let simd = cfg.simd128 && !(cfg.mode == WasmKernelMode::Real && has_function);

    let math = math_imports(prog, cfg.mode);
    let (plans, final_inv) = analyze_invariants(prog);
    let mut func = Func::new();
    let layout = Layout::new(&mut func, prog.num_slots as usize, cfg.mode, simd);
    let mut em = Emitter {
        prog,
        mode: cfg.mode,
        plans: &plans,
        final_inv: &final_inv,
        layout: &layout,
        math: &math,
        func: &mut func,
    };
    em.emit_kernel(simd);

    let bytes = build_module(&func, &math);
    Ok(Some(EmittedWasm {
        bytes,
        math_imports: math.names.clone(),
    }))
}

// ---------------------------------------------------------------------------
// Support / analysis
// ---------------------------------------------------------------------------

fn is_transcendental(op: Opcode) -> bool {
    matches!(
        op,
        Opcode::Sin
            | Opcode::Cos
            | Opcode::Tan
            | Opcode::Cot
            | Opcode::Sec
            | Opcode::Csc
            | Opcode::Exp
            | Opcode::Log
            | Opcode::Sinh
            | Opcode::Cosh
            | Opcode::Tanh
            | Opcode::Asin
            | Opcode::Atan
            | Opcode::Powf
            | Opcode::Hypot2
            | Opcode::LogSumExp2
    )
}

fn program_supported(prog: &FlatProgram, mode: WasmKernelMode) -> bool {
    let allowed = |op: Opcode| match mode {
        WasmKernelMode::Real => op != Opcode::LoadComplexConst,
        WasmKernelMode::ComplexSoa | WasmKernelMode::ComplexAos => matches!(
            op,
            Opcode::LoadInput
                | Opcode::LoadConst
                | Opcode::LoadComplexConst
                | Opcode::LoadParam
                | Opcode::Add
                | Opcode::Sub
                | Opcode::Mul
                | Opcode::Div
                | Opcode::FmaAcc
                | Opcode::Neg
                | Opcode::Recip
                | Opcode::Square
                | Opcode::Powi
        ),
    };
    prog.instrs
        .iter()
        .all(|ins| ins.op_kind().is_some_and(allowed))
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct InvariantPlan {
    pub(crate) inv: bool,
    pub(crate) s0_inv: bool,
    pub(crate) s1_inv: bool,
    pub(crate) dst_inv: bool,
}

/// Marks loop-invariant instructions and source-slot invariance at each
/// program point. Physical slots can be reused, so this is a forward pass.
pub(crate) fn analyze_invariants(prog: &FlatProgram) -> (Vec<InvariantPlan>, Vec<bool>) {
    let n = (prog.num_slots as usize).max(1);
    let mut slot_inv = vec![false; n];
    let mut plans = Vec::with_capacity(prog.instrs.len());
    for ins in &prog.instrs {
        let Some(op) = ins.op_kind() else {
            plans.push(InvariantPlan::default());
            continue;
        };
        let (s0_inv, s1_inv, dst_inv) = match op {
            Opcode::LoadInput
            | Opcode::LoadConst
            | Opcode::LoadComplexConst
            | Opcode::LoadParam => (false, false, false),
            Opcode::Powi => (slot_at(&slot_inv, ins.src0), false, false),
            Opcode::Neg
            | Opcode::Recip
            | Opcode::Square
            | Opcode::Sin
            | Opcode::Cos
            | Opcode::Tan
            | Opcode::Cot
            | Opcode::Sec
            | Opcode::Csc
            | Opcode::Exp
            | Opcode::Log
            | Opcode::Sqrt
            | Opcode::Abs
            | Opcode::Sinh
            | Opcode::Cosh
            | Opcode::Tanh
            | Opcode::Asin
            | Opcode::Atan => (slot_at(&slot_inv, ins.src0), false, false),
            _ => (
                slot_at(&slot_inv, ins.src0),
                slot_at(&slot_inv, ins.src1),
                slot_at(&slot_inv, ins.dst),
            ),
        };
        let inv = match op {
            Opcode::LoadConst | Opcode::LoadComplexConst | Opcode::LoadParam => true,
            Opcode::LoadInput => false,
            Opcode::Powi => s0_inv,
            Opcode::Neg
            | Opcode::Recip
            | Opcode::Square
            | Opcode::Sin
            | Opcode::Cos
            | Opcode::Tan
            | Opcode::Cot
            | Opcode::Sec
            | Opcode::Csc
            | Opcode::Exp
            | Opcode::Log
            | Opcode::Sqrt
            | Opcode::Abs
            | Opcode::Sinh
            | Opcode::Cosh
            | Opcode::Tanh
            | Opcode::Asin
            | Opcode::Atan => s0_inv,
            Opcode::FmaAcc => s0_inv && s1_inv && dst_inv,
            _ => s0_inv && s1_inv,
        };
        plans.push(InvariantPlan {
            inv,
            s0_inv,
            s1_inv,
            dst_inv,
        });
        if let Some(slot) = slot_inv.get_mut(ins.dst as usize) {
            *slot = inv;
        }
    }
    (plans, slot_inv)
}

fn slot_at(v: &[bool], i: u16) -> bool {
    v.get(i as usize).copied().unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Math imports
// ---------------------------------------------------------------------------

#[derive(Default)]
struct MathImports {
    /// `(name, import index, unary)` in import order.
    funcs: Vec<(&'static str, u32, bool)>,
    names: Vec<&'static str>,
}

impl MathImports {
    fn func_index(&self, name: &str) -> Option<u32> {
        self.funcs
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, idx, _)| *idx)
    }
}

fn math_imports(prog: &FlatProgram, mode: WasmKernelMode) -> MathImports {
    let mut out = MathImports::default();
    if mode != WasmKernelMode::Real {
        return out;
    }
    let mut add = |name: &'static str, unary: bool| {
        if out.funcs.iter().any(|(n, _, _)| *n == name) {
            return;
        }
        let idx = out.funcs.len() as u32;
        out.funcs.push((name, idx, unary));
        out.names.push(name);
    };
    for ins in &prog.instrs {
        match ins.op_kind() {
            Some(Opcode::Sin) | Some(Opcode::Csc) => add("sin", true),
            Some(Opcode::Cos) | Some(Opcode::Sec) => add("cos", true),
            Some(Opcode::Tan) | Some(Opcode::Cot) => add("tan", true),
            Some(Opcode::Exp) => add("exp", true),
            Some(Opcode::Log) => add("log", true),
            Some(Opcode::LogSumExp2) => {
                add("log", true);
                add("exp", true);
            }
            Some(Opcode::Sinh) => add("sinh", true),
            Some(Opcode::Cosh) => add("cosh", true),
            Some(Opcode::Tanh) => add("tanh", true),
            Some(Opcode::Asin) => add("asin", true),
            Some(Opcode::Atan) => add("atan", true),
            Some(Opcode::Powf) => add("pow", false),
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Local layout
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    Pair,
    Scalar,
    Tail,
}

struct Layout {
    idx: u32,
    addr: u32,
    t_pair: [u32; 5],
    t_scalar: [u32; 5],
    t_tail: [u32; 5],
    work: Vec<u32>,
    inv: Vec<u32>,
    tail: Vec<u32>,
    comps: usize,
}

impl Layout {
    fn new(f: &mut Func, slots: usize, mode: WasmKernelMode, simd: bool) -> Self {
        let comps = if mode == WasmKernelMode::Real { 1 } else { 2 };
        let idx = f.declare(I32);
        let addr = f.declare(I32);
        let mut t_pair = [0u32; 5];
        let mut t_scalar = [0u32; 5];
        let mut t_tail = [0u32; 5];
        if simd {
            for t in &mut t_pair {
                *t = f.declare(V128);
            }
            for t in &mut t_tail {
                *t = f.declare(F64);
            }
        }
        for t in &mut t_scalar {
            *t = f.declare(F64);
        }
        let value_ty = if simd { V128 } else { F64 };
        let mut work = Vec::with_capacity(slots * comps);
        let mut inv = Vec::with_capacity(slots * comps);
        for _ in 0..slots * comps {
            work.push(f.declare(value_ty));
            inv.push(f.declare(value_ty));
        }
        let tail = if simd {
            (0..slots * comps).map(|_| f.declare(F64)).collect()
        } else {
            Vec::new()
        };
        Self {
            idx,
            addr,
            t_pair,
            t_scalar,
            t_tail,
            work,
            inv,
            tail,
            comps,
        }
    }

    fn temps(&self, ctx: Ctx) -> &[u32; 5] {
        match ctx {
            Ctx::Pair => &self.t_pair,
            Ctx::Scalar => &self.t_scalar,
            Ctx::Tail => &self.t_tail,
        }
    }
}

// ---------------------------------------------------------------------------
// Function builder
// ---------------------------------------------------------------------------

struct Func {
    locals: Vec<(u32, u8)>,
    body: Vec<u8>,
}

impl Func {
    fn new() -> Self {
        Self {
            locals: Vec::new(),
            body: Vec::new(),
        }
    }

    #[inline(never)]
    fn declare(&mut self, ty: u8) -> u32 {
        let index = RUN_PARAMS + self.locals.len() as u32;
        self.locals.push((1, ty));
        index
    }

    #[inline(never)]
    fn op(&mut self, op: u8) {
        self.body.push(op);
    }

    #[inline(never)]
    fn uleb(&mut self, mut v: u32) {
        loop {
            let mut b = (v & 0x7F) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            self.body.push(b);
            if v == 0 {
                break;
            }
        }
    }

    #[inline(never)]
    fn sleb(&mut self, mut v: i64) {
        loop {
            let b = (v & 0x7F) as u8;
            v >>= 7;
            let sign = b & 0x40 != 0;
            let done = (v == 0 && !sign) || (v == -1 && sign);
            self.body.push(if done { b } else { b | 0x80 });
            if done {
                break;
            }
        }
    }

    #[inline(never)]
    fn local_get(&mut self, i: u32) {
        self.op(OP_LOCAL_GET);
        self.uleb(i);
    }

    #[inline(never)]
    fn local_set(&mut self, i: u32) {
        self.op(OP_LOCAL_SET);
        self.uleb(i);
    }

    #[inline(never)]
    fn i32_const(&mut self, v: i32) {
        self.op(OP_I32_CONST);
        self.sleb(v as i64);
    }

    #[inline(never)]
    fn f64_const(&mut self, v: f64) {
        self.op(OP_F64_CONST);
        self.body.extend_from_slice(&v.to_le_bytes());
    }

    #[inline(never)]
    fn f64_load(&mut self, offset: u32) {
        self.op(OP_F64_LOAD);
        self.uleb(0);
        self.uleb(offset);
    }

    #[inline(never)]
    fn f64_store(&mut self, offset: u32) {
        self.op(OP_F64_STORE);
        self.uleb(0);
        self.uleb(offset);
    }

    #[inline(never)]
    fn simd_op(&mut self, op: u32) {
        self.op(0xFD);
        self.uleb(op);
    }

    #[inline(never)]
    fn v128_load(&mut self, offset: u32) {
        self.op(0xFD);
        self.uleb(S_V128_LOAD);
        self.uleb(0);
        self.uleb(offset);
    }

    #[inline(never)]
    fn v128_store(&mut self, offset: u32) {
        self.op(0xFD);
        self.uleb(S_V128_STORE);
        self.uleb(0);
        self.uleb(offset);
    }

    #[inline(never)]
    fn shuffle(&mut self, lanes: [u8; 16]) {
        self.op(0xFD);
        self.uleb(S_I8X16_SHUFFLE);
        self.body.extend_from_slice(&lanes);
    }

    #[inline(never)]
    fn call(&mut self, func_index: u32) {
        self.op(OP_CALL);
        self.uleb(func_index);
    }
}

// ---------------------------------------------------------------------------
// Emitter
// ---------------------------------------------------------------------------

struct Emitter<'a> {
    prog: &'a FlatProgram,
    mode: WasmKernelMode,
    plans: &'a [InvariantPlan],
    final_inv: &'a [bool],
    layout: &'a Layout,
    math: &'a MathImports,
    func: &'a mut Func,
}

impl Emitter<'_> {
    fn emit_kernel(&mut self, simd: bool) {
        let prelude_ctx = if simd { Ctx::Pair } else { Ctx::Scalar };
        for i in 0..self.prog.instrs.len() {
            if self.plans[i].inv {
                self.emit_instr(i, prelude_ctx, true);
            }
        }

        self.func.i32_const(0);
        self.func.local_set(self.layout.idx);
        self.func.op(OP_BLOCK);
        self.func.op(0x40);
        self.func.op(OP_LOOP);
        self.func.op(0x40);
        if simd {
            self.func.local_get(self.layout.idx);
            self.func.i32_const(2);
            self.func.op(OP_I32_ADD);
            self.func.local_get(0);
            self.func.op(OP_I32_GT_U);
            self.func.op(OP_BR_IF);
            self.func.uleb(1);
            self.emit_loop_body(Ctx::Pair);
            self.func.local_get(self.layout.idx);
            self.func.i32_const(2);
            self.func.op(OP_I32_ADD);
            self.func.local_set(self.layout.idx);
        } else {
            self.func.local_get(self.layout.idx);
            self.func.local_get(0);
            self.func.op(OP_I32_GE_U);
            self.func.op(OP_BR_IF);
            self.func.uleb(1);
            self.emit_loop_body(Ctx::Scalar);
            self.func.local_get(self.layout.idx);
            self.func.i32_const(1);
            self.func.op(OP_I32_ADD);
            self.func.local_set(self.layout.idx);
        }
        self.func.op(OP_BR);
        self.func.uleb(0);
        self.func.op(OP_END);
        self.func.op(OP_END);

        if simd {
            self.func.local_get(self.layout.idx);
            self.func.local_get(0);
            self.func.op(OP_I32_LT_U);
            self.func.op(OP_IF);
            self.func.op(0x40);
            self.emit_loop_body(Ctx::Tail);
            self.func.op(OP_END);
        }
    }

    fn emit_loop_body(&mut self, ctx: Ctx) {
        for i in 0..self.prog.instrs.len() {
            if !self.plans[i].inv {
                self.emit_instr(i, ctx, false);
            }
        }
        self.emit_outputs(ctx);
    }

    fn emit_instr(&mut self, index: usize, ctx: Ctx, write_inv: bool) {
        let ins = self.prog.instrs[index];
        let plan = self.plans[index];
        let Some(op) = ins.op_kind() else {
            return;
        };
        match op {
            Opcode::LoadInput => self.emit_load_input(ins, ctx, write_inv),
            Opcode::LoadConst => {
                let value = self.prog.consts[ins.src0 as usize];
                self.emit_const_scalar(value, ctx, write_inv, ins.dst);
            }
            Opcode::LoadComplexConst => {
                let value = self.prog.complex_consts[ins.src0 as usize];
                self.emit_const_complex(value, ctx, write_inv, ins.dst);
            }
            Opcode::LoadParam => self.emit_load_param(ins, ctx, write_inv),
            Opcode::Add => self.emit_binary(op, ins, plan, ctx, write_inv),
            Opcode::Sub => self.emit_binary(op, ins, plan, ctx, write_inv),
            Opcode::Mul => self.emit_binary(op, ins, plan, ctx, write_inv),
            Opcode::Div => {
                if self.layout.comps == 2 {
                    self.emit_complex_div(ins, plan, ctx, write_inv);
                } else {
                    self.emit_binary(op, ins, plan, ctx, write_inv);
                }
            }
            Opcode::FmaAcc => self.emit_fma(ins, plan, ctx, write_inv),
            Opcode::Neg | Opcode::Recip | Opcode::Square => {
                self.emit_unary(op, ins, plan, ctx, write_inv)
            }
            Opcode::Powi => self.emit_powi(ins, plan, ctx, write_inv),
            Opcode::Hypot2 => self.emit_hypot2(ins, plan, ctx, write_inv),
            Opcode::LogSumExp2 => self.emit_logsumexp2(ins, plan, ctx, write_inv),
            Opcode::Sqrt
            | Opcode::Abs
            | Opcode::Sin
            | Opcode::Cos
            | Opcode::Tan
            | Opcode::Cot
            | Opcode::Sec
            | Opcode::Csc
            | Opcode::Exp
            | Opcode::Log
            | Opcode::Sinh
            | Opcode::Cosh
            | Opcode::Tanh
            | Opcode::Asin
            | Opcode::Atan => self.emit_unary(op, ins, plan, ctx, write_inv),
            Opcode::Powf => self.emit_powf(ins, plan, ctx, write_inv),
        }
    }

    // -- value access -------------------------------------------------------

    #[inline(never)]
    fn local_for(&self, slot: u16, comp: usize, ctx: Ctx, inv: bool) -> u32 {
        let k = slot as usize * self.layout.comps + comp;
        if inv {
            self.layout.inv[k]
        } else {
            match ctx {
                Ctx::Pair | Ctx::Scalar => self.layout.work[k],
                Ctx::Tail => self.layout.tail[k],
            }
        }
    }

    #[inline(never)]
    fn get(&mut self, slot: u16, comp: usize, ctx: Ctx, inv: bool) {
        let local = self.local_for(slot, comp, ctx, inv);
        self.func.local_get(local);
        if inv && ctx == Ctx::Tail {
            self.func.simd_op(S_F64X2_EXTRACT_LANE);
            self.func.op(0);
        }
    }

    #[inline(never)]
    fn set(&mut self, slot: u16, comp: usize, ctx: Ctx, inv: bool) {
        let local = self.local_for(slot, comp, ctx, inv);
        self.func.local_set(local);
    }

    #[inline(never)]
    fn set_value(&mut self, slot: u16, ctx: Ctx, inv: bool) {
        self.set(slot, 0, ctx, inv);
    }

    #[inline(never)]
    fn splat(&mut self) {
        self.func.simd_op(S_F64X2_SPLAT);
    }

    // -- loads --------------------------------------------------------------

    fn emit_load_input(&mut self, ins: Instr8, ctx: Ctx, write_inv: bool) {
        match self.mode {
            WasmKernelMode::Real => {
                self.emit_addr(1, ins.src0, 8);
                if ctx == Ctx::Pair {
                    self.func.v128_load(0);
                } else {
                    self.func.f64_load(0);
                }
                self.set_value(ins.dst, ctx, write_inv);
            }
            WasmKernelMode::ComplexSoa => {
                self.emit_addr(1, ins.src0, 8);
                if ctx == Ctx::Pair {
                    self.func.v128_load(0);
                } else {
                    self.func.f64_load(0);
                }
                self.set(ins.dst, 0, ctx, write_inv);
                self.emit_addr(2, ins.src0, 8);
                if ctx == Ctx::Pair {
                    self.func.v128_load(0);
                } else {
                    self.func.f64_load(0);
                }
                self.set(ins.dst, 1, ctx, write_inv);
            }
            WasmKernelMode::ComplexAos => {
                if ctx == Ctx::Pair {
                    self.emit_addr_to(1, ins.src0, 16);
                    self.func.local_get(self.layout.addr);
                    self.func.v128_load(0);
                    self.func.local_get(self.layout.addr);
                    self.func.v128_load(16);
                    self.func.shuffle(RE_LANES);
                    self.set(ins.dst, 0, ctx, write_inv);
                    self.func.local_get(self.layout.addr);
                    self.func.v128_load(0);
                    self.func.local_get(self.layout.addr);
                    self.func.v128_load(16);
                    self.func.shuffle(IM_LANES);
                    self.set(ins.dst, 1, ctx, write_inv);
                } else {
                    self.emit_addr(1, ins.src0, 16);
                    self.func.f64_load(0);
                    self.set(ins.dst, 0, ctx, write_inv);
                    self.emit_addr(1, ins.src0, 16);
                    self.func.f64_load(8);
                    self.set(ins.dst, 1, ctx, write_inv);
                }
            }
        }
    }

    fn emit_const_scalar(&mut self, value: f64, ctx: Ctx, inv: bool, dst: u16) {
        self.func.f64_const(value);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.set(dst, 0, ctx, inv);
        if self.layout.comps == 2 {
            self.func.f64_const(0.0);
            if ctx == Ctx::Pair {
                self.splat();
            }
            self.set(dst, 1, ctx, inv);
        }
    }

    fn emit_const_complex(&mut self, value: [f64; 2], ctx: Ctx, inv: bool, dst: u16) {
        self.func.f64_const(value[0]);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.set(dst, 0, ctx, inv);
        self.func.f64_const(value[1]);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.set(dst, 1, ctx, inv);
    }

    fn emit_load_param(&mut self, ins: Instr8, ctx: Ctx, inv: bool) {
        let p = ins.src0 as u32;
        if self.layout.comps == 1 {
            self.func.local_get(3);
            self.func.i32_const((p * 8) as i32);
            self.func.op(OP_I32_ADD);
            self.func.f64_load(0);
            if ctx == Ctx::Pair {
                self.splat();
            }
            self.set_value(ins.dst, ctx, inv);
            return;
        }
        self.func.local_get(7);
        self.func.op(OP_IF);
        self.func.op(0x40);
        // Interleaved complex parameter [re, im].
        self.param_load(p * 16, 0, ctx, ins.dst, 0, inv);
        self.param_load(p * 16 + 8, 0, ctx, ins.dst, 1, inv);
        self.func.op(OP_ELSE);
        // Real parameter: zero imaginary part.
        self.param_load(p * 8, 0, ctx, ins.dst, 0, inv);
        self.func.f64_const(0.0);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.set(ins.dst, 1, ctx, inv);
        self.func.op(OP_END);
    }

    #[inline(never)]
    fn param_load(
        &mut self,
        offset: u32,
        _unused: u32,
        ctx: Ctx,
        dst: u16,
        comp: usize,
        inv: bool,
    ) {
        self.func.local_get(3);
        self.func.i32_const(offset as i32);
        self.func.op(OP_I32_ADD);
        self.func.f64_load(0);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.set(dst, comp, ctx, inv);
    }

    // -- arithmetic ---------------------------------------------------------

    fn emit_binary(
        &mut self,
        op: Opcode,
        ins: Instr8,
        plan: InvariantPlan,
        ctx: Ctx,
        write_inv: bool,
    ) {
        if self.layout.comps == 2 {
            self.emit_complex_binop(op, ins, plan, ctx, write_inv);
            return;
        }
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        let native = match op {
            Opcode::Add => Some((OP_F64_ADD, S_F64X2_ADD)),
            Opcode::Sub => Some((OP_F64_SUB, S_F64X2_SUB)),
            Opcode::Mul => Some((OP_F64_MUL, S_F64X2_MUL)),
            Opcode::Div => Some((OP_F64_DIV, S_F64X2_DIV)),
            _ => None,
        };
        let (scalar, simd) = native.expect("binary op");
        if ctx == Ctx::Pair {
            self.func.simd_op(simd);
        } else {
            self.func.op(scalar);
        }
        self.set_value(ins.dst, ctx, write_inv);
    }

    fn emit_complex_binop(
        &mut self,
        op: Opcode,
        ins: Instr8,
        plan: InvariantPlan,
        ctx: Ctx,
        write_inv: bool,
    ) {
        let (add, sub, _) = self.arith_triplet(ctx);
        match op {
            Opcode::Add | Opcode::Sub => {
                for comp in 0..2 {
                    self.get(ins.src0, comp, ctx, plan.s0_inv);
                    self.get(ins.src1, comp, ctx, plan.s1_inv);
                    self.emit_numeric(if op == Opcode::Add { add } else { sub }, ctx);
                    let t = self.layout.temps(ctx)[3 + comp];
                    self.func.local_set(t);
                }
            }
            Opcode::Mul => {
                self.emit_cmul_slots(ins.src0, plan.s0_inv, ins.src1, plan.s1_inv, ctx);
            }
            _ => unreachable!(),
        }
        let t = self.layout.temps(ctx);
        self.func.local_get(t[3]);
        self.set(ins.dst, 0, ctx, write_inv);
        self.func.local_get(t[4]);
        self.set(ins.dst, 1, ctx, write_inv);
    }

    /// Emits `t3,t4 = a*b` for two complex slot values.
    fn emit_cmul_slots(&mut self, a: u16, a_inv: bool, b: u16, b_inv: bool, ctx: Ctx) {
        let (add, sub, mul) = self.arith_triplet(ctx);
        let t = self.layout.temps(ctx);
        // re = ar*br - ai*bi
        self.get(a, 0, ctx, a_inv);
        self.get(b, 0, ctx, b_inv);
        self.emit_numeric(mul, ctx);
        self.get(a, 1, ctx, a_inv);
        self.get(b, 1, ctx, b_inv);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(sub, ctx);
        self.func.local_set(t[3]);
        // im = ar*bi + ai*br
        self.get(a, 0, ctx, a_inv);
        self.get(b, 1, ctx, b_inv);
        self.emit_numeric(mul, ctx);
        self.get(a, 1, ctx, a_inv);
        self.get(b, 0, ctx, b_inv);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(add, ctx);
        self.func.local_set(t[4]);
    }

    /// Emits `t3,t4 = a*b` for two complex local pairs.
    fn emit_cmul_locals(&mut self, a_re: u32, a_im: u32, b_re: u32, b_im: u32, ctx: Ctx) {
        let (add, sub, mul) = self.arith_triplet(ctx);
        let t = self.layout.temps(ctx);
        self.func.local_get(a_re);
        self.func.local_get(b_re);
        self.emit_numeric(mul, ctx);
        self.func.local_get(a_im);
        self.func.local_get(b_im);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(sub, ctx);
        self.func.local_set(t[3]);
        self.func.local_get(a_re);
        self.func.local_get(b_im);
        self.emit_numeric(mul, ctx);
        self.func.local_get(a_im);
        self.func.local_get(b_re);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(add, ctx);
        self.func.local_set(t[4]);
    }

    /// Complex division with a `max(|c|,|d|)` guard and scaled cold path.
    fn emit_complex_div(&mut self, ins: Instr8, plan: InvariantPlan, ctx: Ctx, write_inv: bool) {
        let (add, sub, mul, div) = self.arith_quad(ctx);
        let (abs, pmax, gt, lt) = self.guard_ops(ctx);
        let t = self.layout.temps(ctx);
        // m = max(|br|, |bi|)
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.emit_numeric(abs, ctx);
        self.get(ins.src1, 1, ctx, plan.s1_inv);
        self.emit_numeric(abs, ctx);
        self.emit_numeric(pmax, ctx);
        self.func.local_set(t[2]);
        // guard = m > 1e150 || m < 1e-150
        self.func.local_get(t[2]);
        self.func.f64_const(1e150);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.emit_numeric(gt, ctx);
        self.func.local_get(t[2]);
        self.func.f64_const(1e-150);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.emit_numeric(lt, ctx);
        if ctx == Ctx::Pair {
            self.func.simd_op(S_V128_OR);
            self.func.simd_op(S_V128_ANY_TRUE);
        } else {
            self.func.op(OP_I32_OR);
        }
        self.func.op(OP_IF);
        self.func.op(0x40);
        // Cold path: scale numerator and denominator by 1/m.
        self.const_one(ctx);
        self.func.local_get(t[2]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[0]);
        self.scaled_sq_sum(ins.src1, 0, ins.src1, 1, plan.s1_inv, t[0], ctx);
        self.func.local_set(t[1]);
        self.scaled_prod(
            ins.src0,
            0,
            plan.s0_inv,
            ins.src1,
            0,
            plan.s1_inv,
            t[0],
            ctx,
        );
        self.scaled_prod(
            ins.src0,
            1,
            plan.s0_inv,
            ins.src1,
            1,
            plan.s1_inv,
            t[0],
            ctx,
        );
        self.emit_numeric(add, ctx);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[3]);
        self.scaled_prod(
            ins.src0,
            1,
            plan.s0_inv,
            ins.src1,
            0,
            plan.s1_inv,
            t[0],
            ctx,
        );
        self.scaled_prod(
            ins.src0,
            0,
            plan.s0_inv,
            ins.src1,
            1,
            plan.s1_inv,
            t[0],
            ctx,
        );
        self.emit_numeric(sub, ctx);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[4]);
        self.func.op(OP_ELSE);
        // Hot path: den = br^2 + bi^2.
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.get(ins.src1, 1, ctx, plan.s1_inv);
        self.get(ins.src1, 1, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(add, ctx);
        self.func.local_set(t[1]);
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.get(ins.src0, 1, ctx, plan.s0_inv);
        self.get(ins.src1, 1, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(add, ctx);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[3]);
        self.get(ins.src0, 1, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 1, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(sub, ctx);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[4]);
        self.func.op(OP_END);
        self.func.local_get(t[3]);
        self.set(ins.dst, 0, ctx, write_inv);
        self.func.local_get(t[4]);
        self.set(ins.dst, 1, ctx, write_inv);
    }

    /// Complex reciprocal of two raw locals into `t3, t4`.
    fn emit_cmplx_recip_locals(&mut self, re: u32, im: u32, ctx: Ctx) {
        let (add, sub, mul, div) = self.arith_quad(ctx);
        let (abs, pmax, gt, lt) = self.guard_ops(ctx);
        let t = self.layout.temps(ctx);
        self.func.local_get(re);
        self.emit_numeric(abs, ctx);
        self.func.local_get(im);
        self.emit_numeric(abs, ctx);
        self.emit_numeric(pmax, ctx);
        self.func.local_set(t[2]);
        self.func.local_get(t[2]);
        self.func.f64_const(1e150);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.emit_numeric(gt, ctx);
        self.func.local_get(t[2]);
        self.func.f64_const(1e-150);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.emit_numeric(lt, ctx);
        if ctx == Ctx::Pair {
            self.func.simd_op(S_V128_OR);
            self.func.simd_op(S_V128_ANY_TRUE);
        } else {
            self.func.op(OP_I32_OR);
        }
        self.func.op(OP_IF);
        self.func.op(0x40);
        self.const_one(ctx);
        self.func.local_get(t[2]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[0]);
        // den' = (re*inv)^2 + (im*inv)^2, then denm = den' * m
        self.scaled_sq_locals(re, im, t[0], ctx);
        self.func.local_get(t[2]);
        self.emit_numeric(mul, ctx);
        self.func.local_set(t[1]);
        self.func.local_get(re);
        self.func.local_get(t[0]);
        self.emit_numeric(mul, ctx);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[3]);
        self.func.local_get(im);
        self.func.local_get(t[0]);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(if ctx == Ctx::Pair { S_F64X2_NEG } else { 0x9A }, ctx);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[4]);
        self.func.op(OP_ELSE);
        self.func.local_get(re);
        self.func.local_get(re);
        self.emit_numeric(mul, ctx);
        self.func.local_get(im);
        self.func.local_get(im);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(add, ctx);
        self.func.local_set(t[1]);
        self.func.local_get(re);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[3]);
        self.func.local_get(im);
        self.emit_numeric(if ctx == Ctx::Pair { S_F64X2_NEG } else { 0x9A }, ctx);
        self.func.local_get(t[1]);
        self.emit_numeric(div, ctx);
        self.func.local_set(t[4]);
        self.func.op(OP_END);
        let _ = sub;
    }

    fn emit_fma(&mut self, ins: Instr8, plan: InvariantPlan, ctx: Ctx, write_inv: bool) {
        let (add, sub, mul) = self.arith_triplet(ctx);
        if self.layout.comps == 1 {
            self.get(ins.src0, 0, ctx, plan.s0_inv);
            self.get(ins.src1, 0, ctx, plan.s1_inv);
            self.emit_numeric(mul, ctx);
            self.get(ins.dst, 0, ctx, plan.dst_inv);
            self.emit_numeric(add, ctx);
            self.set_value(ins.dst, ctx, write_inv);
            return;
        }
        let t = self.layout.temps(ctx);
        // re = dr + ar*br - ai*bi
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.get(ins.src0, 1, ctx, plan.s0_inv);
        self.get(ins.src1, 1, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(sub, ctx);
        self.get(ins.dst, 0, ctx, plan.dst_inv);
        self.emit_numeric(add, ctx);
        self.func.local_set(t[3]);
        // im = di + ar*bi + ai*br
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 1, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.get(ins.src0, 1, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(add, ctx);
        self.get(ins.dst, 1, ctx, plan.dst_inv);
        self.emit_numeric(add, ctx);
        self.func.local_set(t[4]);
        self.func.local_get(t[3]);
        self.set(ins.dst, 0, ctx, write_inv);
        self.func.local_get(t[4]);
        self.set(ins.dst, 1, ctx, write_inv);
    }

    fn emit_unary(
        &mut self,
        op: Opcode,
        ins: Instr8,
        plan: InvariantPlan,
        ctx: Ctx,
        write_inv: bool,
    ) {
        if self.layout.comps == 2 {
            self.emit_complex_unary(op, ins, plan, ctx, write_inv);
            return;
        }
        let t = self.layout.temps(ctx);
        match op {
            Opcode::Neg => {
                self.get(ins.src0, 0, ctx, plan.s0_inv);
                self.emit_numeric(if ctx == Ctx::Pair { S_F64X2_NEG } else { 0x9A }, ctx);
                self.set_value(ins.dst, ctx, write_inv);
            }
            Opcode::Recip => {
                self.const_one(ctx);
                self.get(ins.src0, 0, ctx, plan.s0_inv);
                self.emit_numeric(
                    if ctx == Ctx::Pair {
                        S_F64X2_DIV
                    } else {
                        OP_F64_DIV as u32
                    },
                    ctx,
                );
                self.set_value(ins.dst, ctx, write_inv);
            }
            Opcode::Square => {
                self.get(ins.src0, 0, ctx, plan.s0_inv);
                self.get(ins.src0, 0, ctx, plan.s0_inv);
                self.emit_numeric(
                    if ctx == Ctx::Pair {
                        S_F64X2_MUL
                    } else {
                        OP_F64_MUL as u32
                    },
                    ctx,
                );
                self.set_value(ins.dst, ctx, write_inv);
            }
            Opcode::Sqrt | Opcode::Abs => {
                self.get(ins.src0, 0, ctx, plan.s0_inv);
                self.emit_numeric(
                    if ctx == Ctx::Pair {
                        if op == Opcode::Sqrt {
                            S_F64X2_SQRT
                        } else {
                            S_F64X2_ABS
                        }
                    } else if op == Opcode::Sqrt {
                        OP_F64_SQRT as u32
                    } else {
                        OP_F64_ABS as u32
                    },
                    ctx,
                );
                self.set_value(ins.dst, ctx, write_inv);
            }
            Opcode::Sin
            | Opcode::Cos
            | Opcode::Tan
            | Opcode::Cot
            | Opcode::Sec
            | Opcode::Csc
            | Opcode::Exp
            | Opcode::Log
            | Opcode::Sinh
            | Opcode::Cosh
            | Opcode::Tanh
            | Opcode::Asin
            | Opcode::Atan => self.emit_math_unary(op, ins, plan, ctx, write_inv),
            _ => {}
        }
        let _ = t;
    }

    fn emit_complex_unary(
        &mut self,
        op: Opcode,
        ins: Instr8,
        plan: InvariantPlan,
        ctx: Ctx,
        write_inv: bool,
    ) {
        let t = self.layout.temps(ctx);
        match op {
            Opcode::Neg => {
                for comp in 0..2 {
                    self.get(ins.src0, comp, ctx, plan.s0_inv);
                    self.emit_numeric(if ctx == Ctx::Pair { S_F64X2_NEG } else { 0x9A }, ctx);
                    self.func.local_set(t[3 + comp]);
                }
            }
            Opcode::Square => {
                self.emit_cmul_slots(ins.src0, plan.s0_inv, ins.src0, plan.s0_inv, ctx);
            }
            Opcode::Recip => {
                let re = self.local_for(ins.src0, 0, ctx, plan.s0_inv);
                let im = self.local_for(ins.src0, 1, ctx, plan.s0_inv);
                self.emit_cmplx_recip_locals(re, im, ctx);
            }
            _ => return,
        }
        self.func.local_get(t[3]);
        self.set(ins.dst, 0, ctx, write_inv);
        self.func.local_get(t[4]);
        self.set(ins.dst, 1, ctx, write_inv);
    }

    fn emit_math_unary(
        &mut self,
        op: Opcode,
        ins: Instr8,
        plan: InvariantPlan,
        ctx: Ctx,
        write_inv: bool,
    ) {
        let (name, recip) = match op {
            Opcode::Sin => ("sin", false),
            Opcode::Csc => ("sin", true),
            Opcode::Cos => ("cos", false),
            Opcode::Sec => ("cos", true),
            Opcode::Tan => ("tan", false),
            Opcode::Cot => ("tan", true),
            Opcode::Exp => ("exp", false),
            Opcode::Log => ("log", false),
            Opcode::Sinh => ("sinh", false),
            Opcode::Cosh => ("cosh", false),
            Opcode::Tanh => ("tanh", false),
            Opcode::Asin => ("asin", false),
            Opcode::Atan => ("atan", false),
            _ => return,
        };
        let Some(idx) = self.math.func_index(name) else {
            return;
        };
        if recip {
            self.const_one(ctx);
        }
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.func.call(idx);
        if recip {
            self.emit_numeric(
                if ctx == Ctx::Pair {
                    S_F64X2_DIV
                } else {
                    OP_F64_DIV as u32
                },
                ctx,
            );
        }
        self.set_value(ins.dst, ctx, write_inv);
    }

    fn emit_powf(&mut self, ins: Instr8, plan: InvariantPlan, ctx: Ctx, write_inv: bool) {
        let Some(idx) = self.math.func_index("pow") else {
            return;
        };
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.func.call(idx);
        self.set_value(ins.dst, ctx, write_inv);
    }

    fn emit_powi(&mut self, ins: Instr8, plan: InvariantPlan, ctx: Ctx, write_inv: bool) {
        let k = ins.exponent() as i32;
        let t = self.layout.temps(ctx);
        let dst_re = self.local_for(ins.dst, 0, ctx, write_inv);
        let dst_im = if self.layout.comps == 2 {
            Some(self.local_for(ins.dst, 1, ctx, write_inv))
        } else {
            None
        };
        if k == 0 {
            self.local_const(dst_re, 1.0, ctx);
            if let Some(dst) = dst_im {
                self.local_const(dst, 0.0, ctx);
            }
            return;
        }
        if let Some(dst_im) = dst_im {
            // base = src
            self.get(ins.src0, 0, ctx, plan.s0_inv);
            self.func.local_set(t[0]);
            self.get(ins.src0, 1, ctx, plan.s0_inv);
            self.func.local_set(t[1]);
            self.local_const(dst_re, 1.0, ctx);
            self.local_const(dst_im, 0.0, ctx);
            let neg = k < 0;
            let mut e = k.unsigned_abs();
            while e > 0 {
                if e & 1 == 1 {
                    self.emit_cmul_locals(dst_re, dst_im, t[0], t[1], ctx);
                    self.func.local_get(t[3]);
                    self.func.local_set(dst_re);
                    self.func.local_get(t[4]);
                    self.func.local_set(dst_im);
                }
                e >>= 1;
                if e > 0 {
                    self.emit_cmul_locals(t[0], t[1], t[0], t[1], ctx);
                    self.func.local_get(t[3]);
                    self.func.local_set(t[0]);
                    self.func.local_get(t[4]);
                    self.func.local_set(t[1]);
                }
            }
            if neg {
                self.emit_cmplx_recip_locals(dst_re, dst_im, ctx);
                self.func.local_get(t[3]);
                self.func.local_set(dst_re);
                self.func.local_get(t[4]);
                self.func.local_set(dst_im);
            }
        } else {
            self.get(ins.src0, 0, ctx, plan.s0_inv);
            self.func.local_set(t[0]);
            self.local_const(dst_re, 1.0, ctx);
            let neg = k < 0;
            let mut e = k.unsigned_abs();
            while e > 0 {
                if e & 1 == 1 {
                    self.func.local_get(dst_re);
                    self.func.local_get(t[0]);
                    self.emit_numeric(
                        if ctx == Ctx::Pair {
                            S_F64X2_MUL
                        } else {
                            OP_F64_MUL as u32
                        },
                        ctx,
                    );
                    self.func.local_set(dst_re);
                }
                e >>= 1;
                if e > 0 {
                    self.func.local_get(t[0]);
                    self.func.local_get(t[0]);
                    self.emit_numeric(
                        if ctx == Ctx::Pair {
                            S_F64X2_MUL
                        } else {
                            OP_F64_MUL as u32
                        },
                        ctx,
                    );
                    self.func.local_set(t[0]);
                }
            }
            if neg {
                self.const_one(ctx);
                self.func.local_get(dst_re);
                self.emit_numeric(
                    if ctx == Ctx::Pair {
                        S_F64X2_DIV
                    } else {
                        OP_F64_DIV as u32
                    },
                    ctx,
                );
                self.func.local_set(dst_re);
            }
        }
    }

    fn emit_hypot2(&mut self, ins: Instr8, plan: InvariantPlan, ctx: Ctx, write_inv: bool) {
        debug_assert!(ctx != Ctx::Pair, "hypot2 is emitted as a scalar kernel");
        let t = self.layout.temps(ctx);
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.func.op(OP_F64_ABS);
        self.func.local_set(t[0]);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.func.op(OP_F64_ABS);
        self.func.local_set(t[1]);
        self.func.local_get(t[0]);
        self.func.local_get(t[1]);
        self.func.op(OP_F64_MAX);
        self.func.local_set(t[2]);
        self.func.local_get(t[0]);
        self.func.local_get(t[1]);
        self.func.op(OP_F64_MIN);
        self.func.local_set(t[0]);
        self.func.local_get(t[2]);
        self.func.f64_const(0.0);
        self.func.op(OP_F64_EQ);
        self.func.op(OP_IF);
        self.func.op(F64);
        self.func.f64_const(0.0);
        self.func.op(OP_ELSE);
        self.func.local_get(t[0]);
        self.func.local_get(t[2]);
        self.func.op(OP_F64_DIV);
        self.func.local_get(t[0]);
        self.func.local_get(t[2]);
        self.func.op(OP_F64_DIV);
        self.func.op(OP_F64_MUL);
        self.func.f64_const(1.0);
        self.func.op(OP_F64_ADD);
        self.func.op(OP_F64_SQRT);
        self.func.local_get(t[2]);
        self.func.op(OP_F64_MUL);
        self.func.op(OP_END);
        self.set_value(ins.dst, ctx, write_inv);
    }

    fn emit_logsumexp2(&mut self, ins: Instr8, plan: InvariantPlan, ctx: Ctx, write_inv: bool) {
        debug_assert!(ctx != Ctx::Pair, "logsumexp2 is emitted as a scalar kernel");
        let t = self.layout.temps(ctx);
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.func.op(OP_F64_MAX);
        self.func.local_set(t[2]);
        self.get(ins.src0, 0, ctx, plan.s0_inv);
        self.get(ins.src1, 0, ctx, plan.s1_inv);
        self.func.op(OP_F64_MIN);
        self.func.local_set(t[1]);
        self.func.local_get(t[2]);
        self.func.f64_const(f64::NEG_INFINITY);
        self.func.op(OP_F64_EQ);
        self.func.op(OP_IF);
        self.func.op(F64);
        self.func.local_get(t[2]);
        self.func.op(OP_ELSE);
        self.func.local_get(t[1]);
        self.func.local_get(t[2]);
        self.func.op(OP_F64_SUB);
        if let Some(idx) = self.math.func_index("exp") {
            self.func.call(idx);
        }
        self.func.f64_const(1.0);
        self.func.op(OP_F64_ADD);
        if let Some(idx) = self.math.func_index("log") {
            self.func.call(idx);
        }
        self.func.local_get(t[2]);
        self.func.op(OP_F64_ADD);
        self.func.op(OP_END);
        self.set_value(ins.dst, ctx, write_inv);
    }

    fn emit_outputs(&mut self, ctx: Ctx) {
        let n_out = self.prog.output_slots.len();
        for k in 0..n_out {
            let slot = self.prog.output_slots[k];
            let inv = self.final_inv.get(slot as usize).copied().unwrap_or(false);
            match self.mode {
                WasmKernelMode::Real => {
                    self.emit_addr_to(4, k as u16, 8);
                    self.func.local_get(self.layout.addr);
                    self.get(slot, 0, ctx, inv);
                    if ctx == Ctx::Pair {
                        self.func.v128_store(0);
                    } else {
                        self.func.f64_store(0);
                    }
                }
                WasmKernelMode::ComplexSoa => {
                    self.emit_addr_to(4, k as u16, 8);
                    self.func.local_get(self.layout.addr);
                    self.get(slot, 0, ctx, inv);
                    if ctx == Ctx::Pair {
                        self.func.v128_store(0);
                    } else {
                        self.func.f64_store(0);
                    }
                    self.emit_addr_to(5, k as u16, 8);
                    self.func.local_get(self.layout.addr);
                    self.get(slot, 1, ctx, inv);
                    if ctx == Ctx::Pair {
                        self.func.v128_store(0);
                    } else {
                        self.func.f64_store(0);
                    }
                }
                WasmKernelMode::ComplexAos => {
                    self.emit_addr_to(4, k as u16, 16);
                    if ctx == Ctx::Pair {
                        let t = self.layout.temps(ctx);
                        self.get(slot, 0, ctx, inv);
                        self.func.local_set(t[0]);
                        self.get(slot, 1, ctx, inv);
                        self.func.local_set(t[1]);
                        self.func.local_get(self.layout.addr);
                        self.func.local_get(t[0]);
                        self.func.local_get(t[1]);
                        self.func.shuffle(RE_LANES);
                        self.func.v128_store(0);
                        self.func.local_get(self.layout.addr);
                        self.func.local_get(t[0]);
                        self.func.local_get(t[1]);
                        self.func.shuffle(IM_LANES);
                        self.func.v128_store(16);
                    } else {
                        self.func.local_get(self.layout.addr);
                        self.get(slot, 0, ctx, inv);
                        self.func.f64_store(0);
                        self.func.local_get(self.layout.addr);
                        self.get(slot, 1, ctx, inv);
                        self.func.f64_store(8);
                    }
                }
            }
        }
    }

    #[inline(never)]
    fn const_one(&mut self, ctx: Ctx) {
        self.func.f64_const(1.0);
        if ctx == Ctx::Pair {
            self.splat();
        }
    }

    #[inline(never)]
    fn local_const(&mut self, local: u32, value: f64, ctx: Ctx) {
        self.func.f64_const(value);
        if ctx == Ctx::Pair {
            self.splat();
        }
        self.func.local_set(local);
    }

    #[inline(never)]
    fn scaled_prod(
        &mut self,
        a: u16,
        ac: usize,
        a_inv: bool,
        b: u16,
        bc: usize,
        b_inv: bool,
        scale: u32,
        ctx: Ctx,
    ) {
        let mul = if ctx == Ctx::Pair {
            S_F64X2_MUL
        } else {
            OP_F64_MUL as u32
        };
        self.get(a, ac, ctx, a_inv);
        self.func.local_get(scale);
        self.emit_numeric(mul, ctx);
        self.get(b, bc, ctx, b_inv);
        self.func.local_get(scale);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(mul, ctx);
    }

    #[inline(never)]
    fn scaled_sq_sum(
        &mut self,
        a: u16,
        ac: usize,
        b: u16,
        bc: usize,
        inv: bool,
        scale: u32,
        ctx: Ctx,
    ) {
        let add = if ctx == Ctx::Pair {
            S_F64X2_ADD
        } else {
            OP_F64_ADD as u32
        };
        self.scaled_prod(a, ac, inv, a, ac, inv, scale, ctx);
        self.scaled_prod(b, bc, inv, b, bc, inv, scale, ctx);
        self.emit_numeric(add, ctx);
    }

    #[inline(never)]
    fn scaled_sq_locals(&mut self, re: u32, im: u32, scale: u32, ctx: Ctx) {
        let mul = if ctx == Ctx::Pair {
            S_F64X2_MUL
        } else {
            OP_F64_MUL as u32
        };
        let add = if ctx == Ctx::Pair {
            S_F64X2_ADD
        } else {
            OP_F64_ADD as u32
        };
        self.func.local_get(re);
        self.func.local_get(scale);
        self.emit_numeric(mul, ctx);
        self.func.local_get(re);
        self.func.local_get(scale);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(mul, ctx);
        self.func.local_get(im);
        self.func.local_get(scale);
        self.emit_numeric(mul, ctx);
        self.func.local_get(im);
        self.func.local_get(scale);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(mul, ctx);
        self.emit_numeric(add, ctx);
    }

    #[inline(never)]
    fn arith_triplet(&self, ctx: Ctx) -> (u32, u32, u32) {
        if ctx == Ctx::Pair {
            (S_F64X2_ADD, S_F64X2_SUB, S_F64X2_MUL)
        } else {
            (OP_F64_ADD as u32, OP_F64_SUB as u32, OP_F64_MUL as u32)
        }
    }

    #[inline(never)]
    fn arith_quad(&self, ctx: Ctx) -> (u32, u32, u32, u32) {
        if ctx == Ctx::Pair {
            (S_F64X2_ADD, S_F64X2_SUB, S_F64X2_MUL, S_F64X2_DIV)
        } else {
            (
                OP_F64_ADD as u32,
                OP_F64_SUB as u32,
                OP_F64_MUL as u32,
                OP_F64_DIV as u32,
            )
        }
    }

    #[inline(never)]
    fn guard_ops(&self, ctx: Ctx) -> (u32, u32, u32, u32) {
        if ctx == Ctx::Pair {
            (S_F64X2_ABS, S_F64X2_PMAX, S_F64X2_GT, S_F64X2_LT)
        } else {
            (
                OP_F64_ABS as u32,
                OP_F64_MAX as u32,
                OP_F64_GT as u32,
                OP_F64_LT as u32,
            )
        }
    }

    #[inline(never)]
    fn emit_numeric(&mut self, op: u32, ctx: Ctx) {
        if ctx == Ctx::Pair {
            self.func.simd_op(op);
        } else {
            self.func.op(op as u8);
        }
    }

    #[inline(never)]
    fn emit_addr(&mut self, base: u32, var: u16, idx_scale: i32) {
        self.func.local_get(base);
        if var != 0 {
            self.func.i32_const(var as i32);
            self.func.local_get(6);
            self.func.op(OP_I32_MUL);
            self.func.op(OP_I32_ADD);
        }
        if idx_scale != 0 {
            self.func.local_get(self.layout.idx);
            self.func.i32_const(idx_scale);
            self.func.op(OP_I32_MUL);
            self.func.op(OP_I32_ADD);
        }
    }

    #[inline(never)]
    fn emit_addr_to(&mut self, base: u32, var: u16, idx_scale: i32) {
        self.emit_addr(base, var, idx_scale);
        self.func.local_set(self.layout.addr);
    }
}

// ---------------------------------------------------------------------------
// Module assembly
// ---------------------------------------------------------------------------

fn build_module(func: &Func, math: &MathImports) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\0asm\x01\0\0\0");

    // Type section: 0 unary math, 1 binary math, 2 run.
    let mut types = Vec::new();
    types.push(3u8);
    types.push(0x60);
    types.push(1);
    types.push(F64);
    types.push(1);
    types.push(F64);
    types.push(0x60);
    types.push(2);
    types.push(F64);
    types.push(F64);
    types.push(1);
    types.push(F64);
    types.push(0x60);
    types.push(RUN_PARAMS as u8);
    for _ in 0..RUN_PARAMS {
        types.push(I32);
    }
    types.push(0);
    section(&mut out, 1, &types);

    // Import section.
    let mut imports = Vec::new();
    imports.push(1 + math.funcs.len() as u8);
    imports.push(MEMORY_MODULE.len() as u8);
    imports.extend_from_slice(MEMORY_MODULE.as_bytes());
    imports.push(MEMORY_FIELD.len() as u8);
    imports.extend_from_slice(MEMORY_FIELD.as_bytes());
    imports.push(0x02); // memory
    imports.push(0x00); // no maximum
    imports.push(0x01); // min 1 page
    for (name, _, unary) in &math.funcs {
        imports.push(MATH_MODULE.len() as u8);
        imports.extend_from_slice(MATH_MODULE.as_bytes());
        imports.push(name.len() as u8);
        imports.extend_from_slice(name.as_bytes());
        imports.push(0x00); // func
        imports.push(if *unary { 0 } else { 1 });
    }
    section(&mut out, 2, &imports);

    // Function section: one defined function using the run type.
    let mut funcs = Vec::new();
    funcs.push(1u8);
    funcs.push(2u8);
    section(&mut out, 3, &funcs);

    // Export section.
    let mut exports = Vec::new();
    exports.push(1u8);
    exports.push(3u8);
    exports.extend_from_slice(b"run");
    exports.push(0x00);
    exports.push(math.funcs.len() as u8);
    section(&mut out, 7, &exports);

    // Code section.
    let mut body = Vec::new();
    let mut locals = Vec::new();
    leb(&mut locals, func.locals.len() as u32);
    for (count, ty) in &func.locals {
        leb(&mut locals, *count);
        locals.push(*ty);
    }
    body.extend_from_slice(&locals);
    body.extend_from_slice(&func.body);
    body.push(OP_END);

    let mut code = Vec::new();
    code.push(1u8);
    leb(&mut code, body.len() as u32);
    code.extend_from_slice(&body);
    section(&mut out, 10, &code);

    out
}

fn section(out: &mut Vec<u8>, id: u8, payload: &[u8]) {
    out.push(id);
    leb(out, payload.len() as u32);
    out.extend_from_slice(payload);
}

fn leb(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}
