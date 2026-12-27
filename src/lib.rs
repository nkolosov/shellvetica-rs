//! Runtime for the original Shellvetica font operating system.
//! Shellvetica's commands and state are encoded in OpenType GSUB rules.
//! We shape the complete text session; we do not emulate commands in Rust.
use rustybuzz::ttf_parser::{Face as OutlineFace, GlyphId, OutlineBuilder};
use rustybuzz::{Face, Feature, UnicodeBuffer};
use serde::Serialize;
use std::{fmt, fmt::Write as FmtWrite, str::FromStr};\n\npub mod terminal;

#[derive(Debug)]
pub enum EngineError {
    InvalidFont,
    Feature(String),
    Serialization(String),
}
impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFont => write!(f, "invalid or unsupported OpenType font"),
            Self::Feature(e) => write!(f, "invalid OpenType feature: {e}"),
            Self::Serialization(e) => write!(f, "serialization error: {e}"),
        }
    }
}
impl std::error::Error for EngineError {}

/// A persistent Shellvetica input buffer.
///
/// Commands are appended using the original prompt and Enter protocol. The
/// complete buffer is then shaped after each command; individual commands are
/// never executed independently.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    EmbeddedLineBreak,
}
impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmbeddedLineBreak => write!(f, "a REPL command must be a single line"),
        }
    }
}
impl std::error::Error for SessionError {}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append one user-entered command using Shellvetica's literal protocol:
    /// "$ " + command + a space, backslash, and newline.
    pub fn append_command(&mut self, command: &str) -> Result<(), SessionError> {
        if command.contains('\r') || command.contains('\n') {
            return Err(SessionError::EmbeddedLineBreak);
        }
        self.source.push_str("$ ");
        self.source.push_str(command);
        self.source.push(' ');
        self.source.push('\\');
        self.source.push('\n');
        Ok(())
    }

    /// Return the exact source buffer that must be shaped as a whole.
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn is_empty(&self) -> bool {
        self.source.is_empty()
    }

    pub fn shape(&self, engine: &Shellvetica) -> Result<ShapeResult, EngineError> {
        engine.shape(&self.source)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct GlyphRecord {
    pub id: u32,
    pub name: Option<String>,
    pub cluster: u32,
    pub x_advance: i32,
    pub y_advance: i32,
    pub x_offset: i32,
    pub y_offset: i32,
    /// TrueType outline in font units, suitable for an SVG path.
    pub outline: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct ShapeResult {
    pub source: String,
    pub glyph_count: usize,
    pub units_per_em: u16,
    pub total_x_advance: i64,
    pub glyphs: Vec<GlyphRecord>,
    pub glyph_stream: String,
}

#[derive(Default)]
struct SvgOutline {
    path: String,
}
impl SvgOutline {
    fn pair(&mut self, command: char, x: f32, y: f32) {
        let _ = write!(self.path, "{} {:.2} {:.2} ", command, x, y);
    }
}
impl OutlineBuilder for SvgOutline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pair('M', x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pair('L', x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let _ = write!(self.path, "Q {:.2} {:.2} {:.2} {:.2} ", x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let _ = write!(
            self.path,
            "C {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} ",
            x1, y1, x2, y2, x, y
        );
    }
    fn close(&mut self) {
        self.path.push_str("Z ");
    }
}

pub struct Shellvetica {
    font_data: Vec<u8>,
    features: Vec<Feature>,
}

impl Shellvetica {
    /// Load the user's original Shellvetica TTF/OTF without modifying its tables.
    pub fn from_bytes(font_data: Vec<u8>) -> Result<Self, EngineError> {
        if Face::from_slice(&font_data, 0).is_none() || OutlineFace::parse(&font_data, 0).is_err() {
            return Err(EngineError::InvalidFont);
        }
        let features =
            vec![Feature::from_str("calt=1").map_err(|e| EngineError::Feature(e.to_string()))?];
        Ok(Self {
            font_data,
            features,
        })
    }
    /// Enable or override an additional OpenType feature, for example ss01=1.
    pub fn set_feature(&mut self, value: &str) -> Result<(), EngineError> {
        let feature = Feature::from_str(value).map_err(|e| EngineError::Feature(e.to_string()))?;
        self.features.retain(|f| f.tag != feature.tag);
        self.features.push(feature);
        Ok(())
    }
    /// Execute the original font program by shaping the entire session buffer.
    /// Each shaped glyph also carries its original TrueType outline.
    pub fn shape(&self, source: &str) -> Result<ShapeResult, EngineError> {
        let face = Face::from_slice(&self.font_data, 0).ok_or(EngineError::InvalidFont)?;
        let outlines =
            OutlineFace::parse(&self.font_data, 0).map_err(|_| EngineError::InvalidFont)?;
        let units_per_em = outlines.units_per_em();
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(source);
        let shaped = rustybuzz::shape(&face, &self.features, buffer);
        let infos = shaped.glyph_infos();
        let positions = shaped.glyph_positions();
        let mut glyphs = Vec::with_capacity(infos.len());
        let mut stream = String::new();
        let mut total_x_advance = 0i64;
        for (info, pos) in infos.iter().zip(positions.iter()) {
            let id = info.glyph_id;
            let glyph_id = GlyphId(id as u16);
            let name = face.glyph_name(glyph_id).map(str::to_owned);
            if !stream.is_empty() {
                stream.push(' ');
            }
            stream.push_str(name.as_deref().unwrap_or("unnamed"));
            let mut outline = SvgOutline::default();
            let has_outline = outlines.outline_glyph(glyph_id, &mut outline).is_some();
            total_x_advance += pos.x_advance as i64;
            glyphs.push(GlyphRecord {
                id,
                name,
                cluster: info.cluster,
                x_advance: pos.x_advance,
                y_advance: pos.y_advance,
                x_offset: pos.x_offset,
                y_offset: pos.y_offset,
                outline: if has_outline {
                    Some(outline.path)
                } else {
                    None
                },
            });
        }
        Ok(ShapeResult {
            source: source.to_owned(),
            glyph_count: glyphs.len(),
            units_per_em,
            total_x_advance,
            glyphs,
            glyph_stream: stream,
        })
    }
    pub fn shape_json(&self, source: &str) -> Result<String, EngineError> {
        serde_json::to_string_pretty(&self.shape(source)?)
            .map_err(|e| EngineError::Serialization(e.to_string()))
    }
    pub fn glyph_count(&self) -> u16 {
        Face::from_slice(&self.font_data, 0)
            .map(|f| f.number_of_glyphs())
            .unwrap_or(0)
    }
}

#[cfg(feature = "wasm")]
mod wasm_api {
    use super::*;
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    pub struct WasmShellvetica {
        inner: Shellvetica,
    }
    #[wasm_bindgen]
    impl WasmShellvetica {
        #[wasm_bindgen(constructor)]
        pub fn new(font_data: &[u8]) -> Result<WasmShellvetica, JsValue> {
            let inner = Shellvetica::from_bytes(font_data.to_vec())
                .map_err(|e| JsValue::from_str(&e.to_string()))?;
            Ok(Self { inner })
        }
        pub fn shape_json(&self, source: &str) -> Result<String, JsValue> {
            self.inner
                .shape_json(source)
                .map_err(|e| JsValue::from_str(&e.to_string()))
        }
        pub fn glyph_count(&self) -> u32 {
            self.inner.glyph_count() as u32
        }
        pub fn set_feature(&mut self, feature: &str) -> Result<(), JsValue> {
            self.inner
                .set_feature(feature)
                .map_err(|e| JsValue::from_str(&e.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_appends_commands_with_the_original_protocol() {
        let mut session = Session::new();
        session.append_command("help").unwrap();
        session.append_command("version").unwrap();
        let expected = ["$ help", " \\", "\n", "$ version", " \\", "\n"].concat();
        assert_eq!(session.source(), expected);
        assert!(!session.is_empty());
    }

    #[test]
    fn session_rejects_embedded_line_breaks_without_mutating_state() {
        let mut session = Session::new();
        session.append_command("help").unwrap();
        let before = session.source().to_owned();
        assert_eq!(
            session.append_command("version\nquit"),
            Err(SessionError::EmbeddedLineBreak)
        );
        assert_eq!(session.source(), before);
    }

    #[test]
    fn empty_session_is_empty() {
        assert!(Session::new().is_empty());
    }

    #[test]
    fn rejects_non_font_data() {
        assert!(matches!(
            Shellvetica::from_bytes(b"not a font".to_vec()),
            Err(EngineError::InvalidFont)
        ));
    }
    #[test]
    fn rejects_truncated_sfnt() {
        let mut bytes = vec![0u8; 12];
        bytes[0..4].copy_from_slice(b"\0\x01\0\0");
        assert!(Shellvetica::from_bytes(bytes).is_err());
    }
    #[test]
    fn outlines_are_returned_for_shaped_glyphs_when_font_is_available() {
        let Ok(path) = std::env::var("SHELLVETICA_FONT") else {
            return;
        };
        let engine = Shellvetica::from_bytes(std::fs::read(path).unwrap()).unwrap();
        let result = engine.shape("$ ").unwrap();
        assert!(result.units_per_em > 0);
        assert!(result.total_x_advance > 0);
        assert!(result
            .glyphs
            .iter()
            .any(|g| g.outline.as_ref().is_some_and(|p| !p.is_empty())));
    }
}
