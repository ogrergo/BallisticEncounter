//! Version du jeu : une empreinte des sources des règles (`crates/core`) et
//! du protocole (`crates/proto`). Serveur et client construits depuis le même
//! code ont la même ; le serveur refuse un client d'une autre version (vieille
//! page restée en cache), qui sinon jouerait d'autres cartes sans le savoir.

use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn main() {
    let roots = ["../core/src", "src"];
    let mut all = Vec::new();
    for root in roots {
        println!("cargo:rerun-if-changed={root}");
        files(Path::new(root), &mut all);
    }
    all.sort();
    // FNV-1a 64 bits sur les chemins et les contenus.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for path in &all {
        let name = path.to_string_lossy().replace('\\', "/");
        let content = std::fs::read(path).unwrap_or_default();
        for byte in name.as_bytes().iter().chain(&content) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=BALLISTIC_GAME_VERSION={:08x}", hash as u32);
}
