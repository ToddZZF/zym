//! Compact integer-node netlists, the full linear / small-signal element set,
//! and reusable subcircuit templates.
//!
//! `NodeId(0)` is always GND. Elements reference nodes and auxiliary branch
//! currents by integer index, so stamping never touches the expression arena
//! unless the caller explicitly asks for the symbolic tier.

use std::collections::HashMap;

use zym_core::{ExprId, SymbolId};

use crate::CircuitError;

/// Ground node. Always index 0.
pub const GND: NodeId = NodeId(0);

/// An integer node index (`0` = GND).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// An auxiliary branch-current unknown (inductor / voltage source / VCVS /
/// CCVS / ideal op-amp output).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BranchId(pub u32);

/// One element value.
///
/// `Numeric` and `Rational` are Arena-free and drive the semi-symbolic and
/// compiled AC tiers. `Sym` / `Expr` select the full-symbolic tier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ElemValue {
    /// A finite `f64`; exact tiers rationalize it with a bounded denominator.
    Numeric(f64),
    /// An exact rational. The denominator is normalized positive.
    Rational(i64, i64),
    /// A symbol (component parameter or excitation).
    Sym(SymbolId),
    /// An arbitrary existing expression (e.g. `gm*R_L`).
    Expr(ExprId),
}

impl ElemValue {
    pub fn numeric(v: f64) -> Self {
        Self::Numeric(v)
    }

    pub fn rational(num: i64, den: i64) -> Self {
        if den == 0 {
            return Self::Rational(0, 1);
        }
        let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
        let g = gcd_i64(num, den);
        Self::Rational(num / g, den / g)
    }

    /// The value as `f64` when it is numeric.
    pub fn to_f64(&self) -> Option<f64> {
        match self {
            Self::Numeric(v) => Some(*v),
            Self::Rational(n, d) => Some(*n as f64 / *d as f64),
            _ => None,
        }
    }

    /// The value as a normalized exact ratio when it is representable.
    pub fn exact_ratio(&self) -> Option<(i128, i128)> {
        match self {
            Self::Rational(n, d) => Some((*n as i128, *d as i128)),
            Self::Numeric(v) => rationalize_f64(*v),
            _ => None,
        }
    }

    pub fn is_symbolic(&self) -> bool {
        matches!(self, Self::Sym(_) | Self::Expr(_))
    }
}

impl From<f64> for ElemValue {
    fn from(v: f64) -> Self {
        Self::Numeric(v)
    }
}

impl From<i64> for ElemValue {
    fn from(v: i64) -> Self {
        Self::Rational(v, 1)
    }
}

impl From<(i64, i64)> for ElemValue {
    fn from((n, d): (i64, i64)) -> Self {
        Self::rational(n, d)
    }
}

impl From<SymbolId> for ElemValue {
    fn from(s: SymbolId) -> Self {
        Self::Sym(s)
    }
}

impl From<ExprId> for ElemValue {
    fn from(e: ExprId) -> Self {
        Self::Expr(e)
    }
}

fn gcd_i64(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.unsigned_abs() as u64, b.unsigned_abs() as u64);
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1) as i64
}

/// Exact rational approximation of a finite `f64` with denominator at most
/// `1e9` (continued fractions). Returns `None` for non-finite values.
pub fn rationalize_f64(v: f64) -> Option<(i128, i128)> {
    if !v.is_finite() {
        return None;
    }
    if v == 0.0 {
        return Some((0, 1));
    }
    let sign = if v < 0.0 { -1i128 } else { 1i128 };
    let x = v.abs();
    let max_den = 1_000_000_000i128;
    // Continued-fraction convergents.
    let mut p0 = 0i128;
    let mut q0 = 1i128;
    let mut p1 = 1i128;
    let mut q1 = 0i128;
    let mut frac = x;
    for _ in 0..64 {
        let a = frac.floor();
        if !a.is_finite() || a > i64::MAX as f64 {
            break;
        }
        let ai = a as i128;
        let p2 = ai.saturating_mul(p1).saturating_add(p0);
        let q2 = ai.saturating_mul(q1).saturating_add(q0);
        if q2 > max_den || q2 <= 0 {
            break;
        }
        p0 = p1;
        q0 = q1;
        p1 = p2;
        q1 = q2;
        let rem = frac - a;
        if rem.abs() < 1e-18 {
            break;
        }
        frac = 1.0 / rem;
    }
    if q1 == 0 {
        return None;
    }
    Some((sign * p1, q1))
}

