# Brand and the licensing perimeter

Same shape as Chromium and Amalgam: **the code is permissive, the name is not.**

| Layer | License | What it covers |
|---|---|---|
| Core, host demo, tests (`src/`, `tests/`) | BSD-3-Clause | All source, the matrix model, the glue gate, the demo |
| Project identity (`Flux`, `SharkRift`, the materials naming) | Reserved | Names, logos, and the "glue kernel" product identity |

BSD-3-Clause grants rights to the **code only**. Clause 3 withholds the right
to use the copyright holder's name to endorse or promote derivatives. Trademark
rights are never granted by a software license.

## The important boundary in this project

Flux models open-source compatibility layers (Darling, Wine, Linux ABI shims,
BSD virtualization) as **source that can be grafted**. Their upstream licenses
are recorded next to each personality and are *not* rewritten by Flux's
BSD-3-Clause header. Flux's own code is BSD-3-Clause; a grafted Apple, Microsoft
or Linux-derived source keeps its own upstream license and is attributed in
[COMPAT.md](COMPAT.md).

Closed platforms (proprietary Darwin frameworks, Win32 closed components) are
represented as **shims with a `closed` source class**. Flux never claims to
contain their source. A shim is a hand-written interface shape, not a copy.

## What is deliberately NOT here

- No trademark application has been filed. Use of `Flux` as a project name is a
  statement of intent, not a claim of a registered mark.
- No CLA yet. Once outside contributions arrive, a CLA or DCO keeps copyright
  concentrated enough to relicense later.
- No commercial dual-license offer. It only becomes meaningful once there is a
  proprietary layer someone would actually pay for.

Registering marks and signing commercial agreements are legal acts. The project
owner is a minor, so those acts must be done by or with a legal guardian. That
is a constraint on the people, not on the code.
