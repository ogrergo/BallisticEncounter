//! Grave le commit (hash court) dans le client, pour l'afficher en bas de l'écran.

use std::process::Command;

fn main() {
    // En CI (GitHub Actions), GITHUB_SHA donne le commit construit ; sinon on
    // demande à git, et à défaut on affiche « dev ».
    let hash = std::env::var("GITHUB_SHA")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let out = Command::new("git")
                .args(["rev-parse", "HEAD"])
                .output()
                .ok()?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        })
        .map(|s| s.chars().take(7).collect::<String>())
        .unwrap_or_else(|| "dev".to_string());
    println!("cargo:rustc-env=BALLISTIC_COMMIT={hash}");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    // Reconstruire quand HEAD bouge (nouveau commit ou changement de branche).
    for path in ["../../.git/HEAD", "../../.git/refs/heads"] {
        if std::path::Path::new(path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}