/// One circuit element.
#[derive(Clone, Debug)]
pub enum Element {
    /// `R` between `p` and `n`, stamped as conductance `1/R`.
    Resistor {
        p: NodeId,
        n: NodeId,
        val: ElemValue,
    },
    /// Explicit conductance `G`.
    Conductance {
        p: NodeId,
        n: NodeId,
        val: ElemValue,
    },
    /// Capacitor, admittance `s*C`.
    Capacitor {
        p: NodeId,
        n: NodeId,
        val: ElemValue,
    },
    /// Inductor with an auxiliary current unknown:
    /// `V_p - V_n - s*L*I = 0`.
    Inductor {
        p: NodeId,
        n: NodeId,
        val: ElemValue,
        branch: BranchId,
    },
    /// Voltage-controlled current source
    /// `I_out_p -> out_n = gm*(V_ctrl_p - V_ctrl_n)`.
    Vccs {
        out_p: NodeId,
        out_n: NodeId,
        ctrl_p: NodeId,
        ctrl_n: NodeId,
        val: ElemValue,
    },
    /// Voltage-controlled voltage source with an auxiliary output current.
    Vcvs {
        out_p: NodeId,
        out_n: NodeId,
        ctrl_p: NodeId,
        ctrl_n: NodeId,
        val: ElemValue,
        branch: BranchId,
    },
    /// Current-controlled current source sensing `sense`.
    Cccs {
        out_p: NodeId,
        out_n: NodeId,
        sense: BranchId,
        val: ElemValue,
    },
    /// Current-controlled voltage source sensing `sense`.
    Ccvs {
        out_p: NodeId,
        out_n: NodeId,
        sense: BranchId,
        val: ElemValue,
        branch: BranchId,
    },
    /// Ideal op-amp / nullor: `V_in_p - V_in_n = 0`, unknown output current.
    IdealOpAmp {
        in_p: NodeId,
        in_n: NodeId,
        out: NodeId,
        branch: BranchId,
    },
    /// Independent voltage source with an auxiliary branch current.
    Vsrc {
        p: NodeId,
        n: NodeId,
        val: ElemValue,
        branch: BranchId,
    },
    /// Independent current source pushing current from `n` to `p` internally.
    Isrc {
        p: NodeId,
        n: NodeId,
        val: ElemValue,
    },
}

impl Element {
    /// The auxiliary branch this element creates, if any.
    pub fn branch(&self) -> Option<BranchId> {
        match self {
            Self::Inductor { branch, .. }
            | Self::Vcvs { branch, .. }
            | Self::Ccvs { branch, .. }
            | Self::IdealOpAmp { branch, .. }
            | Self::Vsrc { branch, .. } => Some(*branch),
            _ => None,
        }
    }

    pub fn value(&self) -> ElemValue {
        match self {
            Self::Resistor { val, .. }
            | Self::Conductance { val, .. }
            | Self::Capacitor { val, .. }
            | Self::Inductor { val, .. }
            | Self::Vccs { val, .. }
            | Self::Vcvs { val, .. }
            | Self::Cccs { val, .. }
            | Self::Ccvs { val, .. }
            | Self::Vsrc { val, .. }
            | Self::Isrc { val, .. } => *val,
            Self::IdealOpAmp { .. } => ElemValue::Rational(0, 1),
        }
    }

