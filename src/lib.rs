//! Runtime for the original Shellvetica font operating system.
//! Shellvetica's commands and state are encoded in OpenType GSUB rules.
//! We shape the complete text session; we do not emulate commands in Rust.
use rustybuzz::{Face, Feature, UnicodeBuffer};
use serde::Serialize;
use std::{fmt, str::FromStr};

#[derive(Debug)]
pub enum EngineError { InvalidFont, Feature(String), Serialization(String) }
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

#[derive(Clone, Debug, Serialize)]
pub struct GlyphRecord {
    pub id: u32, pub name: Option<String>, pub cluster: u32,
    pub x_advance: i32, pub y_advance: i32, pub x_offset: i32, pub y_offset: i32,
}
#[derive(Clone, Debug, Serialize)]
pub struct ShapeResult {
    pub source: String, pub glyph_count: usize,
    pub glyphs: Vec<GlyphRecord>, pub glyph_stream: String,
}

pub struct Shellvetica { font_data: Vec<u8>, features: Vec<Feature> }

impl Shellvetica {
    /// Load the user's original Shellvetica TTF/OTF without modifying its tables.
    pub fn from_bytes(font_data: Vec<u8>) -> Result<Self, EngineError> {
        if Face::from_slice(&font_data, 0).is_none() { return Err(EngineError::InvalidFont); }
        let features = vec![Feature::from_str("calt=1").map_err(|e| EngineError::Feature(e.to_string()))?];
        Ok(Self { font_data, features })
    }
    /// Enable or override an additional OpenType feature, for example ss01=1.
    pub fn set_feature(&mut self, value: &str) -> Result<(), EngineError> {
        let feature = Feature::from_str(value).map_err(|e| EngineError::Feature(e.to_string()))?;
        self.features.retain(|f| f.tag != feature.tag);
        self.features.push(feature);
        Ok(())
    }
    /// Execute the original font program by shaping the entire session buffer.
    pub fn shape(&self, source: &str) -> Result<ShapeResult, EngineError> {
        let face = Face::from_slice(&self.font_data, 0).ok_or(EngineError::InvalidFont)?;
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(source);
        let shaped = rustybuzz::shape(&face, &self.features, buffer);
        let infos = shaped.glyph_infos();
        let positions = shaped.glyph_positions();
        let mut glyphs = Vec::with_capacity(infos.len());
        let mut stream = String::new();
        for (info, pos) in infos.iter().zip(positions.iter()) {
            let id = info.glyph_id;
            let name = face.glyph_name(rustybuzz::ttf_parser::GlyphId(id as u16)).map(str::to_owned);
            if !stream.is_empty() { stream.push(' '); }
            stream.push_str(name.as_deref().unwrap_or("unnamed"));
            glyphs.push(GlyphRecord {
                id, name, cluster: info.cluster,
                x_advance: pos.x_advance, y_advance: pos.y_advance,
                x_offset: pos.x_offset, y_offset: pos.y_offset,
            });
        }
        Ok(ShapeResult { source: source.to_owned(), glyph_count: glyphs.len(), glyphs, glyph_stream: stream })
    }
    pub fn shape_json(&self, source: &str) -> Result<String, EngineError> {
        serde_json::to_string_pretty(&self.shape(source)?).map_err(|e| EngineError::Serialization(e.to_string()))
    }
    pub fn glyph_count(&self) -> u16 {
        Face::from_slice(&self.font_data, 0).map(|f| f.number_of_glyphs()).unwrap_or(0)
    }
}

#[cfg(feature = "wasm")]
mod wasm_api {
    use super::*;
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    pub struct WasmShellvetica { inner: Shellvetica }
    #[wasm_bindgen]
    impl WasmShellvetica {
        #[wasm_bindgen(constructor)]
        pub fn new(font_data: &[u8]) -> Result<WasmShellvetica, JsValue> {
            let inner = Shellvetica::from_bytes(font_data.to_vec()).map_err(|e| JsValue::from_str(&e.to_string()))?;
            Ok(Self { inner })
        }
        pub fn shape_json(&self, source: &str) -> Result<String, JsValue> {
            self.inner.shape_json(source).map_err(|e| JsValue::from_str(&e.to_string()))
        }
        pub fn glyph_count(&self) -> u32 { self.inner.glyph_count() as u32 }
        pub fn set_feature(&mut self, feature: &str) -> Result<(), JsValue> {
            self.inner.set_feature(feature).map_err(|e| JsValue::from_str(&e.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn rejects_non_font_data() {
        assert!(matches!(Shellvetica::from_bytes(b"not a font".to_vec()), Err(EngineError::InvalidFont)));
    }
    #[test] fn rejects_truncated_sfnt() {
        let mut bytes = vec![0u8; 12];
        bytes[0..4].copy_from_slice(b"\0\x01\0\0");
        assert!(Shellvetica::from_bytes(bytes).is_err());
    }
}
