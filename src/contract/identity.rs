use std::{fmt, str::FromStr};

use parc::blake3;
use parc::json::{self, FromJson, Reader, ToJson, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityParseError {
    Prefix { expected: &'static str },
    Shape,
}

impl fmt::Display for IdentityParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prefix { expected } => write!(f, "expected identity prefix {expected:?}"),
            Self::Shape => {
                f.write_str("identity must contain exactly 64 lowercase hexadecimal digits")
            }
        }
    }
}

impl std::error::Error for IdentityParseError {}

fn digest(domain: &str, fields: &[&[u8]]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hash_field(&mut hasher, domain.as_bytes());
    for field in fields {
        hash_field(&mut hasher, field);
    }
    *hasher.finalize().as_bytes()
}

fn hash_field(hasher: &mut blake3::Hasher, field: &[u8]) {
    hasher.update(&(field.len() as u64).to_le_bytes());
    hasher.update(field);
}

/// A prefix followed by the lowercase hex of a 32-byte digest, built on the stack.
struct PrefixedHex {
    text: [u8; 80],
    len: usize,
}

impl PrefixedHex {
    fn new(prefix: &str, bytes: &[u8; 32]) -> Self {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut text = [0_u8; 80];
        let start = prefix.len();
        text[..start].copy_from_slice(prefix.as_bytes());
        for (index, byte) in bytes.iter().enumerate() {
            text[start + index * 2] = HEX[(byte >> 4) as usize];
            text[start + index * 2 + 1] = HEX[(byte & 0x0f) as usize];
        }
        Self {
            text,
            len: start + 64,
        }
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.text[..self.len]).expect("prefix and hex digits are UTF-8")
    }
}

fn parse_digest(value: &str, prefix: &'static str) -> Result<[u8; 32], IdentityParseError> {
    let Some(hex) = value.strip_prefix(prefix) else {
        return Err(IdentityParseError::Prefix { expected: prefix });
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(IdentityParseError::Shape);
    }

    let mut bytes = [0_u8; 32];
    for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] = (decode_nibble(pair[0]) << 4) | decode_nibble(pair[1]);
    }
    Ok(bytes)
}

fn decode_nibble(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        _ => unreachable!("identity shape was checked before decoding"),
    }
}

macro_rules! identity_type {
    ($name:ident, $prefix:literal) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; 32]);

        impl $name {
            pub const fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }

            pub(crate) const fn from_bytes(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(PrefixedHex::new($prefix, &self.0).as_str())
            }
        }

        impl FromStr for $name {
            type Err = IdentityParseError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                parse_digest(value, $prefix).map(Self)
            }
        }

        impl ToJson for $name {
            fn to_json(&self, out: &mut Writer) {
                out.write_str(PrefixedHex::new($prefix, &self.0).as_str());
            }
        }

        impl FromJson for $name {
            fn from_json(input: &mut Reader<'_>) -> json::Result<Self> {
                let value = String::from_json(input)?;
                value.parse().map_err(json::Error::custom)
            }
        }
    };
}

identity_type!(ArtifactFingerprint, "lartifact1_");
identity_type!(ProviderId, "lprovider1_");
identity_type!(ProbeEvidenceId, "lprobe1_");
identity_type!(LinkAnalysisFingerprint, "lanalysis2_");

impl ArtifactFingerprint {
    pub fn from_content(content: &[u8]) -> Self {
        Self::from_bytes(digest("follang.linc.artifact-fingerprint.v1", &[content]))
    }
}

impl ProviderId {
    pub(crate) fn derive(
        artifact: ArtifactFingerprint,
        kind: &[u8],
        path_platform: &[u8],
        canonical_path_units: &[u8],
    ) -> Self {
        Self::from_bytes(digest(
            "follang.linc.provider-id.v1",
            &[
                artifact.as_bytes(),
                kind,
                path_platform,
                canonical_path_units,
            ],
        ))
    }
}

impl ProbeEvidenceId {
    pub(crate) fn derive(fields: &[Vec<u8>]) -> Self {
        let fields = fields.iter().map(Vec::as_slice).collect::<Vec<_>>();
        Self::from_bytes(digest("follang.linc.probe-evidence-id.v1", &fields))
    }
}

impl LinkAnalysisFingerprint {
    pub(crate) fn derive(canonical_payload: &[u8]) -> Self {
        Self::from_bytes(digest(
            "follang.linc.link-analysis-fingerprint.v2",
            &[canonical_payload],
        ))
    }
}
