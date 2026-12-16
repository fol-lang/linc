use std::{fmt, io, path::PathBuf};

use crate::contract::ContractError;
use crate::contract::DeclarationId;

pub type NativeResult<T> = Result<T, NativeError>;

/// Operational failures emitted by the native implementation.
///
/// Every variant maps to a stable LINC diagnostic code so callers never need
/// to classify failures by matching human-readable text.
#[derive(Debug)]
pub enum NativeError {
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    ArtifactTooLarge {
        path: PathBuf,
        limit: u64,
    },
    EmptyArtifact {
        path: PathBuf,
    },
    CorruptArtifact {
        path: PathBuf,
        detail: String,
    },
    UnsupportedArtifact {
        path: PathBuf,
        detail: String,
    },
    ArtifactKindMismatch {
        path: PathBuf,
        expected: &'static str,
        observed: &'static str,
    },
    TargetMismatch {
        path: PathBuf,
        requested: String,
        observed: String,
    },
    InvalidSymbol {
        path: PathBuf,
        detail: String,
    },
    MissingProvider {
        requested: std::ffi::OsString,
    },
    AmbiguousProvider {
        requested: std::ffi::OsString,
        candidates: Vec<PathBuf>,
    },
    DependencyCycle {
        path: PathBuf,
    },
    UnsupportedInput {
        detail: String,
    },
    InvalidPolicy {
        detail: String,
    },
    ToolIdentity {
        path: PathBuf,
        detail: String,
    },
    ProbeTimeout {
        millis: u64,
    },
    ProbeOutputLimit {
        limit: u64,
    },
    ProbeNonzero {
        detail: String,
    },
    ProbeParserGap {
        detail: String,
    },
    ProbeUnsafeStreams,
    MissingCrossRunner {
        target: String,
    },
    InvalidRunner {
        detail: String,
    },
    CompilerIdentityMismatch {
        detail: String,
    },
    SymbolRejected {
        declaration: DeclarationId,
        detail: String,
    },
    AbiMismatch {
        declaration: DeclarationId,
        detail: String,
    },
    UnsupportedProbeType {
        detail: String,
    },
    ProbeRender {
        detail: String,
    },
    Contract(ContractError),
}

impl fmt::Display for NativeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                operation,
                path,
                source,
            } => write!(
                f,
                "{operation} failed for {path}: {source}",
                path = path.display()
            ),
            Self::ArtifactTooLarge { path, limit } => write!(
                f,
                "artifact {path} exceeds the {limit}-byte inspection limit",
                path = path.display()
            ),
            Self::EmptyArtifact { path } => {
                write!(f, "artifact {path} is empty", path = path.display())
            }
            Self::CorruptArtifact { path, detail } => write!(
                f,
                "artifact {path} is truncated or corrupt: {detail}",
                path = path.display()
            ),
            Self::UnsupportedArtifact { path, detail } => write!(
                f,
                "unsupported native artifact at {path}: {detail}",
                path = path.display()
            ),
            Self::ArtifactKindMismatch {
                path,
                expected,
                observed,
            } => write!(
                f,
                "artifact kind mismatch for {path}: expected {expected}, observed {observed}",
                path = path.display()
            ),
            Self::TargetMismatch {
                path,
                requested,
                observed,
            } => write!(
                f,
                "artifact target mismatch for {path}: requested {requested}, observed {observed}",
                path = path.display()
            ),
            Self::InvalidSymbol { path, detail } => write!(
                f,
                "invalid symbol in {path}: {detail}",
                path = path.display()
            ),
            Self::MissingProvider { requested } => {
                write!(f, "native provider {requested:?} was not found")
            }
            Self::AmbiguousProvider {
                requested,
                candidates,
            } => write!(
                f,
                "native provider {requested:?} is ambiguous: {candidates:?}"
            ),
            Self::DependencyCycle { path } => write!(
                f,
                "native provider dependency cycle includes {path}",
                path = path.display()
            ),
            Self::UnsupportedInput { detail } => write!(
                f,
                "unsupported native input for this certified lane: {detail}"
            ),
            Self::InvalidPolicy { detail } => {
                write!(f, "invalid native execution policy: {detail}")
            }
            Self::ToolIdentity { path, detail } => write!(
                f,
                "tool identity check failed for {path}: {detail}",
                path = path.display()
            ),
            Self::ProbeTimeout { millis } => write!(f, "probe process timed out after {millis} ms"),
            Self::ProbeOutputLimit { limit } => {
                write!(f, "probe process exceeded the {limit}-byte output limit")
            }
            Self::ProbeNonzero { detail } => {
                write!(f, "probe process exited unsuccessfully: {detail}")
            }
            Self::ProbeParserGap { detail } => write!(
                f,
                "probe output did not satisfy the evidence protocol: {detail}"
            ),
            Self::ProbeUnsafeStreams => {
                f.write_str("probe process left inherited output streams open")
            }
            Self::MissingCrossRunner { target } => write!(
                f,
                "cross-target execution requires an explicit runner: {target}"
            ),
            Self::InvalidRunner { detail } => write!(f, "runner evidence is invalid: {detail}"),
            Self::CompilerIdentityMismatch { detail } => write!(
                f,
                "probe compiler identity does not match the requested target: {detail}"
            ),
            Self::SymbolRejected {
                declaration,
                detail,
            } => write!(
                f,
                "symbol evidence for declaration {declaration} was rejected: {detail}"
            ),
            Self::AbiMismatch {
                declaration,
                detail,
            } => write!(
                f,
                "ABI evidence for declaration {declaration} was rejected: {detail}"
            ),
            Self::UnsupportedProbeType { detail } => write!(
                f,
                "source type is outside the certified probe profile: {detail}"
            ),
            Self::ProbeRender { detail } => write!(
                f,
                "the certified probe closure cannot be rendered: {detail}"
            ),
            Self::Contract(error) => {
                write!(f, "contract construction rejected native evidence: {error}")
            }
        }
    }
}

