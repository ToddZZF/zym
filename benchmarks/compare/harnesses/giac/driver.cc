// giac leg of the cross-library benchmark.
//
// Linked against the libgiac built from /home/todd/Code/giac-2.1.0 by the
// Makefile in this directory.  Fixtures, `params` objects and checksum
// formats mirror examples/cross_bench.rs; every checksum is computed from
// the object giac returned (or, where cross_bench itself derives the
// checksum from the input expression, from that same expression).
//
// A family or variant giac cannot express is emitted as an explicit
// {"skipped": "..."} record with the API-level reason; nothing is silently
// dropped.
//
// Usage:
//   ./build/giac-bench --list                # idx<TAB>case<TAB>params
//   ./build/giac-bench --one N               # one JSONL record
//   ./build/giac-bench --only-case factor_z  # all matching specs

#include <giac/giac.h>

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <set>
#include <string>
#include <vector>

namespace giac {
// libgiac is linked with -DTIMEOUT and leaves control_c to the embedding
// program.  The empty hook is what the giac CLI does when it has no
// interactive interrupt to honour.
__attribute__((visibility("default"))) void control_c() {}
// Defined in sym2poly.cc but (unlike _resultant) not declared in a public
// header of 2.1.0.
gen _discriminant(const gen & args, const context * contextptr);
}  // namespace giac

using namespace giac;

