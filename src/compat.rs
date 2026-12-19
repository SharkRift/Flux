// SPDX-License-Identifier: BSD-3-Clause
//! The explicit compatibility matrix.
//!
//! A compat edge is a *directed* translation from one personality's ABI to
//! another. Typical pairs from the design brief:
//!
//! - BSD -> Linux   (linuxulator-style ABI translation)
//! - Linux -> Windows (Wine-style Win32 translation)
//! - Linux -> Darwin  (Darling-style Mach/Dyld translation)
//! - BSD -> Darwin    (Darling ported onto the BSD personality)
//! - Windows -> Darwin, Darwin -> Windows (cross-shim, weakest)
//!
//! Two rules are enforced here, not merely documented:
//!
//! 1. **Fidelity composes multiplicatively.** A route through N edges keeps
//!    only the product of their fidelities. Three 0.7 hops keep 0.343.
//! 2. **A closed target's shim runs in userspace.** It is never admitted to
//!    the ring0 primitive set (see `glue.rs`).

use crate::personality::Personality;

/// Where a compatibility layer executes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    /// Native personality server: its own address space, direct syscalls.
    Native,
    /// Userspace translation shim (Wine, Darling, linuxulator userspace side).
    Userspace,
    /// Full guest VM — strongest isolation, highest cost.
    VirtualMachine,
}

impl Domain {
    pub fn label(self) -> &'static str {
        match self {
            Domain::Native => "native",
            Domain::Userspace => "userspace",
            Domain::VirtualMachine => "vm",
        }
    }
    pub fn is_ring0(self) -> bool {
        // No compat layer ever runs in ring0. Kept as an explicit predicate so
        // the gate in glue.rs can assert it rather than assume it.
        false
    }
}

/// A directed compatibility edge from one ABI to another.
#[derive(Clone, Copy, Debug)]
pub struct CompatEdge {
    pub from: Personality,
    pub to: Personality,
    /// Fidelity in basis points: 10000 = perfect, 7000 = 70%.
    pub fidelity_bp: u16,
    pub domain: Domain,
    pub mechanism: &'static str,
    /// Whether the translation source is real graftable code or a hand shim.
    pub grafted: bool,
}

impl CompatEdge {
    pub fn new(
        from: Personality,
        to: Personality,
        fidelity_bp: u16,
        domain: Domain,
        mechanism: &'static str,
        grafted: bool,
    ) -> Self {
        Self {
            from,
            to,
            fidelity_bp,
            domain,
            mechanism,
            grafted,
        }
    }

    pub fn fidelity_percent(self) -> u16 {
        self.fidelity_bp / 100
    }

    /// A grafted edge must point at a personality with legal source.
    pub fn lawful(self) -> bool {
        !self.grafted || self.to.source_class().may_graft_source()
    }
}

/// The compatibility matrix: a set of directed edges plus a selection of which
/// personalities are enabled.
#[derive(Clone, Debug, Default)]
pub struct CompatMatrix {
    edges: Vec<CompatEdge>,
}

impl CompatMatrix {
    pub fn new() -> Self {
        Self { edges: Vec::new() }
    }

    pub fn add(&mut self, edge: CompatEdge) -> Result<(), &'static str> {
        if edge.from == edge.to {
            return Err("self-edge");
        }
        if !(1..=10000).contains(&edge.fidelity_bp) {
            return Err("fidelity out of range");
        }
        if !edge.lawful() {
            return Err("grafted edge targets a personality without legal source");
        }
        if self
            .edges
            .iter()
            .any(|e| e.from == edge.from && e.to == edge.to)
        {
            return Err("duplicate edge");
        }
        self.edges.push(edge);
        Ok(())
    }

    pub fn edges(&self) -> &[CompatEdge] {
        &self.edges
    }

    pub fn edge(&self, from: Personality, to: Personality) -> Option<&CompatEdge> {
        self.edges.iter().find(|e| e.from == from && e.to == to)
    }

    /// Direct edges only — the cheap, high-fidelity path.
    pub fn direct(&self, from: Personality, to: Personality) -> Option<&CompatEdge> {
        self.edge(from, to)
    }
}

