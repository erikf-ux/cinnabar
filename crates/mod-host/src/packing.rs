//! Explicit permission declarations for locally packed SDK components.

use anyhow::Result;
use std::{borrow::Cow, path::Path};
use wasm_encoder::Encode;

/// Packs a guest and validates its optional permission request before writing the result.
pub(super) fn pack(source: &str, output: &str, grants: Option<&str>) -> Result<()> {
    let core = std::fs::read(source)?;
    let mut component = wit_component::ComponentEncoder::default()
        .module(&core)?
        .validate(true)
        .encode()?;
    if let Some(path) = grants {
        let request =
            mod_host::local_files::read(Path::new(path), mod_host::MAX_REQUESTED_GRANTS_BYTES)?;
        add_request(&mut component, &request)?;
    }
    std::fs::write(output, component)?;
    Ok(())
}

/// Packs a `player-mod` guest into one importable file that carries the screens of the package
/// directory `package` and, unless `grants` names a request, asks for its permissions.
pub(super) fn pack_package(
    package: &str,
    source: &str,
    output: &str,
    grants: Option<&str>,
) -> Result<()> {
    let core = std::fs::read(source)?;
    let mut component = wit_component::ComponentEncoder::default()
        .module(&core)?
        .validate(true)
        .encode()?;
    let (screens, manifest) = mod_host::package::screens_section(Path::new(package))?;
    add_section(&mut component, mod_api::SCREENS_SECTION, &screens);
    add_section(
        &mut component,
        mod_api::MOD_ID_SECTION,
        manifest.id.as_bytes(),
    );
    let request = match grants {
        Some(path) => {
            mod_host::local_files::read(Path::new(path), mod_host::MAX_REQUESTED_GRANTS_BYTES)?
        }
        None => serde_json::to_vec(&mod_host::ModGrants::from_manifest(&manifest))?,
    };
    add_request(&mut component, &request)?;
    mod_host::validate_source(&component)?;
    std::fs::write(output, component)?;
    Ok(())
}

fn add_section(component: &mut Vec<u8>, name: &str, data: &[u8]) {
    let section = wasm_encoder::CustomSection {
        name: Cow::Borrowed(name),
        data: Cow::Borrowed(data),
    };
    component.push(0);
    section.encode(component);
}

/// Adds a top-level request and uses the host's parser to reject malformed or duplicate grants.
fn add_request(component: &mut Vec<u8>, request: &[u8]) -> Result<()> {
    add_section(component, mod_host::REQUESTED_GRANTS_SECTION, request);
    let _ = mod_host::declarations_snapshot(component)?.requested?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_requests_are_visible_and_invalid_or_duplicate_requests_fail() {
        let empty = wat::parse_str("(component)").unwrap();
        let mut component = empty.clone();
        let request = include_bytes!("../../../examples/mods/portal-view/grants.json");
        add_request(&mut component, request).unwrap();
        let grants = mod_host::declarations_snapshot(&component)
            .unwrap()
            .requested
            .unwrap()
            .unwrap();
        assert!(grants.world_draw && grants.render_material);
        assert!(!grants.render_through_walls);
        assert!(add_request(&mut component, request).is_err());
        assert!(add_request(&mut empty.clone(), br#"{"unknown":true}"#).is_err());
    }
}