    pub fn value_mut(&mut self) -> Option<&mut ElemValue> {
        match self {
            Self::Resistor { val, .. }
            | Self::Conductance { val, .. }
            | Self::Capacitor { val, .. }
            | Self::Inductor { val, .. }
            | Self::Vccs { val, .. }
            | Self::Vcvs { val, .. }
            | Self::Cccs { val, .. }
            | Self::Ccvs { val, .. }
            | Self::Vsrc { val, .. }
            | Self::Isrc { val, .. } => Some(val),
            Self::IdealOpAmp { .. } => None,
        }
    }

    pub fn set_value(&mut self, value: ElemValue) -> bool {
        match self.value_mut() {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }

    /// Whether this is an independent excitation source.
    pub fn is_excitation(&self) -> bool {
        matches!(self, Self::Vsrc { .. } | Self::Isrc { .. })
    }

    fn remap_nodes(&mut self, mut node: impl FnMut(NodeId) -> NodeId) {
        fn m(node: &mut NodeId, f: &mut impl FnMut(NodeId) -> NodeId) {
            *node = f(*node);
        }
        match self {
            Self::Resistor { p, n, .. }
            | Self::Conductance { p, n, .. }
            | Self::Capacitor { p, n, .. }
            | Self::Inductor { p, n, .. }
            | Self::Vsrc { p, n, .. }
            | Self::Isrc { p, n, .. } => {
                m(p, &mut node);
                m(n, &mut node);
            }
            Self::Vccs {
                out_p,
                out_n,
                ctrl_p,
                ctrl_n,
                ..
            }
            | Self::Vcvs {
                out_p,
                out_n,
                ctrl_p,
                ctrl_n,
                ..
            } => {
                m(out_p, &mut node);
                m(out_n, &mut node);
                m(ctrl_p, &mut node);
                m(ctrl_n, &mut node);
            }
            Self::Cccs { out_p, out_n, .. } | Self::Ccvs { out_p, out_n, .. } => {
                m(out_p, &mut node);
                m(out_n, &mut node);
            }
            Self::IdealOpAmp {
                in_p, in_n, out, ..
            } => {
                m(in_p, &mut node);
                m(in_n, &mut node);
                m(out, &mut node);
            }
        }
    }

    fn remap_branches(&mut self, mut branch: impl FnMut(BranchId) -> BranchId) {
        match self {
            Self::Ccvs {
                branch: b, sense, ..
            } => {
                *b = branch(*b);
                *sense = branch(*sense);
            }
            Self::Inductor { branch: b, .. }
            | Self::Vcvs { branch: b, .. }
            | Self::IdealOpAmp { branch: b, .. }
            | Self::Vsrc { branch: b, .. } => *b = branch(*b),
            Self::Cccs { sense, .. } => *sense = branch(*sense),
            _ => {}
        }
    }
}

/// A flat netlist with integer node and branch indices.
#[derive(Clone, Debug, Default)]
pub struct Netlist {
    /// Number of nodes including GND (`>= 1`).
    node_count: u32,
    branch_count: u32,
    elements: Vec<Element>,
    names: HashMap<String, NodeId>,
}

impl Netlist {
    pub fn new() -> Self {
        Self {
            node_count: 1,
            branch_count: 0,
            elements: Vec::new(),
            names: HashMap::new(),
        }
    }

    /// Creates (or looks up) a named node. `"0"` / `"gnd"` map to [`GND`].
    pub fn node(&mut self, name: &str) -> NodeId {
        if name == "0" || name.eq_ignore_ascii_case("gnd") {
            return GND;
        }
        if let Some(&id) = self.names.get(name) {
            return id;
        }
        let id = self.add_node();
        self.names.insert(name.to_string(), id);
        id
    }

    /// Adds an anonymous node.
    pub fn add_node(&mut self) -> NodeId {
        let id = NodeId(self.node_count);
        self.node_count += 1;
        id
    }