/// A composed route: the hops taken and the surviving fidelity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub hops: Vec<Personality>,
    pub fidelity_bp: u16,
    pub domains: Vec<Domain>,
    pub mechanisms: Vec<&'static str>,
}

impl Route {
    pub fn hop_count(&self) -> usize {
        self.hops.len().saturating_sub(1)
    }

    pub fn fidelity_percent(&self) -> u16 {
        self.fidelity_bp / 100
    }

    /// A route is lossy below the production threshold.
    pub fn is_lossy(&self, threshold_bp: u16) -> bool {
        self.fidelity_bp < threshold_bp
    }

    /// Every leg of the route stays outside ring0.
    pub fn stays_outside_ring0(&self) -> bool {
        self.domains.iter().all(|d| !d.is_ring0())
    }

    pub fn label(&self) -> String {
        self.hops
            .iter()
            .map(|p| p.id())
            .collect::<Vec<_>>()
            .join("->")
    }
}

/// Compose two fidelities with integer arithmetic (basis points).
///
/// `(a/10000) * (b/10000)` expressed in basis points, flooring at 1 so a
/// chain never silently claims zero fidelity.
pub fn compose_bp(a: u16, b: u16) -> u16 {
    let product = (a as u64) * (b as u64) / 10000;
    product.clamp(1, 10000) as u16
}

/// Enumerate simple (cycle-free) routes from `from` to `to`, then return the
/// highest-fidelity one. Ties break toward fewer hops, then lexical label.
pub fn best_route(matrix: &CompatMatrix, from: Personality, to: Personality) -> Option<Route> {
    if from == to {
        return Some(Route {
            hops: vec![from],
            fidelity_bp: 10000,
            domains: Vec::new(),
            mechanisms: Vec::new(),
        });
    }

    struct Walk<'a> {
        matrix: &'a CompatMatrix,
        goal: Personality,
        seen: [bool; 5],
        hops: Vec<Personality>,
        domains: Vec<Domain>,
        mechanisms: Vec<&'static str>,
        best: Option<Route>,
    }

    impl Walk<'_> {
        fn step(&mut self, at: Personality, fidelity: u16) {
            for edge in self.matrix.edges() {
                if edge.from != at || self.seen[edge.to as usize] {
                    continue;
                }
                self.seen[edge.to as usize] = true;
                self.hops.push(edge.to);
                self.domains.push(edge.domain);
                self.mechanisms.push(edge.mechanism);
                let next = compose_bp(fidelity, edge.fidelity_bp);

                if edge.to == self.goal {
                    let candidate = Route {
                        hops: self.hops.clone(),
                        fidelity_bp: next,
                        domains: self.domains.clone(),
                        mechanisms: self.mechanisms.clone(),
                    };
                    let better = match self.best.as_ref() {
                        None => true,
                        Some(cur) => {
                            (candidate.fidelity_bp, usize::MAX - candidate.hop_count())
                                > (cur.fidelity_bp, usize::MAX - cur.hop_count())
                        }
                    };
                    if better {
                        self.best = Some(candidate);
                    }
                } else {
                    self.step(edge.to, next);
                }

                self.mechanisms.pop();
                self.domains.pop();
                self.hops.pop();
                self.seen[edge.to as usize] = false;
            }
        }
    }

    let mut w = Walk {
        matrix,
        goal: to,
        seen: [false; 5],
        hops: vec![from],
        domains: Vec::new(),
        mechanisms: Vec::new(),
        best: None,
    };
    w.seen[from as usize] = true;
    w.step(from, 10000);
    w.best
}

