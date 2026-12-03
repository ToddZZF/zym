//! Dulmage–Mendelsohn decomposition for sparse equation systems.
//!
//! The incidence graph is bipartite: one side for equations, one for
//! unknowns, with an edge whenever an unknown occurs in an equation. A
//! maximum-cardinality matching (Hopcroft–Karp, iterative BFS/DFS) partitions
//! the graph into under-constrained, over-constrained and well-constrained
//! parts. Tarjan's SCC algorithm (also iterative) then refines the
//! well-constrained core into the finest block-triangular order, so blocks can
//! be solved front-to-back with pure forward substitution.
//!
//! Every routine is explicit-stack: a 1000-equation operating point system
//! must never overflow the native or the wasm stack.

use std::collections::VecDeque;

/// Result of the Dulmage–Mendelsohn decomposition.
#[derive(Clone, Debug, Default)]
pub struct DmDecomposition {
    /// Matched `(equation, variable)` pairs in original index space.
    pub pairs: Vec<(usize, usize)>,
    /// Fine blocks as ordered indices into [`DmDecomposition::pairs`]. The
    /// order is dependency-first: solving block `B_i` only needs the values
    /// produced by blocks `B_0..B_i`.
    pub blocks: Vec<Vec<usize>>,
    /// Variables reachable from an unmatched variable (under-constrained).
    pub under_vars: Vec<usize>,
    /// Equations reachable from an unmatched variable (under-constrained).
    pub under_eqs: Vec<usize>,
    /// Equations reachable from an unmatched equation (over-constrained).
    pub over_eqs: Vec<usize>,
    /// Variables reachable from an unmatched equation (over-constrained).
    pub over_vars: Vec<usize>,
}

impl DmDecomposition {
    pub fn is_well_constrained(&self) -> bool {
        self.under_vars.is_empty() && self.over_eqs.is_empty()
    }

    /// Largest block size in the fine decomposition.
    pub fn max_block(&self) -> usize {
        self.blocks.iter().map(|b| b.len()).max().unwrap_or(0)
    }
}

/// Maximum-cardinality bipartite matching via Hopcroft–Karp.
///
/// `match_eq[e]` is the variable matched to equation `e`, and `match_var[v]`
/// is the equation matched to variable `v`. Both are `None` when unmatched.
pub fn maximum_matching(
    incidence: &[Vec<usize>],
    n_vars: usize,
) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
    let n_eq = incidence.len();
    let mut match_eq = vec![None; n_eq];
    let mut match_var = vec![None; n_vars];
    let mut dist = vec![0usize; n_eq];
    let mut edge_pos = vec![0usize; n_eq];
    let mut queue: VecDeque<usize> = VecDeque::new();
    // Infinite layer marker for the BFS (larger than any reachable layer).
    let inf = usize::MAX / 2;

    loop {
        // BFS layers from every free equation.
        for d in dist.iter_mut() {
            *d = inf;
        }
        queue.clear();
        for e in 0..n_eq {
            if match_eq[e].is_none() {
                dist[e] = 0;
                queue.push_back(e);
            }
        }
        let mut found_free = false;
        while let Some(e) = queue.pop_front() {
            for &v in &incidence[e] {
                if let Some(next) = match_var[v] {
                    if dist[next] == inf {
                        dist[next] = dist[e] + 1;
                        queue.push_back(next);
                    }
                } else {
                    found_free = true;
                }
            }
        }
        if !found_free {
            break;
        }

        // Iterative DFS along the layered graph.
        for d in edge_pos.iter_mut() {
            *d = 0;
        }
        for start in 0..n_eq {
            if match_eq[start].is_some() {
                continue;
            }
            // Path entries are (equation, variable chosen from it).
            let mut path: Vec<(usize, usize)> = Vec::new();
            let mut stack: Vec<usize> = vec![start];
            while let Some(&e) = stack.last() {
                if edge_pos[e] < incidence[e].len() {
                    let v = incidence[e][edge_pos[e]];
                    edge_pos[e] += 1;
                    match match_var[v] {
                        None => {
                            path.push((e, v));
                            // Augment: every layer takes its chosen variable;
                            // the previously matched child moves on to its own
                            // choice one level below.
                            for &(pe, pv) in &path {
                                match_eq[pe] = Some(pv);
                                match_var[pv] = Some(pe);
                            }
                            path.clear();
                            stack.clear();
                        }
                        Some(next) => {
                            if dist[next] == dist[e] + 1 {
                                path.push((e, v));
                                stack.push(next);
                            }
                        }
                    }
                } else {
                    dist[e] = inf;
                    stack.pop();
                    path.pop();
                }
            }
        }
    }
    (match_eq, match_var)
}

