//! Grave un numéro de version incrémental dans le client : le nombre de commits
//! de l'historique, qui augmente à chaque fusion sur main.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    // La CI récupère tout l'historique (fetch-depth: 0), sinon le compte vaudrait 1.
    let build = git(&["rev-list", "--count", "HEAD"]).unwrap_or_else(|| "dev".to_string());
    println!("cargo:rustc-env=BALLISTIC_BUILD={build}");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    // Reconstruire quand HEAD bouge (nouveau commit ou changement de branche).
    for path in ["../../.git/HEAD", "../../.git/refs/heads"] {
        if std::path::Path::new(path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}
