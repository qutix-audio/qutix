// SPDX-License-Identifier: GPL-3.0-or-later

//! `qutixd`: el núcleo headless de Qutix.
//!
//! Corre el motor de audio y expone la API que usan la interfaz, los controles
//! y el servicio GPIO. Por ahora solo lista los módulos disponibles.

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
    println!("Módulos disponibles:");
    for module in MODULES {
        println!(
            "  {:<8} {:<12} {}",
            module.id, module.name, module.description
        );
    }
    println!();
    println!("Esqueleto: todavía no procesa audio. Ver docs/vision-y-arquitectura.md");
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
