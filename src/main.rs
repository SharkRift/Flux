// SPDX-License-Identifier: BSD-3-Clause
//! One-command proof of the Flux design.

use flux::compat::{best_route, canonical_matrix, compose_bp, direct_beats_chain};
use flux::distro::{build_plan, count_in_slot, validate, Slot};
use flux::glue::{admit, primitive_count, Verdict};
use flux::personality::Personality;

fn main() {
    println!("Flux — glue kernel + compatibility matrix");
    println!("=========================================\n");

    println!("[1] Personalities and legal source");
    for p in Personality::ALL {
        println!(
            "    {:<8} {:<24} class={:<20} source={}",
            p.name(),
            p.abi(),
            p.source_class().label(),
            p.graft_license()
        );
    }

    let m = canonical_matrix();
    println!(
        "\n[2] Directed compatibility edges ({} total)",
        m.edges().len()
    );
    for e in m.edges() {
        println!(
            "    {:<8} -> {:<8} fidelity={:>3}%  domain={:<10} grafted={}  {}",
            e.from.name(),
            e.to.name(),
            e.fidelity_percent(),
            e.domain.label(),
            e.grafted,
            e.mechanism
        );
    }

    println!("\n[3] Chained translation is lossy");
    let double = compose_bp(7000, 7000);
    println!(
        "    0.7 * 0.7 = {} bp = {}.{:02}%  (compose_bp)",
        double,
        double / 100,
        double % 100
    );
    let triple = compose_bp(double, 7000);
    println!(
        "    0.7^3 = {} bp = {}.{:02}%  (calc confirmed 0.343)",
        triple,
        triple / 100,
        triple % 100
    );
    let bsd_win = best_route(&m, Personality::Bsd, Personality::Windows).unwrap();
    println!(
        "    best BSD->Windows route: {} at {}% ({} hops)",
        bsd_win.label(),
        bsd_win.fidelity_percent(),
        bsd_win.hop_count()
    );

    println!("\n[4] Ring0 gate — 'everything in the kernel' is refused");
    println!("    glue primitives: {}", primitive_count());
    for p in Personality::ALL {
        println!("    {:<8} -> {}", p.name(), admit(p).label());
    }
    assert!(Personality::ALL
        .iter()
        .all(|p| admit(*p) == Verdict::RejectToUserspace));

    println!("\n[5] Direct beats chain invariant");
    let mut holds = true;
    for a in Personality::ALL {
        for b in Personality::ALL {
            if a != b && !direct_beats_chain(&m, a, b) {
                println!("    VIOLATION {:?}->{:?}", a, b);
                holds = false;
            }
        }
    }
    println!("    holds for all ordered pairs: {}", holds);
    assert!(holds);

    println!("\n[6] Linux distribution packaging");
    let route = best_route(&m, Personality::Malus, Personality::Bsd).unwrap();
    let plan = build_plan(&m, &route, "debian");
    println!("    distro: {}", plan.distro);
    println!(
        "    kernel={} userspace={} data={}",
        count_in_slot(&plan, Slot::KernelModule),
        count_in_slot(&plan, Slot::UserspaceServer),
        count_in_slot(&plan, Slot::Data)
    );
    for a in plan.artifacts.iter().take(3) {
        println!("    [{}] {}", a.slot.label(), a.path);
    }
    println!("    ...");
    let verdict = validate(&plan);
    println!("    verdict: {}", verdict.label());
    assert_eq!(verdict, flux::distro::PlanVerdict::Sound);

    println!("\nPASS: matrix, fidelity, ring0 gate, invariant and distro plan all hold.");
}
