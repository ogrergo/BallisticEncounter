//! De quoi peindre la scène du menu et du salon : la lumière (jour, heure
//! dorée, nuit, lueur du feu), les halos et les textes.
//!
//! La lumière est un filtre de couleur posé par un « material » sur tout ce
//! qui est dessiné : l'archer, les arbres ou les textes gardent leurs couleurs
//! habituelles et n'ont pas à connaître l'heure. Ce material garde aussi le
//! canevas opaque : ici, une transparence ne laisse pas voir la page derrière.

use crate::style::{self, Pen};
use macroquad::material::{load_material, Material, MaterialParams};
use macroquad::miniquad::{
    BlendFactor, BlendState, BlendValue, Equation, PipelineParams, UniformDesc, UniformType,
};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
use std::cell::Cell;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Taille de la scène : elle tient toujours en entier dans la fenêtre.
pub const STAGE: Vec2 = Vec2::new(1280.0, 720.0);

/// Couleur des textes.
pub const TEXT: Color = style::rgb(0x343930);

/// Filtres de la lumière : heure dorée, nuit, nuit près du feu.
const GOLDEN: Vec3 = Vec3::new(1.03, 0.9, 0.8);
const NIGHT: Vec3 = Vec3::new(0.47, 0.53, 0.76);
const FIRELIGHT: Vec3 = Vec3::new(1.02, 0.92, 0.77);

const VERTEX: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}";

const FRAGMENT: &str = "#version 100
varying highp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
uniform highp vec4 Tint;
void main() {
    gl_FragColor = color * texture2D(Texture, uv) * Tint;
}";

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
}

/// La place de la scène dans la fenêtre : `x_écran = x * scale + origin.x`.
#[derive(Clone, Copy)]
pub struct Frame {
    pub scale: f32,
    pub origin: Vec2,
}

impl Frame {
    /// Scène centrée dans la fenêtre, remontée de `lift` pixels.
    pub fn fit(lift: f32) -> Self {
        let screen = vec2(screen_width(), screen_height());
        let scale = (screen / STAGE).min_element().max(0.05);
        Self {
            scale,
            origin: (screen - STAGE * scale) / 2.0 - vec2(0.0, lift),
        }
    }

    pub fn to_stage(self, p: Vec2) -> Vec2 {
        (p - self.origin) / self.scale
    }

    pub fn to_screen(self, r: Rect) -> Rect {
        let at = r.point() * self.scale + self.origin;
        Rect::new(at.x, at.y, r.w * self.scale, r.h * self.scale)
    }

    /// Ce que la fenêtre montre, en coordonnées de la scène.
    pub fn visible(self) -> Rect {
        let lo = self.to_stage(Vec2::ZERO);
        let hi = self.to_stage(vec2(screen_width(), screen_height()));
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }
}

pub struct Paint {
    lit: Material,
    glow: Material,
    semi: Font,
    bold: Font,
    pub frame: Cell<Frame>,
    /// Nuit et heure dorée, de 0 à 1.
    night: Cell<f32>,
    gold: Cell<f32>,
    tint: Cell<Vec3>,
}

impl Paint {
    pub fn new() -> Self {
        let font = |bytes: &[u8]| load_ttf_font_from_bytes(bytes).expect("police Fredoka");
        Self {
            lit: material(BlendValue::SourceAlpha, false),
            glow: material(BlendValue::SourceAlpha, true),
            semi: font(include_bytes!("../../assets/Fredoka-SemiBold.ttf")),
            bold: font(include_bytes!("../../assets/Fredoka-Bold.ttf")),
            frame: Cell::new(Frame {
                scale: 1.0,
                origin: Vec2::ZERO,
            }),
            night: Cell::new(0.0),
            gold: Cell::new(0.0),
            tint: Cell::new(Vec3::ZERO),
        }
    }

    /// Commence à peindre dans la scène, avec cette lumière. `sway` décale
    /// toute l'image (px de scène).
    pub fn begin(&self, frame: Frame, sway: f32, night: f32, gold: f32) {
        self.frame.set(frame);
        self.night.set(night);
        self.gold.set(gold);
        self.stage_camera(sway);
        self.set_tint(Vec3::ONE);
        gl_use_material(&self.lit);
    }

    /// Caméra de la scène, y vers le bas.
    pub fn stage_camera(&self, sway: f32) {
        let f = self.frame.get();
        let screen = vec2(screen_width(), screen_height());
        set_camera(&Camera2D {
            target: f.to_stage(screen / 2.0) - vec2(0.0, sway),
            zoom: vec2(2.0, 2.0) * f.scale / screen,
            ..Default::default()
        });
    }

    pub fn end(&self) {
        gl_use_default_material();
        set_default_camera();
    }

