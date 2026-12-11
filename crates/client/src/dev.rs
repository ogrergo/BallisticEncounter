//! Mode développeur : les salons montrent aussi les mécaniques en essai
//! ([`ballistic_core::Level::Dev`]).
//!
//! Dans le navigateur : page ouverte avec `?dev` (mémorisé, `?dev=0` pour
//! l'enlever), via le plugin `web/dev.js`. En natif : variable
//! d'environnement `BALLISTIC_DEV`.

use std::sync::OnceLock;

/// Le mode développeur est-il actif ? Lu une fois au démarrage.
pub fn enabled() -> bool {
    static DEV: OnceLock<bool> = OnceLock::new();
    *DEV.get_or_init(imp::enabled)
}

#[cfg(target_arch = "wasm32")]
mod imp {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn dev_mode() -> i32;
    }

    pub fn enabled() -> bool {
        unsafe { dev_mode() != 0 }
    }

    /// Version attendue par `web/dev.js` (vérifiée au chargement par gl.js).
    #[no_mangle]
    pub extern "C" fn ballistic_dev_crate_version() -> u32 {
        1
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    pub fn enabled() -> bool {
        std::env::var_os("BALLISTIC_DEV").is_some()
    }
}
