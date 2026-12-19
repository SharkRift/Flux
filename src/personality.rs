// SPDX-License-Identifier: BSD-3-Clause
//! OS personalities and their source provenance.
//!
//! A personality is an ABI surface a program can be built against, not a whole
//! kernel image. Five are modelled: BSD, Linux, Windows, Darwin and Malus.
//! The important distinction is `SourceClass`: an open personality can be
//! grafted from real upstream source; a closed one can only be met by a
//! hand-written shim. Flux never claims to contain closed source.

/// Service surface a personality expects from its host.
pub mod surface {
    pub const PROCESS: u16 = 1 << 0;
    pub const VM: u16 = 1 << 1;
    pub const IPC: u16 = 1 << 2;
    pub const VFS: u16 = 1 << 3;
    pub const NET: u16 = 1 << 4;
    pub const SIGNAL: u16 = 1 << 5;
    pub const TIMER: u16 = 1 << 6;
    pub const DRIVER: u16 = 1 << 7;
    pub const SECURITY: u16 = 1 << 8;
    pub const DYLD: u16 = 1 << 9;
    pub const GUI: u16 = 1 << 10;
}

/// What kind of source exists for a personality, and what may be grafted.
///
/// The distinction that matters: a closed target (Windows, Darwin) has no
/// proprietary source to copy, but an *open reimplementation* does exist —
/// Wine (LGPL-2.1+) and Darling (MIT). That source is legal to graft, and its
/// upstream license travels with it. Flux never claims Apple or Microsoft
/// source is present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceClass {
    /// The upstream kernel itself is open source (BSD, Linux).
    Open,
    /// No proprietary source, but a legal open reimplementation exists.
    OpenReimplementation,
    /// Our own code (Malus); no third-party license attaches.
    Native,
}

impl SourceClass {
    /// Every class here has some legal source that can be grafted.
    pub fn may_graft_source(self) -> bool {
        true
    }
    /// True when the real proprietary implementation is absent.
    pub fn is_reimplementation(self) -> bool {
        matches!(self, SourceClass::OpenReimplementation)
    }
    pub fn label(self) -> &'static str {
        match self {
            SourceClass::Open => "open",
            SourceClass::OpenReimplementation => "open-reimplementation",
            SourceClass::Native => "native",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Personality {
    Bsd,
    Linux,
    Windows,
    Darwin,
    Malus,
}

impl Personality {
    pub const ALL: [Personality; 5] = [
        Personality::Bsd,
        Personality::Linux,
        Personality::Windows,
        Personality::Darwin,
        Personality::Malus,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Personality::Bsd => "bsd",
            Personality::Linux => "linux",
            Personality::Windows => "windows",
            Personality::Darwin => "darwin",
            Personality::Malus => "malus",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Personality::Bsd => "BSD",
            Personality::Linux => "Linux",
            Personality::Windows => "Windows",
            Personality::Darwin => "Darwin",
            Personality::Malus => "Malus",
        }
    }

    pub fn abi(self) -> &'static str {
        match self {
            Personality::Bsd => "BSD syscall / ELF",
            Personality::Linux => "Linux syscall / ELF",
            Personality::Windows => "Win32 / PE",
            Personality::Darwin => "Mach + BSD / Mach-O",
            Personality::Malus => "Malus syscall / ELF",
        }
    }

    pub fn source_class(self) -> SourceClass {
        match self {
            Personality::Bsd => SourceClass::Open,
            Personality::Linux => SourceClass::Open,
            Personality::Windows => SourceClass::OpenReimplementation,
            Personality::Darwin => SourceClass::OpenReimplementation,
            Personality::Malus => SourceClass::Native,
        }
    }

    /// The legal source grafted for this personality, with its upstream license.
    pub fn upstream(self) -> &'static str {
        match self {
            Personality::Bsd => "FreeBSD (BSD-2-Clause)",
            Personality::Linux => "Linux kernel (GPL-2.0-only, ABI headers only)",
            Personality::Windows => "Wine (LGPL-2.1+) — open reimplementation of Win32",
            Personality::Darwin => "Darling (MIT) — open reimplementation of Darwin",
            Personality::Malus => "Malus (project code)",
        }
    }

    /// License that travels with grafted source for this personality.
    pub fn graft_license(self) -> &'static str {
        match self {
            Personality::Bsd => "BSD-2-Clause",
            Personality::Linux => "GPL-2.0-only (headers/ABI surface)",
            Personality::Windows => "LGPL-2.1+",
            Personality::Darwin => "MIT",
            Personality::Malus => "BSD-3-Clause (Flux core)",
        }
    }

    /// The ABI/framework surface a full personality needs.
    pub fn required_surface(self) -> u16 {
        use surface::*;
        match self {
            Personality::Bsd => PROCESS | VM | IPC | VFS | NET | SIGNAL | TIMER | DRIVER | SECURITY,
            Personality::Linux => {
                PROCESS | VM | IPC | VFS | NET | SIGNAL | TIMER | DRIVER | SECURITY | DYLD
            }
            Personality::Windows => {
                PROCESS | VM | IPC | VFS | NET | TIMER | DRIVER | SECURITY | DYLD | GUI
            }
            Personality::Darwin => {
                PROCESS | VM | IPC | VFS | NET | SIGNAL | TIMER | DRIVER | SECURITY | DYLD | GUI
            }
            Personality::Malus => PROCESS | VM | IPC | VFS | TIMER | DRIVER,
        }
    }

    /// True when this personality's whole surface fits the tiny ring0 set.
    pub fn fits_ring0(self, primitives: u16) -> bool {
        self.required_surface() & !primitives == 0
    }

    pub fn from_id(id: &str) -> Option<Personality> {
        Personality::ALL.into_iter().find(|p| p.id() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_personality_has_legal_graftable_source() {
        for p in Personality::ALL {
            assert!(
                p.source_class().may_graft_source(),
                "{} has no source",
                p.name()
            );
            assert!(!p.graft_license().is_empty());
        }
    }

    #[test]
    fn closed_targets_are_marked_as_open_reimplementations() {
        for p in [Personality::Windows, Personality::Darwin] {
            let class = p.source_class();
            assert!(
                class.is_reimplementation(),
                "{} should be a reimplementation",
                p.name()
            );
            assert!(
                class.may_graft_source(),
                "{} source is legal to graft",
                p.name()
            );
        }
    }

    #[test]
    fn every_personality_has_unique_id_and_roundtrips() {
        let mut ids = [""; 5];
        for (i, p) in Personality::ALL.iter().enumerate() {
            ids[i] = p.id();
            assert_eq!(Personality::from_id(p.id()), Some(*p));
        }
        let mut sorted = ids;
        sorted.sort_unstable();
        assert!(sorted.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn full_personalities_never_fit_a_minimal_ring0_set() {
        use surface::{IPC, PROCESS, TIMER, VM};
        let tiny = PROCESS | VM | IPC | TIMER;
        for p in Personality::ALL {
            assert!(
                !p.fits_ring0(tiny),
                "{} should stay outside ring0",
                p.name()
            );
        }
    }

    #[test]
    fn required_surface_is_nonzero_and_subset_of_known_bits() {
        let known = surface::PROCESS
            | surface::VM
            | surface::IPC
            | surface::VFS
            | surface::NET
            | surface::SIGNAL
            | surface::TIMER
            | surface::DRIVER
            | surface::SECURITY
            | surface::DYLD
            | surface::GUI;
        for p in Personality::ALL {
            let s = p.required_surface();
            assert_ne!(s, 0);
            assert_eq!(s & !known, 0, "{} declares an unknown surface", p.name());
        }
    }
}
