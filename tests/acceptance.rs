use shellvetica::{EngineError, Session, Shellvetica};
use std::process::Command;

#[test]
fn rejects_invalid_font_before_execution() {
    let result = Shellvetica::from_bytes(b"not an OpenType font".to_vec());
    assert!(matches!(result, Err(EngineError::InvalidFont)));
}

fn compare_with_harfbuzz(runtime: &Shellvetica, font_path: &str, source: &str) {
    let rust = runtime.shape(source).expect("RustyBuzz shaping");
    let output = Command::new("hb-shape")
        .args([
            "--output-format=json",
            "--no-glyph-names",
            "--single-par",
            "--shapers=ot",
            "--features=calt=1",
            font_path,
            source,
        ])
        .output()
        .expect("hb-shape must be installed in the differential-test job");
    assert!(
        output.status.success(),
        "hb-shape failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let hb: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("hb-shape must return JSON");
    let hb_glyphs = hb.as_array().expect("hb-shape JSON must be an array");
    assert_eq!(
        rust.glyphs.len(),
        hb_glyphs.len(),
        "glyph count differs for {source:?}"
    );

    for (index, (rust_glyph, hb_glyph)) in rust.glyphs.iter().zip(hb_glyphs).enumerate() {
        let hb_id = hb_glyph["g"]
            .as_u64()
            .or_else(|| hb_glyph["g"].as_str().and_then(|s| s.parse::<u64>().ok()))
            .expect("numeric glyph ID from --no-glyph-names") as u32;
        assert_eq!(
            rust_glyph.id, hb_id,
            "glyph ID differs at {index} for {source:?}"
        );
        for (field, actual, expected) in [
            (
                "cluster",
                rust_glyph.cluster as i64,
                hb_glyph["cl"].as_i64().unwrap(),
            ),
            (
                "x_advance",
                rust_glyph.x_advance as i64,
                hb_glyph["ax"].as_i64().unwrap(),
            ),
            (
                "y_advance",
                rust_glyph.y_advance as i64,
                hb_glyph["ay"].as_i64().unwrap(),
            ),
            (
                "x_offset",
                rust_glyph.x_offset as i64,
                hb_glyph["dx"].as_i64().unwrap(),
            ),
            (
                "y_offset",
                rust_glyph.y_offset as i64,
                hb_glyph["dy"].as_i64().unwrap(),
            ),
        ] {
            assert_eq!(
                actual, expected,
                "{field} differs at glyph {index} for {source:?}"
            );
        }
    }
}

#[test]
fn original_font_smoke_and_harfbuzz_differential_tests() {
    let Ok(path) = std::env::var("SHELLVETICA_FONT") else {
        return;
    };
    let bytes = std::fs::read(&path).expect("read original Shellvetica font");
    let runtime = Shellvetica::from_bytes(bytes).expect("parse original Shellvetica font");
    assert_eq!(runtime.glyph_count(), 44_467);

    for source in [
        "$ ",
        "$ help \\",
        "$ version \\",
        "$ help \\\n$ version \\",
        "$ help \\\n$ version \\\n$ ",
    ] {
        let result = runtime.shape(source).expect("shape original font session");
        assert!(!result.glyphs.is_empty());
        assert!(result.units_per_em > 0);
        assert!(result.total_x_advance > 0);
        assert!(result.glyphs.iter().any(|g| g.name.is_some()));
        assert!(result
            .glyphs
            .iter()
            .any(|g| g.outline.as_ref().is_some_and(|p| !p.is_empty())));
        compare_with_harfbuzz(&runtime, &path, source);
    }

    // Exercise the same persistent command builder used by the interactive CLI.
    let mut session = Session::new();
    session
        .append_command("help")
        .expect("append first command");
    session
        .append_command("version")
        .expect("append second command");
    let shaped = session.shape(&runtime).expect("shape accumulated session");
    assert_eq!(shaped.source, session.source());
    assert_eq!(shaped.source, "$ help \\\n$ version \\\n");
    compare_with_harfbuzz(&runtime, &path, session.source());
}
