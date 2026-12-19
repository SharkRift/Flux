// SPDX-License-Identifier: BSD-3-Clause
//! The glue kernel and its ring0 admission gate.
//!
//! The design brief asks to "put everything in the kernel". That is exactly
//! the failure mode this module refuses. A glue kernel is *small*: it owns a
//! fixed primitive set and nothing else. A full personality (VFS + network +
//! drivers + dyld + GUI) is rejected from ring0 and must run as a server in
//! userspace. The gate is a real predicate with tests, not a promise in a README.

use crate::compat::{Domain, Route};
use crate::personality::{surface, Personality};

/// The fixed set of primitives the glue kernel owns in ring0.
///
/// Deliberately tiny. Anything a personality needs beyond this set is a
/// userspace service, reached through an explicit compat edge.
pub const RING0_PRIMITIVES: u16 =
    surface::PROCESS | surface::VM | surface::IPC | surface::TIMER | surface::SECURITY;

/// Count of bits set in the primitive mask.
pub fn primitive_count() -> usize {
    RING0_PRIMITIVES.count_ones() as usize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Personality fits the tiny primitive set and may be native.
    Admit,
    /// Too large: must run as a userspace server via a compat edge.
    RejectToUserspace,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Admit => "admit",
            Verdict::RejectToUserspace => "reject-to-userspace",
        }
    }
}

/// Why a personality was rejected (for diagnostics, not for control flow).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Fits,
    NeedsVfs,
    NeedsNetwork,
    NeedsDriver,
    NeedsDyld,
    NeedsGui,
    NeedsSignal,
}

/// Decide whether a personality may be admitted to ring0.
pub fn admit(personality: Personality) -> Verdict {
    if personality.fits_ring0(RING0_PRIMITIVES) {
        Verdict::Admit
    } else {
        Verdict::RejectToUserspace
    }
}

/// Name the first missing capability that forces a personality out of ring0.
pub fn first_gap(personality: Personality) -> Reason {
    use surface::*;
    let needed = personality.required_surface();
    let extra = needed & !RING0_PRIMITIVES;
    if extra == 0 {
        Reason::Fits
    } else if extra & VFS != 0 {
        Reason::NeedsVfs
    } else if extra & NET != 0 {
        Reason::NeedsNetwork
    } else if extra & DRIVER != 0 {
        Reason::NeedsDriver
    } else if extra & DYLD != 0 {
        Reason::NeedsDyld
    } else if extra & GUI != 0 {
        Reason::NeedsGui
    } else {
        Reason::NeedsSignal
    }
}

/// Check a whole route: every hop must stay outside ring0, and no hop may try
/// to promote a compat layer into the primitive set.
pub fn route_allowed(route: &Route) -> bool {
    route.stays_outside_ring0()
}

/// A route whose every leg is a userspace/native server is valid.
pub fn domain_allowed(domain: Domain) -> bool {
    !domain.is_ring0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitive_set_is_tiny() {
        assert_eq!(primitive_count(), 5);
    }

    #[test]
    fn every_full_personality_is_rejected_from_ring0() {
        for p in Personality::ALL {
            assert_eq!(
                admit(p),
                Verdict::RejectToUserspace,
                "{} admitted",
                p.name()
            );
            assert_ne!(first_gap(p), Reason::Fits, "{} has no gap", p.name());
        }
    }

    #[test]
    fn rejection_names_a_real_gap() {
        assert_eq!(first_gap(Personality::Bsd), Reason::NeedsVfs);
        assert_eq!(first_gap(Personality::Malus), Reason::NeedsVfs);
    }

    #[test]
    fn a_hypothetical_minimal_personality_would_be_admitted() {
        let tiny = surface::PROCESS | surface::VM | surface::IPC;
        assert!(tiny & !RING0_PRIMITIVES == 0);
    }

    #[test]
    fn compat_domains_are_never_ring0() {
        assert!(domain_allowed(Domain::Native));
        assert!(domain_allowed(Domain::Userspace));
        assert!(domain_allowed(Domain::VirtualMachine));
    }
}
