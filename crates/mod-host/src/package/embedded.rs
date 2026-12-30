//! A package's manifest and templates carried inside its one importable component file.

use super::{MAX_MANIFEST_BYTES, Package, template_files};
use anyhow::{Result, anyhow, ensure};
use experience_sdk::mod_manifest::ModManifest;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path, sync::Arc};

/// The JSON of [`mod_api::SCREENS_SECTION`].
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    manifest: String,
    #[serde(default)]
    templates: BTreeMap<String, String>,
}

impl Package {
    /// Checks the embedded screens `section` of the component file `source`. The file is one
    /// unit, so its manifest lists no hashes and its component is left empty here.
    pub(crate) fn embedded(section: &[u8], source: &[u8]) -> Result<Self> {
        let Section {
            manifest,
            mut templates,
        } = serde_json::from_slice(section)?;
        ensure!(
            manifest.len() <= MAX_MANIFEST_BYTES,
            "embedded manifest exceeds byte limit"
        );
        let manifest = ModManifest::parse_declarations(&manifest)
            .map_err(|error| anyhow!("embedded mod.toml: {error}"))?;
        ensure!(
            manifest.files.is_empty() && manifest.textures.is_empty(),
            "an embedded manifest cannot list hashes or textures"
        );
        let files = template_files(&manifest, |path, limit| {
            let text = templates
                .remove(path)
                .ok_or_else(|| anyhow!("{path} is declared but not embedded"))?;
            ensure!(text.len() <= limit, "{path} exceeds byte limit");
            Ok(text.into_bytes())
        })?;
        ensure!(
            templates.is_empty(),
            "an embedded template is not declared in mod.toml"
        );
        Ok(Self {
            manifest,
            component: Vec::new(),
            files: Arc::new(files),
            digest: Sha256::digest(source).into(),
        })
    }
}

/// Reads `mod.toml` and its templates at `dir` into the section a packed component carries,
/// with the manifest it holds.
pub fn screens_section(dir: &Path) -> Result<(Vec<u8>, ModManifest)> {
    let root = crate::local_files::Directory::open(dir)?;
    let read = |path: &str, limit: usize| -> Result<String> {
        Ok(String::from_utf8(root.read(Path::new(path), limit)?)?)
    };
    let manifest = read(super::MANIFEST, MAX_MANIFEST_BYTES)?;
    let declared = ModManifest::parse_declarations(&manifest).map_err(|error| anyhow!(error))?;
    let templates = declared
        .templates
        .iter()
        .map(|path| {
            Ok((
                path.clone(),
                read(path, server_experience::policy::MAX_TEMPLATE_BYTES)?,
            ))
        })
        .collect::<Result<_>>()?;
    let section = serde_json::to_vec(&Section {
        manifest,
        templates,
    })?;
    ensure!(
        section.len() <= mod_api::MAX_SCREENS_SECTION_BYTES,
        "the package's screens exceed the byte limit"
    );
    Package::embedded(&section, &[])?;
    Ok((section, declared))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(manifest: &str, templates: &[(&str, &str)]) -> Vec<u8> {
        serde_json::to_vec(&Section {
            manifest: manifest.into(),
            templates: templates
                .iter()
                .map(|(path, text)| ((*path).into(), (*text).into()))
                .collect(),
        })
        .unwrap()
    }

    const MANIFEST: &str = r#"
        id = "demo"
        version = "0.1.0"
        api = "0.1"
        permissions = ["screen"]
        templates = ["ui/overlay.json"]
        actions = ["demo.go"]
    "#;
    const OVERLAY: &str = r#"{"namespace": "demo", "overlay": {"type": "panel"}}"#;

    #[test]
    fn an_embedded_package_carries_exactly_its_declared_templates() {
        let good = section(MANIFEST, &[("ui/overlay.json", OVERLAY)]);
        let package = Package::embedded(&good, b"file").unwrap();
        assert_eq!(package.manifest.id, "demo");
        assert_eq!(package.files.templates.len(), 1);
        assert_ne!(
            package.digest,
            Package::embedded(&good, b"other").unwrap().digest
        );

        let foreign = OVERLAY.replace("demo", "other");
        for bad in [
            section(MANIFEST, &[]),
            section(MANIFEST, &[("ui/overlay.json", &foreign)]),
            section(
                MANIFEST,
                &[("ui/overlay.json", OVERLAY), ("ui/extra.json", OVERLAY)],
            ),
            section("id = 1", &[]),
            section(
                &format!("{MANIFEST}\ntextures = [\"textures/a.png\"]"),
                &[("ui/overlay.json", OVERLAY)],
            ),
            b"not json".to_vec(),
        ] {
            assert!(Package::embedded(&bad, b"file").is_err());
        }
    }

    #[test]
    fn a_directory_packs_into_a_section_the_host_accepts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("ui")).unwrap();
        std::fs::write(dir.path().join("mod.toml"), MANIFEST).unwrap();
        assert!(screens_section(dir.path()).is_err());
        std::fs::write(dir.path().join("ui/overlay.json"), OVERLAY).unwrap();
        let (section, manifest) = screens_section(dir.path()).unwrap();
        assert_eq!(manifest.id, "demo");
        Package::embedded(&section, b"file").unwrap();
    }
}