    pub fn node_by_name(&self, name: &str) -> Option<NodeId> {
        if name == "0" || name.eq_ignore_ascii_case("gnd") {
            Some(GND)
        } else {
            self.names.get(name).copied()
        }
    }

    pub fn nodes(&self) -> u32 {
        self.node_count
    }

    pub fn branches(&self) -> u32 {
        self.branch_count
    }

    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    pub fn elements_mut(&mut self) -> &mut [Element] {
        &mut self.elements
    }

    pub fn element(&self, index: usize) -> Option<&Element> {
        self.elements.get(index)
    }

    /// Number of MNA unknowns: non-ground node voltages + branch currents.
    pub fn unknowns(&self) -> usize {
        (self.node_count as usize - 1) + self.branch_count as usize
    }

    /// MNA row/column of a node voltage (`None` for GND).
    pub fn node_unknown(&self, node: NodeId) -> Option<usize> {
        if node.0 == 0 {
            None
        } else {
            Some(node.0 as usize - 1)
        }
    }

    /// MNA row/column of an auxiliary branch current.
    pub fn branch_unknown(&self, branch: BranchId) -> usize {
        (self.node_count as usize - 1) + branch.0 as usize
    }

    fn new_branch(&mut self) -> BranchId {
        let b = BranchId(self.branch_count);
        self.branch_count += 1;
        b
    }

    /// Applies `values[i]` to element `i` when it has a value slot.
    pub fn apply_values(&mut self, values: &[f64]) -> Result<(), CircuitError> {
        if values.len() > self.elements.len() {
            return Err(CircuitError::Shape(format!(
                "{} values for {} elements",
                values.len(),
                self.elements.len()
            )));
        }
        for (element, &value) in self.elements.iter_mut().zip(values.iter()) {
            element.set_value(ElemValue::Numeric(value));
        }
        Ok(())
    }

    /// Applies exact rational values element-wise.
    pub fn apply_rational_values(&mut self, values: &[(i64, i64)]) -> Result<(), CircuitError> {
        if values.len() > self.elements.len() {
            return Err(CircuitError::Shape(format!(
                "{} values for {} elements",
                values.len(),
                self.elements.len()
            )));
        }
        for (element, &(n, d)) in self.elements.iter_mut().zip(values.iter()) {
            element.set_value(ElemValue::rational(n, d));
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Builder methods (return the new element index)
    // ------------------------------------------------------------------

    pub fn add_resistor(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.push(Element::Resistor {
            p,
            n,
            val: val.into(),
        })
    }

    pub fn add_conductance(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.push(Element::Conductance {
            p,
            n,
            val: val.into(),
        })
    }

    pub fn add_capacitor(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.push(Element::Capacitor {
            p,
            n,
            val: val.into(),
        })
    }

    pub fn add_inductor(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        let branch = self.new_branch();
        self.push(Element::Inductor {
            p,
            n,
            val: val.into(),
            branch,
        })
    }

    pub fn add_vccs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        ctrl_p: NodeId,
        ctrl_n: NodeId,
        val: impl Into<ElemValue>,
    ) -> usize {
        self.push(Element::Vccs {
            out_p,
            out_n,
            ctrl_p,
            ctrl_n,
            val: val.into(),
        })
    }

    pub fn add_vcvs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        ctrl_p: NodeId,
        ctrl_n: NodeId,
        val: impl Into<ElemValue>,
    ) -> usize {
        let branch = self.new_branch();
        self.push(Element::Vcvs {
            out_p,
            out_n,
            ctrl_p,
            ctrl_n,
            val: val.into(),
            branch,
        })
    }

    /// Adds a CCCS sensing the auxiliary branch created by `sense_element`.
    pub fn add_cccs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        sense_element: usize,
        val: impl Into<ElemValue>,
    ) -> Result<usize, CircuitError> {
        let sense = self
            .elements
            .get(sense_element)
            .and_then(Element::branch)
            .ok_or_else(|| {
                CircuitError::Shape(format!(
                    "element {sense_element} has no auxiliary branch to sense"
                ))
            })?;
        Ok(self.push(Element::Cccs {
            out_p,
            out_n,
            sense,
            val: val.into(),
        }))
    }

