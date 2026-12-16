//! Strict schema-v2 transport codec.

use std::fmt;

use serde_json::Error as JsonError;

use super::{
    package::validate_internal,
    schema::{is_link_analysis_v2, LINK_ANALYSIS_SCHEMA_ID},
    wire::{
        analysis_fingerprint, LinkAnalysisEnvelope, LinkAnalysisPackageWire,
        RawLinkAnalysisEnvelope,
    },
    ContractError, LinkAnalysisFingerprint, LinkAnalysisPackage, SchemaHeader, LINK_ANALYSIS_KIND,
    LINK_ANALYSIS_SCHEMA_VERSION,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeLimits {
    pub max_bytes: usize,
    pub max_native_inputs: usize,
    pub max_inventories: usize,
    pub max_symbols: usize,
    pub max_abi_probes: usize,
    pub max_layouts: usize,
    pub max_declaration_evidence: usize,
    pub max_link_atoms: usize,
    pub max_diagnostics: usize,
}

impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024 * 1024,
            max_native_inputs: 1_000_000,
            max_inventories: 65_536,
            max_symbols: 4_000_000,
            max_abi_probes: 1_000_000,
            max_layouts: 1_000_000,
            max_declaration_evidence: 1_000_000,
            max_link_atoms: 1_000_000,
            max_diagnostics: 1_000_000,
        }
    }
}

#[derive(Debug)]
pub enum DecodeError {
    ByteLimit {
        actual: usize,
        maximum: usize,
    },
    ResourceLimit {
        resource: &'static str,
        actual: usize,
        maximum: usize,
    },
    Envelope(JsonError),
    Kind {
        found: String,
    },
    SchemaId {
        found: String,
    },
    SchemaVersion {
        found: u32,
    },
    Payload(JsonError),
    UnitVariantShape {
        tag: String,
    },
    PayloadSchema,
    EnvelopeFingerprint,
    Contract(ContractError),
    Fingerprint {
        stored: LinkAnalysisFingerprint,
        recomputed: LinkAnalysisFingerprint,
    },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ByteLimit { actual, maximum } => write!(
                f,
                "link-analysis envelope is {actual} bytes; decoder limit is {maximum}"
            ),
            Self::ResourceLimit { resource, actual, maximum } => write!(
                f,
                "link-analysis {resource} count {actual} exceeds decoder limit {maximum}"
            ),
            Self::Envelope(error) => write!(f, "malformed link-analysis envelope: {error}"),
            Self::Kind { found } => write!(
                f,
                "unexpected artifact kind {found:?}; expected {LINK_ANALYSIS_KIND:?}"
            ),
            Self::SchemaId { found } => write!(
                f,
                "unsupported schema id {found:?}; expected {LINK_ANALYSIS_SCHEMA_ID:?}"
            ),
            Self::SchemaVersion { found } => write!(
                f,
                "unsupported link-analysis schema version {found}; only version {LINK_ANALYSIS_SCHEMA_VERSION} is accepted"
            ),
            Self::Payload(error) => write!(f, "malformed schema-v2 link-analysis payload: {error}"),
            Self::UnitVariantShape { tag } => write!(
                f,
                "unit variant {tag:?} contains fields beyond its discriminator"
            ),
            Self::PayloadSchema => {
                f.write_str("payload schema header does not exactly match the envelope header")
            }
            Self::EnvelopeFingerprint => {
                f.write_str("link-analysis fingerprint differs between envelope and payload")
            }
            Self::Contract(error) => write!(f, "link-analysis contract violation: {error}"),
            Self::Fingerprint { stored, recomputed } => write!(
                f,
                "link-analysis fingerprint mismatch: stored {stored}, recomputed {recomputed}"
            ),
        }
    }
}

impl std::error::Error for DecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Envelope(error) => Some(error),
            Self::Payload(error) => Some(error),
            Self::Contract(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum EncodeError {
    Contract(ContractError),
    Schema,
    Fingerprint {
        stored: LinkAnalysisFingerprint,
        recomputed: LinkAnalysisFingerprint,
    },
    Serialization(JsonError),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Contract(error) => write!(f, "link-analysis contract violation: {error}"),
            Self::Schema => {
                f.write_str("link-analysis package does not carry the current schema-v2 header")
            }
            Self::Fingerprint { stored, recomputed } => write!(
                f,
                "link-analysis fingerprint mismatch: stored {stored}, recomputed {recomputed}"
            ),
            Self::Serialization(error) => write!(
                f,
                "could not serialize schema-v2 link-analysis package: {error}"
            ),
        }
    }
}

impl std::error::Error for EncodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Contract(error) => Some(error),
            Self::Serialization(error) => Some(error),
            _ => None,
        }
    }
}

pub fn decode_link_analysis(bytes: &[u8]) -> Result<LinkAnalysisPackage, DecodeError> {
    decode_link_analysis_with_limits(bytes, DecodeLimits::default())
}

