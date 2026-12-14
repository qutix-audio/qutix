// SPDX-License-Identifier: GPL-3.0-or-later

//! `qutixd`: the headless Qutix core.
//!
//! Runs the audio engine and exposes the API used by the interface, the
//! controls and the GPIO service. For now it only lists the available modules.

use qutix_core::ModuleInfo;

const MODULES: [ModuleInfo; 4] = [
    qutix_fx::INFO,
    qutix_studio::INFO,
    qutix_ai::INFO,
    qutix_deck::INFO,
];

fn main() {
    println!("qutixd {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("Available modules:");
    for module in MODULES {
        println!(
            "  {:<8} {:<12} {}",
            module.id, module.name, module.description
        );
    }
    println!();
    println!("Skeleton: it does not process audio yet. See docs/en/vision.md");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_ids_are_unique() {
        let mut ids: Vec<_> = MODULES.iter().map(|m| m.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), MODULES.len());
    }
}
