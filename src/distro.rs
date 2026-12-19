// SPDX-License-Identifier: BSD-3-Clause
//! Linux distribution packaging for the fused compatibility subsystem.
//!
//! "Put it in a Linux distro" means: ship the glue kernel as a small kernel
//! module, ship each personality as a userspace server, and ship each compat
//! edge as a translation daemon. It does **not** mean stuffing a BSD or Windows
//! kernel image into ring0. This module produces a concrete file manifest and
//! a verdict that refuses unsound layouts.

use crate::compat::{CompatMatrix, Route};
use crate::glue::{self, Verdict};
use crate::personality::Personality;

/// Where a packaged artifact lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Built into the kernel image or a .ko module — tiny primitives only.
    KernelModule,
    /// /usr/libexec/flux/<name> — personality server or compat daemon.
    UserspaceServer,
    /// /usr/share/flux — license and attribution data.
    Data,
}

impl Slot {
    pub fn label(self) -> &'static str {
        match self {
            Slot::KernelModule => "kernel",
            Slot::UserspaceServer => "userspace",
            Slot::Data => "data",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub path: String,
    pub slot: Slot,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistroPlan {
    pub distro: String,
    pub artifacts: Vec<Artifact>,
    pub glue_primitive_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanVerdict {
    Sound,
    UnsoundGlue,
    Ring0Leak,
    ClosedSourceInKernel,
}

impl PlanVerdict {
    pub fn label(self) -> &'static str {
        match self {
            PlanVerdict::Sound => "sound",
            PlanVerdict::UnsoundGlue => "unsound-glue",
            PlanVerdict::Ring0Leak => "ring0-leak",
            PlanVerdict::ClosedSourceInKernel => "closed-source-in-kernel",
        }
    }
}

/// Build a packaging plan from a compatibility matrix and the selected route.
pub fn build_plan(matrix: &CompatMatrix, route: &Route, distro: &str) -> DistroPlan {
    let mut artifacts = Vec::new();

    artifacts.push(Artifact {
        path: "/lib/modules/flux/glue.ko".into(),
        slot: Slot::KernelModule,
        note: format!("{} ring0 primitives only", glue::primitive_count()),
    });

    for p in Personality::ALL {
        artifacts.push(Artifact {
            path: format!("/usr/libexec/flux/personality-{}", p.id()),
            slot: Slot::UserspaceServer,
            note: format!("{} / {}", p.abi(), p.source_class().label()),
        });
    }

    for edge in matrix.edges() {
        artifacts.push(Artifact {
            path: format!(
                "/usr/libexec/flux/compat-{}-to-{}",
                edge.from.id(),
                edge.to.id()
            ),
            slot: Slot::UserspaceServer,
            note: format!(
                "{} via {} ({}, fidelity {}%)",
                edge.mechanism,
                edge.domain.label(),
                edge.to.graft_license(),
                edge.fidelity_percent()
            ),
        });
    }

    artifacts.push(Artifact {
        path: "/usr/share/flux/COMPAT.md".into(),
        slot: Slot::Data,
        note: "grafted source licenses and attribution".into(),
    });

    let _ = route; // route is validated separately; it does not change the layout.
    DistroPlan {
        distro: distro.into(),
        artifacts,
        glue_primitive_count: glue::primitive_count(),
    }
}

/// Validate the plan. Any artifact that puts a full personality or a compat
/// shim in the kernel is rejected, as is an oversized primitive set.
pub fn validate(plan: &DistroPlan) -> PlanVerdict {
    if plan.glue_primitive_count > 5 {
        return PlanVerdict::UnsoundGlue;
    }
    for a in &plan.artifacts {
        if a.slot == Slot::KernelModule
            && (a.path.contains("personality") || a.path.contains("compat"))
        {
            return PlanVerdict::Ring0Leak;
        }
    }
    // A closed target's grafted source must never end up in the kernel module.
    for p in Personality::ALL {
        if p.source_class().is_reimplementation() {
            let needle = format!("personality-{}", p.id());
            for a in &plan.artifacts {
                if a.slot == Slot::KernelModule && a.path.contains(&needle) {
                    return PlanVerdict::ClosedSourceInKernel;
                }
            }
        }
    }
    PlanVerdict::Sound
}

/// Count artifacts by slot for the demo summary.
pub fn count_in_slot(plan: &DistroPlan, slot: Slot) -> usize {
    plan.artifacts.iter().filter(|a| a.slot == slot).count()
}

/// Every personality must be admitted only as a userspace server, never as a
/// kernel module entry, in a sound plan.
pub fn plan_respects_gate(plan: &DistroPlan) -> bool {
    let all_userspace = Personality::ALL.iter().all(|p| {
        let needle = format!("/usr/libexec/flux/personality-{}", p.id());
        plan.artifacts
            .iter()
            .any(|a| a.path == needle && a.slot == Slot::UserspaceServer)
    });
    let admit = Personality::ALL
        .iter()
        .all(|p| glue::admit(*p) == Verdict::RejectToUserspace);
    all_userspace && admit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::{best_route, canonical_matrix};

    #[test]
    fn canonical_plan_is_sound() {
        let m = canonical_matrix();
        let r = best_route(&m, Personality::Bsd, Personality::Darwin).unwrap();
        let plan = build_plan(&m, &r, "debian");
        assert_eq!(validate(&plan), PlanVerdict::Sound);
    }

    #[test]
    fn plan_respects_ring0_gate() {
        let m = canonical_matrix();
        let r = best_route(&m, Personality::Malus, Personality::Linux).unwrap();
        let plan = build_plan(&m, &r, "arch");
        assert!(plan_respects_gate(&plan));
    }

    #[test]
    fn personality_in_kernel_is_rejected() {
        let mut plan = DistroPlan {
            distro: "test".into(),
            artifacts: Vec::new(),
            glue_primitive_count: 5,
        };
        plan.artifacts.push(Artifact {
            path: "/lib/modules/flux/personality-windows".into(),
            slot: Slot::KernelModule,
            note: "bad".into(),
        });
        assert_eq!(validate(&plan), PlanVerdict::Ring0Leak);
    }

    #[test]
    fn compat_shim_in_kernel_is_rejected() {
        let mut plan = DistroPlan {
            distro: "test".into(),
            artifacts: Vec::new(),
            glue_primitive_count: 5,
        };
        plan.artifacts.push(Artifact {
            path: "/lib/modules/flux/compat-linux-to-windows".into(),
            slot: Slot::KernelModule,
            note: "bad".into(),
        });
        assert_eq!(validate(&plan), PlanVerdict::Ring0Leak);
    }

    #[test]
    fn oversized_glue_is_rejected() {
        let plan = DistroPlan {
            distro: "test".into(),
            artifacts: Vec::new(),
            glue_primitive_count: 6,
        };
        assert_eq!(validate(&plan), PlanVerdict::UnsoundGlue);
    }

    #[test]
    fn all_personalities_get_a_userspace_server() {
        let m = canonical_matrix();
        let r = best_route(&m, Personality::Bsd, Personality::Linux).unwrap();
        let plan = build_plan(&m, &r, "fedora");
        assert_eq!(
            count_in_slot(&plan, Slot::UserspaceServer),
            5 + m.edges().len()
        );
        assert_eq!(count_in_slot(&plan, Slot::KernelModule), 1);
        assert_eq!(count_in_slot(&plan, Slot::Data), 1);
    }
}