/// The invariant the design brief keeps tripping over: a direct edge always
/// beats any multi-hop chain between the same two personalities.
pub fn direct_beats_chain(matrix: &CompatMatrix, from: Personality, to: Personality) -> bool {
    let direct = match matrix.direct(from, to) {
        Some(e) => e.fidelity_bp,
        None => return true, // nothing to compare
    };
    struct Scan<'a> {
        matrix: &'a CompatMatrix,
        goal: Personality,
        seen: [bool; 5],
        any: bool,
        best: u16,
    }

    impl Scan<'_> {
        fn walk(&mut self, at: Personality, fidelity: u16, depth: usize) {
            if depth > 0 && at == self.goal {
                self.any = true;
                self.best = self.best.max(fidelity);
                return;
            }
            if depth >= 4 {
                return;
            }
            for edge in self.matrix.edges() {
                if edge.from != at || self.seen[edge.to as usize] {
                    continue;
                }
                self.seen[edge.to as usize] = true;
                self.walk(edge.to, compose_bp(fidelity, edge.fidelity_bp), depth + 1);
                self.seen[edge.to as usize] = false;
            }
        }
    }

    let mut s = Scan {
        matrix,
        goal: to,
        seen: [false; 5],
        any: false,
        best: 0,
    };
    s.seen[from as usize] = true;
    s.walk(from, 10000, 0);
    !s.any || direct >= s.best
}

