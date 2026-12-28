//! Offline regression fixture. Only the graphics, metadata and display blocks, no user data.
use larp_settings_core::{
    registry::{RAW_BLOCK_REGISTRY, REGISTRY},
    toml::LmbDoc,
};
#[test]
fn vice_natural_uses_supported_settings() {
    let source = include_str!("vice_natural.toml");
    let (doc, issues) = LmbDoc::parse_with_issues(source);
    assert!(issues.is_empty(), "{issues:?}");
    let mut keys = 0;
    for def in REGISTRY {
        if let Some(value) = doc.get(def.section, def.key) {
            let text = value.scalar_text().unwrap();
            assert!(def.accepts(&text), "{}: {text}", def.key);
            keys += 1;
        }
    }
    for def in RAW_BLOCK_REGISTRY {
        if let Some(value) = doc.get("raw_block", def.key) {
            let text = value.scalar_text().unwrap();
            assert!(def.accepts(&text), "{}: {text}", def.key);
            keys += 1;
        }
    }
    assert_eq!(keys, source.lines().filter(|l| l.contains(" = ")).count());
    assert_eq!(
        doc.get("graphics", "fg_multiplier").unwrap().as_str(),
        Some("2x")
    );
    for key in [
        "motion_blur",
        "depth_of_field",
        "vignette",
        "aim_vignette",
        "ray_reconstruction",
    ] {
        assert_eq!(doc.get("graphics", key).unwrap().as_bool(), Some(false));
    }
}
