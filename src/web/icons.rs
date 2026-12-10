//! The typed icon registry.
//!
//! Database rows store the historical icon *filename* (`safari.png`,
//! `gdc.svg`, ...). Those names are never turned into URLs: each one is mapped
//! here to a build-time [`Asset`], so only compiled-in icons can ever appear in
//! a page, and an unknown legacy value falls back to a safe default.

use topcoat::asset::{Asset, asset};

/// One selectable icon: the label shown in the admin form, the filename the
/// database stores, and the bundled asset.
pub struct Icon {
    pub label: &'static str,
    pub filename: &'static str,
    pub asset: Asset,
}

pub const ICONS: [Icon; 12] = [
    Icon {
        label: "Blender3D",
        filename: "blender.png",
        asset: asset!("src/assets/blender.png"),
    },
    Icon {
        label: "Deepnight",
        filename: "deepnight.png",
        asset: asset!("src/assets/deepnight.png"),
    },
    Icon {
        label: "Ferris",
        filename: "ferris-happy.svg",
        asset: asset!("src/assets/ferris-happy.svg"),
    },
    Icon {
        label: "Firefox",
        filename: "firefox.svg",
        asset: asset!("src/assets/firefox.svg"),
    },
    Icon {
        label: "GDC",
        filename: "gdc.svg",
        asset: asset!("src/assets/gdc.svg"),
    },
    Icon {
        label: "Gamasutra",
        filename: "gamasutra.ico",
        asset: asset!("src/assets/gamasutra.ico"),
    },
    Icon {
        label: "Github",
        filename: "github.png",
        asset: asset!("src/assets/github.png"),
    },
    Icon {
        label: "Godot",
        filename: "godot.png",
        asset: asset!("src/assets/godot.png"),
    },
    Icon {
        label: "Itch.io",
        filename: "itchio.png",
        asset: asset!("src/assets/itchio.png"),
    },
    Icon {
        label: "Safari",
        filename: "safari.png",
        asset: asset!("src/assets/safari.png"),
    },
    Icon {
        label: "Swift",
        filename: "swiftlang.svg",
        asset: asset!("src/assets/swiftlang.svg"),
    },
    Icon {
        label: "YouTube",
        filename: "youtube.svg",
        asset: asset!("src/assets/youtube.svg"),
    },
];

/// The default icon for new snippets and for legacy filenames that are not
/// registered.
const DEFAULT_FILENAME: &str = "safari.png";

/// Looks an icon up by the filename stored in the database.
pub fn lookup(filename: &str) -> Option<&'static Icon> {
    ICONS.iter().find(|icon| icon.filename == filename)
}

/// The asset for a stored filename, falling back to the default icon when the
/// value predates the registry or was never valid.
pub fn asset_for(filename: &str) -> Asset {
    lookup(filename)
        .or_else(|| lookup(DEFAULT_FILENAME))
        .expect("the default icon is registered")
        .asset
}

pub const DEFAULT: &str = DEFAULT_FILENAME;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_twelve_unique_icons() {
        assert_eq!(ICONS.len(), 12);
        for (index, icon) in ICONS.iter().enumerate() {
            assert!(
                ICONS[..index]
                    .iter()
                    .all(|other| other.filename != icon.filename),
                "duplicate filename {}",
                icon.filename
            );
            assert!(lookup(icon.filename).is_some());
        }
    }

    #[test]
    fn unknown_filenames_fall_back_to_the_default() {
        assert_eq!(
            asset_for("not-a-real-icon.png").id(),
            asset_for(DEFAULT).id()
        );
    }
}