impl std::error::Error for NativeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Contract(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ContractError> for NativeError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}

impl NativeError {
    /// Stable diagnostic identity for this failure class.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Io { .. } => "LINC-E3001",
            Self::ArtifactTooLarge { .. } => "LINC-E3002",
            Self::EmptyArtifact { .. } => "LINC-E3003",
            Self::CorruptArtifact { .. } => "LINC-E3004",
            Self::UnsupportedArtifact { .. } => "LINC-E3005",
            Self::ArtifactKindMismatch { .. } => "LINC-E3006",
            Self::TargetMismatch { .. } => "LINC-E3007",
            Self::InvalidSymbol { .. } => "LINC-E3008",
            Self::MissingProvider { .. } => "LINC-E3010",
            Self::AmbiguousProvider { .. } => "LINC-E3011",
            Self::DependencyCycle { .. } => "LINC-E3012",
            Self::UnsupportedInput { .. } => "LINC-E3013",
            Self::InvalidPolicy { .. } => "LINC-E3014",
            Self::ToolIdentity { .. } => "LINC-E3020",
            Self::ProbeTimeout { .. } => "LINC-E3030",
            Self::ProbeOutputLimit { .. } => "LINC-E3031",
            Self::ProbeNonzero { .. } => "LINC-E3032",
            Self::ProbeParserGap { .. } => "LINC-E3033",
            Self::ProbeUnsafeStreams => "LINC-E3037",
            Self::MissingCrossRunner { .. } => "LINC-E3034",
            Self::InvalidRunner { .. } => "LINC-E3035",
            Self::CompilerIdentityMismatch { .. } => "LINC-E3036",
            Self::SymbolRejected { .. } => "LINC-E3040",
            Self::AbiMismatch { .. } => "LINC-E3041",
            Self::UnsupportedProbeType { .. } => "LINC-E3050",
            Self::ProbeRender { .. } => "LINC-E3051",
            Self::Contract(_) => "LINC-E3099",
        }
    }
}

pub(crate) fn io_error(
    operation: &'static str,
    path: impl Into<PathBuf>,
    source: io::Error,
) -> NativeError {
    NativeError::Io {
        operation,
        path: path.into(),
        source,
    }
}
