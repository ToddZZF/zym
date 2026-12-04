//! Arbitrary-precision kernel accuracy, canonical arena leaves and
//! cancellation-recovery tests.

use std::cmp::Ordering;

use zym_core::mp;
use zym_core::mp::{BigComplex, BigFloat, MpError};
use zym_core::{Arena, BigVal, Coeff8, ConstId, ExprId, FunKind, RegionKind, ScratchScope};

fn bf(s: &str, prec: u32) -> BigFloat {
    BigFloat::parse_decimal(s, prec).expect("decimal literal")
}

fn assert_abs_close(a: &BigFloat, b: &BigFloat, tol: &str, prec: u32, label: &str) {
    let tol = bf(tol, prec);
    let d = a.sub(b, prec).abs();
    assert!(
        d.cmp(&tol) == Ordering::Less,
        "{label}: {} vs {} (|d|={})",
        a.to_decimal_string(20),
        b.to_decimal_string(20),
        d.to_decimal_string(10)
    );
}

#[test]
fn golden_constants() {
    let p = 170;
    assert_eq!(
        zym_core::pi(p).to_decimal_string(50),
        "3.1415926535897932384626433832795028841971693993751"
    );
    assert_eq!(
        zym_core::pi(350).to_decimal_string(100),
        "3.141592653589793238462643383279502884197169399375105820974944592307816406286208998628034825342117068"
    );
    assert_eq!(
        zym_core::euler_e(p).to_decimal_string(50),
        "2.7182818284590452353602874713526624977572470937"
    );
    // 170 bits is close enough to the 50-digit rounding boundary of ln2 that
    // the last decimal digit depends on the final binary ULP; compare the
    // value instead of its rounded spelling.
    let ln2_golden = bf(
        "0.69314718055994530941723212145817656807550013436025525412068",
        p,
    );
    assert_abs_close(&zym_core::ln2(p), &ln2_golden, "1e-48", p, "ln2");
    assert_eq!(
        zym_core::ln2(350).to_decimal_string(100),
        "0.6931471805599453094172321214581765680755001343602552541206800094933936219696947156058633269964186875"
    );
}

#[test]
fn decimal_parse_format_roundtrip() {
    let p = 136;
    for text in [
        "1.380649e-23",
        "3.141592653589793238462643383279502884197",
        "1e500",
        "1e-500",
        "-2.718281828459045235360287471352662497757e400",
    ] {
        let v = bf(text, p);
        let printed = v.to_decimal_string(zym_core::prec_to_dps(v.prec));
        let back = bf(&printed, p);
        assert_eq!(v, back, "roundtrip {text} -> {printed}");
    }
    assert_eq!(bf("1.380649e-23", p).to_decimal_string(7), "1.380649e-23");
    assert_eq!(bf("1e500", p).to_decimal_string(6), "1e500");
    assert_eq!(bf("-1e-500", p).to_decimal_string(6), "-1e-500");
    assert_eq!(
        bf("1.0000000000000000000000000", p).to_decimal_string(3),
        "1"
    );
    assert_eq!(
        BigFloat::parse_decimal("nope", p),
        Err(MpError::InvalidLiteral)
    );
}

#[test]
fn real_identities_at_50_digits() {
    let p = 170;
    let tol = "1e-48";
    let x = bf("1.234567890123456789", p);
    let one = BigFloat::one(p);
    let (s, c) = mp::sin_cos(&x, p);
    assert_abs_close(
        &s.mul(&s, p).add(&c.mul(&c, p), p),
        &one,
        tol,
        p,
        "sin^2+cos^2",
    );
    assert_abs_close(
        &mp::cosh(&x, p).mul(&mp::cosh(&x, p), p),
        &mp::sinh(&x, p).mul(&mp::sinh(&x, p), p).add(&one, p),
        tol,
        p,
        "cosh^2-sinh^2",
    );
    let y = bf("2.718281828", p);
    assert_abs_close(&mp::exp(&mp::ln(&y, p), p), &y, tol, p, "exp(ln x)");
    let z = bf("0.7654321", p);
    assert_abs_close(&mp::tan(&mp::atan(&z, p), p), &z, tol, p, "tan(atan x)");
    assert_abs_close(&mp::sin(&mp::asin(&z, p), p), &z, tol, p, "sin(asin x)");
    let pi = zym_core::pi(p);
    let i_pi = BigComplex::new(BigFloat::zero(p), pi);
    let e_ipi = i_pi.exp(p).add(&BigComplex::one(p), p);
    assert_abs_close(&e_ipi.re, &BigFloat::zero(p), tol, p, "e^{i pi} re");
    assert_abs_close(&e_ipi.im, &BigFloat::zero(p), tol, p, "e^{i pi} im");
}

