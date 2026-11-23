//! Concurrent symbol registration through a shared `&Arena`.

use std::collections::HashSet;

use rayon::prelude::*;
use zym_core::{Arena, SymbolAttributes, SymbolId};

const THREADS: usize = 8;
const SHARED: usize = 64;
const DISTINCT: usize = 64;

#[test]
fn concurrent_symbol_registration_is_consistent() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(THREADS)
        .build()
        .expect("rayon pool");
    let arena = Arena::new(8);

    let shared_names: Vec<String> = (0..SHARED).map(|i| format!("shared_{i}")).collect();
    let shared_ref: &[String] = &shared_names;

    let results: Vec<Vec<SymbolId>> = pool.install(|| {
        (0..THREADS)
            .into_par_iter()
            .map(|t| {
                let mut ids = Vec::with_capacity(SHARED + DISTINCT + 1);
                // Overlapping registrations: every thread races on the same
                // names, including the same attribute mask.
                for name in shared_ref {
                    ids.push(arena.symbol(name));
                }
                ids.push(arena.symbol_with_attrs("fixed_attr", SymbolAttributes::SYMMETRIC));
                // Distinct registrations interleave with the shared ones.
                for i in 0..DISTINCT {
                    ids.push(arena.symbol(&format!("thread_{t}_sym_{i}")));
                }
                ids
            })
            .collect()
    });

    // Every thread agreed on the shared ids, and the records are fully
    // published (name and attributes match).
    let expected_len = SHARED + 1 + THREADS * DISTINCT;
    assert_eq!(arena.symbols.len(), expected_len);
    for (k, name) in shared_names.iter().enumerate() {
        let id = results[0][k];
        for per_thread in &results {
            assert_eq!(per_thread[k], id, "shared symbol split across threads");
        }
        assert_eq!(arena.symbols.name(id), name);
        assert_eq!(arena.symbols.hash64(id), arena.symbols.get(id).hash64);
    }

    // Attribute-carrying registrations also agree.
    let attr_id = results[0][SHARED];
    for per_thread in &results {
        assert_eq!(per_thread[SHARED], attr_id);
    }
    assert_eq!(
        arena.symbols.get(attr_id).attrs,
        SymbolAttributes::SYMMETRIC
    );

    // Distinct names got distinct ids and can be read back without races.
    let mut seen: HashSet<u32> = HashSet::with_capacity(THREADS * DISTINCT);
    for (t, per_thread) in results.iter().enumerate() {
        for i in 0..DISTINCT {
            let id = per_thread[SHARED + 1 + i];
            assert!(seen.insert(id.0), "symbol id allocated twice");
            assert_eq!(
                arena.symbols.name(id),
                format!("thread_{t}_sym_{i}"),
                "record body was not published before the id"
            );
        }
    }

    // Idempotent after the race.
    for (k, name) in shared_names.iter().enumerate() {
        assert_eq!(arena.symbol(name), results[0][k]);
    }
    assert_eq!(
        arena.symbol_with_attrs("fixed_attr", SymbolAttributes::SYMMETRIC),
        attr_id
    );
}

#[test]
fn concurrent_custom_function_interning_shares_symbols() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .expect("rayon pool");
    let arena = Arena::new(4);
    let ids: Vec<SymbolId> = pool.install(|| {
        (0..64)
            .into_par_iter()
            .map(|i| {
                let name = format!("f_{}", i % 8);
                let sym = arena.symbol(&name);
                // Interning a custom function reads the symbol table through
                // `&self` while other threads register new symbols.
                arena.intern_custom_fun(zym_core::RegionKind::Base, sym, &[]);
                sym
            })
            .collect()
    });
    assert_eq!(arena.symbols.len(), 8);
    for (i, &id) in ids.iter().enumerate() {
        assert_eq!(id, ids[i % 8]);
        assert_eq!(arena.symbols.name(id), format!("f_{}", i % 8));
    }
}
