// Native C++ control for FLINT: the same workloads measured through
// python-flint, but called directly with no Python/Cython layer.

extern "C" {
#include <flint/flint.h>
#include <flint/fmpz.h>
#include <flint/fmpz_mat.h>
#include <flint/fmpz_poly.h>
#include <flint/nmod_mat.h>
#include <flint/nmod_mpoly.h>
#include <flint/nmod_poly.h>
}

#include <cassert>
#include <iostream>
#include <string>
#include <vector>

#include "bench_common.h"

static const ulong P = 998244353UL;

static ulong coeff_from(Lcg &rng) { return (rng.next() % (P - 1)) + 1; }

int main() {
    // Dense univariate multiplication over F_p.
    for (int len : {1024, 8192, 65536}) {
        nmod_poly_t a, b, c;
        nmod_poly_init2(a, P, len);
        nmod_poly_init2(b, P, len);
        nmod_poly_init(c, P);
        Lcg ra(0xDEADBEEFULL);
        Lcg rb(0xDEADBEEFULL ^ 0xFFFFULL);
        for (int i = 0; i < len; ++i) {
            nmod_poly_set_coeff_ui(a, i, coeff_from(ra));
            nmod_poly_set_coeff_ui(b, i, coeff_from(rb));
        }
        int reps = len <= 8192 ? 20 : 5;
        report(
            "flint-cpp", "univar_mul_zp",
            "{\"len\":" + std::to_string(len) + ",\"p\":" + std::to_string(P) + "}",
            reps, 1,
            [&]() {
                nmod_poly_mul(c, a, b);
                return static_cast<long>(nmod_poly_degree(c)) + 1;
            },
            [](long d) { return std::to_string(d); },
            "FLINT C nmod_poly_mul");
        nmod_poly_clear(a);
        nmod_poly_clear(b);
        nmod_poly_clear(c);
    }

    // Dense univariate multiplication over Z.
    for (int len : {100, 500, 2000}) {
        fmpz_poly_t a, b, c;
        fmpz_poly_init2(a, len);
        fmpz_poly_init2(b, len);
        fmpz_poly_init(c);
        for (int i = 0; i < len; ++i) {
            fmpz_poly_set_coeff_si(a, i, ((i * 37 + 11) % 201 + 201) % 201 - 100);
            fmpz_poly_set_coeff_si(b, i, ((i * 91 + 7) % 201 + 201) % 201 - 100);
        }
        int reps = len <= 100 ? 20 : (len <= 500 ? 5 : 1);
        report(
            "flint-cpp", "univar_mul_z", "{\"len\":" + std::to_string(len) + "}",
            reps, 1,
            [&]() {
                fmpz_poly_mul(c, a, b);
                return static_cast<long>(fmpz_poly_degree(c)) + 1;
            },
            [](long d) { return std::to_string(d); },
            "FLINT C fmpz_poly_mul");
        fmpz_poly_clear(a);
        fmpz_poly_clear(b);
        fmpz_poly_clear(c);
    }

    // Exact determinant over Z.
    {
        const int expected_digits[] = {33, 65, 129, 193, 257, 385, 513};
        int idx = 0;
        for (int n : {8, 16, 32, 48, 64, 96, 128}) {
            auto vals = dense_matrix(n, 0x5EED + n, true);
            fmpz_mat_t m;
            fmpz_mat_init(m, n, n);
            for (int i = 0; i < n; ++i)
                for (int j = 0; j < n; ++j)
                    fmpz_set_si(fmpz_mat_entry(m, i, j), vals[i * n + j]);
            fmpz_t d;
            fmpz_init(d);
            fmpz_mat_det(d, m);
            char *s = fmpz_get_str(nullptr, 10, d);
            assert(static_cast<int>(std::string(s).size()) == expected_digits[idx]);
            flint_free(s);
            int reps = n <= 16 ? 10 : (n <= 32 ? 5 : (n <= 64 ? 3 : 1));
            report(
                "flint-cpp", "det_z", "{\"n\":" + std::to_string(n) + "}",
                reps, 1,
                [&]() {
                    fmpz_mat_det(d, m);
                    return static_cast<long>(fmpz_bits(d));
                },
                [](long bits) { return std::to_string(bits); },
                "FLINT C fmpz_mat_det");
            fmpz_clear(d);
            fmpz_mat_clear(m);
            ++idx;
        }
    }

    // Determinant over F_p.
    {
        for (int n : {64, 128, 256, 512, 1024}) {
            Lcg rng(0xF00D + n);
            nmod_mat_t m;
            nmod_mat_init(m, n, n, P);
            for (int i = 0; i < n; ++i)
                for (int j = 0; j < n; ++j)
                    nmod_mat_entry(m, i, j) = (rng.next() % (P - 1)) + 1;
            int reps = n <= 128 ? 10 : (n <= 256 ? 5 : (n <= 512 ? 2 : 1));
            report(
                "flint-cpp", "det_zp",
                "{\"n\":" + std::to_string(n) + ",\"p\":" + std::to_string(P) + "}",
                reps, 1, [&]() { return nmod_mat_det(m); },
                [](ulong d) { return std::to_string(d); },
                "FLINT C nmod_mat_det");
            nmod_mat_clear(m);
        }
    }

    // Fateman f*(f+1) over F_p, nmod_mpoly.
    {
        nmod_mpoly_ctx_t ctx;
        nmod_mpoly_ctx_init(ctx, 4, ORD_DEGREVLEX, P);
        const char *vars[] = {"x", "y", "z", "t"};
        const long expected_terms[] = {10626, 46376, 135751};
        int idx = 0;
        for (int d : {10, 15, 20}) {
            nmod_mpoly_t base, f, f1, h;
            nmod_mpoly_init(base, ctx);
            nmod_mpoly_init(f, ctx);
            nmod_mpoly_init(f1, ctx);
            nmod_mpoly_init(h, ctx);
            int ok = nmod_mpoly_set_str_pretty(base, "1+x+y+z+t", vars, ctx);
            assert(ok == 0);
            ok = nmod_mpoly_pow_ui(f, base, d, ctx);
            assert(ok == 1);
            nmod_mpoly_add_ui(f1, f, 1, ctx);
            nmod_mpoly_mul(h, f, f1, ctx);
            assert(nmod_mpoly_length(h, ctx) == expected_terms[idx]);
            int reps = d <= 10 ? 5 : (d <= 15 ? 3 : 2);
            report(
                "flint-cpp", "fateman_zp",
                "{\"d\":" + std::to_string(d) + ",\"p\":" + std::to_string(P) +
                    ",\"in_terms\":" + std::to_string(nmod_mpoly_length(f, ctx)) + "}",
                reps, 1,
                [&]() {
                    nmod_mpoly_mul(h, f, f1, ctx);
                    return nmod_mpoly_length(h, ctx);
                },
                [](slong l) { return std::to_string(l); },
                "FLINT C nmod_mpoly_mul");
            nmod_mpoly_clear(base, ctx);
            nmod_mpoly_clear(f, ctx);
            nmod_mpoly_clear(f1, ctx);
            nmod_mpoly_clear(h, ctx);
            ++idx;
        }
        nmod_mpoly_ctx_clear(ctx);
    }

    // Multivariate GCD over F_p (medium fixture).
    {
        nmod_mpoly_ctx_t ctx;
        nmod_mpoly_ctx_init(ctx, 3, ORD_DEGREVLEX, P);
        const char *vars[] = {"x", "y", "z"};
        nmod_mpoly_t g, p, q, a, b, d;
        nmod_mpoly_init(g, ctx);
        nmod_mpoly_init(p, ctx);
        nmod_mpoly_init(q, ctx);
        nmod_mpoly_init(a, ctx);
        nmod_mpoly_init(b, ctx);
        nmod_mpoly_init(d, ctx);
        assert(nmod_mpoly_set_str_pretty(g, "x^2*y+y^2*z+z^2*x+x*y*z+x+y+z+1", vars, ctx) == 0);
        assert(nmod_mpoly_set_str_pretty(p, "x^2*z+y^2*x+z^2+x*y+3", vars, ctx) == 0);
        assert(nmod_mpoly_set_str_pretty(q, "x*y^2+y*z^2+x*z+y+5", vars, ctx) == 0);
        nmod_mpoly_mul(a, g, p, ctx);
        nmod_mpoly_mul(b, g, q, ctx);
        report(
            "flint-cpp", "gcd_zp",
            "{\"size\":\"medium\",\"vars\":3,\"p\":" + std::to_string(P) +
                ",\"a_terms\":" + std::to_string(nmod_mpoly_length(a, ctx)) +
                ",\"b_terms\":" + std::to_string(nmod_mpoly_length(b, ctx)) + "}",
            5, 1,
            [&]() {
                int ok = nmod_mpoly_gcd(d, a, b, ctx);
                assert(ok == 1);
                return nmod_mpoly_length(d, ctx);
            },
            [](slong l) { return std::to_string(l); },
            "FLINT C nmod_mpoly_gcd");
        for (auto *x : {&g, &p, &q, &a, &b, &d}) nmod_mpoly_clear(*x, ctx);
        nmod_mpoly_ctx_clear(ctx);
    }

    return 0;
}