#[test]
fn complex_identities_at_50_digits() {
    let p = 170;
    let tol = "1e-48";
    for (re, im) in [
        ("1.3", "2.7"),
        ("-1.3", "2.7"),
        ("-1.3", "-2.7"),
        ("1.3", "-2.7"),
    ] {
        let z = BigComplex::new(bf(re, p), bf(im, p));
        let w = z.sqrt(p);
        let back = w.mul(&w, p);
        assert_abs_close(&back.re, &z.re, tol, p, "sqrt^2 re");
        assert_abs_close(&back.im, &z.im, tol, p, "sqrt^2 im");
        assert!(!w.re.is_negative(), "principal sqrt Re >= 0");
        let round = z.ln(p).exp(p);
        assert_abs_close(&round.re, &z.re, tol, p, "exp(ln z) re");
        assert_abs_close(&round.im, &z.im, tol, p, "exp(ln z) im");
        let s = z.sin(p);
        let c = z.cos(p);
        let id = s.mul(&s, p).add(&c.mul(&c, p), p);
        assert_abs_close(&id.re, &BigFloat::one(p), tol, p, "sin^2+cos^2 re");
        assert_abs_close(&id.im, &BigFloat::zero(p), tol, p, "sin^2+cos^2 im");
    }
}

#[test]
fn bigfloat_collision_and_difference() {
    let p = 136; // 40 digits
    let a = bf("1.0000000000000000000000001", p);
    let b = bf("1.0000000000000000000000002", p);
    let arena = Arena::new(4);
    let ia = arena.bigfloat(RegionKind::Base, a.clone());
    let ib = arena.bigfloat(RegionKind::Base, b.clone());
    assert_ne!(
        ia, ib,
        "distinct 40-digit floats must have distinct ExprIds"
    );
    assert_ne!(arena.meta(ia).hash64, arena.meta(ib).hash64);
    assert_eq!(arena.float_value(ia), arena.float_value(ib)); // same f64
    assert_eq!(arena.bigfloat_of(ia), Some(&a));
    assert_eq!(arena.bigfloat_of(ib), Some(&b));
    let d = b.sub(&a, p);
    assert_abs_close(&d, &bf("1e-25", p), "1e-38", p, "b-a");
    // Repeated identical interning deduplicates the side table.
    let count = arena.base_bigfloat_count();
    assert_eq!(arena.bigfloat(RegionKind::Base, a.clone()), ia);
    assert_eq!(arena.base_bigfloat_count(), count);
}

#[test]
fn arena_bigfloat_canonical_arithmetic() {
    let arena = Arena::new(4);
    let p = 136;
    let a = arena.bigfloat(RegionKind::Base, bf("0.1", p));
    let b = arena.bigfloat(RegionKind::Base, bf("0.2", p));
    let sum = arena.add(RegionKind::Base, &[a, b]);
    let sum_bf = arena.bigfloat_of(sum).expect("BigFloat sum");
    assert_abs_close(sum_bf, &bf("0.3", p), "1e-39", p, "0.1+0.2");
    let expr = arena.mul(RegionKind::Base, &[arena.int(RegionKind::Base, 3), b]);
    let expr_bf = arena.bigfloat_of(expr).expect("BigFloat product");
    assert_abs_close(expr_bf, &bf("0.6", p), "1e-39", p, "0.2*3");
    let powered = arena.pow(RegionKind::Base, b, arena.int(RegionKind::Base, 4));
    let powered_bf = arena.bigfloat_of(powered).expect("BigFloat power");
    assert_abs_close(powered_bf, &bf("0.0016", p), "1e-39", p, "0.2^4");
    let neg = arena.neg(RegionKind::Base, a);
    assert_abs_close(
        arena.bigfloat_of(neg).unwrap(),
        &bf("-0.1", p),
        "1e-39",
        p,
        "neg",
    );
    let abs = arena.fun(RegionKind::Base, FunKind::Abs, &[neg]);
    assert_abs_close(
        arena.bigfloat_of(abs).unwrap(),
        &bf("0.1", p),
        "1e-39",
        p,
        "abs",
    );
    assert!(arena.is_canonical(sum));
    assert_eq!(
        arena.ask(a, zym_core::Predicate::Positive),
        zym_core::Tri::True
    );
    assert_eq!(
        arena.ask(neg, zym_core::Predicate::Negative),
        zym_core::Tri::True
    );
    assert_eq!(
        arena.ask(sum, zym_core::Predicate::Finite),
        zym_core::Tri::True
    );
}

#[test]
fn promote_and_copy_preserve_bigfloat() {
    let src = Arena::new(4);
    let value = bf("1.2345678901234567890123456789", 136);
    let scratch = src.bigfloat(RegionKind::Scratch, value.clone());
    let base = src.promote_to_base(scratch);
    assert!(base.is_base());
    assert_eq!(src.bigfloat_of(base), Some(&value));
    assert_eq!(src.base_bigfloat_count(), 1);

    let dst = Arena::new(4);
    let copied = dst.copy_expr_from(&src, base, RegionKind::Base).unwrap();
    assert_eq!(dst.bigfloat_of(copied), Some(&value));
    assert_eq!(dst.meta(copied).hash64, src.meta(base).hash64);
}

