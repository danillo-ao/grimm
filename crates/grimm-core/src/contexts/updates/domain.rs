use std::fmt;

/// Compared number by number, so 0.10.0 comes after 0.9.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u64; 3]);

impl Version {
    /// Reads `1.2.3`, with or without a `v` before it.
    pub fn parse(text: &str) -> Option<Self> {
        let numbers = text.strip_prefix('v').unwrap_or(text).split('.').map(|n| n.parse().ok());
        Some(Self(numbers.collect::<Option<Vec<_>>>()?.try_into().ok()?))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// The installers of a release (SPEC-0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Dmg,
    Setup,
    Deb,
    AppImage,
}

impl Package {
    /// The file `cargo-packager` makes. Each format has its own names for `arch`, given as Rust does.
    pub fn file_name(self, version: Version, arch: &str) -> String {
        let arch = match (self, arch) {
            (Self::Dmg | Self::Setup, "x86_64") => "x64",
            (Self::Deb, "x86_64") => "amd64",
            (Self::Setup | Self::Deb, "aarch64") => "arm64",
            (_, other) => other,
        };
        match self {
            Self::Dmg => format!("Grimm_{version}_{arch}.dmg"),
            Self::Setup => format!("grimm-desktop_{version}_{arch}-setup.exe"),
            Self::Deb => format!("grimm-desktop_{version}_{arch}.deb"),
            Self::AppImage => format!("grimm-desktop_{version}_{arch}.AppImage"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_0013_ca_03_versions_are_compared_by_number() {
        let version = |text| Version::parse(text).unwrap();
        assert!(version("v0.10.0") > version("0.9.0"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("v0.1.0").to_string(), "0.1.0");
        for text in ["", "v", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta"] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
    }

    #[test]
    fn installers_have_the_names_of_the_packager() {
        let version = Version([0, 2, 0]);
        for (package, arch, name) in [
            (Package::Dmg, "aarch64", "Grimm_0.2.0_aarch64.dmg"),
            (Package::Dmg, "x86_64", "Grimm_0.2.0_x64.dmg"),
            (Package::Setup, "x86_64", "grimm-desktop_0.2.0_x64-setup.exe"),
            (Package::Deb, "x86_64", "grimm-desktop_0.2.0_amd64.deb"),
            (Package::AppImage, "x86_64", "grimm-desktop_0.2.0_x86_64.AppImage"),
        ] {
            assert_eq!(package.file_name(version, arch), name);
        }
    }
}
