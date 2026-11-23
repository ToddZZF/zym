// Native C++ control for GinacSym: same workloads as the ginacsympy runner,
// but without the Python/Cython wrapper or Python result-object materialisation.

#include <ginacsym/ginacsym.h>

#include <iostream>
#include <sstream>
#include <string>
#include <vector>

#include "bench_common.h"

using namespace ginacsym;

static std::string ex_str_len(const ex &e) {
    std::ostringstream ss;
    ss << e;
    return std::to_string(ss.str().size());
}

static matrix make_matrix(const std::vector<int64_t> &vals, int rows, int cols) {
    matrix m(rows, cols);
    for (int i = 0; i < rows; ++i) {
        for (int j = 0; j < cols; ++j) {
            m.set(i, j, numeric(static_cast<long>(vals[i * cols + j])));
        }
    }
    return m;
}

int main() {
    ex x = generator.symGenerator("x");
    ex y = generator.symGenerator("y");

    // Expression construction: sum of n distinct terms, timed from prebuilt terms.
    for (int n : {256, 2048, 8192}) {
        std::vector<ex> terms;
        terms.reserve(n);
        for (int i = 1; i <= n; ++i) {
            terms.push_back(numeric(i) * pow(x, i) * pow(y, i));
        }
        int reps = n <= 2048 ? 10 : 1;
        report(
            "ginacsym-cpp", "expr_build_sum", "{\"terms\":" + std::to_string(n) + "}",
            reps, 1,
            [&]() {
                ex s = 0;
                for (const auto &t : terms) s += t;
                return s;
            },
            [&](const ex &e) { return std::to_string(n) + ":" + std::to_string(e.nops()); },
            "GinacSym C++ Add over prebuilt terms");
    }

    // Dense univariate multiplication over Z.
    for (int len : {100, 500, 2000}) {
        ex a = generator.exGenerator(univar_expr(len, 37, 11));
        ex b = generator.exGenerator(univar_expr(len, 91, 7));
        int reps = len <= 100 ? 20 : (len <= 500 ? 5 : 1);
        report(
            "ginacsym-cpp", "univar_mul_z", "{\"len\":" + std::to_string(len) + "}",
            reps, 1, [&]() { return expandflint(a * b); },
            [](const ex &e) { return std::to_string(e.nops()); },
            "GinacSym C++ expand");
    }

    // Fateman f*(f+1) over Z.
    for (int d : {8, 10, 12, 14}) {
        ex f = expandflint(generator.exGenerator("(1+x+y+z+t)^" + std::to_string(d)));
        int reps = d <= 8 ? 5 : (d <= 10 ? 3 : (d <= 12 ? 2 : 1));
        report(
            "ginacsym-cpp", "fateman_z",
            "{\"d\":" + std::to_string(d) + ",\"in_terms\":" + std::to_string(f.nops()) + "}",
            reps, 1, [&]() { return expandflint(f * (f + 1)); },
            [](const ex &e) { return std::to_string(e.nops()); },
            "GinacSym C++ expand");
    }

    // Multivariate GCD over Z (medium fixture).
    {
        ex g = generator.exGenerator("x^2*y+y^2*z+z^2*x+x*y*z+x+y+z+1");
        ex pp = generator.exGenerator("x^2*z+y^2*x+z^2+x*y+3");
        ex qq = generator.exGenerator("x*y^2+y*z^2+x*z+y+5");
        ex a = expandflint(g * pp);
        ex b = expandflint(g * qq);
        report(
            "ginacsym-cpp", "gcd_z",
            "{\"size\":\"medium\",\"vars\":3,\"a_terms\":" + std::to_string(a.nops()) +
                ",\"b_terms\":" + std::to_string(b.nops()) + "}",
            5, 1, [&]() { return gcd(a, b); },
            [](const ex &d) { return std::to_string(expandflint(d).nops()); },
            "GinacSym C++ gcd over Z");
    }

    // Exact determinant over Z.
    for (int n : {8, 16, 32, 48}) {
        matrix m = make_matrix(dense_matrix(n, 0x5EED + n, true), n, n);
        int reps = n <= 8 ? 10 : (n <= 16 ? 5 : (n <= 32 ? 2 : 1));
        report(
            "ginacsym-cpp", "det_z", "{\"n\":" + std::to_string(n) + "}",
            reps, 1, [&]() { return m.determinant(); },
            [](const ex &d) { return ex_str_len(d); },
            "GinacSym C++ matrix determinant");
    }

    // Exact rational solve (single RHS), via lsolve.
    for (int n : {8, 16, 32}) {
        auto mv = dense_matrix(n, 0xA11CE + n, true);
        auto bv = rhs_matrix(n, 1, 0xB0B + n);
        matrix m = make_matrix(mv, n, n);
        std::vector<ex> vars;
        vars.reserve(n);
        for (int i = 0; i < n; ++i) vars.push_back(generator.symGenerator("v" + std::to_string(i)));
        lst eqns;
        for (int i = 0; i < n; ++i) {
            ex e = 0;
            for (int j = 0; j < n; ++j) e += m(i, j) * vars[j];
            e -= numeric(static_cast<long>(bv[i]));
            eqns.append(e == 0);
        }
        lst lstvars;
        for (auto &v : vars) lstvars.append(v);
        int reps = n <= 8 ? 5 : (n <= 16 ? 3 : 1);
        report(
            "ginacsym-cpp", "solve_q",
            "{\"n\":" + std::to_string(n) + ",\"rhs_cols\":1}",
            reps, 1, [&]() { return lsolve(eqns, lstvars); },
            [](const ex &sol) {
                if (sol.nops() == 0) return std::string("none");
                return "true:" + ex_str_len(sol.op(0).rhs());
            },
            "GinacSym C++ lsolve");
    }

    // Exact inverse.
    for (int n : {16, 32}) {
        matrix m = make_matrix(dense_matrix(n, 0x1A5 + n, true), n, n);
        int reps = n <= 16 ? 3 : 1;
        report(
            "ginacsym-cpp", "inv_z", "{\"n\":" + std::to_string(n) + "}",
            reps, 1, [&]() { return m.inverse(); },
            [&](const matrix &inv) {
                size_t sum = 0;
                for (int j = 0; j < n; ++j) sum += std::stoul(ex_str_len(inv(0, j)));
                return std::to_string(sum);
            },
            "GinacSym C++ inverse");
    }

    // Exact rank, rectangular 32x48.
    {
        const int rows = 32, cols = 48;
        matrix m = make_matrix(matrix_rect(rows, cols, 0xBEEF + rows, true), rows, cols);
        report(
            "ginacsym-cpp", "rank_z", "{\"rows\":32,\"cols\":48}", 2, 1,
            [&]() { return m.rank(solve_algo::automatic); },
            [](unsigned r) { return std::to_string(r); },
            "GinacSym C++ rank");
    }

    return 0;
}