#[test]
fn evalf_cancellation_sqrt_sin() {
    let arena = Arena::new(4);
    let p = 136;
    // sqrt(10^40 + 1) - 10^20.
    let big = Coeff8::demote(
        BigVal::from_parts(
            "10000000000000000000000000000000000000001"
                .parse::<malachite_nz::integer::Integer>()
                .unwrap(),
            malachite_nz::integer::Integer::from(1u32),
        )
        .unwrap(),
        arena.big_for(RegionKind::Base),
    );
    let n = arena.intern_int(RegionKind::Base, big);
    let root = arena.fun(RegionKind::Base, FunKind::Sqrt, &[n]);
    let ten20 = Coeff8::demote(
        BigVal::from_parts(
            "100000000000000000000"
                .parse::<malachite_nz::integer::Integer>()
                .unwrap(),
            malachite_nz::integer::Integer::from(1u32),
        )
        .unwrap(),
        arena.big_for(RegionKind::Base),
    );
    let t = arena.intern_int(RegionKind::Base, ten20);
    let expr = arena.sub(RegionKind::Base, root, t);
    let out = zym_core::evalf_mp(&arena, RegionKind::Base, expr, p, true);
    let v = arena.bigfloat_of(out).expect("real result");
    assert_abs_close(v, &bf("5e-21", p), "1e-38", p, "sqrt cancellation");

    // sin(pi) at 40 digits: pure real and below the chop threshold.
    let pi = arena.const_in_region(RegionKind::Base, ConstId::Pi);
    let sp = arena.fun(RegionKind::Base, FunKind::Sin, &[pi]);
    let out = zym_core::evalf_mp(&arena, RegionKind::Base, sp, p, true);
    let v = if let Some(bf) = arena.bigfloat_of(out) {
        bf.clone()
    } else if let Some(f) = arena.float_value(out) {
        BigFloat::from_f64(f, p)
    } else if arena.op(out) == zym_core::Op::Zero {
        BigFloat::zero(p)
    } else {
        panic!("sin(pi) did not produce a real result");
    };
    assert_abs_close(&v, &BigFloat::zero(p), "1e-38", p, "sin(pi)");
}

#[test]
fn evalf_scratch_leak_and_partial() {
    let arena = Arena::new(4);
    {
        let _scope = ScratchScope::enter(&arena);
        let x = arena.intern_sym(RegionKind::Scratch, arena.symbol("x"));
        let pi = arena.const_in_region(RegionKind::Scratch, ConstId::Pi);
        let pix = arena.mul(RegionKind::Scratch, &[pi, x]);
        let third = arena.intern_int(
            RegionKind::Scratch,
            Coeff8::from_rat_i128(1, 3, arena.big_for(RegionKind::Scratch)).unwrap(),
        );
        let expr = arena.add(RegionKind::Scratch, &[pix, third]);
        for _ in 0..200 {
            let out = zym_core::evalf_mp(&arena, RegionKind::Scratch, expr, 136, true);
            assert!(!arena.is_bigfloat(out));
        }
        assert_eq!(arena.scratch_bigfloat_count() > 0, true);
    }
    assert_eq!(arena.scratch_bigfloat_count(), 0);
    assert_eq!(arena.scratch_node_count(), 0);
    assert_eq!(arena.base_bigfloat_count(), 0);
}

#[test]
fn layout_invariants_hold() {
    use std::mem::size_of;
    assert_eq!(size_of::<zym_core::Node8>(), 8);
    assert_eq!(size_of::<ExprId>(), 4);
    assert_eq!(size_of::<Coeff8>(), 8);
    assert_eq!(size_of::<zym_core::ExtNode>(), 16);
    // BigFloat is a side-table value, never part of Node8.
    assert!(size_of::<BigFloat>() > 8);
}

#[test]
fn high_precision_512_bits() {
    let p = 512; // ~154 decimal digits
    assert_eq!(
        zym_core::pi(p).to_decimal_string(150),
        "3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651328230664709384460955058223172535940813"
    );
    assert_eq!(
        zym_core::ln2(p).to_decimal_string(150),
        "0.693147180559945309417232121458176568075500134360255254120680009493393621969694715605863326996418687542001481020570685733685520235758130557032670751635"
    );
    assert_eq!(
        zym_core::euler_e(p).to_decimal_string(150),
        "2.71828182845904523536028747135266249775724709369995957496696762772407663035354759457138217852516642742746639193200305992181741359662904357290033429526"
    );
    let x = bf("3.7", p);
    assert_abs_close(
        &mp::exp(&mp::ln(&x, p), p),
        &x,
        "1e-145",
        p,
        "exp(ln x) at 512 bits",
    );
    let (s, c) = mp::sin_cos(&bf("1.23456789", p), p);
    assert_abs_close(
        &s.mul(&s, p).add(&c.mul(&c, p), p),
        &BigFloat::one(p),
        "1e-145",
        p,
        "sin^2+cos^2 at 512 bits",
    );
}