    /// Voile de couleur sur toute la fenêtre, `alpha` de 0 à 1.
    pub fn veil(&self, color: Color, alpha: f32) {
        set_default_camera();
        self.set_tint(Vec3::ONE);
        gl_use_material(&self.lit);
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            fade(color, alpha),
        );
        gl_use_default_material();
    }

    pub fn night(&self) -> f32 {
        self.night.get()
    }

    /// Éclaire la suite par la lumière du moment, plus ou moins (`lit`, de 0
    /// à 1) réchauffée par le feu.
    pub fn light(&self, lit: f32) {
        let night = NIGHT.lerp(FIRELIGHT, lit);
        self.set_tint(
            Vec3::ONE.lerp(GOLDEN, self.gold.get()) * Vec3::ONE.lerp(night, self.night.get()),
        );
    }

    /// Peint la suite sans filtre (ciel, étoiles, flammes).
    pub fn raw(&self) {
        self.set_tint(Vec3::ONE);
    }

    fn set_tint(&self, tint: Vec3) {
        // Changer le filtre coupe le lot de triangles en cours : seulement
        // quand il change.
        if self.tint.replace(tint) != tint {
            self.lit.set_uniform("Tint", tint.extend(1.0));
        }
    }

    /// Halo chaud qui s'ajoute à ce qui est dessous.
    pub fn glow(&self, c: Vec2, radius: Vec2, strength: f32) {
        if strength <= 0.004 {
            return;
        }
        self.glow.set_uniform("Tint", Vec4::ONE);
        gl_use_material(&self.glow);
        let warm = |a: f32| Color::new(1.0, 0.62, 0.3, (a * strength).min(1.0));
        halo(
            c,
            radius,
            &[
                (0.0, 1.0),
                (0.18, 0.68),
                (0.4, 0.4),
                (0.7, 0.13),
                (1.0, 0.0),
            ],
            warm,
        );
        gl_use_material(&self.lit);
    }

    /// Halo d'une couleur donnée, posé par-dessus (lune, soleil).
    pub fn haze(&self, c: Vec2, radius: f32, color: Color, strength: f32) {
        if strength > 0.004 {
            halo(
                c,
                Vec2::splat(radius),
                &[(0.0, 1.0), (0.5, 0.45), (1.0, 0.0)],
                |a| fade(color, a * strength),
            );
        }
    }

    // ---------- Textes ----------

    fn font(&self, bold: bool) -> &Font {
        if bold {
            &self.bold
        } else {
            &self.semi
        }
    }

    /// Taille de police nette à l'écran, et l'échelle qui la ramène à `size`
    /// dans la scène.
    fn sharp(&self, size: f32) -> (u16, f32) {
        let px = (size * self.frame.get().scale).round().max(4.0);
        (px as u16, size / px)
    }

    pub fn width(&self, text: &str, size: f32) -> f32 {
        let (px, scale) = self.sharp(size);
        measure_text(text, Some(&self.semi), px, scale).width
    }

    /// Taille, à partir de `size`, pour que `text` tienne dans `width`.
    pub fn fit(&self, text: &str, size: f32, width: f32) -> f32 {
        let w = self.width(text, size);
        if w > width {
            size * width / w
        } else {
            size
        }
    }

    /// Texte dont le milieu (en hauteur) est à `at.y`.
    pub fn text(&self, text: &str, at: Vec2, size: f32, color: Color, align: Align) {
        self.write(text, at, size, color, align, false, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &self,
        text: &str,
        at: Vec2,
        size: f32,
        color: Color,
        align: Align,
        bold: bool,
        rotation: f32,
    ) {
        let (px, scale) = self.sharp(size);
        let font = self.font(bold);
        let back = match align {
            Align::Left => 0.0,
            Align::Center => measure_text(text, Some(font), px, scale).width / 2.0,
        };
        // Du milieu du texte au début de sa ligne de base.
        let start = at + Vec2::from_angle(rotation).rotate(vec2(-back, size * 0.345));
        draw_text_ex(
            text,
            start.x,
            start.y,
            TextParams {
                font: Some(font),
                font_size: px,
                font_scale: scale,
                rotation,
                color,
                ..Default::default()
            },
        );
    }

    /// Un mot du logo : contour, ombre et couleur ; `at` = début de la ligne
    /// de base.
    pub fn logo(&self, word: &str, at: Vec2, size: f32, color: Color) {
        let (px, scale) = self.sharp(size);
        let put = |d: Vec2, color: Color| {
            draw_text_ex(
                word,
                at.x + d.x,
                at.y + d.y,
                TextParams {
                    font: Some(&self.bold),
                    font_size: px,
                    font_scale: scale,
                    color,
                    ..Default::default()
                },
            );
        };
        let r = size * 0.03 + 2.2;
        for i in 0..24 {
            put(Vec2::from_angle(i as f32 / 24.0 * TAU) * r, style::OUTLINE);
        }
        put(vec2(1.4, 1.8), style::shade(color));
        put(vec2(-1.4, -1.8), color);
    }

    /// Plusieurs lignes centrées de largeur `width` au plus, la première à
    /// hauteur `at.y`. Renvoie le nombre de lignes.
    pub fn paragraph(&self, text: &str, at: Vec2, size: f32, width: f32, color: Color) -> usize {
        let mut lines: Vec<String> = vec![String::new()];
        for word in text.split(' ') {
            let last = lines.last_mut().expect("au moins une ligne");
            let longer = if last.is_empty() {
                word.to_string()
            } else {
                format!("{last} {word}")
            };
            if last.is_empty() || self.width(&longer, size) <= width {
                *last = longer;
            } else {
                lines.push(word.to_string());
            }
        }
        for (i, line) in lines.iter().enumerate() {
            let y = at.y + i as f32 * size * 1.3;
            self.text(line, vec2(at.x, y), size, color, Align::Center);
        }
        lines.len()
    }

    // ---------- Formes de l'interface ----------

    /// Rectangle à coins ronds avec contour et ombre.
    pub fn slab(&self, r: Rect, radius: f32, color: Color) {
        let points = style::round_rect(r.point(), r.point() + r.size(), radius);
        Pen::screen(2.4).shape(&points, color, 5.0);
    }

    /// Liseré autour d'une case (survol, clavier).
    pub fn ring(&self, r: Rect, radius: f32, color: Color) {
        let grow = 6.0;
        let lo = r.point() - Vec2::splat(grow);
        let hi = r.point() + r.size() + Vec2::splat(grow);
        let mut points = style::round_rect(lo, hi, radius + grow);
        points.push(points[0]);
        Pen::screen(0.0).stroke(&points, 4.0, color);
    }

    /// Ne peint plus que dans `r` (coordonnées de la scène), ou partout.
    pub fn clip(&self, r: Option<Rect>) {
        let area = r.map(|r| {
            let r = self.frame.get().to_screen(r);
            let k = miniquad::window::dpi_scale();
            (
                (r.x * k) as i32,
                (r.y * k) as i32,
                (r.w * k).ceil() as i32,
                (r.h * k).ceil() as i32,
            )
        });
        let gl = unsafe { get_internal_gl().quad_gl };
        gl.scissor(area);
    }
}

