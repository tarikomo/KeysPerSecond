use tiny_skia::{ColorU8, Pixmap, PremultipliedColorU8};

use crate::config::ThemeSettings;

const IMG_LOWER_RIGHT: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_lower_right.png");
const IMG_LOWER_LEFT: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_lower_left.png");
const IMG_LOWER_MIDDLE: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_lower_middle.png");
const IMG_SIDE_LEFT: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_side_left.png");
const IMG_SIDE_RIGHT: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_side_right.png");
const IMG_UPPER_RIGHT: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_upper_right.png");
const IMG_UPPER_LEFT: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_upper_left.png");
const IMG_UPPER_MIDDLE: &[u8] = include_bytes!("../../KeysPerSecond/resources/graph_upper_middle.png");
const IMG_CHECKMARK: &[u8] = include_bytes!("../../KeysPerSecond/resources/checkmark.png");
const IMG_ARROW: &[u8] = include_bytes!("../../KeysPerSecond/resources/arrow.png");

#[derive(Clone)]
pub struct ColorResources {
    pub graph_lower_right: Pixmap,
    pub graph_lower_left: Pixmap,
    pub graph_lower_middle: Pixmap,
    pub graph_side_left: Pixmap,
    pub graph_side_right: Pixmap,
    pub graph_upper_right: Pixmap,
    pub graph_upper_left: Pixmap,
    pub graph_upper_middle: Pixmap,
    pub checkmark: Pixmap,
    pub arrow: Pixmap,
    pub alpha_aqua: [u8; 4],   // RGBA non-premultiplied
    pub active_color: [u8; 3], // RGB
    pub transparency: bool,
}

impl ColorResources {
    pub fn prepare(theme: &ThemeSettings) -> Self {
        let fg = theme.get_foreground();
        let transparency = theme.is_transparency_required();

        let (alpha_aqua, active_color, custom) = if theme.custom_colors {
            (
                [fg.r, fg.g, fg.b, 51],
                [
                    ((221u16 + 2 * fg.r as u16) / 3) as u8,
                    ((255u16 + 2 * fg.g as u16) / 3) as u8,
                    ((255u16 + 2 * fg.b as u16) / 3) as u8,
                ],
                true,
            )
        } else {
            ([0, 255, 255, 51], [221, 255, 255], false)
        };

        let load = |bytes: &[u8], do_dye: bool| -> Pixmap {
            let mut pm = decode_png(bytes);
            if do_dye {
                dye_pixmap(&mut pm, fg.r, fg.g, fg.b);
            }
            pm
        };

        Self {
            graph_lower_right: load(IMG_LOWER_RIGHT, custom),
            graph_lower_left: load(IMG_LOWER_LEFT, custom),
            graph_lower_middle: load(IMG_LOWER_MIDDLE, custom),
            graph_side_left: load(IMG_SIDE_LEFT, custom),
            graph_side_right: load(IMG_SIDE_RIGHT, custom),
            graph_upper_right: load(IMG_UPPER_RIGHT, custom),
            graph_upper_left: load(IMG_UPPER_LEFT, custom),
            graph_upper_middle: load(IMG_UPPER_MIDDLE, custom),
            checkmark: load(IMG_CHECKMARK, true),
            arrow: load(IMG_ARROW, true),
            alpha_aqua,
            active_color,
            transparency,
        }
    }
}

fn decode_png(bytes: &[u8]) -> Pixmap {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().expect("valid PNG");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("PNG frame");
    let mut pm = Pixmap::new(info.width, info.height).expect("pixmap");
    let pixels = pm.pixels_mut();
    for (i, chunk) in buf[..info.buffer_size()].chunks_exact(4).enumerate() {
        let c = ColorU8::from_rgba(chunk[0], chunk[1], chunk[2], chunk[3]).premultiply();
        pixels[i] = c;
    }
    pm
}

fn dye_pixmap(pm: &mut Pixmap, fg_r: u8, fg_g: u8, fg_b: u8) {
    for px in pm.pixels_mut() {
        let a = px.alpha();
        if a == 0 {
            continue;
        }
        // Un-premultiply to match Java BufferedImage ARGB
        let a_f = a as f32 / 255.0;
        let orig_r = ((px.red() as f32 / a_f).round().clamp(0.0, 255.0)) as u16;
        let orig_g = ((px.green() as f32 / a_f).round().clamp(0.0, 255.0)) as u16;
        let orig_b = ((px.blue() as f32 / a_f).round().clamp(0.0, 255.0)) as u16;
        let r = ((orig_r + 2 * fg_r as u16) / 3) as u8;
        let g = ((orig_g + 2 * fg_g as u16) / 3) as u8;
        let b = ((orig_b + 2 * fg_b as u16) / 3) as u8;
        *px = ColorU8::from_rgba(r, g, b, a).premultiply();
    }
}

#[inline]
pub fn premul_from_rgba(r: u8, g: u8, b: u8, a: u8) -> PremultipliedColorU8 {
    ColorU8::from_rgba(r, g, b, a).premultiply()
}
