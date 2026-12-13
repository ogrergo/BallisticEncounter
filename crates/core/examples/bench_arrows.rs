//! Mesure du coût de la simulation avec beaucoup de flèches plantées.
//! cargo run --release -p ballistic-core --example bench_arrows
use ballistic_core::*;
use std::time::Instant;

fn main() {
    let cfg = Config::default();
    for n in [0usize, 100, 300, 600] {
        let mut w = World::duel(7, &cfg);
        let base = w.archers[0].pos.x;
        // Plante n flèches au sol entre les deux archers.
        for k in 0..n {
            let i = w.fire(
                0,
                Shot {
                    angle: 1.0,
                    power: 0.5,
                },
                &cfg,
            );
            let x = base + 2.0 + (k as f32 * 0.37) % 30.0;
            let a = &mut w.arrows[i];
            a.pos = Vec2::new(x, w.terrain.height_at(x));
            a.angle = -1.2;
            a.vel = Vec2::ZERO;
            a.state = ArrowState::Stuck;
            a.armed = true;
        }
        let shot = Shot {
            angle: 0.6,
            power: 0.8,
        };
        let t = Instant::now();
        for _ in 0..20 {
            std::hint::black_box(w.predict(0, shot, &cfg));
        }
        let predict = t.elapsed().as_secs_f64() * 1000.0 / 20.0;
        let t = Instant::now();
        std::hint::black_box(best_shot(&w, 1, 0, &cfg));
        let ai = t.elapsed().as_secs_f64() * 1000.0;
        let mut f = w.clone();
        f.launch(0, shot, &cfg);
        let t = Instant::now();
        let mut steps = 0;
        while !f.is_idle() {
            f.step(&cfg);
            steps += 1;
        }
        let step = t.elapsed().as_secs_f64() * 1e6 / steps.max(1) as f64;
        println!(
            "{n:4} plantées : aperçu {predict:7.2} ms/image, IA {ai:8.1} ms, pas {step:7.1} µs"
        );
    }
}
