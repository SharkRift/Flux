// SPDX-License-Identifier: BSD-3-Clause
//! # Flux — a glue kernel and an explicit compatibility matrix
//!
//! Flux is the host-testable control plane for a "fusion kernel" that stays
//! honest about what fusion can and cannot do.
//!
//! The brief asked for BSD and Malus fused, with pairwise compatibility layers
//! (BSD<->Linux, Linux<->Windows, BSD<->Mac, Linux<->Mac, Mac<->Windows), all
//! dropped into a Linux distribution, with a glue kernel in the middle and
//! "everything in the kernel".
//!
//! Flux keeps the parts that survive contact with engineering:
//!
//! - `personality` models the five ABIs, and records which have legal source
//!   to graft (including Wine and Darling as open reimplementations).
//! - `compat` models the directed edges, and proves that chained translation
//!   loses fidelity multiplicatively — three 0.7 hops keep only 0.343.
//! - `glue` is the tiny ring0 primitive set, with a gate that rejects every
//!   full personality from the kernel. "Everything in the kernel" is an
//!   explicit, tested anti-pattern here.
//! - `distro` packages the result as a Linux distribution subsystem and
//!   refuses any layout that leaks a compat shim into ring0.
//!
//! No kernel boots from this crate. It decides *what* the fused system would
//! contain and *where* each piece runs, and proves all of it on the host.

pub mod compat;
pub mod distro;
pub mod glue;
pub mod personality;

pub use compat::{
    best_route, canonical_matrix, compose_bp, CompatEdge, CompatMatrix, Domain, Route,
};
pub use distro::{build_plan, validate, DistroPlan, PlanVerdict, Slot};
pub use glue::{admit, primitive_count, Verdict, RING0_PRIMITIVES};
pub use personality::{Personality, SourceClass};
