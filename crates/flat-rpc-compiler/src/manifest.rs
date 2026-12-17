//! SHA-256 of each upstream release ZIP and its single flatc entry.
//! https://github.com/google/flatbuffers/releases/tag/v26.12.11
pub struct Artifact {
    pub asset: &'static str,
    pub archive: &'static str,
    pub executable: &'static str,
}

pub fn artifact(os: &str, arch: &str) -> Option<Artifact> {
    Some(match (os, arch) {
        ("linux", "x86_64") => Artifact {
            asset: "Linux.flatc.binary.g%2B%2B-13.zip",
            archive: "97dc397fd2ea57241a2419030299b66dc880ba0016abe6070dce3754b6ac44f9",
            executable: "c4dedd32c41e7c2f633374ba475a002ae0e4b7f547bf0f3f81d6c00536eedcd6",
        },
        ("macos", "aarch64") => Artifact {
            asset: "Mac.flatc.binary.zip",
            archive: "ab257bb0afb60c92548e725a3a70f7005bc78aff64d3e94f6687a0b10370b61c",
            executable: "e16d934c58bea4256412283657d0ae11c8cd9e2e981f5f6c6cf470c4aec5a900",
        },
        ("macos", "x86_64") => Artifact {
            asset: "MacIntel.flatc.binary.zip",
            archive: "eb4f53846be6984b22dbf20c1c27c39310ab6f1c0b7313843842d65cfeac29ab",
            executable: "00d470e65f67a8e774bfe822856630246ed7bcb314a09c04ad394167739e6e67",
        },
        ("windows", "x86_64") => Artifact {
            asset: "Windows.flatc.binary.zip",
            archive: "941472ec6cddf8c08ffca6ad93d7b2894bfa58c57bac658ac3f059ecd148bb2f",
            executable: "0aede4ad97bcb021ac4fca855e0c9dfb171e4fadfe12552b294947494a0d5e5d",
        },
        _ => return None,
    })
}
