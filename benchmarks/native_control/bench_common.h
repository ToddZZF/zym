// Shared timing/JSON helpers for the native C++ control drivers.
#pragma once

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <iomanip>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

struct Lcg {
    uint64_t s;
    explicit Lcg(uint64_t seed) : s(seed) {}
    uint64_t next() {
        s = s * 6364136223846793005ULL + 1442695040888963407ULL;
        return s;
    }
};

inline std::vector<int64_t> dense_matrix(int n, uint64_t seed, bool dominant) {
    Lcg rng(seed);
    std::vector<int64_t> vals;
    vals.reserve(n * n);
    for (int i = 0; i < n; ++i) {
        for (int j = 0; j < n; ++j) {
            vals.push_back(static_cast<int64_t>((rng.next() >> 33) % 101) - 50);
        }
        if (dominant) vals[i * n + i] = 10000 + i;
    }
    return vals;
}

inline std::vector<int64_t> matrix_rect(int rows, int cols, uint64_t seed, bool dominant) {
    Lcg rng(seed);
    std::vector<int64_t> vals;
    vals.reserve(rows * cols);
    for (int i = 0; i < rows; ++i) {
        for (int j = 0; j < cols; ++j) {
            vals.push_back(static_cast<int64_t>((rng.next() >> 33) % 101) - 50);
        }
        if (dominant && i < cols) vals[i * cols + i] = 10000 + i;
    }
    return vals;
}

inline std::vector<int64_t> rhs_matrix(int rows, int cols, uint64_t seed) {
    Lcg rng(seed);
    std::vector<int64_t> vals;
    vals.reserve(rows * cols);
    for (int i = 0; i < rows; ++i) {
        for (int j = 0; j < cols; ++j) {
            vals.push_back(static_cast<int64_t>((rng.next() >> 34) % 37) - 18);
        }
    }
    return vals;
}

inline std::string univar_expr(int length, int mult, int add) {
    std::ostringstream out;
    for (int i = 0; i < length; ++i) {
        int c = ((i * mult + add) % 201 + 201) % 201 - 100;
        if (i == 0) {
            out << c;
        } else if (c >= 0) {
            out << "+" << c << "*x^" << i;
        } else {
            out << c << "*x^" << i;
        }
    }
    return out.str();
}

template <class F, class C>
void report(const std::string &lib, const std::string &case_name,
            const std::string &params, int reps, int warmups, F f, C checksum,
            const std::string &note) {
    for (int i = 0; i < warmups; ++i) {
        auto r = f();
        (void)r;
    }
    std::vector<double> times;
    times.reserve(reps);
    for (int i = 0; i < reps; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        auto r = f();
        auto t1 = std::chrono::steady_clock::now();
        times.push_back(std::chrono::duration<double, std::milli>(t1 - t0).count());
        if (i + 1 == reps) {
            std::string ck = checksum(r);
            std::sort(times.begin(), times.end());
            double med = times[times.size() / 2];
            std::cout << "{\"lib\":\"" << lib << "\",\"case\":\"" << case_name
                      << "\",\"params\":" << params << ",\"reps\":" << reps
                      << ",\"min_ms\":" << std::fixed << std::setprecision(6) << times.front()
                      << ",\"median_ms\":" << med
                      << ",\"max_ms\":" << times.back()
                      << ",\"checksum\":\"" << ck << "\",\"note\":\"" << note
                      << "\"}" << std::endl;
        }
    }
}