    /// Adds a CCVS sensing the auxiliary branch created by `sense_element`.
    pub fn add_ccvs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        sense_element: usize,
        val: impl Into<ElemValue>,
    ) -> Result<usize, CircuitError> {
        let sense = self
            .elements
            .get(sense_element)
            .and_then(Element::branch)
            .ok_or_else(|| {
                CircuitError::Shape(format!(
                    "element {sense_element} has no auxiliary branch to sense"
                ))
            })?;
        let branch = self.new_branch();
        Ok(self.push(Element::Ccvs {
            out_p,
            out_n,
            sense,
            val: val.into(),
            branch,
        }))
    }

    pub fn add_opamp(&mut self, in_p: NodeId, in_n: NodeId, out: NodeId) -> usize {
        let branch = self.new_branch();
        self.push(Element::IdealOpAmp {
            in_p,
            in_n,
            out,
            branch,
        })
    }

    pub fn add_vsrc(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        let branch = self.new_branch();
        self.push(Element::Vsrc {
            p,
            n,
            val: val.into(),
            branch,
        })
    }

    pub fn add_isrc(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.push(Element::Isrc {
            p,
            n,
            val: val.into(),
        })
    }

    fn push(&mut self, element: Element) -> usize {
        let index = self.elements.len();
        self.elements.push(element);
        index
    }

    // ------------------------------------------------------------------
    // Hierarchical instantiation
    // ------------------------------------------------------------------

    /// Flattens `sub` into this netlist.
    ///
    /// `port_map[i]` is the caller node bound to the subcircuit's local port
    /// `i`. Internal nodes are allocated contiguously; `overrides` replaces the
    /// value of the subcircuit element at that index. Returns the index of the
    /// first appended element.
    pub fn instantiate(
        &mut self,
        sub: &Subcircuit,
        port_map: &[NodeId],
        overrides: &[(usize, ElemValue)],
    ) -> Result<usize, CircuitError> {
        let ports = sub.ports.len();
        if ports == 0 {
            return Err(CircuitError::Shape(
                "subcircuit needs at least one port".to_string(),
            ));
        }
        if port_map.len() != ports {
            return Err(CircuitError::Shape(format!(
                "subcircuit has {ports} ports, got {} mapping entries",
                port_map.len()
            )));
        }
        let local_nodes = sub.net.node_count;
        if (local_nodes as usize) < ports {
            return Err(CircuitError::Shape(
                "subcircuit node count is smaller than its port list".to_string(),
            ));
        }
        let node_base = self.node_count;
        let branch_base = self.branch_count;
        let internal = local_nodes as usize - ports;
        let first = self.elements.len();
        for (local_index, mut element) in sub.net.elements.iter().cloned().enumerate() {
            element.remap_nodes(|node| {
                let idx = node.0 as usize;
                if idx < ports {
                    port_map[idx]
                } else {
                    NodeId(node_base + (idx - ports) as u32)
                }
            });
            element.remap_branches(|branch| BranchId(branch.0 + branch_base));
            if let Some((_, value)) = overrides
                .iter()
                .find(|(index, _)| *index == local_index)
                .copied()
            {
                element.set_value(value);
            }
            self.elements.push(element);
        }
        self.node_count += internal as u32;
        self.branch_count += sub.net.branch_count;
        Ok(first)
    }
}

/// A reusable subcircuit template.
///
/// Local nodes `0..ports.len()` are ports; local nodes above that are internal.
/// Branch ids are local and remapped on every instantiation.
#[derive(Clone, Debug, Default)]
pub struct Subcircuit {
    pub ports: Vec<NodeId>,
    /// The flattened template body. Its local node ids are template-local.
    pub net: Netlist,
}

