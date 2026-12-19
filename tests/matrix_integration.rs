// SPDX-License-Identifier: BSD-3-Clause
//! End-to-end invariants across personality, compat, glue and distro.

use flux::compat::{
    best_route, canonical_matrix, compose_bp, direct_beats_chain, CompatEdge, CompatMatrix, Domain,
};
use flux::distro::{build_plan, validate, DistroPlan, PlanVerdict, Slot};
use flux::glue::{admit, primitive_count, route_allowed, Verdict};
use flux::personality::{Personality, SourceClass};

#[test]
fn brief_pairwise_edges_all_exist() {
    let m = canonical_matrix();
    let wanted = [
        (Personality::Bsd, Personality::Linux),
        (Personality::Linux, Personality::Windows),
        (Personality::Bsd, Personality::Darwin),
        (Personality::Linux, Personality::Darwin),
        (Personality::Windows, Personality::Darwin),
        (Personality::Darwin, Personality::Windows),
    ];
    for (a, b) in wanted {
        assert!(m.edge(a, b).is_some(), "missing edge {:?}->{:?}", a, b);
    }
}

#[test]
fn open_reimplementation_source_is_graftable_not_copied_closed() {
    for p in [Personality::Windows, Personality::Darwin] {
        assert_eq!(p.source_class(), SourceClass::OpenReimplementation);
        assert!(p.source_class().may_graft_source());
        assert!(p.graft_license() == "LGPL-2.1+" || p.graft_license() == "MIT");
    }
}

#[test]
fn chain_of_three_weak_hops_keeps_only_343_bp() {
    let mut m = CompatMatrix::new();
    let chain = [
        (Personality::Bsd, Personality::Linux),
        (Personality::Linux, Personality::Windows),
        (Personality::Windows, Personality::Darwin),
    ];
    for (a, b) in chain {
        m.add(CompatEdge::new(a, b, 7000, Domain::Userspace, "shim", true))
            .unwrap();
    }
    let r = best_route(&m, Personality::Bsd, Personality::Darwin).unwrap();
    assert_eq!(r.hop_count(), 3);
    assert_eq!(r.fidelity_bp, 3430);
    assert!(r.is_lossy(7000));
    assert_eq!(compose_bp(3430, 10000), 3430);
}

#[test]
fn every_route_stays_outside_ring0() {
    let m = canonical_matrix();
    for a in Personality::ALL {
        for b in Personality::ALL {
            if a == b {
                continue;
            }
            if let Some(r) = best_route(&m, a, b) {
                assert!(route_allowed(&r), "route {} touches ring0", r.label());
            }
        }
    }
}

#[test]
fn no_full_personality_is_admitted_to_ring0() {
    assert_eq!(primitive_count(), 5);
    for p in Personality::ALL {
        assert_eq!(admit(p), Verdict::RejectToUserspace);
    }
}

#[test]
fn direct_always_beats_chain_across_all_pairs() {
    let m = canonical_matrix();
    for a in Personality::ALL {
        for b in Personality::ALL {
            if a != b {
                assert!(direct_beats_chain(&m, a, b));
            }
        }
    }
}

#[test]
fn distribution_plan_is_sound_and_gate_respecting() {
    let m = canonical_matrix();
    let r = best_route(&m, Personality::Malus, Personality::Linux).unwrap();
    let plan = build_plan(&m, &r, "ubuntu");
    assert_eq!(validate(&plan), PlanVerdict::Sound);
    assert!(plan.artifacts.iter().all(|a| a.slot != Slot::KernelModule
        || (!a.path.contains("personality") && !a.path.contains("compat"))));
}

#[test]
fn shipping_a_shim_in_the_kernel_is_caught_by_the_plan_gate() {
    let mut plan = DistroPlan {
        distro: "broken".into(),
        artifacts: Vec::new(),
        glue_primitive_count: 5,
    };
    plan.artifacts.push(flux::distro::Artifact {
        path: "/lib/modules/flux/compat-darwin-to-windows".into(),
        slot: Slot::KernelModule,
        note: "someone ignored the gate".into(),
    });
    assert_eq!(validate(&plan), PlanVerdict::Ring0Leak);
}

#[test]
fn graft_edge_to_closed_target_is_lawful_because_source_is_open() {
    let e = CompatEdge::new(
        Personality::Linux,
        Personality::Darwin,
        7000,
        Domain::Userspace,
        "Darling",
        true,
    );
    assert!(e.lawful(), "Darling is MIT source and may be grafted");
}
