use shellvetica::{EngineError, Shellvetica};

#[test]
fn rejects_invalid_font_before_execution() {
    let result = Shellvetica::from_bytes(b"not an OpenType font".to_vec());
    assert!(matches!(result, Err(EngineError::InvalidFont)));
}

#[test]
fn original_font_smoke_test_when_path_is_supplied() {
    let Ok(path) = std::env::var("SHELLVETICA_FONT") else { return; };
    let bytes = std::fs::read(path).expect("read original Shellvetica font");
    let runtime = Shellvetica::from_bytes(bytes).expect("parse original Shellvetica font");
    assert_eq!(runtime.glyph_count(), 44_467);
    let result = runtime.shape("$ help \\").expect("shape initial command");
    assert!(!result.glyphs.is_empty());
    assert!(result.glyphs.iter().any(|g| g.name.is_some()));
    assert!(result.units_per_em > 0);
    assert!(result.total_x_advance > 0);
    assert!(result.glyphs.iter().any(|g| g.outline.as_ref().is_some_and(|path| !path.is_empty())));
}
