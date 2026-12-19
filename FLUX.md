# Flux design

## The claim being tested

"Fuse BSD and Malus, run outside BSD, add a BSD-Linux VM and compat layer, a
Linux-Windows compat layer, BSD-Mac / Linux-Mac / Mac-Windows compat layers,
drop the whole thing into a Linux distro, put a glue kernel in the middle, and
put everything in the kernel."

Two of those ideas are load-bearing and correct: **a small glue kernel** and
**an explicit pairwise compatibility matrix**. The others fail for measurable
reasons. Flux is the instrument that shows which is which.

## Why "everything in the kernel" fails

A full personality needs VFS, network, drivers, dyld and GUI surface. The glue
kernel owns five primitives: process, VM, IPC, timer, security. Admitting a full
personality to ring0 means adding at least five more subsystems to the most
privileged code in the machine. `glue::admit` rejects all five modelled
personalities by a real predicate on their declared surface bits, and
`distro::validate` rejects any packaging plan that smuggles a compat shim into a
kernel module. This is a gate, not a suggestion.

## Why a chain of compat layers is not a compat layer

Translation is lossy. Modelling each edge's fidelity in basis points,
`compose_bp(a, b) = a*b/10000`. A BSD→Linux→Windows→Darwin route of three 0.7
edges keeps 0.343. Signals, thread models and ABIs do not survive that — the
0.343 is not a vague metaphor, it is the number the code produces and the test
pins. `direct_beats_chain` proves that for every ordered pair in the canonical
matrix, a direct edge is at least as good as any multi-hop route. The design
consequence is a star, not a chain: every personality connects to the glue
kernel directly, and compat edges are chosen per pair.

## Why open source changes the picture

Wine (LGPL-2.1+) and Darling (MIT) are real open-source reimplementations of
Win32 and Darwin. FreeBSD is BSD-2-Clause. That means the *source* for these
compat layers can be grafted, with upstream licenses preserved. Flux records
this in `SourceClass::OpenReimplementation` and in `COMPAT.md`. The old framing
— "closed platforms can only be shimmed" — was wrong in a specific way: the
closed product is absent, but an open reimplementation is not. Flux credits it.

## Packaging into a Linux distribution

A sound plan contains:

- `/lib/modules/flux/glue.ko` — the five ring0 primitives, nothing else.
- `/usr/libexec/flux/personality-<id>` — one userspace server per personality.
- `/usr/libexec/flux/compat-<from>-to-<to>` — one daemon per directed edge.
- `/usr/share/flux/COMPAT.md` — grafted source licenses and attribution.

`distro::validate` returns `Sound` only when the primitive set is <= 5, no
personality or compat shim is in a kernel module, and no closed-target
reimplementation is placed in the kernel image.

## Boundary

This is a logic core, not a bootable image. It makes and verifies decisions
about composition, placement and packaging on the host. It does not link
upstream kernel source, does not boot, and does not run foreign binaries. The
next steps are a real kernel module implementing the five primitives, real
syscall/ABI dispatch, and actual virtio/VM backends for the compat daemons.
