use ballistic_core::Config;
use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Ballistic Encounter".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let cfg = Config::default();

    loop {
        clear_background(Color::from_rgba(235, 235, 228, 255));

        // Sol provisoire : une simple ligne, remplacée par le terrain généré.
        let ground_y = screen_height() * 0.8;
        draw_line(0.0, ground_y, screen_width(), ground_y, 3.0, DARKGRAY);

        draw_text("Ballistic Encounter", 24.0, 48.0, 40.0, BLACK);
        draw_text(
            &format!(
                "Jalon 1 en cours - map {} m, gravite {} m/s2",
                cfg.map_width, cfg.gravity
            ),
            24.0,
            80.0,
            24.0,
            DARKGRAY,
        );

        next_frame().await;
    }
}