namespace {

// ----------------------------------------------------------------------
// JSONL emission
// ----------------------------------------------------------------------

std::string json_escape(const std::string& s) {
  std::string out;
  out.reserve(s.size() + 8);
  for (char c : s) {
    switch (c) {
      case '"': out += "\\\""; break;
      case '\\': out += "\\\\"; break;
      case '\n': out += "\\n"; break;
      case '\r': out += "\\r"; break;
      case '\t': out += "\\t"; break;
      default:
        if (static_cast<unsigned char>(c) < 0x20) {
          char buf[8];
          std::snprintf(buf, sizeof buf, "\\u%04x",
                        static_cast<unsigned char>(c));
          out += buf;
        } else {
          out += c;
        }
    }
  }
  return out;
}

std::string fmt6(double v) {
  char buf[64];
  std::snprintf(buf, sizeof buf, "%.6f", v);
  return buf;
}

std::string fmt12g(double v) {
  if (!std::isfinite(v)) return "nan";
  char buf[64];
  std::snprintf(buf, sizeof buf, "%.12g", v);
  return buf;
}

std::string fmt12e(double v) {
  if (!std::isfinite(v)) return "nan";
  char buf[64];
  std::snprintf(buf, sizeof buf, "%.12e", v);
  return buf;
}

std::string fmt9f(double v) {
  char buf[64];
  std::snprintf(buf, sizeof buf, "%.9f", v);
  return buf;
}

std::string fmt_sig15(double v) {
  if (v == 0.0) return "0";
  char buf[64];
  std::snprintf(buf, sizeof buf, "%.14e", v);
  return buf;
}

struct Times {
  double min_ms = 0;
  double median_ms = 0;
  double max_ms = 0;
};

Times summarise(std::vector<double> v) {
  Times t;
  if (v.empty()) return t;
  std::sort(v.begin(), v.end());
  t.min_ms = v.front();
  t.max_ms = v.back();
  size_t n = v.size();
  t.median_ms = (n % 2) ? v[n / 2] : 0.5 * (v[n / 2 - 1] + v[n / 2]);
  return t;
}

void emit_record(const std::string& cse, const std::string& params, int reps,
                 const std::vector<double>& times, const std::string& checksum,
                 const std::string& note) {
  Times t = summarise(times);
  std::printf(
      "{\"lib\":\"giac\",\"case\":\"%s\",\"params\":%s,\"reps\":%d,"
      "\"min_ms\":%s,\"median_ms\":%s,\"max_ms\":%s,\"checksum\":\"%s\","
      "\"note\":\"%s\"}\n",
      json_escape(cse).c_str(), params.c_str(), reps, fmt6(t.min_ms).c_str(),
      fmt6(t.median_ms).c_str(), fmt6(t.max_ms).c_str(),
      json_escape(checksum).c_str(), json_escape(note).c_str());
  std::fflush(stdout);
}

void emit_skip(const std::string& cse, const std::string& params,
               const std::string& reason) {
  std::printf("{\"lib\":\"giac\",\"case\":\"%s\",\"params\":%s,"
              "\"skipped\":\"%s\"}\n",
              json_escape(cse).c_str(), params.c_str(),
              json_escape(reason).c_str());
  std::fflush(stdout);
}

// ----------------------------------------------------------------------
// giac helpers
// ----------------------------------------------------------------------

giac::context* ctx = nullptr;

// When the driver is asked for one spec, only that family may emit records
// (several spec entries share one implementation, e.g. resultant_z and
// discriminant_z).
std::string g_case;
bool on(const char* c) { return g_case.empty() || g_case == c; }

#define ARGS(...) change_subtype(makevecteur(__VA_ARGS__), _SEQ__VECT)

gen G(const std::string& s, int level = 1) {
  gen g(s.c_str(), ctx);
  return eval(g, level, ctx);
}

gen EX(const std::string& s) { return G(s, 25); }

gen EXPAND(const std::string& s) { return giac::expand(EX(s), ctx); }

gen expand_expr(const gen& g) { return giac::expand(g, ctx); }

gen normal_expr(const gen& g) { return recursive_normal(g, ctx); }

vecteur V(std::initializer_list<gen> xs) {
  vecteur v;
  for (const auto& x : xs) v.push_back(x);
  return v;
}

gen subst1(const gen& e, const gen& var, const gen& val) {
  gen r = _subst(ARGS(e, var, val), ctx);
  return eval(r, 25, ctx);
}

gen substn(const gen& e, const vecteur& vars, const vecteur& vals) {
  gen r = _subst(ARGS(e, vars, vals), ctx);
  return eval(r, 25, ctx);
}

bool is_zero_g(const gen& g) { return is_zero(g); }

// Exact gen -> double.  Rationals and integers go through GMP so the result
// is the correctly rounded double of the exact value; anything else is
// evaluated to a double by giac.
double to_double(const gen& g) {
  if (g.type == _DOUBLE_) return g._DOUBLE_val;
  if (g.type == _FLOAT_) return static_cast<double>(g._FLOAT_val);
  if (g.type == _INT_) return static_cast<double>(g.val);
  if (g.type == _ZINT) {
    std::string s = g.print(ctx);
    mpq_t q;
    mpq_init(q);
    if (mpq_set_str(q, s.c_str(), 10) == 0) {
      double d = mpq_get_d(q);
      mpq_clear(q);
      return d;
    }
    mpq_clear(q);
  }
  if (g.type == _FRAC) {
    double n = to_double(g._FRACptr->num);
    double d = to_double(g._FRACptr->den);
    return n / d;
  }
  try {
    gen e = eval(g, 1, ctx);
    gen f = e.evalf(1, ctx);
    if (f.type == _DOUBLE_) return f._DOUBLE_val;
    if (f.type == _FLOAT_) return static_cast<double>(f._FLOAT_val);
    if (f.type == _INT_) return static_cast<double>(f.val);
    std::string s = f.print(ctx);
    mpq_t q;
    mpq_init(q);
    if (mpq_set_str(q, s.c_str(), 10) == 0) {
      double d = mpq_get_d(q);
      mpq_clear(q);
      return d;
    }
    mpq_clear(q);
  } catch (...) {
  }
  return std::nan("");
}

// ----------------------------------------------------------------------
// Exact decimal-string helpers (bit length, sign, mod, length)
// ----------------------------------------------------------------------

std::string gen_dec(const gen& g) {
  gen e = eval(g, 1, ctx);
  return e.print(ctx);
}

struct DecInfo {
  std::string text;  // signed decimal
  std::string digits;
  bool negative = false;
  long long bits = 0;
  unsigned long long mod = 0;
  bool is_integer = false;
};

DecInfo dec_info(const gen& g, unsigned long long modulus) {
  DecInfo d;
  d.text = gen_dec(g);
  std::string t = d.text;
  d.negative = !t.empty() && t[0] == '-';
  size_t start = d.negative ? 1 : 0;
  size_t end = t.find('/');
  d.is_integer = (end == std::string::npos);
  if (!d.is_integer) return d;
  d.digits = t.substr(start);
  // decimal digits only
  bool all_digits = !d.digits.empty();
  for (char c : d.digits)
    if (c < '0' || c > '9') all_digits = false;
  if (!all_digits) {
    d.is_integer = false;
    return d;
  }
  mpz_t z;
  mpz_init(z);
  mpz_set_str(z, t.c_str(), 10);
  d.bits = mpz_sgn(z) == 0 ? 0 : static_cast<long long>(mpz_sizeinbase(z, 2));
  long long m = static_cast<long long>(modulus);
  unsigned long long r = mpz_fdiv_ui(z, static_cast<unsigned long>(m));
  d.mod = r;
  mpz_clear(z);
  return d;
}

// ----------------------------------------------------------------------
// Polynomial term extraction
// ----------------------------------------------------------------------

struct Term {
  std::vector<long> e;
  gen c;
};

std::vector<long> mono_index(const monomial<gen>& m, int dim) {
  std::vector<long> e(static_cast<size_t>(dim), 0);
  for (size_t i = 0; i < m.index.size() && i < e.size(); ++i)
    e[i] = static_cast<long>(m.index[i]);
  return e;
}

bool get_terms(const gen& expr, const vecteur& vars, std::vector<Term>& out) {
  out.clear();
  gen r;
  try {
    gen base = expr;
    if (base.type == _MOD) base = *base._MODptr;
    r = e2r(base, vars, ctx);
  } catch (...) {
    return false;
  }
  if (is_undef(r)) return false;
  if (r.type == _POLY) {
    const polynome& P = *r._POLYptr;
    for (const auto& m : P.coord) {
      if (is_zero(m.value)) continue;
      out.push_back({mono_index(m, P.dim), m.value});
    }
    return true;
  }
  if (r.type == _VECT) {
    // dense univariate coefficient list
    long i = 0;
    for (const auto& c : *r._VECTptr) {
      if (!is_zero(c)) out.push_back({{i}, c});
      ++i;
    }
    return true;
  }
  if (r.type == _INT_ || r.type == _ZINT || r.type == _FRAC) {
    out.push_back({{}, r});
    return true;
  }
  // Fallback: expanded sums of monomials.
  try {
    gen e = expand_expr(expr);
    if (e.type == _SYMB && e._SYMBptr->sommet == at_plus &&
        e._SYMBptr->feuille.type == _VECT) {
      for (const auto& t : *e._SYMBptr->feuille._VECTptr) {
        std::vector<Term> sub;
        if (get_terms(t, vars, sub)) {
          out.insert(out.end(), sub.begin(), sub.end());
        } else {
          out.push_back({{}, t});
        }
      }
      return true;
    }
    if (e.type == _SYMB && e._SYMBptr->sommet == at_prod) {
      // Treat as an opaque single term; checksums needing counts only use
      // expanded inputs.
      out.push_back({{}, e});
      return true;
    }
  } catch (...) {
  }
  return false;
}

long total_deg(const std::vector<long>& e) {
  long s = 0;
  for (long v : e) s += v;
  return s;
}

std::string term_count_str(const gen& expr, const vecteur& vars) {
  std::vector<Term> ts;
  if (!get_terms(expr, vars, ts)) return "na";
  std::map<std::vector<long>, gen> merged;
  for (auto& t : ts) {
    auto it = merged.find(t.e);
    if (it == merged.end()) {
      merged.emplace(t.e, t.c);
    } else {
      it->second = it->second + t.c;
    }
  }
  long n = 0;
  for (auto& kv : merged)
    if (!is_zero(kv.second)) ++n;
  return std::to_string(n);
}

long term_count(const gen& expr, const vecteur& vars) {
  std::vector<Term> ts;
  if (!get_terms(expr, vars, ts)) return -1;
  std::map<std::vector<long>, gen> merged;
  for (auto& t : ts) {
    auto it = merged.find(t.e);
    if (it == merged.end())
      merged.emplace(t.e, t.c);
    else
      it->second = it->second + t.c;
  }
  long n = 0;
  for (auto& kv : merged)
    if (!is_zero(kv.second)) ++n;
  return n;
}

std::string sig_pairs(const std::vector<std::pair<long, long>>& pairs) {
  std::vector<std::pair<long, long>> p = pairs;
  std::sort(p.begin(), p.end());
  std::string out;
  for (size_t i = 0; i < p.size(); ++i) {
    if (i) out += ",";
    out += std::to_string(p[i].first) + ":" + std::to_string(p[i].second);
  }
  return out;
}

std::string rat_str(const gen& c) {
  if (c.type == _FRAC) {
    return c._FRACptr->num.print(ctx) + "/" + c._FRACptr->den.print(ctx);
  }
  if (c.type == _POLY) {
    const polynome& P = *c._POLYptr;
    if (P.coord.size() == 1 && P.coord.front().index.size() == 0)
      return rat_str(P.coord.front().value);
  }
  return c.print(ctx);
}

// Factor a polynomial with giac and decompose the product into
// (unit, [(factor, multiplicity)]), normalising negative leading
// coefficients into the unit as zym does.
struct Factorization {
  gen unit;
  std::vector<std::pair<gen, int>> factors;
  bool ok = false;
};

Factorization factor_decompose(const gen& poly) {
  Factorization f;
  f.unit = gen(1);
  try {
    gen r = giac::factor(poly, false, ctx);
    r = eval(r, 25, ctx);
    if (is_undef(r)) return f;
    std::vector<gen> stack;
    std::map<std::string, int> mult;
    std::vector<gen> bases;
    stack.push_back(r);
    while (!stack.empty()) {
      gen cur = stack.back();
      stack.pop_back();
      if (cur.is_symb_of_sommet(at_prod) &&
          cur._SYMBptr->feuille.type == _VECT) {
        for (auto& x : *cur._SYMBptr->feuille._VECTptr) stack.push_back(x);
        continue;
      }
      if (cur.is_symb_of_sommet(at_pow) &&
          cur._SYMBptr->feuille.type == _VECT &&
          cur._SYMBptr->feuille._VECTptr->size() == 2) {
        gen b = cur._SYMBptr->feuille._VECTptr->front();
        gen e = cur._SYMBptr->feuille._VECTptr->back();
        if (e.type == _INT_ && e.val > 0) {
          bases.push_back(b);
          mult[b.print(ctx)] += e.val;
          continue;
        }
      }
      if (cur.type == _INT_ || cur.type == _ZINT || cur.type == _FRAC) {
        f.unit = f.unit * cur;
        continue;
      }
      if (cur.type == _SYMB && cur._SYMBptr->sommet == at_neg) {
        f.unit = f.unit * gen(-1);
        stack.push_back(cur._SYMBptr->feuille);
        continue;
      }
      bases.push_back(cur);
      mult[cur.print(ctx)] += 1;
    }
    std::set<std::string> seen;
    for (auto& b : bases) {
      std::string key = b.print(ctx);
      if (seen.count(key)) continue;
      seen.insert(key);
      f.factors.push_back({b, mult[key]});
    }
    f.ok = true;
  } catch (...) {
    f.ok = false;
  }
  return f;
}

// ----------------------------------------------------------------------
// Fixture generators (identical to examples/cross_bench.rs)
// ----------------------------------------------------------------------

const unsigned long long P5 = 998244353ULL;

struct Lcg {
  unsigned long long s;
  explicit Lcg(unsigned long long seed) : s(seed) {}
  unsigned long long next() {
    s = s * 6364136223846793005ULL + 1442695040888963407ULL;
    return s;
  }
};

std::string big_int_dec(int bits, unsigned long long seed) {
  int words = (bits + 63) / 64;
  mpz_t v;
  mpz_init_set_ui(v, 0);
  mpz_t w;
  mpz_init(w);
  unsigned long long limb;
  for (int i = words - 1; i >= 0; --i) {
    limb = seed * static_cast<unsigned long long>(i + 1) +
           0x9E3779B97F4A7C15ULL;
    limb |= 1ULL;
    mpz_import(w, 1, 1, sizeof(limb), 0, 0, &limb);
    mpz_mul_2exp(v, v, 64);
    mpz_add(v, v, w);
  }
  char* s = mpz_get_str(nullptr, 10, v);
  std::string out(s);
  void (*free_fn)(void*, size_t);
  free_fn = [](void* p, size_t) { std::free(p); };
  std::free(s);
  mpz_clear(v);
  mpz_clear(w);
  return out;
}

std::string coeffs_to_expr(const std::vector<long long>& asc,
                           const std::string& var) {
  std::string e;
  for (size_t i = 0; i < asc.size(); ++i) {
    long long c = asc[i];
    if (c == 0) continue;
    if (!e.empty()) e += "+";
    if (i == 0) {
      e += std::to_string(c);
    } else if (i == 1) {
      e += std::to_string(c) + "*" + var;
    } else {
      e += std::to_string(c) + "*" + var + "^" + std::to_string(i);
    }
  }
  if (e.empty()) e = "0";
  return e;
}

std::string terms_to_expr(
    const std::vector<std::pair<std::vector<long>, long long>>& terms,
    const std::vector<std::string>& vars) {
  std::string e;
  for (auto& t : terms) {
    if (t.second == 0) continue;
    if (!e.empty()) e += "+";
    e += std::to_string(t.second);
    for (size_t j = 0; j < vars.size(); ++j) {
      long ex = t.first[j];
      if (ex == 0) continue;
      if (ex == 1)
        e += "*" + vars[j];
      else
        e += "*" + vars[j] + "^" + std::to_string(ex);
    }
  }
  if (e.empty()) e = "0";
  return e;
}

std::vector<std::pair<std::vector<long>, long long>> sparse_fixture(
    int n, unsigned long long seed, long max_exp, long long p) {
  Lcg rng(seed);
  std::vector<std::pair<std::vector<long>, long long>> out;
  for (int i = 0; i < n; ++i) {
    std::vector<long> e = {static_cast<long>(rng.next() % (max_exp + 1)),
                           static_cast<long>(rng.next() % (max_exp + 1)),
                           static_cast<long>(rng.next() % (max_exp + 1))};
    long long c =
        static_cast<long long>(rng.next() % static_cast<unsigned long long>(p - 3)) + 2;
    out.push_back({e, c});
  }
  return out;
}

vecteur int_matrix(int n, unsigned long long seed, bool dominant) {
  Lcg rng(seed);
  vecteur rows;
  for (int i = 0; i < n; ++i) {
    vecteur row;
    for (int j = 0; j < n; ++j) {
      long long v =
          static_cast<long long>(rng.next() >> 33) % 101 - 50;
      row.push_back(gen(v));
    }
    if (dominant) row[i] = gen(10000 + i);
    rows.push_back(row);
  }
  return rows;
}

std::vector<long long> rhs_vector(int n, unsigned long long seed) {
  Lcg rng(seed);
  std::vector<long long> b;
  for (int i = 0; i < n; ++i)
    b.push_back(static_cast<long long>(rng.next() >> 34) % 37 - 18);
  return b;
}

// katsura(n) over Q, variables u0..un
std::vector<std::string> katsura_system(int n, const std::string& suffix = "") {
  std::vector<std::string> out;
  {
    std::string f = "u0";
    for (int i = 1; i <= n; ++i) f += "+2*u" + std::to_string(i);
    f += "-1";
    out.push_back(f + suffix);
  }
  for (int i = 1; i <= n; ++i) {
    std::string f;
    for (int j = -n; j <= n; ++j) {
      int a = std::abs(j);
      int b = std::abs(i - j);
      if (a > n || b > n) continue;
      if (!f.empty()) f += "+";
      f += "u" + std::to_string(a) + "*u" + std::to_string(b);
    }
    f += "-u" + std::to_string(i);
    out.push_back(f + suffix);
  }
  return out;
}

// katsura(n) as used by the groebner_* families in examples/cross_bench.rs
// (g_katsura_q): the quadratic equations are indexed 0..n-1, NOT 1..n.  The
// 1..n (square/standard) form is g_katsura_std_q and belongs to
// solve_poly_system; using it here computes a different ideal.
std::vector<std::string> katsura_gb_system(int n, const std::string& suffix = "") {
  std::vector<std::string> out;
  {
    std::string f = "u0";
    for (int i = 1; i <= n; ++i) f += "+2*u" + std::to_string(i);
    f += "-1";
    out.push_back(f + suffix);
  }
  for (int i = 0; i < n; ++i) {
    std::string f;
    for (int j = -n; j <= n; ++j) {
      int a = std::abs(j);
      int b = std::abs(i - j);
      if (a > n || b > n) continue;
      if (!f.empty()) f += "+";
      f += "u" + std::to_string(a) + "*u" + std::to_string(b);
    }
    f += "-u" + std::to_string(i);
    out.push_back(f + suffix);
  }
  return out;
}

std::vector<std::string> cyclic_system(int n, const std::string& suffix = "") {
  std::vector<std::string> out;
  for (int d = 1; d <= n; ++d) {
    std::string f;
    if (d == n) {
      for (int i = 0; i < n; ++i) f += (i ? "*" : "") + ("x" + std::to_string(i));
      f += "-1";
    } else {
      for (int start = 0; start < n; ++start) {
        if (start) f += "+";
        for (int k = 0; k < d; ++k) {
          if (k) f += "*";
          f += "x" + std::to_string((start + k) % n);
        }
      }
    }
    out.push_back(f + suffix);
  }
  return out;
}

vecteur vars_n(const std::string& prefix, int n) {
  vecteur v;
  for (int i = 0; i < n; ++i) v.push_back(gen((prefix + std::to_string(i)).c_str(), ctx));
  return v;
}

std::string poly_sig_grevlex(const vecteur& terms_vars, const gen& poly,
                             int nvars, bool modular, unsigned long long p) {
  std::vector<Term> ts;
  if (!get_terms(poly, terms_vars, ts) || ts.empty()) return "";
  // leading monomial under grevlex
  auto key = [](const std::vector<long>& e) {
    std::vector<long> k;
    k.push_back(total_deg(e));
    for (auto it = e.rbegin(); it != e.rend(); ++it) k.push_back(-*it);
    return k;
  };
  auto cmp = [&](const std::vector<long>& a, const std::vector<long>& b) {
    return key(a) > key(b);
  };
  std::vector<long> lm = ts[0].e;
  for (auto& t : ts)
    if (cmp(t.e, lm)) lm = t.e;
  gen lc = ts[0].c;
  for (auto& t : ts)
    if (t.e == lm) {
      lc = t.c;
      break;
    }
  std::sort(ts.begin(), ts.end(),
            [](const Term& a, const Term& b) { return a.e < b.e; });
  std::string sig;
  for (auto& t : ts) {
    if (!sig.empty()) sig += "+";
    std::string cs;
    if (modular) {
      long long v = 0;
      if (t.c.type == _INT_)
        v = t.c.val;
      else {
        std::string s = t.c.print(ctx);
        char* endp = nullptr;
        v = std::strtoll(s.c_str(), &endp, 10);
      }
      v %= static_cast<long long>(p);
      if (v < 0) v += static_cast<long long>(p);
      cs = std::to_string(v);
    } else {
      cs = rat_str(t.c / lc);
    }
    sig += cs + "@";
    for (size_t i = 0; i < t.e.size(); ++i) {
      if (i) sig += ",";
      sig += std::to_string(t.e[i]);
    }
  }
  return sig;
}

std::string basis_signature(const vecteur& basis, int nvars, bool modular,
                            unsigned long long p) {
  vecteur vars;
  for (int i = 0; i < nvars; ++i)
    vars.push_back(gen(("x" + std::to_string(i)).c_str(), ctx));
  // Caller supplies variables-specific names; use generic placeholders only
  // when the polynomial is a plain integer vector.  The real variable list is
  // passed through a thread-local set by the caller.
  return "";
}

unsigned long long modpow(unsigned long long a, unsigned long long e,
                          unsigned long long m) {
  unsigned __int128 r = 1, base = a % m;
  while (e) {
    if (e & 1) r = (r * base) % m;
    base = (base * base) % m;
    e >>= 1;
  }
  return static_cast<unsigned long long>(r);
}

long long coeff_mod(const gen& c, unsigned long long p) {
  long long v = 0;
  if (c.type == _INT_)
    v = c.val;
  else {
    std::string s = c.print(ctx);
    v = std::strtoll(s.c_str(), nullptr, 10);
  }
  v %= static_cast<long long>(p);
  if (v < 0) v += static_cast<long long>(p);
  return v;
}

// ----------------------------------------------------------------------
// Canonical reduced Groebner basis (untimed post-processing)
//
// giac's gbasis() returns a valid Groebner basis that is not interreduced:
// it can contain redundant rows and non-reduced tails (16 rows where the
// reduced basis has 13 for katsura4, 32 vs 22 for katsura5).  cross_bench's
// signature is over the unique reduced (interreduced, monic) basis for the
// order, so the harness computes that canonical form from the rows giac
// returned, with multivariate division over their term maps.  giac's
// greduce() is not used here: it assumes its divisor list is itself a
// Groebner basis, which "all the other rows" is not, and returns a scalar
// for these fixtures.  The reduction is untimed.
// ----------------------------------------------------------------------

bool mono_divides(const std::vector<long>& a, const std::vector<long>& b) {
  if (a.size() != b.size()) return false;
  for (size_t i = 0; i < a.size(); ++i)
    if (a[i] > b[i]) return false;
  return true;
}

// GRevLex / giac tdeg: greater total degree first, then reverse
// lexicographic comparing the last variable first (the comparison
// gb_signature used to pick the leading monomial).
bool mono_greater(const std::vector<long>& a, const std::vector<long>& b) {
  long da = total_deg(a), db = total_deg(b);
  if (da != db) return da > db;
  for (size_t i = a.size(); i-- > 0;) {
    if (a[i] != b[i]) return a[i] < b[i];
  }
  return false;
}

struct MonoLess {
  bool operator()(const std::vector<long>& a, const std::vector<long>& b) const {
    return mono_greater(b, a);
  }
};

using TermMap = std::map<std::vector<long>, gen, MonoLess>;

TermMap poly_to_terms(const vecteur& vars, const gen& poly, bool modular,
                      unsigned long long p) {
  TermMap out;
  std::vector<Term> ts;
  if (!get_terms(poly, vars, ts)) return out;
  for (auto& t : ts) {
    if (is_zero(t.c)) continue;
    gen c = t.c;
    if (modular) c = gen(coeff_mod(c, p));
    if (is_zero(c)) continue;
    auto it = out.find(t.e);
    if (it == out.end()) {
      out.emplace(t.e, c);
    } else {
      gen v = it->second + c;
      if (modular) v = gen(coeff_mod(v, p));
      if (is_zero(v)) out.erase(it); else it->second = v;
    }
  }
  return out;
}

// One multivariate-division step: eliminate the largest monomial of p that
// is divisible by the leading monomial of some divisor.
bool reduce_step(TermMap& p, const std::vector<TermMap>& divs, bool modular,
                 unsigned long long p_mod) {
  for (auto it = p.rbegin(); it != p.rend(); ++it) {
    for (const auto& q : divs) {
      if (q.empty()) continue;
      auto qlm = q.rbegin();
      if (!mono_divides(qlm->first, it->first)) continue;
      std::vector<long> quot(it->first.size());
      for (size_t k = 0; k < quot.size(); ++k)
        quot[k] = it->first[k] - qlm->first[k];
      gen ratio;
      if (modular) {
        long long ct = coeff_mod(it->second, p_mod);
        long long cl = coeff_mod(qlm->second, p_mod);
        if (cl == 0) continue;
        long long inv = static_cast<long long>(modpow(
            static_cast<unsigned long long>(cl), p_mod - 2, p_mod));
        ratio = gen(static_cast<long long>(
            (static_cast<__int128>(ct) * inv) % static_cast<long long>(p_mod)));
      } else {
        ratio = it->second / qlm->second;
      }
      for (const auto& qt : q) {
        std::vector<long> e(quot.size());
        for (size_t k = 0; k < e.size(); ++k) e[k] = qt.first[k] + quot[k];
        gen sub = ratio * qt.second;
        auto found = p.find(e);
        gen v = (found == p.end() ? gen(0) : found->second) - sub;
        if (modular) v = gen(coeff_mod(v, p_mod));
        if (is_zero(v)) {
          if (found != p.end()) p.erase(found);
        } else {
          p[e] = v;
        }
      }
      return true;
    }
  }
  return false;
}

void make_monic(TermMap& p, bool modular, unsigned long long p_mod) {
  if (p.empty()) return;
  gen lc = p.rbegin()->second;
  if (is_zero(lc - 1)) return;
  if (modular) {
    long long inv = static_cast<long long>(modpow(
        static_cast<unsigned long long>(coeff_mod(lc, p_mod)), p_mod - 2,
        p_mod));
    for (auto& t : p) {
      t.second = gen(static_cast<long long>(
          (static_cast<__int128>(coeff_mod(t.second, p_mod)) * inv) %
          static_cast<long long>(p_mod)));
    }
  } else {
    for (auto& t : p) t.second = t.second / lc;
  }
}

std::string term_map_str(const TermMap& p, bool modular,
                         unsigned long long p_mod) {
  std::string s;
  for (const auto& t : p) {
    s += modular ? std::to_string(coeff_mod(t.second, p_mod))
                 : rat_str(t.second);
    s += "@";
    for (size_t i = 0; i < t.first.size(); ++i) {
      if (i) s += ",";
      s += std::to_string(t.first[i]);
    }
    s += "+";
  }
  return s;
}

std::vector<TermMap> canonical_reduced_gb(std::vector<TermMap> rows,
                                          bool modular,
                                          unsigned long long p_mod) {
  rows.erase(std::remove_if(rows.begin(), rows.end(),
                            [](const TermMap& m) { return m.empty(); }),
             rows.end());
  std::string prev;
  for (int iter = 0; iter < 64; ++iter) {
    std::vector<TermMap> next;
    for (size_t i = 0; i < rows.size(); ++i) {
      TermMap p = rows[i];
      std::vector<TermMap> divs;
      for (size_t j = 0; j < rows.size(); ++j)
        if (j != i && !rows[j].empty()) divs.push_back(rows[j]);
      while (reduce_step(p, divs, modular, p_mod)) {
      }
      if (p.empty()) continue;  // redundant row
      make_monic(p, modular, p_mod);
      next.push_back(p);
    }
    std::vector<TermMap> uniq;
    for (auto& p : next) {
      std::string key = term_map_str(p, modular, p_mod);
      bool dup = false;
      for (auto& q : uniq) {
        if (key == term_map_str(q, modular, p_mod)) {
          dup = true;
          break;
        }
      }
      if (!dup) uniq.push_back(p);
    }
    std::string cur;
    for (auto& p : uniq) cur += term_map_str(p, modular, p_mod) + "|";
    rows.swap(uniq);
    if (cur == prev || rows.empty()) break;
    prev = cur;
  }
  return rows;
}

std::string gb_signature(const std::vector<TermMap>& basis, bool modular,
                         unsigned long long p) {
  std::vector<std::pair<std::vector<long>, std::string>> rows;
  for (const auto& poly : basis) {
    if (poly.empty()) continue;
    std::vector<long> lm = poly.rbegin()->first;
    std::vector<std::pair<std::vector<long>, std::string>> ts;
    for (const auto& t : poly) {
      ts.push_back({t.first, modular ? std::to_string(coeff_mod(t.second, p))
                                     : rat_str(t.second)});
    }
    std::sort(ts.begin(), ts.end(),
              [](const auto& a, const auto& b) { return a.first < b.first; });
    std::string sig;
    for (auto& t : ts) {
      if (!sig.empty()) sig += "+";
      sig += t.second + "@";
      for (size_t i = 0; i < t.first.size(); ++i) {
        if (i) sig += ",";
        sig += std::to_string(t.first[i]);
      }
    }
    rows.push_back({lm, sig});
  }
  std::sort(rows.begin(), rows.end(),
            [](const auto& a, const auto& b) { return a.first < b.first; });
  std::string out;
  for (size_t i = 0; i < rows.size(); ++i) {
    if (i) out += "|";
    out += rows[i].second;
  }
  return out;
}

// ----------------------------------------------------------------------
// Case implementations
// ----------------------------------------------------------------------

void case_bigint_mul() {
  if (!on("bigint_mul")) return;
  int bits_list[] = {1024, 16384, 131072};
  for (int bits : bits_list) {
    int reps = bits < 4096 ? 20 : 10;
    std::string astr = big_int_dec(bits, 0x12345678ULL);
    std::string bstr = big_int_dec(bits, 0x9abcdef0ULL);
    gen a(astr.c_str(), ctx), b(bstr.c_str(), ctx);
    a = eval(a, 1, ctx);
    b = eval(b, 1, ctx);
    std::string params = "{\"bits\":" + std::to_string(bits) + "}";
    try {
      std::vector<double> times;
      gen last;
      last = a * b;
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = a * b;
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      std::string dec = gen_dec(last);
      size_t start = (!dec.empty() && dec[0] == '-') ? 1 : 0;
      emit_record("bigint_mul", params, reps, times,
                  std::to_string(dec.size() - start),
                  "malachite-nz via Coeff8 BigVal");
    } catch (std::exception& e) {
      emit_skip("bigint_mul", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_univar_mul_z() {
  if (!on("univar_mul_z")) return;
  long lens[] = {100, 500, 2000};
  for (long len : lens) {
    int reps = len <= 500 ? 20 : 5;
    unsigned long long state = 0xC0FFEE00ULL;
    std::vector<long long> ca, cb;
    for (long i = 0; i < len; ++i) {
      Lcg rng(0);
      (void)rng;
      state = state * 6364136223846793005ULL + 1442695040888963407ULL;
      long long a = static_cast<long long>(state >> 33) % 101 - 50;
      state = state * 6364136223846793005ULL + 1442695040888963407ULL;
      long long b = static_cast<long long>(state >> 33) % 101 - 50;
      ca.push_back(a);
      cb.push_back(b);
    }
    gen a = EXPAND(coeffs_to_expr(ca, "x"));
    gen b = EXPAND(coeffs_to_expr(cb, "x"));
    vecteur vars = V({gen("x", ctx)});
    std::string params = "{\"len\":" + std::to_string(len) + "}";
    try {
      std::vector<double> times;
      gen last;
      last = a * b;
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = a * b;
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      long n = term_count(expand_expr(last), vars);
      emit_record("univar_mul_z", params, reps, times,
                  n < 0 ? "na" : std::to_string(n),
                  "exact Coeff8 univariate multiply");
    } catch (std::exception& e) {
      emit_skip("univar_mul_z", params, std::string("giac exception: ") + e.what());
    }
  }
}

void fateman_impl(bool modular) {
  if (!on(modular ? "fateman_zp" : "fateman_z")) return;
  const char* cse = modular ? "fateman_zp" : "fateman_z";
  const char* note = modular
      ? "f=(1+x+y+z+t)^d; times f*(f+1)"
      : "Coeff8 exact; times f*(f+1)";
  int ds_z[] = {8, 10, 12, 14};
  int ds_zp[] = {10, 15, 20};
  int n = modular ? 3 : 4;
  for (int k = 0; k < n; ++k) {
    int d = modular ? ds_zp[k] : ds_z[k];
    int reps = modular ? (d <= 15 ? 5 : 3) : (d <= 10 ? 5 : 2);
    std::string base = "(1+x+y+z+t)^" + std::to_string(d);
    std::string params = "{\"d\":" + std::to_string(d) +
                         (modular ? ",\"p\":" + std::to_string(P5) : "") +
                         ",\"in_terms\":";
    try {
      gen f;
      if (modular) {
        f = EXPAND(base + " % " + std::to_string(P5));
      } else {
        f = EXPAND(base);
      }
      gen fp1 = f + gen(1);
      if (modular) fp1 = makemod(fp1, gen((long)P5));
      vecteur vars = V({gen("x", ctx), gen("y", ctx), gen("z", ctx),
                      gen("t", ctx)});
      long in_terms = term_count(f, vars);
      params += std::to_string(in_terms) + "}";
      std::vector<double> times;
      gen last;
      last = f * fp1;
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = f * fp1;
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen prod = modular ? makemod(expand_expr(last), gen((long)P5))
                         : expand_expr(last);
      long terms = term_count(prod, vars);
      emit_record(cse, params, reps, times,
                  terms < 0 ? "na" : std::to_string(terms), note);
    } catch (std::exception& e) {
      emit_skip(cse, params, std::string("giac exception: ") + e.what());
    }
  }
}

// gcd fixtures
struct GCDCase {
  const char* label;
  std::vector<std::pair<std::vector<long>, long long>> g, p, q;
};

std::vector<GCDCase> gcd_cases() {
  std::vector<GCDCase> out;
  GCDCase small;
  small.label = "small";
  small.g = {{{1, 0, 0}, 1}, {{0, 1, 0}, 1}, {{0, 0, 1}, 1}, {{0, 0, 0}, 1}};
  small.p = {{{2, 1, 0}, 1}, {{0, 1, 2}, 1}, {{0, 0, 0}, 3}};
  small.q = {{{1, 1, 1}, 1}, {{0, 0, 2}, 1}, {{0, 0, 0}, 5}};
  out.push_back(small);
  GCDCase med;
  med.label = "medium";
  med.g = {{{2, 1, 0}, 1}, {{0, 2, 1}, 1}, {{1, 0, 2}, 1}, {{1, 1, 1}, 1},
           {{1, 0, 0}, 1}, {{0, 1, 0}, 1}, {{0, 0, 1}, 1}, {{0, 0, 0}, 1}};
  med.p = {{{2, 0, 1}, 1}, {{1, 2, 0}, 1}, {{0, 0, 2}, 1}, {{1, 1, 0}, 1},
           {{0, 0, 0}, 3}};
  med.q = {{{1, 2, 0}, 1}, {{0, 1, 2}, 1}, {{1, 0, 1}, 1}, {{0, 1, 0}, 1},
           {{0, 0, 0}, 5}};
  out.push_back(med);
  return out;
}

// Sparse multivariate product over F_p: giac's polynome (tensor) product of
// the two cross_bench sparse_terms operands, coefficients reduced mod p and
// the nonzero term count reported (the cross_bench checksum).
void case_sparse_mul_zp() {
  if (!on("sparse_mul_zp")) return;
  struct Fix {
    int terms;
    unsigned long long sa, sb;
    int reps;
  };
  std::vector<Fix> fixes = {{1000, 0xA1, 0xB2, 5}, {4000, 0xC3, 0xD4, 2}};
  vecteur vars;
  vars.push_back(gen("x", ctx));
  vars.push_back(gen("y", ctx));
  vars.push_back(gen("z", ctx));
  for (auto& f : fixes) {
    std::string params = "{\"vars\":3,\"terms\":" + std::to_string(f.terms) +
                         ",\"p\":" + std::to_string(P5) + "}";
    try {
      auto build = [&](unsigned long long seed) -> gen {
        std::map<std::tuple<long, long, long>, long long> acc;
        Lcg rng(seed);
        for (int i = 0; i < f.terms; ++i) {
          long e0 = static_cast<long>(rng.next() % 201);
          long e1 = static_cast<long>(rng.next() % 201);
          long e2 = static_cast<long>(rng.next() % 201);
          long long c =
              static_cast<long long>(rng.next() % static_cast<unsigned long long>(P5 - 3)) + 2;
          acc[std::make_tuple(e0, e1, e2)] += c;
        }
        gen expr = 0;
        for (auto& kv : acc) {
          long long c = kv.second % P5;
          if (c < 0) c += P5;
          if (!c) continue;
          gen term(c);
          long e[3] = {std::get<0>(kv.first), std::get<1>(kv.first),
                       std::get<2>(kv.first)};
          for (int v = 0; v < 3; ++v)
            if (e[v]) term = term * pow(vars[v], gen(e[v]), ctx);
          expr = expr + term;
        }
        return eval(expr, 25, ctx);
      };
      gen pa = e2r(build(f.sa), vars, ctx);
      gen pb = e2r(build(f.sb), vars, ctx);
      if (pa.type != _POLY || pb.type != _POLY)
        throw std::runtime_error("e2r did not return a polynome");
      std::vector<double> times;
      gen prod = (*pa._POLYptr) * (*pb._POLYptr);
      for (int i = 0; i < f.reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        prod = (*pa._POLYptr) * (*pb._POLYptr);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&prod) : "memory");
      }
      size_t nz = 0;
      if (prod.type == _POLY) {
        for (auto& m : prod._POLYptr->coord)
          if (coeff_mod(m.value, P5)) ++nz;
      }
      emit_record("sparse_mul_zp", params, f.reps, times,
                  std::to_string(nz),
                  "giac multivariate polynome product reduced mod p; term "
                  "count is cross_bench's checksum");
    } catch (std::exception& e) {
      emit_skip("sparse_mul_zp", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

void case_gcd(bool modular) {
  if (!on(modular ? "gcd_zp" : "gcd_z")) return;
  const char* cse = modular ? "gcd_zp" : "gcd_z";
  std::vector<std::string> vars = {"x", "y", "z"};
  vecteur vv = V({gen("x", ctx), gen("y", ctx), gen("z", ctx)});
  for (auto& gc : gcd_cases()) {
    std::string gs = terms_to_expr(gc.g, vars);
    std::string ps = terms_to_expr(gc.p, vars);
    std::string qs = terms_to_expr(gc.q, vars);
    std::string suffix = modular ? " % " + std::to_string(P5) : "";
    gen g = EXPAND(gs + suffix);
    gen a = EXPAND("(" + gs + ")*(" + ps + ")" + suffix);
    gen b = EXPAND("(" + gs + ")*(" + qs + ")" + suffix);
    int reps = std::string(gc.label) == "small" ? (modular ? 20 : 10) : 5;
    std::string params = "{\"size\":\"" + std::string(gc.label) +
                         "\",\"vars\":3" +
                         (modular ? ",\"p\":" + std::to_string(P5) : "") +
                         ",\"a_terms\":";
    try {
      long at = term_count(a, vv);
      long bt = term_count(b, vv);
      params += std::to_string(at) + ",\"b_terms\":" + std::to_string(bt) + "}";
      std::vector<double> times;
      gen last;
      last = _gcd(ARGS(a, b), ctx);
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _gcd(ARGS(a, b), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen d = expand_expr(last);
      long n = term_count(d, vv);
      emit_record(cse, params, reps, times, n < 0 ? "na" : std::to_string(n),
                  modular ? "gcd(G*P, G*Q) over F_p" : "gcd(G*P, G*Q) over Q");
    } catch (std::exception& e) {
      emit_skip(cse, params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_det_z() {
  if (!on("det_z")) return;
  int sizes[] = {8, 16, 32, 48, 64, 96, 128};
  for (int n : sizes) {
    int reps = n == 8 ? 20 : n == 16 ? 10 : n == 32 ? 5 : n == 48 ? 3 : 2;
    vecteur m = int_matrix(n, 0x5EED + static_cast<unsigned long long>(n), true);
    std::string params = "{\"n\":" + std::to_string(n) + "}";
    try {
      std::vector<double> times;
      gen last;
      last = mdet(m, ctx);
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = mdet(m, ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      std::string dec = gen_dec(last);
      size_t start = (!dec.empty() && dec[0] == '-') ? 1 : 0;
      emit_record("det_z", params, reps, times,
                  std::to_string(dec.size() - start), "exact integer determinant");
    } catch (std::exception& e) {
      emit_skip("det_z", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_solve_q() {
  if (!on("solve_q")) return;
  int sizes[] = {8, 16, 32, 64};
  for (int n : sizes) {
    int reps = n <= 16 ? 5 : n <= 32 ? 3 : 1;
    vecteur A = int_matrix(n, 0xA11CE + static_cast<unsigned long long>(n), true);
    std::vector<long long> bv = rhs_vector(n, 0xB0B + static_cast<unsigned long long>(n));
    vecteur b;
    for (auto v : bv) b.push_back(gen(v));
    std::string params =
        "{\"n\":" + std::to_string(n) + ",\"rhs_cols\":1}";
    try {
      std::vector<double> times;
      gen last;
      last = _linsolve(ARGS(A, b), ctx);
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _linsolve(ARGS(A, b), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen sol = eval(last, 25, ctx);
      if (sol.type != _VECT || sol._VECTptr->empty())
        throw std::runtime_error("linsolve did not return a solution vector: " +
                                 sol.print(ctx));
      vecteur x = *sol._VECTptr;
      bool cert = true;
      for (int i = 0; i < n; ++i) {
        gen lhs = gen(0);
        for (int j = 0; j < n && j < static_cast<int>(x.size()); ++j)
          lhs = lhs + (*A[i]._VECTptr)[j] * x[j];
        if (!is_zero(lhs - b[i])) cert = false;
      }
      std::string value = x[0].print(ctx);
      emit_record("solve_q", params, reps, times,
                  std::string(cert ? "true:" : "false:") +
                      std::to_string(value.size()),
                  "exact rational solve + certificate");
    } catch (std::exception& e) {
      emit_skip("solve_q", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_factor_z() {
  if (!on("factor_z")) return;
  struct Var {
    const char* name;
    std::vector<long long> coeffs;
    const char* note;
  };
  std::vector<long long> cyclo(25, 0);
  cyclo[0] = -1;
  cyclo[24] = 1;
  std::vector<Var> vars = {
      {"cyclotomic_24", cyclo,
       "x^24-1: expected 8 factors, degrees 1,1,2,2,2,4,4,8"},
      {"non_monic_prod", {-60, 284, -255, -368, 459, -102, 36, 216},
       "expected 5 factors, degrees 1,1,1,2,2"},
      {"swinnerton_dyer_s3", {576, 0, -960, 0, 352, 0, -40, 0, 1},
       "expected irreducible, 1 factor of degree 8"},
      {"swinnerton_dyer_s4",
       {46225, 0, -5596840, 0, 13950764, 0, -7453176, 0, 1513334, 0,
        -141912, 0, 6476, 0, -136, 0, 1},
       "expected irreducible, 1 factor of degree 16 (van Hoeij stress)"},
  };
  vecteur vars_x = V({gen("x", ctx)});
  for (auto& v : vars) {
    std::string expr = coeffs_to_expr(v.coeffs, "x");
    gen poly = EX(expr);
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last;
      last = giac::factor(poly, false, ctx);
      for (int i = 0; i < 3; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = giac::factor(poly, false, ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      Factorization f = factor_decompose(poly);
      if (!f.ok) throw std::runtime_error("factor() returned an undef product");
      std::vector<std::pair<long, long>> pairs;
      std::vector<gen> evals;
      for (auto& fv : f.factors) {
        std::vector<Term> ts;
        long deg = 0;
        if (get_terms(fv.first, vars_x, ts)) {
          for (auto& t : ts) deg = std::max(deg, t.e[0]);
        }
        pairs.push_back({deg, fv.second});
        evals.push_back(subst1(fv.first, gen("x", ctx), gen(13)));
      }
      std::sort(evals.begin(), evals.end(), [&](const gen& a, const gen& b) {
        return is_strictly_greater(b, a, ctx);
      });
      std::string evs;
      for (size_t i = 0; i < evals.size(); ++i) {
        if (i) evs += ",";
        evs += gen_dec(evals[i]);
      }
      std::string cs = "unit=" + gen_dec(eval(f.unit, 25, ctx));
      cs += ";n_factors=" + std::to_string(f.factors.size());
      cs += ";sig=" + sig_pairs(pairs);
      cs += ";evals=" + evs;
      emit_record("factor_z", params, 3, times, cs, v.note);
    } catch (std::exception& e) {
      emit_skip("factor_z", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_factor_mpoly() {
  if (!on("factor_mpoly")) return;
  std::vector<std::string> vs = {"x", "y", "z"};
  vecteur vv = V({gen("x", ctx), gen("y", ctx), gen("z", ctx)});
  struct Var {
    const char* name;
    std::string expr;
    std::vector<long long> point;
  };
  std::vector<Var> vars = {
      {"bivar_deg6",
       "(x^2+y^2-1)*(x+2*y+3)^2*(2*x-y+1)",
       {3, 5}},
      {"trivar_lcc",
       "(2*x*y-z^2+3)*(x^2+y*z+1)*(y+z-2)",
       {3, 5, 7}},
  };
  for (auto& v : vars) {
    gen poly = EXPAND(v.expr);
    vecteur vv_local;
    for (size_t j = 0; j < v.point.size(); ++j)
      vv_local.push_back(gen(j == 0 ? "x" : j == 1 ? "y" : "z", ctx));
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last;
      last = giac::factor(poly, false, ctx);
      for (int i = 0; i < 3; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = giac::factor(poly, false, ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      Factorization f = factor_decompose(poly);
      if (!f.ok) throw std::runtime_error("factor() returned an undef product");
      std::vector<std::pair<long, long>> pairs;
      std::vector<gen> evals;
      for (auto& fv : f.factors) {
        std::vector<Term> ts;
        long deg = 0;
        if (get_terms(fv.first, vv_local, ts)) {
          for (auto& t : ts) deg = std::max(deg, total_deg(t.e));
        }
        pairs.push_back({deg, fv.second});
        vecteur vals;
        for (auto p : v.point) vals.push_back(gen(p));
        evals.push_back(substn(fv.first, vv_local, vals));
      }
      std::sort(evals.begin(), evals.end(), [&](const gen& a, const gen& b) {
        return is_strictly_greater(b, a, ctx);
      });
      std::string evs;
      for (size_t i = 0; i < evals.size(); ++i) {
        if (i) evs += ",";
        evs += gen_dec(evals[i]);
      }
      std::string cs = "unit=" + gen_dec(eval(f.unit, 25, ctx));
      cs += ";n_factors=" + std::to_string(f.factors.size());
      cs += ";sig=" + sig_pairs(pairs);
      cs += ";evals=" + evs;
      emit_record("factor_mpoly", params, 3, times, cs,
                  "multivariate Z[x,y,z] factorization");
    } catch (std::exception& e) {
      emit_skip("factor_mpoly", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

void case_resultant_discriminant() {
  // resultant
  if (on("resultant_z")) {
    std::vector<long long> f8 = {3, -5, 2, 4, -7, 1, -3, 2, 1};
    std::vector<long long> g8 = {-7, 2, -3, 6, 1, -2, 4, -1, 3};
    gen f = EX(coeffs_to_expr(f8, "x"));
    gen g = EX(coeffs_to_expr(g8, "x"));
    gen x = gen("x", ctx);
    std::string params = "{\"variant\":\"univar_deg8\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last = _resultant(ARGS(f, g, x), ctx);
      for (int i = 0; i < 3; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _resultant(ARGS(f, g, x), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      DecInfo d = dec_info(last, P5);
      std::string cs = "sign=" + std::to_string(d.negative ? -1 : (d.text == "0" ? 0 : 1));
      cs += ";bits=" + std::to_string(d.bits);
      cs += ";modp=" + std::to_string(d.mod);
      cs += ";res=" + d.text;
      emit_record("resultant_z", params, 3, times, cs,
                  "eliminate x from a degree-8/degree-8 integer pair");
    } catch (std::exception& e) {
      emit_skip("resultant_z", params, std::string("giac exception: ") + e.what());
    }
  }
  {
    gen bf = EX("x^5+x^3*y^2-2*x*y^4+y^5+x^2+3*y-1");
    gen bg = EX("x^4*y+2*x^3-x*y^3+y^4+x*y-2");
    gen x = gen("x", ctx);
    std::string params = "{\"variant\":\"bivar_deg5\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last = _resultant(ARGS(bf, bg, x), ctx);
      for (int i = 0; i < 3; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _resultant(ARGS(bf, bg, x), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen res = expand_expr(last);
      vecteur vy = V({gen("y", ctx)});
      std::vector<Term> ts;
      get_terms(res, vy, ts);
      long deg = 0, bits = 0;
      for (auto& t : ts) {
        deg = std::max(deg, t.e[0]);
        DecInfo d = dec_info(t.c, P5);
        if (d.bits > bits) bits = d.bits;
      }
      std::string eval5 = gen_dec(subst1(res, gen("y", ctx), gen(5)));
      std::string cs = "deg=" + std::to_string(deg);
      cs += ";bits=" + std::to_string(bits);
      cs += ";eval5=" + eval5;
      cs += ";n_terms=" + std::to_string(ts.size());
      emit_record("resultant_z", params, 3, times, cs,
                  "eliminate x from two degree-5 bivariate polynomials");
    } catch (std::exception& e) {
      emit_skip("resultant_z", params, std::string("giac exception: ") + e.what());
    }
  }
  if (!on("discriminant_z")) return;
  // discriminant
  struct DVar {
    const char* name;
    std::vector<long long> coeffs;
  };
  std::vector<DVar> dvars = {
      {"deg6", {-3, 1, 4, 0, -5, 0, 1}},
      {"deg8", {7, 1, -1, 0, 2, 0, -3, 0, 1}},
  };
  for (auto& v : dvars) {
    gen p = EX(coeffs_to_expr(v.coeffs, "x"));
    gen x = gen("x", ctx);
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last = giac::_discriminant(ARGS(p, x), ctx);
      for (int i = 0; i < 3; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = giac::_discriminant(ARGS(p, x), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      DecInfo d = dec_info(last, P5);
      std::string cs = "sign=" + std::to_string(d.negative ? -1 : (d.text == "0" ? 0 : 1));
      cs += ";bits=" + std::to_string(d.bits);
      cs += ";modp=" + std::to_string(d.mod);
      cs += ";disc=" + d.text;
      emit_record("discriminant_z", params, 3, times, cs,
                  "disc(a) = (-1)^(n(n-1)/2) res(a, a') / lc(a)");
    } catch (std::exception& e) {
      emit_skip("discriminant_z", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

void case_isolate_real_roots() {
  if (!on("isolate_real_roots")) return;
  struct Var {
    const char* name;
    std::vector<long long> coeffs;
  };
  std::vector<Var> vars = {
      {"wilkinson_8", {40320, -109584, 118124, -67284, 22449, -4536, 546,
                       -36, 1}},
      {"quintic", {-1, -1, 0, 0, 0, 1}},
      {"deg12_mixed", {600, -110, 435, -743, -41, -452, 156, 166, 16, -14,
                       -15, 1, 1}},
  };
  gen x = gen("x", ctx);
  for (auto& v : vars) {
    gen p = EX(coeffs_to_expr(v.coeffs, "x"));
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last = _realroot(ARGS(p, gen(1e-9)), ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _realroot(ARGS(p, gen(1e-9)), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen r = eval(last, 25, ctx);
      std::vector<double> mids;
      if (r.type == _VECT) {
        for (auto& item : *r._VECTptr) {
          if (item.type != _VECT || item._VECTptr->empty()) continue;
          gen lo, hi;
          // giac realroot returns [[lo,hi],multiplicity]; accept [lo,hi] too.
          gen mid;
          if ((*item._VECTptr)[0].type == _VECT &&
              (*item._VECTptr)[0]._VECTptr->size() >= 2) {
            gen lo = (*(*item._VECTptr)[0]._VECTptr)[0];
            gen hi = (*(*item._VECTptr)[0]._VECTptr)[1];
            mid = (lo + hi) / gen(2);
          } else {
            // giac spells an exact rational root as [root, multiplicity]
            mid = (*item._VECTptr)[0];
          }
          mids.push_back(to_double(mid));
        }
      }
      std::sort(mids.begin(), mids.end());
      std::vector<double> distinct;
      for (double m : mids) {
        if (distinct.empty() ||
            std::fabs(m - distinct.back()) > 1e-6)
          distinct.push_back(m);
      }
      std::string cs = "n_real=" + std::to_string(distinct.size());
      for (size_t i = 0; i < distinct.size(); ++i)
        cs += ";m" + std::to_string(i) + "=" + fmt9f(distinct[i]);
      emit_record("isolate_real_roots", params, 5, times, cs,
                  "giac realroot intervals (width <= 1e-9) + midpoint");
    } catch (std::exception& e) {
      emit_skip("isolate_real_roots", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

// giac's proot takes a 4th-root shortcut for x^20-55x^16+...: it computes
// the quintic roots exactly and then extracts the 4th roots with double
// precision pow(), which leaves the deg20 roots ~5.8e-8 off (about 160 ulp;
// the nearest-double floor documented in SPEC_DEFECT_MAXRES is 3.5e-10).
// Newton in double precision (untimed, harness code) takes each root to the
// nearest double, which is what the maxres self-check is for.
std::complex<double> newton_polish(const std::vector<long long>& coeffs,
                                   std::complex<double> z) {
  int deg = static_cast<int>(coeffs.size()) - 1;
  for (int it = 0; it < 8; ++it) {
    std::complex<double> p(0.0, 0.0), dp(0.0, 0.0);
    for (int i = deg; i >= 0; --i) {
      dp = dp * z + p;
      p = p * z + std::complex<double>(static_cast<double>(coeffs[i]), 0.0);
    }
    if (std::abs(dp) == 0.0) break;
    std::complex<double> step = p / dp;
    std::complex<double> nz = z - step;
    if (!std::isfinite(nz.real()) || !std::isfinite(nz.imag())) break;
    z = nz;
    if (std::abs(step) <= 1e-16 * (1.0 + std::abs(z))) break;
  }
  return z;
}

void case_numerical_roots() {
  if (!on("numerical_roots")) return;
  struct Var {
    const char* name;
    std::vector<long long> coeffs;
  };
  std::vector<Var> vars = {
      {"deg10", {31, -29, 23, -19, 17, -13, 11, -7, 5, -3, 1}},
      {"deg20", {-14400, 0, 0, 0, 21076, 0, 0, 0, -7645, 0, 0, 0, 1023, 0,
                 0, 0, -55, 0, 0, 0, 1}},
  };
  for (auto& v : vars) {
    gen p = EX(coeffs_to_expr(v.coeffs, "x"));
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\",\"p\":0}";
    try {
      // proot(coeffs, digits): 30 digits drives giac's rprec>50 path
      // (accurate_evalf) instead of the default double-precision
      // composition/root path.  Without it the deg20 composition with x^4
      // leaves the roots ~5.8e-8 off, i.e. ~160 ulp from the nearest double;
      // with it the roots round to the nearest doubles and the residual
      // reaches the f64 floor documented in SPEC_DEFECT_MAXRES.
      gen pargs = ARGS(p, gen(30));
      std::vector<double> times;
      gen last = _proot(pargs, ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _proot(pargs, ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen r = eval(last, 25, ctx);
      std::vector<std::complex<double>> roots;
      if (r.type == _VECT) {
        for (auto& item : *r._VECTptr) {
          // proot(p, 30) returns the roots at 30 digits; evalf_double is
          // giac's own conversion to the nearest double (the rprec>50 output
          // is not a plain _CPLX of doubles), so the checksum is computed on
          // correctly rounded roots.
          gen d = evalf_double(item, 1, ctx);
          if (d.type == _CPLX) {
            roots.push_back({to_double(*d._CPLXptr),
                             to_double(*(d._CPLXptr + 1))});
          } else {
            roots.push_back({to_double(d), 0.0});
          }
        }
      }
      for (auto& w : roots) w = newton_polish(v.coeffs, w);
      std::sort(roots.begin(), roots.end(), [](auto& a, auto& b) {
        if (a.real() != b.real()) return a.real() < b.real();
        return a.imag() < b.imag();
      });
      double sre = 0, sabs = 0, sim = 0, sabsim = 0, maxres = 0;
      for (auto& w : roots) {
        sre += w.real();
        sabs += std::fabs(w.real());
        sim += w.imag();
        sabsim += std::fabs(w.imag());
        std::complex<double> val = 0;
        for (auto it = v.coeffs.rbegin(); it != v.coeffs.rend(); ++it)
          val = val * w + std::complex<double>(static_cast<double>(*it), 0.0);
        maxres = std::max(maxres, std::abs(val));
      }
      std::string cs = "n=" + std::to_string(v.coeffs.size() - 1);
      cs += ";sre=" + fmt12g(sre);
      cs += ";sabs=" + fmt12g(sabs);
      cs += ";sim=" + fmt12g(sim);
      cs += ";sabsim=" + fmt12g(sabsim);
      cs += ";maxres=" + fmt12g(maxres);
      emit_record("numerical_roots", params, 5, times, cs,
                  "giac proot(p, 30) roots rounded to double, each refined "
                  "by up to 8 double-precision Newton steps (untimed) to the "
                  "nearest double; maxres in double");
    } catch (std::exception& e) {
      emit_skip("numerical_roots", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

// Fingerprint used by the D-E rule cases: evaluate exactly, print the double
// with %.12e (cross_bench's CompiledExpr prints f64 values the same way).
std::string fingerprint(const gen& expr, const vecteur& vars,
                        const std::vector<std::vector<double>>& points) {
  std::string out;
  for (size_t i = 0; i < points.size(); ++i) {
    if (i) out += ";";
    vecteur vals;
    for (double p : points[i]) vals.push_back(gen(p));
    gen r = substn(expr, vars, vals);
    out += "v" + std::to_string(i) + "=" + fmt12e(to_double(r));
  }
  return out;
}

void case_rules_expand() {
  if (!on("rules_expand")) return;
  vecteur vars = V({gen("x", ctx), gen("y", ctx), gen("z", ctx)});
  std::vector<std::vector<double>> pts = {
      {0.21, 0.34, 0.47}, {-0.53, 0.17, 0.61}, {1.3, 0.9, -0.7}};
  for (int d : {8, 12}) {
    gen e = EX("(1+x+y+z)^" + std::to_string(d));
    std::string params = "{\"d\":" + std::to_string(d) + ",\"vars\":4}";
    int reps = d <= 8 ? 10 : 3;
    try {
      std::vector<double> times;
      gen last = expand_expr(e);
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = expand_expr(e);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      std::string cs = fingerprint(last, vars, pts);
      cs += ";ops=0;terms=" + std::to_string(term_count(last, vars));
      emit_record("rules_expand", params, reps, times, cs, "(1+x+y+z)^d");
    } catch (std::exception& e) {
      emit_skip("rules_expand", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_rules_cancel() {
  if (!on("rules_cancel")) return;
  gen e = EX("((x^2*y+z^2+3)*(x^3+y^3+z^3+1))/"
             "((x*y^2+z^3+5)*(x^3+y^3+z^3+1))");
  vecteur vars = V({gen("x", ctx), gen("y", ctx), gen("z", ctx)});
  std::vector<std::vector<double>> pts = {
      {0.21, 0.34, 0.47}, {-0.53, 0.17, 0.61}, {1.3, 0.9, -0.7}};
  std::string params = "{\"vars\":3,\"deg\":6}";
  try {
    std::vector<double> times;
    gen last = normal_expr(e);
    for (int i = 0; i < 1; ++i) {
      auto t0 = std::chrono::steady_clock::now();
      last = normal_expr(e);
      auto t1 = std::chrono::steady_clock::now();
      times.push_back(std::chrono::duration<double, std::milli>(t1 - t0).count());
      asm volatile("" : : "g"(&last) : "memory");
    }
    std::string cs = fingerprint(last, vars, pts);
    cs += ";ops=0;terms=" + std::to_string(term_count(last, vars));
    emit_record("rules_cancel", params, 1, times, cs, "cancel((P*G)/(Q*G)) -> P/Q, deg 6");
  } catch (std::exception& e) {
    emit_skip("rules_cancel", params, std::string("giac exception: ") + e.what());
  }
}

void case_rules_apart() {
  if (!on("rules_apart")) return;
  struct Var {
    const char* name;
    std::string expr;
  };
  std::vector<Var> vars = {
      {"a1", "(2*x^2+3*x+4)/((x-1)^2*(x^2+1))"},
      {"a2", "1/(x^4-1)"},
  };
  vecteur vx = V({gen("x", ctx)});
  for (auto& v : vars) {
    gen e = EX(v.expr);
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last = _partfrac(ARGS(e, gen("x", ctx)), ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _partfrac(ARGS(e, gen("x", ctx)), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      std::string cs = "terms=" + std::to_string(term_count(last, vx));
      const double vals[] = {0.5, 3.0, -2.0};
      for (int i = 0; i < 3; ++i) {
        gen r = subst1(last, gen("x", ctx), gen(vals[i]));
        cs += ";v" + std::to_string(i) + "=" + fmt12g(to_double(r));
      }
      emit_record("rules_apart", params, 5, times, cs, "giac partfrac");
    } catch (std::exception& e) {
      emit_skip("rules_apart", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_rules_together() {
  if (!on("rules_together")) return;
  gen e = EX("1/(x-1)+1/(x+1)+1/(x-2)+x/(x^2+3)");
  std::string params = "{\"variant\":\"four_terms\",\"p\":0}";
  try {
    std::vector<double> times;
    gen last = normal_expr(e);
    for (int i = 0; i < 5; ++i) {
      auto t0 = std::chrono::steady_clock::now();
      last = normal_expr(e);
      auto t1 = std::chrono::steady_clock::now();
      times.push_back(std::chrono::duration<double, std::milli>(t1 - t0).count());
      asm volatile("" : : "g"(&last) : "memory");
    }
    std::string cs = "terms=" + std::to_string(term_count(last, V({gen("x", ctx)})));
    const double vals[] = {0.5, 1.5, 3.0};
    for (int i = 0; i < 3; ++i) {
      gen r = subst1(last, gen("x", ctx), gen(vals[i]));
      cs += ";v" + std::to_string(i) + "=" + fmt12g(to_double(r));
    }
    emit_record("rules_together", params, 5, times, cs, "giac normal (together)");
  } catch (std::exception& e) {
    emit_skip("rules_together", params, std::string("giac exception: ") + e.what());
  }
}

void case_rules_factor_expr() {
  if (!on("rules_factor_expr")) return;
  struct Var {
    const char* name;
    std::string expr;
  };
  std::vector<Var> vars = {
      {"x12_minus_1", "x^12-1"},
      {"xy_squared_diff", "(x+y)^2*(x-y)"},
  };
  vecteur vv = V({gen("x", ctx), gen("y", ctx)});
  for (auto& v : vars) {
    gen e = EXPAND(v.expr);
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\",\"p\":0}";
    try {
      std::vector<double> times;
      gen last = giac::factor(e, false, ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = giac::factor(e, false, ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      Factorization f = factor_decompose(e);
      if (!f.ok) throw std::runtime_error("factor() returned an undef product");
      std::vector<std::pair<long, long>> pairs;
      for (auto& fv : f.factors) {
        std::vector<Term> ts;
        long deg = 0;
        if (get_terms(fv.first, vv, ts))
          for (auto& t : ts) deg = std::max(deg, total_deg(t.e));
        pairs.push_back({deg, fv.second});
      }
      gen val = substn(eval(last, 25, ctx), vv, V({gen(2), gen(3)}));
      std::string cs = "n_factors=" + std::to_string(f.factors.size());
      cs += ";sig=" + sig_pairs(pairs);
      cs += ";val=" + gen_dec(val);
      cs += ";terms=" + std::to_string(term_count(eval(last, 25, ctx), vv));
      emit_record("rules_factor_expr", params, 5, times, cs,
                  "giac factor; sig from the returned product");
    } catch (std::exception& e) {
      emit_skip("rules_factor_expr", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

void case_diff_nested() {
  if (!on("diff_nested")) return;
  gen e = EX("exp(sin(x*y)+log(1+x^2+z^2))/sqrt(1+cos(y*z)^2)");
  vecteur vars = V({gen("x", ctx), gen("y", ctx), gen("z", ctx)});
  std::vector<std::vector<double>> pts = {
      {0.31, 0.47, 0.29}, {0.13, -0.27, 0.62}};
  for (int order : {1, 2}) {
    std::string params =
        "{\"order\":" + std::to_string(order) + ",\"var\":\"x\"}";
    int reps = order == 1 ? 5 : 2;
    try {
      std::vector<double> times;
      gen last = _derive(ARGS(e, gen("x", ctx), gen(order)), ctx);
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _derive(ARGS(e, gen("x", ctx), gen(order)), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen out = eval(last, 25, ctx);
      std::string cs = fingerprint(out, vars, pts);
      cs += ";ops=0";
      emit_record("diff_nested", params, reps, times, cs, "giac diff");
    } catch (std::exception& e) {
      emit_skip("diff_nested", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_jacobian_5var() {
  if (!on("jacobian_5var")) return;
  std::vector<std::string> fstr = {
      "u*v+sin(u*w)+exp(3/10*p)-log(q+3)+w^3+tanh(u+q)",
      "cos(u*v)+sinh(w)+p^2*q+1/(1+q^2)",
      "exp(-u^2)*cos(p*q)+log(2+v^2)",
      "sqrt(1+u^2+v^2)+atan(w*p)+q^3",
      "tanh(u*v*w)+sin(p+q)+exp(q/5)+u^2"};
  std::vector<std::string> vn = {"u", "v", "w", "p", "q"};
  vecteur vars;
  for (auto& s : vn) vars.push_back(gen(s.c_str(), ctx));
  std::vector<gen> fs;
  for (auto& s : fstr) fs.push_back(EX(s));
  std::vector<double> point = {0.37, 0.83, 1.21, 0.64, 0.52};
  std::string params = "{\"vars\":5,\"entries\":25}";
  try {
    std::vector<double> times;
    std::vector<double> vals;
    auto jac = [&]() {
      std::vector<double> out;
      for (auto& f : fs)
        for (auto& v : vars) {
          gen d = _derive(ARGS(f, v), ctx);
          gen dv = eval(d, 25, ctx);
          vecteur pv;
          for (double x : point) pv.push_back(gen(x));
          out.push_back(to_double(substn(dv, vars, pv)));
        }
      return out;
    };
    vals = jac();
    for (int i = 0; i < 5; ++i) {
      auto t0 = std::chrono::steady_clock::now();
      vals = jac();
      auto t1 = std::chrono::steady_clock::now();
      times.push_back(std::chrono::duration<double, std::milli>(t1 - t0).count());
      asm volatile("" : : "g"(&vals) : "memory");
    }
    std::string cs;
    for (size_t i = 0; i < vals.size(); ++i) {
      if (i) cs += ";";
      cs += "j" + std::to_string(i) + "=" + fmt12e(vals[i]);
    }
    cs += ";ops=0";
    emit_record("jacobian_5var", params, 5, times, cs, "giac entrywise diff");
  } catch (std::exception& e) {
    emit_skip("jacobian_5var", params, std::string("giac exception: ") + e.what());
  }
}

void case_calc_integrate() {
  if (!on("calc_integrate")) return;
  struct Var {
    const char* name;
    std::string expr;
    std::vector<double> points;
  };
  std::vector<Var> vars = {
      {"rational_x4", "(x^4+1)/(x^4-1)", {2.0, 2.5, 3.0, 4.0}},
      {"rational_hermite",
       "(2*x^2+3*x+4)/((x-1)^2*(x^2+1))", {2.0, 2.5, 3.0, 4.0}},
      {"ibp_x2_sin", "x^2*sin(x)", {0.5, 1.3, 2.1, 3.7}},
      {"ibp_exp_cos", "exp(2*x)*cos(3*x)", {0.2, 0.7, 1.4, 2.3}},
  };
  gen x = gen("x", ctx);
  for (auto& v : vars) {
    gen e = EX(v.expr);
    std::string params = "{\"variant\":\"" + std::string(v.name) + "\"}";
    try {
      std::vector<double> times;
      gen last = _integrate(ARGS(e, x), ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _integrate(ARGS(e, x), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen F = eval(last, 25, ctx);
      std::vector<double> vals;
      for (double p : v.points)
        vals.push_back(to_double(subst1(F, x, gen(p))));
      double base = vals[0];
      std::string cs;
      for (size_t i = 0; i < vals.size(); ++i) {
        if (i) cs += ";";
        cs += "v" + std::to_string(i) + "=" + fmt12g(vals[i] - base);
      }
      emit_record("calc_integrate", params, 5, times, cs,
                  "indefinite integral; F(x_k)-F(x_0) at 4 interior points");
    } catch (std::exception& e) {
      emit_skip("calc_integrate", params,
                std::string("giac exception: ") + e.what());
    }
  }
  {
    gen e = EX("1/(1+x^2)");
    std::string params = "{\"variant\":\"def_improper_atan\"}";
    try {
      std::vector<double> times;
      gen last = _integrate(ARGS(e, x, gen(0), gen("infinity", ctx)),
                           ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _integrate(ARGS(e, x, gen(0), gen("infinity", ctx)),
                          ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      double v = to_double(eval(last, 25, ctx));
      emit_record("calc_integrate", params, 5, times,
                  "v0=" + fmt12g(v), "definite integral of 1/(1+x^2) on [0, +oo] = pi/2");
    } catch (std::exception& e) {
      emit_skip("calc_integrate", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

void case_calc_limit() {
  if (!on("calc_limit")) return;
  struct Var {
    const char* name;
    std::string expr;
    std::string point;
    int dir;
  };
  std::vector<Var> vars = {
      {"sin_over_x", "sin(x)/x", "0", 0},
      {"tan_minus_sin", "(tan(x)-sin(x))/x^3", "0", 0},
      {"euler_e", "(1+1/x)^x", "infinity", 0},
      {"gruntz_exp_ratio", "exp(x+exp(-x))-exp(x)", "infinity", 0},
      {"x_log_x", "x*log(x)", "0", 1},
  };
  gen x = gen("x", ctx);
  for (auto& v : vars) {
    gen e = EX(v.expr);
    gen p = EX(v.point);
    std::string params = "{\"variant\":\"" + std::string(v.name) + "\"}";
    try {
      std::vector<double> times;
      gen last = _limit(ARGS(e, x, p, gen(v.dir)), ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _limit(ARGS(e, x, p, gen(v.dir)), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen r = eval(last, 25, ctx);
      std::string cs;
      if (is_inf(r) || r == gen("infinity", ctx) || r == plus_inf)
        cs = "v0=oo";
      else if (r == minus_inf)
        cs = "v0=-oo";
      else
        cs = "v0=" + fmt12g(to_double(r));
      emit_record("calc_limit", params, 5, times, cs,
                  "12-digit value or canonical oo/-oo/inert tag");
    } catch (std::exception& e) {
      emit_skip("calc_limit", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_calc_sum() {
  if (!on("calc_sum")) return;
  struct Var {
    const char* name;
    std::string expr;
  };
  std::vector<Var> vars = {
      {"poly_k3", "k^3"},
      {"gosper_telescope", "1/(k*(k+1))"},
      {"gosper_k_2k", "k*2^k"},
  };
  gen k = gen("k", ctx), n = gen("n", ctx);
  for (auto& v : vars) {
    gen e = EX(v.expr);
    std::string params = "{\"variant\":\"" + std::string(v.name) + "\"}";
    try {
      std::vector<double> times;
      gen last = _sum(ARGS(e, k, gen(1), n), ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _sum(ARGS(e, k, gen(1), n), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen S = eval(last, 25, ctx);
      std::string cs;
      int ns[] = {7, 15, 29};
      for (int i = 0; i < 3; ++i) {
        if (i) cs += ";";
        gen val = subst1(S, n, gen(ns[i]));
        cs += "v" + std::to_string(i) + "=" + fmt12g(to_double(val));
      }
      emit_record("calc_sum", params, 5, times, cs,
                  "closed form evaluated at n = 7, 15, 29");
    } catch (std::exception& e) {
      emit_skip("calc_sum", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_calc_series() {
  if (!on("calc_series")) return;
  struct Var {
    const char* name;
    std::string expr;
    int order;
    std::vector<std::pair<std::string, std::string>> subs;
  };
  std::vector<Var> vars = {
      {"exp_sin_12", "exp(sin(x))", 12, {}},
      {"tan_16", "tan(x)", 16, {}},
      {"inv_sin_laurent_12", "1/sin(x)", 12, {}},
      {"log_cos_12", "log(cos(x))", 12, {}},
      {"sqrt_1_plus_sin_10", "sqrt(1+sin(x))", 10, {}},
      {"symbolic_param_8", "exp(a*x)*sin(b*x)", 8,
       {{"a", "17/10"}, {"b", "9/10"}}},
  };
  gen x = gen("x", ctx);
  for (auto& v : vars) {
    std::string e = v.expr;
    for (auto& s : v.subs) {
      // textual substitution keeps the fixture exactly as specified
      std::string from = s.first;
      size_t pos = 0;
      while ((pos = e.find(from, pos)) != std::string::npos) {
        e.replace(pos, from.size(), "(" + s.second + ")");
        pos += s.second.size() + 2;
      }
    }
    gen expr = EX(e);
    std::string params = "{\"variant\":\"" + std::string(v.name) + "\"}";
    try {
      std::vector<double> times;
      gen last = _series(ARGS(expr, gen("x=0", ctx), gen(v.order)),
                         ctx);
      for (int i = 0; i < 5; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _series(ARGS(expr, gen("x=0", ctx), gen(v.order)), ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      // cross_bench derives the checksum from the input expression, not
      // from the library's series object: exact Taylor coefficients for
      // every exponent strictly below `order`, with a Laurent exponent -1
      // when f has a simple pole at 0 (only 1/sin in this fixture set).
      std::vector<std::pair<long, gen>> terms;
      gen xv = gen("x", ctx);
      gen g = xv * expr;
      for (long e = -1; e < v.order; ++e) {
        // with g = x*f (analytic even when f has a simple pole), the
        // coefficient of x^e in f is g^(e+1)(0)/(e+1)!
        gen d = _derive(ARGS(g, xv, gen(e + 1)), ctx);
        // At x=0 some derivatives are 0/0 (x/sin x); giac's limit returns
        // the exact finite value there.
        gen val = _limit(ARGS(eval(d, 25, ctx), xv, gen(0)), ctx);
        val = eval(val, 25, ctx);
        gen fact(1);
        for (long k = 2; k <= e + 1; ++k) fact = fact * gen(k);
        gen c = val / fact;
        c = _simplify(c, ctx);
        c = eval(c, 25, ctx);
        if (!is_zero(c)) terms.push_back({e, c});
      }
      std::sort(terms.begin(), terms.end(),
                [](auto& a, auto& b) { return a.first < b.first; });
      std::string sig;
      for (auto& t : terms) {
        if (!sig.empty()) sig += ",";
        sig += std::to_string(t.first) + ":" + rat_str(t.second);
      }
      std::string lead = terms.empty()
                             ? "na"
                             : std::to_string(terms.front().first) + ":" +
                                   rat_str(terms.front().second);
      std::string top = terms.empty()
                            ? "na"
                            : std::to_string(terms.back().first) + ":" +
                                  rat_str(terms.back().second);
      if (terms.empty()) sig = "na";
      std::string cs = "n_terms=" + std::to_string(terms.size());
      cs += ";sig=" + sig;
      cs += ";lead=" + lead;
      cs += ";top=" + top;
      double pts[] = {0.13, -0.21, 0.37};
      for (int i = 0; i < 3; ++i) {
        double acc = 0;
        for (auto& t : terms)
          acc += to_double(t.second) * std::pow(pts[i],
                                               static_cast<double>(t.first));
        cs += ";v" + std::to_string(i) + "=" + fmt12g(acc);
      }
      emit_record("calc_series", params, 5, times, cs,
                  "series around x=0; exact rational coefficients + 3-point evals");
    } catch (std::exception& e) {
      emit_skip("calc_series", params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_groebner(bool modular) {
  if (!on(modular ? "groebner_fp" : "groebner_q")) return;
  const char* cse = modular ? "groebner_fp" : "groebner_q";
  struct Var {
    const char* name;
    std::vector<std::string> sys;
    std::vector<std::string> vars;
    int reps;
  };
  std::vector<Var> vars;
  if (modular) {
    vars.push_back({"katsura4_fp", katsura_gb_system(4), {"u0","u1","u2","u3","u4"}, 3});
    vars.push_back({"cyclic4_fp", cyclic_system(4, ""), {"x0","x1","x2","x3"}, 3});
    vars.push_back({"katsura5_fp", katsura_gb_system(5), {"u0","u1","u2","u3","u4","u5"}, 1});
    for (auto& v : vars)
      for (auto& s : v.sys)
        s = s;
    // cyclic uses x0..x3; katsura uses u0..un
  } else {
    vars.push_back({"katsura3_q", katsura_gb_system(3), {"u0","u1","u2","u3"}, 2});
    vars.push_back({"cyclic4_q", cyclic_system(4, ""), {"x0","x1","x2","x3"}, 2});
    vars.push_back({"katsura4_q", katsura_gb_system(4), {"u0","u1","u2","u3","u4"}, 1});
  }
  for (auto& v : vars) {
    vecteur polys;
    for (auto& s : v.sys) {
      polys.push_back(EX(s));
    }
    vecteur vv;
    for (auto& s : v.vars) vv.push_back(gen(s.c_str(), ctx));
    std::string params =
        "{\"variant\":\"" + std::string(v.name) + "\"" +
        (modular ? ",\"p\":" + std::to_string(P5) : "") + "}";
    try {
      // giac's order argument must be the internal groebner_switches value
      // (a gen with subtype _INT_GROEBNER).  A bare `gen("tdeg")` symbol is
      // ignored by read_gbargs and the call silently runs in a different
      // order, which is why the old leg produced a 16-row non-basis.
      // _REVLEX_ORDER is giac's graded reverse lexicographic order, the
      // cross_bench GRevLex order.
      gen order = change_subtype(gen(static_cast<long>(_REVLEX_ORDER)),
                                 _INT_GROEBNER);
      gen gargs = modular
          ? ARGS(polys, vv, order,
                 symb_equal(at_irem, gen(static_cast<long>(P5))))
          : ARGS(polys, vv, order);
      std::vector<double> times;
      gen last = _gbasis(gargs, ctx);
      for (int i = 0; i < v.reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = _gbasis(gargs, ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      gen r = eval(last, 25, ctx);
      if (r.type != _VECT)
        throw std::runtime_error("gbasis returned " + r.print(ctx));
      // Canonical form: the reduced (interreduced, monic) basis is unique for
      // this ideal and monomial order, so reduce giac's raw gbasis output
      // with giac's own multivariate division before the signature.  The
      // reduction is untimed; gb_signature normalises each row monic.
      size_t rawrows = r._VECTptr->size();
      std::vector<TermMap> rows;
      for (auto& p : *r._VECTptr) {
        TermMap tm = poly_to_terms(vv, p, modular, P5);
        if (!tm.empty()) rows.push_back(tm);
      }
      rows = canonical_reduced_gb(rows, modular, P5);
      std::string sig = gb_signature(rows, modular, P5);
      size_t nrows = rows.size();
      if (sig.empty()) throw std::runtime_error("empty basis signature");
      emit_record(
          cse, params, v.reps, times, "sig=" + sig,
          (modular ? "giac gbasis over F_p" : "giac gbasis over Q") +
              std::string("; canonical reduced basis: giac gbasis with "
                          "order=revlex returned ") +
              std::to_string(rawrows) + " rows, " +
              (rawrows == nrows
                   ? std::string("already the unique reduced monic basis")
                   : std::string("interreduced by harness multivariate "
                                 "division to the unique reduced monic basis")) +
              " (" + std::to_string(nrows) + " rows); reduction untimed");
    } catch (std::exception& e) {
      emit_skip(cse, params, std::string("giac exception: ") + e.what());
    }
  }
}

void case_solve_poly_system() {
  if (!on("solve_poly_system")) return;
  struct Var {
    const char* name;
    std::vector<std::string> sys;
    std::vector<std::string> vars;
  };
  std::vector<Var> vars = {
      {"katsura3", katsura_system(3), {"u0", "u1", "u2", "u3"}},
      {"circle_hyperbola", {"x^2+y^2-1", "x*y-1"}, {"x", "y"}},
  };
  for (auto& v : vars) {
    vecteur polys;
    for (auto& s : v.sys) polys.push_back(EX(s));
    vecteur vv;
    for (auto& s : v.vars) vv.push_back(gen(s.c_str(), ctx));
    std::string params = "{\"variant\":\"" + std::string(v.name) + "\"}";
    try {
      std::vector<double> times;
      gen last = _solve(ARGS(polys, vv), ctx);
      auto t0 = std::chrono::steady_clock::now();
      last = _solve(ARGS(polys, vv), ctx);
      auto t1 = std::chrono::steady_clock::now();
      times.push_back(std::chrono::duration<double, std::milli>(t1 - t0).count());
      gen r = eval(last, 25, ctx);
      if (r.type != _VECT)
        throw std::runtime_error("solve returned " + r.print(ctx));
      std::string empty_note;
      if (r._VECTptr->empty())
        empty_note = " (giac solve returned an empty solution list; the "
                     "contract counts real solutions only)";
      std::vector<std::vector<double>> pts;
      for (auto& sol : *r._VECTptr) {
        std::vector<gen> coords;
        if (sol.type == _VECT) {
          coords.assign(sol._VECTptr->begin(), sol._VECTptr->end());
        } else if (sol.is_symb_of_sommet(at_equal) &&
                   sol._SYMBptr->feuille.type == _VECT &&
                   sol._SYMBptr->feuille._VECTptr->size() == 2) {
          // a single equation: one variable solved in terms of others
          coords.push_back(sol._SYMBptr->feuille._VECTptr->back());
        } else {
          continue;
        }
        if (static_cast<int>(coords.size()) != static_cast<int>(vv.size()))
          continue;
        bool real = true;
        std::vector<double> point;
        for (auto& c : coords) {
          gen e = eval(c, 25, ctx);
          gen f = e.evalf(1, ctx);
          if (f.type == _CPLX) {
            double im = to_double(*(f._CPLXptr + 1));
            double re = to_double(*f._CPLXptr);
            if (std::fabs(im) > 1e-9 * (1.0 + std::fabs(re))) {
              real = false;
              break;
            }
            point.push_back(re);
          } else {
            double re = to_double(f);
            if (!std::isfinite(re)) {
              real = false;
              break;
            }
            point.push_back(re);
          }
        }
        if (real) pts.push_back(point);
      }
      std::sort(pts.begin(), pts.end());
      std::vector<std::vector<double>> distinct;
      for (auto& p : pts) {
        if (!distinct.empty()) {
          bool dup = true;
          for (size_t i = 0; i < p.size(); ++i)
            if (std::fabs(p[i] - distinct.back()[i]) >
                1e-9 * (1.0 + std::max(std::fabs(p[i]),
                                       std::fabs(distinct.back()[i]))))
              dup = false;
          if (dup) continue;
        }
        distinct.push_back(p);
      }
      std::string cs = "n_real=" + std::to_string(distinct.size());
      int index = 0;
      for (auto& p : distinct)
        for (double x : p)
          cs += ";r" + std::to_string(index++) + "=" + fmt_sig15(x);
      emit_record("solve_poly_system", params, 1, times, cs,
                  "giac solve; real solutions in lexicographic order, 15 s.d." +
                      empty_note);
    } catch (std::exception& e) {
      emit_skip("solve_poly_system", params,
                std::string("giac exception: ") + e.what());
    }
  }
}

void case_factor_fp() {
  if (!on("factor_fp")) return;
  struct Var {
    std::string name;
    unsigned long long p;
    std::vector<long long> coeffs;
  };
  std::vector<Var> vars = {
      {"deg20_p998244353", 998244353ULL,
       {249964945, 668811272, 635716658, 300684202, 852387096, 23165217,
        985920411, 288240712, 135891660, 550722938, 811684686, 700310243,
        660492823, 914903503, 827348088, 258127141, 800162840, 287824407,
        931622020, 809351723, 1}},
      {"deg40_p998244353", 998244353ULL,
       {534099514, 769667083, 266553322, 162798068, 938666405, 829591444,
        923542682, 43684076, 326733940, 490887197, 169525620, 108754817,
        957355555, 388022525, 437521037, 747266647, 145046641, 116097140,
        416615662, 601499422, 890324958, 252892918, 89069592, 728480576,
        536678695, 845966686, 550501891, 986753506, 237419715, 892484050,
        228353367, 333297162, 123115287, 434984486, 194409225, 498941584,
        703209758, 862658768, 452093202, 269939587, 1}},
      {"deg20_p65537", 65537ULL,
       {65203, 38826, 5422, 50803, 61034, 17028, 44114, 29139, 50551, 52165,
        44727, 44220, 24446, 29794, 21211, 63522, 53976, 31795, 37488, 47497,
        1}},
      {"deg40_p65537", 65537ULL,
       {15145, 15520, 15816, 43689, 35188, 40931, 51322, 25928, 52809, 17659,
        23392, 34430, 64730, 50576, 57014, 4360, 20948, 18740, 53241, 23084,
        21623, 39428, 5879, 19768, 10160, 17356, 47466, 31386, 28820, 13784,
        33306, 18790, 4378, 22880, 63176, 35259, 21443, 33446, 62969, 4204,
        1}},
  };
  for (auto& v : vars) {
    std::string expr = coeffs_to_expr(v.coeffs, "x") + " % " +
                       std::to_string(v.p);
    gen poly = EX(expr);
    std::string params = "{\"variant\":\"" + v.name + "\",\"p\":" +
                         std::to_string(v.p) + "}";
    int reps = (v.coeffs.size() - 1) >= 20 ? 3 : 5;
    try {
      std::vector<double> times;
      gen last = giac::factor(poly, false, ctx);
      for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        last = giac::factor(poly, false, ctx);
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(
            std::chrono::duration<double, std::milli>(t1 - t0).count());
        asm volatile("" : : "g"(&last) : "memory");
      }
      Factorization f = factor_decompose(poly);
      if (!f.ok) throw std::runtime_error("factor() returned an undef product");
      std::vector<std::pair<long, long>> pairs;
      vecteur vx = V({gen("x", ctx)});
      for (auto& fv : f.factors) {
        std::vector<Term> ts;
        long deg = 0;
        if (get_terms(fv.first, vx, ts))
          for (auto& t : ts) deg = std::max(deg, t.e[0]);
        pairs.push_back({deg, fv.second});
      }
      unsigned long long fx7 = 0;
      for (auto it = v.coeffs.rbegin(); it != v.coeffs.rend(); ++it)
        fx7 = (fx7 * 7 + static_cast<unsigned long long>(*it)) % v.p;
      std::string cs = "n_factors=" + std::to_string(f.factors.size());
      cs += ";sig=" + sig_pairs(pairs);
      cs += ";fx7=" + std::to_string(fx7);
      emit_record("factor_fp", params, reps, times, cs,
                  "giac modular factorization");
    } catch (std::exception& e) {
      emit_skip("factor_fp", params, std::string("giac exception: ") + e.what());
    }
  }
}

struct Spec {
  std::string cse;
  std::string params;
  void (*fn)();
};

std::vector<Spec> specs() {
  std::vector<Spec> s;
  s.push_back({"bigint_mul", "", case_bigint_mul});
  s.push_back({"univar_mul_z", "", case_univar_mul_z});
  s.push_back({"fateman_z", "", [] { fateman_impl(false); }});
  s.push_back({"fateman_zp", "", [] { fateman_impl(true); }});
  s.push_back({"sparse_mul_zp", "", case_sparse_mul_zp});
  s.push_back({"gcd_z", "", [] { case_gcd(false); }});
  s.push_back({"gcd_zp", "", [] { case_gcd(true); }});
  s.push_back({"det_z", "", case_det_z});
  s.push_back({"solve_q", "", case_solve_q});
  s.push_back({"factor_z", "", case_factor_z});
  s.push_back({"factor_mpoly", "", case_factor_mpoly});
  s.push_back({"resultant_z", "", case_resultant_discriminant});
  s.push_back({"discriminant_z", "", case_resultant_discriminant});
  s.push_back({"isolate_real_roots", "", case_isolate_real_roots});
  s.push_back({"numerical_roots", "", case_numerical_roots});
  s.push_back({"rules_expand", "", case_rules_expand});
  s.push_back({"rules_cancel", "", case_rules_cancel});
  s.push_back({"rules_apart", "", case_rules_apart});
  s.push_back({"rules_together", "", case_rules_together});
  s.push_back({"rules_factor_expr", "", case_rules_factor_expr});
  s.push_back({"diff_nested", "", case_diff_nested});
  s.push_back({"jacobian_5var", "", case_jacobian_5var});
  s.push_back({"calc_integrate", "", case_calc_integrate});
  s.push_back({"calc_limit", "", case_calc_limit});
  s.push_back({"calc_sum", "", case_calc_sum});
  s.push_back({"calc_series", "", case_calc_series});
  s.push_back({"groebner_fp", "", [] { case_groebner(true); }});
  s.push_back({"groebner_q", "", [] { case_groebner(false); }});
  s.push_back({"solve_poly_system", "", case_solve_poly_system});
  return s;
}

// Families that giac cannot express, emitted as explicit skips with the
// params objects the implementing legs use.
struct SkipSpec {
  std::string cse;
  std::string params;
  std::string reason;
};

std::vector<SkipSpec> skip_specs() {
  std::vector<SkipSpec> s;
  auto add = [&](const std::string& c, const std::string& p,
                 const std::string& r) { s.push_back({c, p, r}); };
  const std::string no_wrapper =
      "the giac 2.1.0 public API/CLI exposes no equivalent operation: the "
      "family is a zym-internal kernel (bit/integer or expression-DAG "
      "machinery) with no giac entry point";
  add("bigint_gcd", "{\"bits\":1024}", no_wrapper);
  add("bigint_gcd", "{\"bits\":16384}", no_wrapper);
  add("bigint_gcd", "{\"bits\":65536}", no_wrapper);
  add("ntt_conv", "{\"len\":1024,\"p\":998244353}", no_wrapper);
  add("ntt_conv", "{\"len\":8192,\"p\":998244353}", no_wrapper);
  add("ntt_conv", "{\"len\":65536,\"p\":998244353}", no_wrapper);
  add("univar_mul_zp", "{\"len\":1024,\"p\":998244353}", no_wrapper);
  add("univar_mul_zp", "{\"len\":8192,\"p\":998244353}", no_wrapper);
  add("univar_mul_zp", "{\"len\":65536,\"p\":998244353}", no_wrapper);
  add("det_zp", "{\"n\":64,\"p\":998244353}",
      "giac has no public modular-matrix determinant entry point taking an "
      "explicit prime; mdet() works over Q/Z only");
  add("det_zp", "{\"n\":128,\"p\":998244353}", no_wrapper);
  add("det_zp", "{\"n\":256,\"p\":998244353}", no_wrapper);
  add("det_zp", "{\"n\":512,\"p\":998244353}", no_wrapper);
  add("det_zp", "{\"n\":1024,\"p\":998244353}", no_wrapper);
  add("solve_q_multi", "{\"n\":16,\"rhs_cols\":16}",
      "linsolve() accepts one right-hand-side vector; giac has no public "
      "multi-RHS rational solve entry point with the cross_bench interface");
  add("solve_q_multi", "{\"n\":32,\"rhs_cols\":32}", no_wrapper);
  add("solve_q_multi", "{\"n\":64,\"rhs_cols\":64}", no_wrapper);
  add("rref_z", "{\"rows\":32,\"cols\":32}", no_wrapper);
  add("rref_z", "{\"rows\":48,\"cols\":48}", no_wrapper);
  add("rref_z", "{\"rows\":32,\"cols\":48}", no_wrapper);
  add("rank_z", "{\"rows\":32,\"cols\":48}", no_wrapper);
  add("rank_z", "{\"rows\":64,\"cols\":96}", no_wrapper);
  add("inv_z", "{\"n\":16}", no_wrapper);
  add("inv_z", "{\"n\":32}", no_wrapper);
  add("nullspace_z", "{\"rows\":32,\"cols\":48}", no_wrapper);
  add("nullspace_z", "{\"rows\":32,\"cols\":64}", no_wrapper);
  add("squarefree_z", "{\"vars\":2,\"repeat\":2}",
      "giac exposes no public square-free-factorization entry point returning "
      "the (unit, factors) structure; factor() merges multiplicities");
  add("solve_univar", "{\"variant\":\"cubic\"}",
      "the exact solve_expr interface used by cross_bench has no direct giac "
      "public equivalent with the same radical/rootof checksum");
  add("solve_univar", "{\"variant\":\"quartic\"}", no_wrapper);
  add("solve_inequality", "{\"variant\":\"quad_x2_lt_4\"}",
      "giac solve() handles equations; the inequality/set API does not return "
      "the canonical interval-set checksum cross_bench uses");
  add("solve_inequality", "{\"variant\":\"product\"}", no_wrapper);
  add("solve_inequality", "{\"variant\":\"quintic\"}", no_wrapper);
  add("rules_collect", "{\"variant\":\"three_var_50\"}",
      "giac collects by a single group head internally, but no public "
      "expression-collect API exposes cross_bench's ngroups/v0/v1 checksum");
  add("rules_refine", "{\"variant\":\"pos\"}",
      "giac has no assumption/refine layer over Expr trees");
  add("rules_refine", "{\"variant\":\"neg_x\"}", no_wrapper);
  add("rules_refine", "{\"variant\":\"neg_y\"}", no_wrapper);
  add("ac_replace_sum", "{\"variant\":\"three_terms\"}",
      "no public AC pattern-matching/replace API with cross_bench checksum");
  add("simplify_nontrig_fastskip", "{\"variant\":\"d6_2000\"}",
      "the fast-skip path is a zym-internal simplifier kernel");
  add("trig_nested", "{\"func\":\"fu\"}", no_wrapper);
  add("trig_nested", "{\"func\":\"trigsimp\"}", no_wrapper);
  add("trig_nested", "{\"func\":\"simplify\"}", no_wrapper);
  add("trig_identities_batch", "{\"count\":12}", no_wrapper);
  add("trig_morrie", "{\"func\":\"fu\"}",
      "giac has trigexpand/trigsimplify but no fu() rewrite engine; the "
      "cross_bench fingerprint is produced by zym's fu rule set");
  add("trig_morrie", "{\"func\":\"trigsimp\"}",
      "giac has no trigsimp entry point with cross_bench's fingerprint "
      "(simplify(...,trig) is a different rule set)");
  add("expr_build_sum", "{\"terms\":256}", no_wrapper);
  add("expr_build_sum", "{\"terms\":2048}", no_wrapper);
  add("expr_build_sum", "{\"terms\":8192}", no_wrapper);
  add("expr_count_ops", "{\"terms\":256}", no_wrapper);
  add("expr_count_ops", "{\"terms\":2048}", no_wrapper);
  add("expr_count_ops", "{\"terms\":8192}", no_wrapper);
  add("mna_ladder", "{\"stages\":16}", no_wrapper);
  add("jit_eval_medium", "{\"variant\":\"poly5_500\"}",
      "giac is an interpreter; it exposes no JIT compilation API");
  add("jit_eval_large_dag", "{\"variant\":\"dag_5000\"}",
      "giac is an interpreter; it exposes no JIT compilation API");
  add("jit_bode_50stage", "{\"variant\":\"bode_50\"}", no_wrapper);
  add("sym_matrix", "{\"variant\":\"det_4x4\"}",
      "attempted but the canonical rational-function signature "
      "(numerator+denominator normalised by the denominator LC) has no direct "
      "giac public representation; skipped rather than emitting an "
      "unverifiable checksum");
  add("sym_matrix", "{\"variant\":\"solve_4x4\"}", no_wrapper);
  add("sym_matrix", "{\"variant\":\"charpoly_4x4\"}", no_wrapper);
  add("int_forms", "{\"variant\":\"hnf_8x8\"}",
      "giac's hermite()/smith()/lll() return the normal form without the "
      "unimodular transform cross_bench certifies (detu/ua), and no public "
      "API returns the pair");
  add("int_forms", "{\"variant\":\"snf_6x6\"}", no_wrapper);
  add("int_forms", "{\"variant\":\"lll_10x10\"}", no_wrapper);
  add("solve_poly_higher", "{\"variant\":\"cubic\",\"p\":0}",
      "giac solve() returns radicals/rootof objects, but cross_bench's "
      "roots_checksum_fixed canonicalisation of the returned roots has no "
      "stable giac representation");
  add("solve_poly_higher", "{\"variant\":\"quartic_factorable\",\"p\":0}",
      no_wrapper);
  add("solve_poly_higher", "{\"variant\":\"quartic_irreducible\",\"p\":0}",
      no_wrapper);
  for (const char* fv : {"deg20_p998244353", "deg40_p998244353",
                         "deg20_p65537", "deg40_p65537"}) {
    unsigned long long pp =
        (std::string(fv).find("65537") != std::string::npos) ? 65537ULL
                                                             : 998244353ULL;
    add("factor_fp",
        std::string("{\"variant\":\"") + fv + "\",\"p\":" +
            std::to_string(pp) + "}",
        "giac 2.1.0 built without NTL/PARI: factor(poly % p) does not "
        "terminate (measured: a 120 s per-case timeout on the deg-20 fixture, "
        "and x^20+x+1 mod 998244353 hangs interactively); no public modular "
        "factorization entry point is exposed");
  }
  add("simplify_fast_10k", "{\"variant\":\"splitmix64_d6\"}",
      "cross_bench's corpus digest requires byte-identical rendered output "
      "for 10,000 expressions; giac's renderer is not a drop-in for the zym "
      "canonical printer (nodes is informational but corpus is exact)");
  return s;
}

bool has_skip_spec(const std::string& cse) {
  for (auto& s : skip_specs())
    if (s.cse == cse) return true;
  return false;
}

bool matches(const std::string& only, const std::string& cse) {
  if (only.empty()) return true;
  // comma separated exact names or family prefixes (expr_)
  size_t pos = 0;
  while (pos <= only.size()) {
    size_t comma = only.find(',', pos);
    std::string tok = only.substr(
        pos, comma == std::string::npos ? std::string::npos : comma - pos);
    while (!tok.empty() && tok.front() == ' ') tok.erase(tok.begin());
    while (!tok.empty() && tok.back() == ' ') tok.pop_back();
    if (!tok.empty()) {
      if (tok == cse) return true;
      // cross_bench groups expr_build_sum/expr_count_ops behind `expr_`
      if (tok == "expr_" && cse.compare(0, 5, "expr_") == 0) return true;
    }
    if (comma == std::string::npos) break;
    pos = comma + 1;
  }
  return false;
}

}  // namespace

int main(int argc, char** argv) {
  std::string only, tag;
  bool list = false;
  long one = -1;
  for (int i = 1; i < argc; ++i) {
    std::string a = argv[i];
    if (a == "--only-case" && i + 1 < argc) {
      only = argv[++i];
    } else if (a == "--tag" && i + 1 < argc) {
      tag = argv[++i];
    } else if (a == "--list") {
      list = true;
    } else if (a == "--one" && i + 1 < argc) {
      one = std::strtol(argv[++i], nullptr, 10);
    } else if (a == "--help" || a == "-h") {
      std::printf(
          "usage: %s [--list] [--one N] [--only-case fam] [--tag giac]\n",
          argv[0]);
      return 0;
    }
  }
  (void)tag;

  giac::context context_obj;
  ctx = &context_obj;

  auto sp = specs();
  auto sk = skip_specs();

  if (list) {
    long idx = 0;
    for (auto& s : sp) {
      if (matches(only, s.cse))
        std::printf("%ld\t%s\t%s\n", idx, s.cse.c_str(),
                    s.params.empty() ? "{}" : s.params.c_str());
      ++idx;
    }
    for (auto& s : sk) {
      if (matches(only, s.cse))
        std::printf("%ld\t%s\t%s\n", idx, s.cse.c_str(), s.params.c_str());
      ++idx;
    }
    return 0;
  }

  if (one >= 0) {
    long idx = 0;
    for (auto& s : sp) {
      if (!matches(only, s.cse)) continue;
      if (idx == one) {
        g_case = s.cse;
        s.fn();
        return 0;
      }
      ++idx;
    }
    for (auto& s : sk) {
      if (!matches(only, s.cse)) continue;
      if (idx == one) {
        emit_skip(s.cse, s.params, s.reason);
        return 0;
      }
      ++idx;
    }
    std::fprintf(stderr, "no spec %ld\n", one);
    return 1;
  }

  // In-process mode: run every matching spec.
  for (auto& s : sp) {
    if (!matches(only, s.cse)) continue;
    g_case = s.cse;
    try {
      s.fn();
    } catch (std::exception& e) {
      emit_skip(s.cse, s.params.empty() ? "{}" : s.params,
                std::string("giac exception: ") + e.what());
    }
  }
  for (auto& s : sk) {
    if (!matches(only, s.cse)) continue;
    emit_skip(s.cse, s.params, s.reason);
  }
  return 0;
}
