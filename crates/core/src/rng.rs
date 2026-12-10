/// Générateur pseudo-aléatoire à graine (SplitMix64).
///
/// Simple, rapide et identique sur toutes les plateformes. Il sert à générer
/// la map et les positions ; ce n'est pas un générateur cryptographique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Nombre dans [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        // 24 bits de mantisse : valeurs exactement représentables.
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Nombre dans [lo, hi).
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }

    /// Tirage selon une loi normale centrée réduite (Box-Muller).
    pub fn gaussian(&mut self) -> f32 {
        // 1 - u évite ln(0).
        let u1 = 1.0 - self.next_f32();
        let u2 = self.next_f32();
        libm::sqrtf(-2.0 * libm::logf(u1)) * libm::cosf(core::f32::consts::TAU * u2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn floats_stay_in_range() {
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            let x = r.range(-3.0, 5.0);
            assert!((-3.0..5.0).contains(&x));
        }
    }
}