pub fn decode_link_analysis_with_limits(
    bytes: &[u8],
    limits: DecodeLimits,
) -> Result<LinkAnalysisPackage, DecodeError> {
    if bytes.len() > limits.max_bytes {
        return Err(DecodeError::ByteLimit {
            actual: bytes.len(),
            maximum: limits.max_bytes,
        });
    }

    // Keep payload bytes opaque until kind and schema have been accepted.
    let envelope: RawLinkAnalysisEnvelope =
        serde_json::from_slice(bytes).map_err(DecodeError::Envelope)?;
    validate_envelope_header(&envelope.kind, &envelope.schema)?;

    let preflight: serde_json::Value =
        serde_json::from_str(envelope.payload.get()).map_err(DecodeError::Payload)?;
    validate_unit_variant_shapes(&preflight)?;
    let wire: LinkAnalysisPackageWire =
        serde_json::from_value(preflight).map_err(DecodeError::Payload)?;
    if wire.schema != envelope.schema {
        return Err(DecodeError::PayloadSchema);
    }
    if wire.fingerprint != envelope.fingerprint {
        return Err(DecodeError::EnvelopeFingerprint);
    }
    wire.check_limits(limits)?;

    let package = wire.into_domain().map_err(DecodeError::Contract)?;
    let recomputed = analysis_fingerprint(&package).map_err(DecodeError::Contract)?;
    if package.fingerprint() != recomputed {
        return Err(DecodeError::Fingerprint {
            stored: package.fingerprint(),
            recomputed,
        });
    }
    Ok(package)
}

fn validate_unit_variant_shapes(value: &serde_json::Value) -> Result<(), DecodeError> {
    const KIND_UNITS: &[&str] = &[
        "explicit",
        "none",
        "group_start",
        "group_end",
        "probe_source",
        "output_artifact",
        "probe_executable",
    ];
    const STATE_UNITS: &[&str] = &[
        "unavailable",
        "not_executed",
        "not_required",
        "unresolved",
        "not_applicable",
        "unset",
    ];

    fn walk(
        value: &serde_json::Value,
        kind_units: &[&str],
        state_units: &[&str],
    ) -> Result<(), DecodeError> {
        match value {
            serde_json::Value::Object(object) => {
                for (discriminator, units) in [("kind", kind_units), ("state", state_units)] {
                    if let Some(tag) = object.get(discriminator).and_then(|value| value.as_str()) {
                        if units.contains(&tag) && object.len() != 1 {
                            return Err(DecodeError::UnitVariantShape {
                                tag: tag.to_owned(),
                            });
                        }
                    }
                }
                for nested in object.values() {
                    walk(nested, kind_units, state_units)?;
                }
            }
            serde_json::Value::Array(values) => {
                for nested in values {
                    walk(nested, kind_units, state_units)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    walk(value, KIND_UNITS, STATE_UNITS)?;
    if let Some(evidence) = value
        .get("declaration_evidence")
        .and_then(serde_json::Value::as_array)
    {
        for declaration in evidence {
            for field in ["layout", "callable_abi"] {
                let Some(object) = declaration
                    .get(field)
                    .and_then(serde_json::Value::as_object)
                else {
                    continue;
                };
                if object.get("state").and_then(|value| value.as_str()) == Some("missing")
                    && object.len() != 1
                {
                    return Err(DecodeError::UnitVariantShape {
                        tag: "missing".to_owned(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Produces the unique minified schema-v2 JSON representation.
pub fn encode_link_analysis(package: &LinkAnalysisPackage) -> Result<Vec<u8>, EncodeError> {
    if !is_link_analysis_v2(package.schema()) {
        return Err(EncodeError::Schema);
    }
    validate_internal(package).map_err(EncodeError::Contract)?;
    let recomputed = analysis_fingerprint(package).map_err(EncodeError::Contract)?;
    if package.fingerprint() != recomputed {
        return Err(EncodeError::Fingerprint {
            stored: package.fingerprint(),
            recomputed,
        });
    }
    serde_json::to_vec(&LinkAnalysisEnvelope {
        kind: LINK_ANALYSIS_KIND,
        schema: package.schema(),
        fingerprint: package.fingerprint(),
        payload: LinkAnalysisPackageWire::from_domain(package),
    })
    .map_err(EncodeError::Serialization)
}

fn validate_envelope_header(kind: &str, schema: &SchemaHeader) -> Result<(), DecodeError> {
    if kind != LINK_ANALYSIS_KIND {
        return Err(DecodeError::Kind {
            found: kind.to_owned(),
        });
    }
    if schema.id != LINK_ANALYSIS_SCHEMA_ID {
        return Err(DecodeError::SchemaId {
            found: schema.id.clone(),
        });
    }
    if schema.version != LINK_ANALYSIS_SCHEMA_VERSION {
        return Err(DecodeError::SchemaVersion {
            found: schema.version,
        });
    }
    Ok(())
}