impl Subcircuit {
    /// Creates a template with `port_count` local ports (`0..port_count`).
    pub fn new(port_count: usize) -> Self {
        let mut net = Netlist::new();
        net.node_count = port_count.max(1) as u32;
        Self {
            ports: (0..port_count as u32).map(NodeId).collect(),
            net,
        }
    }

    pub fn ports(&self) -> &[NodeId] {
        &self.ports
    }

    pub fn internal_nodes(&self) -> u32 {
        self.net.node_count - self.ports.len() as u32
    }

    pub fn elements(&self) -> &[Element] {
        &self.net.elements
    }

    pub fn add_internal_node(&mut self) -> NodeId {
        self.net.add_node()
    }

    pub fn add_resistor(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.net.add_resistor(p, n, val)
    }

    pub fn add_conductance(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.net.add_conductance(p, n, val)
    }

    pub fn add_capacitor(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.net.add_capacitor(p, n, val)
    }

    pub fn add_inductor(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.net.add_inductor(p, n, val)
    }

    pub fn add_vccs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        ctrl_p: NodeId,
        ctrl_n: NodeId,
        val: impl Into<ElemValue>,
    ) -> usize {
        self.net.add_vccs(out_p, out_n, ctrl_p, ctrl_n, val)
    }

    pub fn add_vcvs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        ctrl_p: NodeId,
        ctrl_n: NodeId,
        val: impl Into<ElemValue>,
    ) -> usize {
        self.net.add_vcvs(out_p, out_n, ctrl_p, ctrl_n, val)
    }

    pub fn add_opamp(&mut self, in_p: NodeId, in_n: NodeId, out: NodeId) -> usize {
        self.net.add_opamp(in_p, in_n, out)
    }

    pub fn add_vsrc(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.net.add_vsrc(p, n, val)
    }

    pub fn add_isrc(&mut self, p: NodeId, n: NodeId, val: impl Into<ElemValue>) -> usize {
        self.net.add_isrc(p, n, val)
    }

    pub fn add_cccs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        sense_element: usize,
        val: impl Into<ElemValue>,
    ) -> Result<usize, CircuitError> {
        self.net.add_cccs(out_p, out_n, sense_element, val)
    }

    pub fn add_ccvs(
        &mut self,
        out_p: NodeId,
        out_n: NodeId,
        sense_element: usize,
        val: impl Into<ElemValue>,
    ) -> Result<usize, CircuitError> {
        self.net.add_ccvs(out_p, out_n, sense_element, val)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rationalize_common_values() {
        assert_eq!(rationalize_f64(0.5), Some((1, 2)));
        assert_eq!(rationalize_f64(-2.0), Some((-2, 1)));
        assert_eq!(rationalize_f64(1e-3), Some((1, 1000)));
        assert!(rationalize_f64(f64::NAN).is_none());
    }

    #[test]
    fn instantiate_remaps_nodes_and_branches() {
        let mut sub = Subcircuit::new(2);
        let mid = sub.add_internal_node();
        sub.add_resistor(NodeId(0), mid, 1i64);
        sub.add_capacitor(mid, NodeId(1), 2i64);
        sub.add_vsrc(NodeId(1), mid, 3i64);

        let mut net = Netlist::new();
        let a = net.node("a");
        let b = net.node("b");
        assert_eq!(sub.internal_nodes(), 1);
        let first = net.instantiate(&sub, &[a, b], &[]).unwrap();
        assert_eq!(first, 0);
        assert_eq!(net.nodes(), 1 + 2 + 1); // GND + ports + internal
        assert_eq!(net.branches(), 1);
        match &net.elements()[2] {
            Element::Vsrc { p, n, branch, .. } => {
                assert_eq!(*p, b);
                assert_eq!(*branch, BranchId(0));
                assert_eq!(*n, NodeId(3));
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