pub fn fade(c: Color, alpha: f32) -> Color {
    Color::new(c.r, c.g, c.b, alpha.clamp(0.0, 1.0))
}

/// Dessine ce que fait `light` par transparence, sans que la page, blanche, ne
/// se voie à travers le canevas.
pub fn glowing(light: impl FnOnce()) {
    static GLOW: OnceLock<Material> = OnceLock::new();
    let glow = GLOW.get_or_init(|| material(BlendValue::SourceAlpha, false));
    glow.set_uniform("Tint", Vec4::ONE);
    gl_use_material(glow);
    light();
    gl_use_default_material();
}

/// Un « material » qui mélange les couleurs sans toucher à l'opacité du
/// canevas ; `additive` = ajoute la lumière au lieu de recouvrir.
pub fn material(source: BlendValue, additive: bool) -> Material {
    let onto = if additive {
        BlendFactor::One
    } else {
        BlendFactor::OneMinusValue(source)
    };
    load_material(
        ShaderSource::Glsl {
            vertex: VERTEX,
            fragment: FRAGMENT,
        },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(source),
                    onto,
                )),
                // L'opacité du canevas ne change jamais.
                alpha_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Zero,
                    BlendFactor::One,
                )),
                ..Default::default()
            },
            uniforms: vec![UniformDesc::new("Tint", UniformType::Float4)],
            ..Default::default()
        },
    )
    .expect("material de la scène")
}

/// Anneaux dégradés autour de `c` ; `stops` = (rayon, force).
fn halo(c: Vec2, radius: Vec2, stops: &[(f32, f32)], color: impl Fn(f32) -> Color) {
    const N: usize = 40;
    let mut vertices = Vec::with_capacity(stops.len() * N);
    let mut indices: Vec<u16> = Vec::new();
    for (ring, &(r, a)) in stops.iter().enumerate() {
        for i in 0..N {
            let p = c + Vec2::from_angle(i as f32 / N as f32 * TAU) * radius * r;
            vertices.push(Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, color(a)));
            if ring > 0 {
                let (j, inner) = ((i + 1) % N, (ring - 1) * N);
                let outer = ring * N;
                let quad = [
                    inner + i,
                    inner + j,
                    outer + j,
                    inner + i,
                    outer + j,
                    outer + i,
                ];
                indices.extend(quad.map(|v| v as u16));
            }
        }
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Dégradé vertical dans `r` ; `stops` = (place de 0 à 1, couleur).
pub fn gradient(r: Rect, stops: &[(f32, Color)]) {
    let mut vertices = Vec::new();
    let mut indices: Vec<u16> = Vec::new();
    for (i, &(k, color)) in stops.iter().enumerate() {
        let y = r.y + r.h * k;
        for x in [r.x, r.right()] {
            vertices.push(Vertex::new(x, y, 0.0, 0.0, 0.0, color));
        }
        if i > 0 {
            let v = (i as u16 - 1) * 2;
            indices.extend([v, v + 1, v + 3, v, v + 3, v + 2]);
        }
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}
