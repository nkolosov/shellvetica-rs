//! Rasterize shaped TrueType outlines into ANSI true-colour half-blocks.
use crate::ShapeResult;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

/// Render a shaped session into a terminal-sized ANSI image.
///
/// Each terminal cell represents two vertical pixels using U+2580 (▀).
/// This uses ordinary ANSI true-colour sequences and does not require a
/// terminal-specific graphics protocol such as Kitty or Sixel.
pub fn render(result: &ShapeResult, columns: u32, rows: u32) -> Result<String, String> {
    let width = columns.clamp(20, 240);
    let height = rows.clamp(8, 120).saturating_mul(2);
    let upem = result.units_per_em.max(1) as f32;
    let line_count = result.source.matches('\n').count() + 1;
    let line_height = upem * 1.2;

    let mut line_x = vec![0.0f32; line_count];
    let mut placements = Vec::with_capacity(result.glyphs.len());
    for glyph in &result.glyphs {
        let cluster = (glyph.cluster as usize).min(result.source.len());
        let line = result.source[..cluster]
            .bytes()
            .filter(|b| *b == b'\\n')
            .count();
        let line = line.min(line_count - 1);
        let x = line_x[line];
        placements.push((glyph, line, x));
        line_x[line] += glyph.x_advance as f32;
    }
    let max_advance = line_x.iter().copied().fold(0.0f32, f32::max).max(1.0);
    let content_height = line_count as f32 * line_height;
    let scale = ((width.saturating_sub(2)) as f32 / max_advance)
        .min((height.saturating_sub(2)) as f32 / content_height)
        .max(0.0001);
    let left = ((width as f32 - max_advance * scale) / 2.0).max(1.0);
    let top = ((height as f32 - content_height * scale) / 2.0).max(1.0);

    let mut pixmap = Pixmap::new(width, height)
        .ok_or_else(|| format!("cannot allocate terminal raster {width}x{height}"))?;
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);

    for (glyph, line, pen_x) in placements {
        let Some(data) = glyph.outline.as_deref() else {
            continue;
        };
        if data.is_empty() {
            continue;
        }
        let path = parse_outline(data)?;
        let baseline = top + (line as f32 * line_height + upem * 0.9) * scale;
        let tx = left + (pen_x + glyph.x_offset as f32) * scale;
        let ty = baseline - glyph.y_offset as f32 * scale;
        let transform = Transform::from_row(scale, 0.0, 0.0, -scale, tx, ty);
        pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }

    let pixels = pixmap.data();
    let mut output = String::new();
    for y in (0..height).step_by(2) {
        let mut last_top = None;
        let mut last_bottom = None;
        for x in 0..width {
            let top_on = is_ink(pixels, width, x, y);
            let bottom_on = y + 1 < height && is_ink(pixels, width, x, y + 1);
            let fg = if top_on { 255 } else { 0 };
            let bg = if bottom_on { 255 } else { 0 };
            if last_top != Some(fg) {
                output.push_str(if fg == 255 {
                    "\x1b[38;2;255;255;255m"
                } else {
                    "\x1b[38;2;0;0;0m"
                });
                last_top = Some(fg);
            }
            if last_bottom != Some(bg) {
                output.push_str(if bg == 255 {
                    "\x1b[48;2;255;255;255m"
                } else {
                    "\x1b[48;2;0;0;0m"
                });
                last_bottom = Some(bg);
            }
            output.push(if top_on || bottom_on { '▀' } else { ' ' });
        }
        output.push_str("\x1b[0m\n");
    }
    Ok(output)
}

fn is_ink(pixels: &[u8], width: u32, x: u32, y: u32) -> bool {
    let offset = ((y * width + x) * 4 + 3) as usize;
    pixels.get(offset).copied().unwrap_or(0) > 16
}

fn parse_outline(source: &str) -> Result<tiny_skia::Path, String> {
    let tokens: Vec<&str> = source.split_whitespace().collect();
    let mut builder = PathBuilder::new();
    let mut index = 0;
    while index < tokens.len() {
        let command = tokens[index];
        index += 1;
        let count = match command {
            "M" | "L" => 2,
            "Q" => 4,
            "C" => 6,
            "Z" => {
                builder.close();
                continue;
            }
            other => return Err(format!("unsupported outline command: {other}")),
        };
        if index + count > tokens.len() {
            return Err("truncated glyph outline".to_owned());
        }
        let mut values = [0.0f32; 6];
        for value in values.iter_mut().take(count) {
            *value = tokens[index]
                .parse::<f32>()
                .map_err(|_| "invalid coordinate in glyph outline".to_owned())?;
            index += 1;
        }
        match command {
            "M" => builder.move_to(values[0], values[1]),
            "L" => builder.line_to(values[0], values[1]),
            "Q" => builder.quad_to(values[0], values[1], values[2], values[3]),
            "C" => builder.cubic_to(
                values[0], values[1], values[2], values[3], values[4], values[5],
            ),
            _ => unreachable!(),
        }
    }
    builder
        .finish()
        .ok_or_else(|| "glyph outline produced an empty path".to_owned())
}

#[cfg(test)]
mod tests {
    use super::parse_outline;

    #[test]
    fn parses_all_outline_segment_types() {
        let path = parse_outline("M 0 0 L 10 0 Q 12 5 10 10 C 8 12 2 12 0 10 Z")
            .expect("valid generated outline");
        assert!(!path.bounds().width().is_nan());
    }

    #[test]
    fn rejects_unknown_outline_commands() {
        assert!(parse_outline("A 0 0").is_err());
    }

    #[test]
    fn renders_a_shaped_outline_to_ansi_half_blocks() {
        use crate::{GlyphRecord, ShapeResult};

        let result = ShapeResult {
            source: "A".to_owned(),
            glyph_count: 1,
            units_per_em: 1000,
            total_x_advance: 600,
            glyphs: vec![GlyphRecord {
                id: 1,
                name: Some("A".to_owned()),
                cluster: 0,
                x_advance: 600,
                y_advance: 0,
                x_offset: 0,
                y_offset: 0,
                outline: Some("M 0 0 L 500 0 L 500 700 L 0 700 Z".to_owned()),
            }],
            glyph_stream: "A".to_owned(),
        };

        let rendered = super::render(&result, 80, 24).expect("render valid outline");
        assert!(rendered.contains('▀'));
        assert!(rendered.contains("\x1b[38;2;"));
    }
}