/// Build the canonical matrix from the brief with honest fidelities.
pub fn canonical_matrix() -> CompatMatrix {
    let mut m = CompatMatrix::new();
    // High-fidelity virtualized / grafted paths.
    let _ = m.add(CompatEdge::new(
        Personality::Bsd,
        Personality::Linux,
        9000,
        Domain::Userspace,
        "linuxulator ABI translation",
        true,
    ));
    let _ = m.add(CompatEdge::new(
        Personality::Linux,
        Personality::Windows,
        7500,
        Domain::Userspace,
        "Wine Win32 reimplementation",
        true,
    ));
    let _ = m.add(CompatEdge::new(
        Personality::Linux,
        Personality::Darwin,
        7000,
        Domain::Userspace,
        "Darling Mach/Dyld reimplementation",
        true,
    ));
    let _ = m.add(CompatEdge::new(
        Personality::Bsd,
        Personality::Darwin,
        6500,
        Domain::Userspace,
        "Darling ported onto BSD personality",
        true,
    ));
    let _ = m.add(CompatEdge::new(
        Personality::Malus,
        Personality::Linux,
        8000,
        Domain::Native,
        "native Malus Linux ABI personality",
        true,
    ));
    let _ = m.add(CompatEdge::new(
        Personality::Malus,
        Personality::Bsd,
        8500,
        Domain::Native,
        "native Malus BSD ABI personality",
        true,
    ));
    // The explicit cross-shims the brief asks about — weakest, userspace only.
    let _ = m.add(CompatEdge::new(
        Personality::Windows,
        Personality::Darwin,
        4500,
        Domain::Userspace,
        "cross-shim Win32 -> Darwin",
        true,
    ));
    let _ = m.add(CompatEdge::new(
        Personality::Darwin,
        Personality::Windows,
        4000,
        Domain::Userspace,
        "cross-shim Darwin -> Win32",
        true,
    ));
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_multiplies_basis_points() {
        assert_eq!(compose_bp(10000, 7000), 7000);
        assert_eq!(compose_bp(7000, 7000), 4900);
        assert_eq!(compose_bp(7000, 7000), 4900);
        // 0.7^3 = 0.343, confirmed by calc.
        assert_eq!(compose_bp(compose_bp(7000, 7000), 7000), 3430);
    }

    #[test]
    fn compose_floors_at_one_not_zero() {
        assert_eq!(compose_bp(1, 1), 1);
        assert!(compose_bp(100, 100) >= 1);
    }

    #[test]
    fn duplicate_and_self_edges_rejected() {
        let mut m = CompatMatrix::new();
        assert!(m
            .add(CompatEdge::new(
                Personality::Bsd,
                Personality::Bsd,
                9000,
                Domain::Native,
                "self",
                true
            ))
            .is_err());
        let ok = CompatEdge::new(
            Personality::Bsd,
            Personality::Linux,
            9000,
            Domain::Userspace,
            "x",
            true,
        );
        assert!(m.add(ok).is_ok());
        assert!(m.add(ok).is_err());
    }

    #[test]
    fn fidelity_out_of_range_rejected() {
        let mut m = CompatMatrix::new();
        assert!(m
            .add(CompatEdge::new(
                Personality::Bsd,
                Personality::Linux,
                0,
                Domain::Userspace,
                "x",
                true
            ))
            .is_err());
        assert!(m
            .add(CompatEdge::new(
                Personality::Bsd,
                Personality::Linux,
                10001,
                Domain::Userspace,
                "x",
                true
            ))
            .is_err());
    }

    #[test]
    fn direct_route_is_single_hop_and_full_fidelity() {
        let m = canonical_matrix();
        let r = best_route(&m, Personality::Bsd, Personality::Linux).unwrap();
        assert_eq!(r.hop_count(), 1);
        assert_eq!(r.fidelity_bp, 9000);
        assert_eq!(r.label(), "bsd->linux");
    }

    #[test]
    fn chained_route_loses_fidelity() {
        let mut m = CompatMatrix::new();
        let _ = m.add(CompatEdge::new(
            Personality::Bsd,
            Personality::Linux,
            9000,
            Domain::Userspace,
            "a",
            true,
        ));
        let _ = m.add(CompatEdge::new(
            Personality::Linux,
            Personality::Windows,
            7000,
            Domain::Userspace,
            "b",
            true,
        ));
        let r = best_route(&m, Personality::Bsd, Personality::Windows).unwrap();
        assert_eq!(r.hop_count(), 2);
        assert_eq!(r.fidelity_bp, 6300);
        assert!(r.is_lossy(7000));
        assert!(r.stays_outside_ring0());
    }

    #[test]
    fn best_route_prefers_one_strong_hop_over_two_weak_ones() {
        let mut m = CompatMatrix::new();
        // indirect: 0.7 * 0.7 = 0.49
        let _ = m.add(CompatEdge::new(
            Personality::Bsd,
            Personality::Linux,
            7000,
            Domain::Userspace,
            "a",
            true,
        ));
        let _ = m.add(CompatEdge::new(
            Personality::Linux,
            Personality::Windows,
            7000,
            Domain::Userspace,
            "b",
            true,
        ));
        // direct: 0.8 — should win despite being added last
        let _ = m.add(CompatEdge::new(
            Personality::Bsd,
            Personality::Windows,
            8000,
            Domain::Userspace,
            "direct",
            true,
        ));
        let r = best_route(&m, Personality::Bsd, Personality::Windows).unwrap();
        assert_eq!(r.hop_count(), 1);
        assert_eq!(r.fidelity_bp, 8000);
        assert_eq!(r.mechanisms[0], "direct");
    }

    #[test]
    fn direct_beats_chain_holds_on_canonical_matrix() {
        let m = canonical_matrix();
        for a in Personality::ALL {
            for b in Personality::ALL {
                if a != b {
                    assert!(direct_beats_chain(&m, a, b), "{:?}->{:?}", a, b);
                }
            }
        }
    }

    #[test]
    fn no_route_is_reported_when_disconnected() {
        let mut m = CompatMatrix::new();
        let _ = m.add(CompatEdge::new(
            Personality::Bsd,
            Personality::Linux,
            9000,
            Domain::Userspace,
            "a",
            true,
        ));
        assert!(best_route(&m, Personality::Linux, Personality::Bsd).is_none());
    }

    #[test]
    fn same_personality_route_is_perfect() {
        let m = canonical_matrix();
        let r = best_route(&m, Personality::Malus, Personality::Malus).unwrap();
        assert_eq!(r.fidelity_bp, 10000);
        assert_eq!(r.hop_count(), 0);
    }

    #[test]
    fn no_edge_is_ring0() {
        for e in canonical_matrix().edges() {
            assert!(!e.domain.is_ring0(), "{} runs in ring0", e.mechanism);
        }
    }

    #[test]
    fn label_uses_short_ids() {
        let m = canonical_matrix();
        let r = best_route(&m, Personality::Malus, Personality::Linux).unwrap();
        assert_eq!(r.label(), "malus->linux");
    }
}
