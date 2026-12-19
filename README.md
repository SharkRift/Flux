# Flux

**A glue kernel plus an explicit compatibility matrix between OS personalities.**

Flux is the host-testable control plane for a fusion kernel that survives
contact with engineering. It models BSD, Linux, Windows, Darwin and Malus as
ABI personalities, defines directed compatibility edges between them, and
decides where every piece runs — ring0, userspace server, or VM.

- License: BSD-3-Clause for all Flux code. See [LICENSE](LICENSE).
- Names and marks: reserved. See [BRAND.md](BRAND.md).
- Upstream source licenses: [COMPAT.md](COMPAT.md).
- Funding/wallet reality: [FUNDING.md](FUNDING.md).
- Full design: [FLUX.md](FLUX.md).
- Owner: [Nutmeg](https://github.com/nutmeg916), under [SharkRift](https://github.com/SharkRift).

> Named after the metallurgical flux: the small agent that lets unlike metals
> fuse. Cinnabar, Rime, Quench, Amalgam and Flux are siblings in the same
> SharkRift materials family.

```sh
mise run build    # Build the library and host-demo binary
mise run demo     # One-command proof: matrix -> lossy chain -> gate -> distro
mise run test     # Unit + integration suites
mise run check    # Format audit + build + all tests
```

## The design brief, answered honestly

The brief asked for: BSD + our kernel fused; us running outside BSD; a
BSD-Linux VM and compat layer; a Linux-Windows compat layer; BSD-Mac, Linux-Mac
and Mac-Windows compat layers; a new project; stuffed into a Linux distro; a
glue kernel in the middle; "everything in the kernel".

Flux implements the parts that work:

- **Five personalities, explicit edges.** BSD→Linux, Linux→Windows (Wine),
  Linux→Darwin (Darling), BSD→Darwin, Malus→Linux/BSD, and the two cross-shims
  are all modelled as directed edges with fidelity and execution domain.
- **Open source can be grafted.** Wine is LGPL-2.1+, Darling is MIT, FreeBSD is
  BSD-2-Clause. The `SourceClass` enum records reimplementations explicitly so
  the tree never claims to contain Apple or Microsoft source.
- **Chained compat is lossy, measured.** Fidelity composes multiplicatively:
  three 0.7 hops keep 0.343. `compose_bp` computes it in integer basis points
  and a test pins the result. A direct edge always beats a chain between the
  same pair — checked for every ordered pair.
- **A tiny glue kernel with a real gate.** The ring0 primitive set has exactly
  five entries. Every full personality is *rejected* from ring0 by `admit()` and
  must run as a userspace server. "Everything in the kernel" is an explicit,
  tested anti-pattern, not a feature claim.
- **A Linux distribution plan.** `build_plan` emits a concrete file manifest:
  one small `glue.ko`, one userspace server per personality, one daemon per
  compat edge, and an attribution file. `validate` refuses any layout that
  leaks a shim into ring0 or oversizes the primitive set.

## What Flux is not

Flux is a **control plane**, not a bootable image. It decides what the fused
system contains, where each piece runs, and whether a packaging plan is sound —
and proves all of it on the host. It does not contain upstream kernel source,
does not boot, and does not claim to run Windows or macOS binaries. The real
trampoline, LAPIC MMIO, syscall/ABI dispatch at kernel level and device drivers
remain future work, exactly as in Amalgam.

## Demo output

`mise run demo` prints: the five personalities and their graftable source; the
directed edge matrix; the fidelity arithmetic including the confirmed 0.343;
the ring0 gate verdict for all five; the direct-beats-chain invariant; and a
sound Debian packaging plan.

## Layout

| File | Contents |
|---|---|
| `src/personality.rs` | ABI personalities, source classes, upstream licenses + 5 tests |
| `src/compat.rs` | Directed edge matrix, fidelity composition, best-route search + 12 tests |
| `src/glue.rs` | Tiny ring0 primitive set and the admission gate + 5 tests |
| `src/distro.rs` | Linux distro file manifest and soundness verdict + 6 tests |
| `src/main.rs` | `flux-demo`: the one-command proof |
| `tests/matrix_integration.rs` | End-to-end invariants across all four modules |

`mise run test` runs 28 unit tests plus 9 integration tests, all on the host.
