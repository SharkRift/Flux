# Grafted source and upstream licenses

Flux's own code is BSD-3-Clause. The personalities and compat layers it models
come from separate upstream projects; their licenses are recorded here and are
**not** overwritten by Flux's header.

| Personality | Source class | Grafted source | Upstream license | Where it runs |
|---|---|---|---|---|
| BSD | open | FreeBSD | BSD-2-Clause | personality server (userspace) |
| Linux | open | Linux kernel ABI headers | GPL-2.0-only | personality server (userspace) |
| Windows | open reimplementation | Wine | LGPL-2.1+ | compat daemon (userspace) |
| Darwin | open reimplementation | Darling | MIT | compat daemon (userspace) |
| Malus | native | project code | BSD-3-Clause | personality server (userspace) |

## Why "open reimplementation" and not "closed"

Windows and Darwin have proprietary implementations, but Flux does not contain
them. The graftable source is Wine (LGPL-2.1+) for Win32 and Darling (MIT) for
Darwin. Both are real open-source projects. The `SourceClass::OpenReimplementation`
variant exists precisely so nobody can later claim Flux smuggled closed source
into the tree — the class is explicit, tested, and printed in the demo.

## Composition integrity

A route through several translation layers keeps only the product of their
fidelities. Three 0.7 hops keep 0.343. `compat::compose_bp` does this in integer
basis points and the integration test pins the 3430 bp result. The direct edge
is always at least as good as any chain between the same pair; a test checks
every ordered pair in the canonical matrix.

## License hygiene

- No upstream source is copied into this repository. Flux models the matrix and
  the gate; it does not vendor Wine, Darling, FreeBSD or Linux trees.
- A distribution that actually grafts those sources must ship their licenses
  alongside the binaries. `distro::build_plan` emits `/usr/share/flux/COMPAT.md`
  for exactly that purpose.
- A closed-source reimplementation must never be placed in the kernel image;
  `distro::validate` returns `ClosedSourceInKernel` if a plan attempts it.