/// Alternating reachability used by the coarse DM partition.
///
/// `from_vars` starts from unmatched variables and alternates
/// variable -> (all incident equations) -> matched variable. The other
/// direction starts from unmatched equations and alternates
/// equation -> variable -> matched equation.
fn alternating_reach(
    incidence: &[Vec<usize>],
    match_eq: &[Option<usize>],
    match_var: &[Option<usize>],
    roots: impl IntoIterator<Item = usize>,
    from_vars: bool,
    n_vars: usize,
) -> (Vec<usize>, Vec<usize>) {
    let n_eq = incidence.len();
    let mut eq_seen = vec![false; n_eq];
    let mut var_seen = vec![false; n_vars];
    // Reverse incidence: variable -> equations containing it.
    let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); n_vars];
    for (e, vars) in incidence.iter().enumerate() {
        for &v in vars {
            reverse[v].push(e);
        }
    }
    let mut eq_queue: VecDeque<usize> = VecDeque::new();
    let mut var_queue: VecDeque<usize> = VecDeque::new();
    if from_vars {
        for v in roots {
            if v < n_vars && !var_seen[v] {
                var_seen[v] = true;
                var_queue.push_back(v);
            }
        }
    } else {
        for e in roots {
            if e < n_eq && !eq_seen[e] {
                eq_seen[e] = true;
                eq_queue.push_back(e);
            }
        }
    }
    loop {
        if let Some(v) = var_queue.pop_front() {
            if from_vars {
                // Non-matching edge variable -> every incident equation.
                for &e in &reverse[v] {
                    if !eq_seen[e] {
                        eq_seen[e] = true;
                        eq_queue.push_back(e);
                    }
                }
            } else if let Some(e) = match_var[v] {
                // Matching edge variable -> its matched equation.
                if !eq_seen[e] {
                    eq_seen[e] = true;
                    eq_queue.push_back(e);
                }
            }
            continue;
        }
        let Some(e) = eq_queue.pop_front() else {
            break;
        };
        if from_vars {
            // Matching edge equation -> its matched variable.
            if let Some(v) = match_eq[e] {
                if !var_seen[v] {
                    var_seen[v] = true;
                    var_queue.push_back(v);
                }
            }
        } else {
            // Non-matching edge equation -> every incident variable.
            for &v in &incidence[e] {
                if !var_seen[v] {
                    var_seen[v] = true;
                    var_queue.push_back(v);
                }
            }
        }
    }
    let eqs = (0..n_eq).filter(|&e| eq_seen[e]).collect();
    let vars = (0..n_vars).filter(|&v| var_seen[v]).collect();
    (eqs, vars)
}

/// Iterative Tarjan SCC. Returns components in reverse topological order of
/// the condensation, i.e. a component is emitted before every component that
/// depends on it.
fn strongly_connected(graph: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = graph.len();
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    let mut call: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut next_index = 0usize;

    for start in 0..n {
        if index[start] != usize::MAX {
            continue;
        }
        index[start] = next_index;
        low[start] = next_index;
        next_index += 1;
        stack.push(start);
        on_stack[start] = true;
        call.push((start, 0));
        while !call.is_empty() {
            let (v, edge) = *call.last().expect("non-empty call stack");
            if edge < graph[v].len() {
                call.last_mut().expect("non-empty").1 += 1;
                let w = graph[v][edge];
                if index[w] == usize::MAX {
                    index[w] = next_index;
                    low[w] = next_index;
                    next_index += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    call.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(parent, _)) = call.last() {
                    low[parent] = low[parent].min(low[v]);
                }
                if low[v] == index[v] {
                    let mut component = Vec::new();
                    loop {
                        let w = stack.pop().expect("SCC stack matches call stack");
                        on_stack[w] = false;
                        component.push(w);
                        if w == v {
                            break;
                        }
                    }
                    component.sort_unstable();
                    out.push(component);
                }
            }
        }
    }
    out
}

