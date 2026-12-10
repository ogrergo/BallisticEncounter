//! Logique du jeu : règles, physique, terrain.
//!
//! Cette crate ne dépend d'aucun moteur graphique, pour pouvoir être testée
//! seule et réutilisée plus tard par le serveur multijoueur.

/// Réglages du jeu. Unités : mètres, secondes, axe Y vers le haut.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Accélération de la gravité (m/s²).
    pub gravity: f32,
    /// Largeur de la map (m).
    pub map_width: f32,
    /// Vitesse d'une flèche à puissance minimale (m/s).
    pub arrow_speed_min: f32,
    /// Vitesse d'une flèche à puissance maximale (m/s).
    pub arrow_speed_max: f32,
    /// Pas de simulation (s).
    pub dt: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            gravity: 9.81,
            map_width: 100.0,
            arrow_speed_min: 10.0,
            arrow_speed_max: 35.0,
            dt: 1.0 / 60.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_sane() {
        let cfg = Config::default();
        assert!(cfg.gravity > 0.0);
        assert!(cfg.arrow_speed_min < cfg.arrow_speed_max);
        assert!(cfg.dt > 0.0 && cfg.dt < 0.1);
    }
}