/// Decomposes `incidence[e]` (the variables occurring in equation `e`) into
/// fine, dependency-ordered blocks.
pub fn decompose(incidence: &[Vec<usize>], n_vars: usize) -> DmDecomposition {
    let n_eq = incidence.len();
    let (match_eq, match_var) = maximum_matching(incidence, n_vars);
    let unmatched_vars: Vec<usize> = (0..n_vars).filter(|&v| match_var[v].is_none()).collect();
    let unmatched_eqs: Vec<usize> = (0..n_eq).filter(|&e| match_eq[e].is_none()).collect();
    let (under_eqs, under_vars) = alternating_reach(
        incidence,
        &match_eq,
        &match_var,
        unmatched_vars,
        true,
        n_vars,
    );
    let (over_eqs, over_vars) = alternating_reach(
        incidence,
        &match_eq,
        &match_var,
        unmatched_eqs,
        false,
        n_vars,
    );
    let mut under_eq_flag = vec![false; n_eq];
    for &e in &under_eqs {
        under_eq_flag[e] = true;
    }
    let mut over_eq_flag = vec![false; n_eq];
    for &e in &over_eqs {
        over_eq_flag[e] = true;
    }
    let mut under_var_flag = vec![false; n_vars];
    for &v in &under_vars {
        under_var_flag[v] = true;
    }
    let mut over_var_flag = vec![false; n_vars];
    for &v in &over_vars {
        over_var_flag[v] = true;
    }

    // Well-constrained matched pairs, in equation order.
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut pair_of_eq = vec![None; n_eq];
    for e in 0..n_eq {
        if under_eq_flag[e] || over_eq_flag[e] {
            continue;
        }
        let Some(v) = match_eq[e] else { continue };
        if under_var_flag[v] || over_var_flag[v] {
            continue;
        }
        pair_of_eq[e] = Some(pairs.len());
        pairs.push((e, v));
    }
    // Pair-level dependency graph: pair i needs pair j when equation e_i
    // contains variable v_j.
    let mut pair_of_var = vec![None; n_vars];
    for (i, &(_, v)) in pairs.iter().enumerate() {
        pair_of_var[v] = Some(i);
    }
    let mut graph: Vec<Vec<usize>> = vec![Vec::new(); pairs.len()];
    for (i, &(e, _)) in pairs.iter().enumerate() {
        for &v in &incidence[e] {
            if let Some(j) = pair_of_var[v] {
                if j != i && !graph[i].contains(&j) {
                    graph[i].push(j);
                }
            }
        }
        graph[i].sort_unstable();
    }
    let blocks = strongly_connected(&graph);
    DmDecomposition {
        pairs,
        blocks,
        under_vars,
        under_eqs,
        over_eqs,
        over_vars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangular_chain_has_singleton_blocks_in_dependency_order() {
        // e0: v0          e1: v0 + v1          e2: v1 + v2
        let incidence = vec![vec![0], vec![0, 1], vec![1, 2]];
        let dm = decompose(&incidence, 3);
        assert!(dm.is_well_constrained());
        assert_eq!(dm.blocks.len(), 3);
        for block in &dm.blocks {
            assert_eq!(block.len(), 1);
        }
        // e0 solves v0 alone, e1 then v1, e2 then v2.
        let order: Vec<usize> = dm.blocks.iter().map(|b| dm.pairs[b[0]].1).collect();
        assert_eq!(order, vec![0, 1, 2]);
    }

    #[test]
    fn two_by_two_cycle_is_one_block() {
        // e0: v0 + v1, e1: v0 + v1 -> a coupled 2x2 block.
        let incidence = vec![vec![0, 1], vec![0, 1]];
        let dm = decompose(&incidence, 2);
        assert!(dm.is_well_constrained());
        assert_eq!(dm.blocks.len(), 1);
        assert_eq!(dm.blocks[0].len(), 2);
    }

    #[test]
    fn under_and_over_constrained_parts_are_reported() {
        // Two equations on v0, and v1/v2 with no equation.
        let incidence = vec![vec![0], vec![0]];
        let dm = decompose(&incidence, 3);
        assert_eq!(dm.under_vars, vec![1, 2]);
        assert_eq!(dm.over_eqs, vec![0, 1]);
        assert!(dm.pairs.is_empty());
    }

    #[test]
    fn large_path_is_iterative() {
        // 20k equations on a path: recursive Tarjan/HK would overflow.
        let n = 20_000usize;
        let mut incidence = Vec::with_capacity(n);
        for e in 0..n {
            if e + 1 < n {
                incidence.push(vec![e, e + 1]);
            } else {
                incidence.push(vec![e]);
            }
        }
        let dm = decompose(&incidence, n);
        assert_eq!(dm.pairs.len(), n);
        assert!(dm.blocks.iter().all(|b| b.len() == 1));
    }
}
