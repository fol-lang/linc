use std::{fmt, path::PathBuf};

use parc::contract::{
    ChildId, ContentFingerprint, DeclarationId, SourceFingerprint, TargetFingerprint,
};

use super::{ArtifactFingerprint, ArtifactSymbolId, ProbeEvidenceId, ProviderId, SymbolKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractError {
    InvalidText {
        field: &'static str,
    },
    InvalidDiagnosticCode {
        value: String,
    },
    DiagnosticSeverityMismatch {
        code: String,
        expected: &'static str,
        actual: &'static str,
    },
    InvalidProbeRejectionCode {
        code: String,
    },
    InvalidPath {
        field: &'static str,
        path: PathBuf,
    },
    InvalidNativeString {
        field: &'static str,
    },
    NativePathPlatform {
        found: &'static str,
        host: &'static str,
    },
    InvalidPointerWidth {
        bits: u16,
    },
    InvalidLayout {
        declaration: DeclarationId,
    },
    DuplicateLayoutChild {
        declaration: DeclarationId,
        child: ChildId,
    },
    InvalidAmbiguity {
        declaration: DeclarationId,
    },
    UnexpectedGroupEnd {
        index: usize,
    },
    UnclosedGroups {
        depth: usize,
    },
    ArtifactKindMismatch {
        atom_kind: &'static str,
        artifact_kind: &'static str,
    },
    InvalidSymbol {
        provider: ProviderId,
        index: usize,
        reason: &'static str,
    },
    DuplicateSymbol {
        provider: ProviderId,
        symbol: String,
    },
    DuplicateArtifactSymbolId {
        provider: ProviderId,
        symbol: ArtifactSymbolId,
    },
    InvalidInspectionProvenance {
        reason: &'static str,
    },
    InspectionParserMismatch {
        provider: ProviderId,
    },
    EmptyProbeSubjects,
    DuplicateProbeSubject {
        subject: String,
    },
    ProbeSubjectCountMismatch {
        subjects: usize,
        outcomes: usize,
    },
    InvalidProbeResult {
        reason: &'static str,
    },
    InvalidProbeEnvironment {
        reason: &'static str,
    },
    ProbeEnvironmentFingerprintMismatch {
        stored: ContentFingerprint,
        derived: ContentFingerprint,
    },
    ProbeIdMismatch {
        stored: ProbeEvidenceId,
        derived: ProbeEvidenceId,
    },
    DuplicateProbeEvidence {
        probe: ProbeEvidenceId,
    },
    MissingProbeEvidence {
        probe: ProbeEvidenceId,
    },
    ProbeSubjectMismatch {
        probe: ProbeEvidenceId,
        declaration: DeclarationId,
        subject: &'static str,
    },
    ProbeOutcomeFingerprintMismatch {
        probe: ProbeEvidenceId,
        declaration: DeclarationId,
    },
    ProbeCompilerMismatch {
        probe: ProbeEvidenceId,
    },
    ProbeMethodMismatch {
        probe: ProbeEvidenceId,
        subject: &'static str,
    },
    DuplicateProvider {
        provider: ProviderId,
    },
    ProviderIdMismatch {
        stored: ProviderId,
        derived: ProviderId,
    },
    DuplicateDeclarationEvidence {
        declaration: DeclarationId,
        evidence_kind: &'static str,
    },
    MissingParentProvider {
        provider: ProviderId,
        parent: ProviderId,
    },
    DependencyCrossReference {
        parent: ProviderId,
        child: ProviderId,
    },
    SelfParentProvider {
        provider: ProviderId,
    },
    DependencyCycle {
        provider: ProviderId,
    },
    UnresolvedDependency {
        parent: ProviderId,
    },
    DependencyPlanOrder {
        parent: ProviderId,
        child: ProviderId,
    },
    InvalidResolutionInput {
        provider: ProviderId,
        index: u32,
    },
    MissingProvider {
        provider: ProviderId,
    },
    ArtifactFingerprintMismatch {
        provider: ProviderId,
        expected: ArtifactFingerprint,
        actual: ArtifactFingerprint,
    },
    PlanArtifactMismatch {
        provider: ProviderId,
    },
    ProviderNotInPlan {
        provider: ProviderId,
    },
    AmbiguousVisibleProviders {
        declaration: DeclarationId,
        count: usize,
    },
    MissingSymbolIdentity {
        declaration: DeclarationId,
        provider: ProviderId,
        symbol: ArtifactSymbolId,
    },
    SymbolNotVisible {
        declaration: DeclarationId,
    },
    SymbolKindMismatch {
        declaration: DeclarationId,
        expected: SymbolKind,
        actual: SymbolKind,
    },
    SymbolEvidenceMismatch {
        declaration: DeclarationId,
    },
    InvalidSymbolDecoration {
        declaration: DeclarationId,
        reason: &'static str,
    },
    MissingExportedSymbol {
        provider: ProviderId,
        symbol: String,
    },
    SymbolNameMismatch {
        declaration: DeclarationId,
        expected: String,
        actual: String,
    },
    EvidenceTargetMismatch {
        evidence_kind: &'static str,
        expected: TargetFingerprint,
        actual: TargetFingerprint,
    },
    EvidenceSourceFingerprintMismatch {
        evidence_kind: &'static str,
        expected: SourceFingerprint,
        actual: SourceFingerprint,
    },
    SourceFingerprintMismatch {
        expected: SourceFingerprint,
        actual: SourceFingerprint,
    },
    TargetFingerprintMismatch {
        expected: TargetFingerprint,
        actual: TargetFingerprint,
    },
    ObservedTargetMismatch {
        provider: ProviderId,
    },
    DeclarationOutsideClosure {
        declaration: DeclarationId,
    },
    InvalidLayoutDeclaration {
        declaration: DeclarationId,
    },
    ForeignLayoutChild {
        declaration: DeclarationId,
        child: ChildId,
    },
    EnumValueMismatch {
        declaration: DeclarationId,
        child: ChildId,
    },
    RequiredSymbolEvidence {
        declaration: DeclarationId,
    },
    RequiredLayoutEvidence {
        declaration: DeclarationId,
    },
    RequiredDeclarationEvidence {
        declaration: DeclarationId,
    },
    InferredLayoutEvidence {
        declaration: DeclarationId,
    },
    RequiredCallableAbiEvidence {
        declaration: DeclarationId,
    },
    IncoherentDeclarationEvidence {
        declaration: DeclarationId,
        reason: &'static str,
    },
    InvalidPolicy {
        reason: &'static str,
    },
    InvalidDiagnosticContext {
        reason: &'static str,
    },
    DuplicateDiagnostic,
    NonCanonicalOrder {
        collection: &'static str,
    },
    Canonical {
        message: String,
    },
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidText { field } => write!(
                f,
                "{field} must be nonempty and contain no NUL byte"
            ),
            Self::InvalidDiagnosticCode { value } => write!(
                f,
                "diagnostic code {value:?} must match LINC-[ENPW]dddd"
            ),
            Self::DiagnosticSeverityMismatch { code, expected, actual } => write!(
                f,
                "diagnostic code {code} requires {expected} severity, found {actual}"
            ),
            Self::InvalidProbeRejectionCode { code } => write!(
                f,
                "probe rejection code {code} must use the LINC-E or LINC-P class"
            ),
            Self::InvalidPath { field, path } => write!(
                f,
                "{field} must be an absolute, lexically normalized native path: {path:?}"
            ),
            Self::InvalidNativeString { field } => write!(
                f,
                "{field} must be a nonempty native string without NUL or path separators"
            ),
            Self::NativePathPlatform { found, host } => write!(
                f,
                "wire native-string platform {found:?} cannot be decoded on {host:?}"
            ),
            Self::InvalidPointerWidth { bits } => write!(
                f,
                "observed pointer width {bits} is not a supported byte-aligned width"
            ),
            Self::InvalidLayout { declaration } => write!(
                f,
                "layout for declaration {declaration} has invalid size/alignment"
            ),
            Self::DuplicateLayoutChild { declaration, child } => write!(
                f,
                "layout for declaration {declaration} repeats child {child}"
            ),
            Self::InvalidAmbiguity { declaration } => write!(
                f,
                "ambiguous declaration evidence for {declaration} requires at least two distinct providers"
            ),
            Self::UnexpectedGroupEnd { index } => write!(
                f,
                "link group ends before a matching group start at atom {index}"
            ),
            Self::UnclosedGroups { depth } => write!(
                f,
                "resolved link plan has {depth} unclosed group(s)"
            ),
            Self::ArtifactKindMismatch { atom_kind, artifact_kind } => write!(
                f,
                "link atom kind {atom_kind} does not match artifact kind {artifact_kind}"
            ),
            Self::InvalidSymbol { provider, index, reason } => write!(
                f,
                "symbol inventory for provider {provider} has an invalid symbol at index {index}: {reason}"
            ),
            Self::DuplicateSymbol { provider, symbol } => write!(
                f,
                "symbol inventory for provider {provider} repeats symbol identity {symbol:?}"
            ),
            Self::DuplicateArtifactSymbolId { provider, symbol } => write!(
                f,
                "symbol inventory for provider {provider} repeats artifact-local symbol id {symbol:?}"
            ),
            Self::InvalidInspectionProvenance { reason } => write!(
                f,
                "symbol inspection provenance is invalid: {reason}"
            ),
            Self::InspectionParserMismatch { provider } => write!(
                f,
                "inspection parser identities do not match provider {provider} artifact format"
            ),
            Self::EmptyProbeSubjects => {
                f.write_str("ABI probe evidence must contain at least one subject")
            }
            Self::DuplicateProbeSubject { subject } => write!(
                f,
                "ABI probe evidence repeats subject {subject}"
            ),
            Self::ProbeSubjectCountMismatch { subjects, outcomes } => write!(
                f,
                "ABI probe has {subjects} subjects but {outcomes} subject outcomes"
            ),
            Self::InvalidProbeResult { reason } => write!(
                f,
                "ABI probe result is inconsistent: {reason}"
            ),
            Self::InvalidProbeEnvironment { reason } => write!(
                f,
                "probe environment is inconsistent: {reason}"
            ),
            Self::ProbeEnvironmentFingerprintMismatch { stored, derived } => write!(
                f,
                "stored probe environment fingerprint {stored} differs from derived {derived}"
            ),
            Self::ProbeIdMismatch { stored, derived } => write!(
                f,
                "stored ABI probe id {stored} differs from derived id {derived}"
            ),
            Self::DuplicateProbeEvidence { probe } => write!(
                f,
                "ABI probe evidence {probe} occurs more than once"
            ),
            Self::MissingProbeEvidence { probe } => write!(
                f,
                "ABI probe evidence {probe} is absent from the package"
            ),
            Self::ProbeSubjectMismatch { probe, declaration, subject } => write!(
                f,
                "ABI probe evidence {probe} does not cover declaration {declaration} as {subject}"
            ),
            Self::ProbeOutcomeFingerprintMismatch { probe, declaration } => write!(
                f,
                "ABI probe evidence {probe} outcome fingerprint does not bind layout declaration {declaration}"
            ),
            Self::ProbeCompilerMismatch { probe } => write!(
                f,
                "ABI probe evidence {probe} compiler or ABI flags differ from the PARC target"
            ),
            Self::ProbeMethodMismatch { probe, subject } => write!(
                f,
                "ABI probe evidence {probe} uses an incompatible method for {subject}"
            ),
            Self::DuplicateProvider { provider } => write!(
                f,
                "provider {provider} occurs more than once"
            ),
            Self::ProviderIdMismatch { stored, derived } => write!(
                f,
                "stored provider id {stored} differs from derived provider id {derived}"
            ),
            Self::DuplicateDeclarationEvidence { declaration, evidence_kind } => write!(
                f,
                "declaration {declaration} has repeated {evidence_kind} evidence"
            ),
            Self::MissingParentProvider { provider, parent } => write!(
                f,
                "provider {provider} references absent parent provider {parent}"
            ),
            Self::DependencyCrossReference { parent, child } => write!(
                f,
                "dependency parent {parent} and child {child} do not cross-reference each other"
            ),
            Self::SelfParentProvider { provider } => write!(
                f,
                "provider {provider} cannot depend on itself"
            ),
            Self::DependencyCycle { provider } => write!(
                f,
                "provider dependency graph contains a cycle through {provider}"
            ),
            Self::UnresolvedDependency { parent } => write!(
                f,
                "provider {parent} has an unresolved transitive dependency"
            ),
            Self::DependencyPlanOrder { parent, child } => write!(
                f,
                "dependency provider {child} does not follow parent {parent} in the link plan"
            ),
            Self::InvalidResolutionInput { provider, index } => write!(
                f,
                "provider {provider} search resolution references invalid native input {index}"
            ),
            Self::MissingProvider { provider } => write!(
                f,
                "provider {provider} is absent from symbol inventories"
            ),
            Self::ArtifactFingerprintMismatch { provider, expected, actual } => write!(
                f,
                "provider {provider} has artifact fingerprint {actual}, expected {expected}"
            ),
            Self::PlanArtifactMismatch { provider } => write!(
                f,
                "resolved link atom for provider {provider} differs from its inventory artifact"
            ),
            Self::ProviderNotInPlan { provider } => write!(
                f,
                "provider {provider} is not present in the resolved link plan"
            ),
            Self::AmbiguousVisibleProviders { declaration, count } => write!(
                f,
                "declaration {declaration} has {count} visible providers in the resolved plan"
            ),
            Self::MissingSymbolIdentity { declaration, provider, symbol } => write!(
                f,
                "declaration {declaration} references absent symbol {symbol:?} from provider {provider}"
            ),
            Self::SymbolNotVisible { declaration } => write!(
                f,
                "declaration {declaration} references a symbol that is imported, local, or hidden"
            ),
            Self::SymbolKindMismatch { declaration, expected, actual } => write!(
                f,
                "declaration {declaration} requires symbol kind {expected:?}, found {actual:?}"
            ),
            Self::SymbolEvidenceMismatch { declaration } => write!(
                f,
                "declaration {declaration} symbol evidence differs from its inventory record"
            ),
            Self::InvalidSymbolDecoration { declaration, reason } => write!(
                f,
                "declaration {declaration} has invalid symbol decoration evidence: {reason}"
            ),
            Self::MissingExportedSymbol { provider, symbol } => write!(
                f,
                "provider {provider} does not export symbol {symbol:?}"
            ),
            Self::SymbolNameMismatch { declaration, expected, actual } => write!(
                f,
                "declaration {declaration} expects link symbol {expected:?}, evidence names {actual:?}"
            ),
            Self::EvidenceTargetMismatch { evidence_kind, expected, actual } => write!(
                f,
                "{evidence_kind} evidence target {actual} differs from package target {expected}"
            ),
            Self::EvidenceSourceFingerprintMismatch { evidence_kind, expected, actual } => write!(
                f,
                "{evidence_kind} evidence source {actual} differs from package source {expected}"
            ),
            Self::SourceFingerprintMismatch { expected, actual } => write!(
                f,
                "source fingerprint {actual} differs from required source {expected}"
            ),
            Self::TargetFingerprintMismatch { expected, actual } => write!(
                f,
                "target fingerprint {actual} differs from required target {expected}"
            ),
            Self::ObservedTargetMismatch { provider } => write!(
                f,
                "observed target for provider {provider} does not match the requested target"
            ),
            Self::DeclarationOutsideClosure { declaration } => write!(
                f,
                "declaration evidence references {declaration}, which is outside the complete source closure"
            ),
            Self::InvalidLayoutDeclaration { declaration } => write!(
                f,
                "layout evidence references missing or incompatible declaration {declaration}"
            ),
            Self::ForeignLayoutChild { declaration, child } => write!(
                f,
                "layout evidence for declaration {declaration} references foreign child {child}"
            ),
            Self::EnumValueMismatch { declaration, child } => write!(
                f,
                "enum evidence for declaration {declaration} disagrees on child {child} value"
            ),
            Self::RequiredSymbolEvidence { declaration } => write!(
                f,
                "selected declaration {declaration} requires resolved symbol evidence"
            ),
            Self::RequiredLayoutEvidence { declaration } => write!(
                f,
                "selected declaration {declaration} requires layout evidence"
            ),
            Self::RequiredDeclarationEvidence { declaration } => write!(
                f,
                "selected declaration {declaration} requires a declaration-evidence record"
            ),
            Self::InferredLayoutEvidence { declaration } => write!(
                f,
                "selected declaration {declaration} has only inferred layout evidence"
            ),
            Self::RequiredCallableAbiEvidence { declaration } => write!(
                f,
                "selected callable declaration {declaration} lacks confirmed ABI evidence"
            ),
            Self::IncoherentDeclarationEvidence { declaration, reason } => write!(
                f,
                "declaration {declaration} has incoherent evidence dimensions: {reason}"
            ),
            Self::InvalidPolicy { reason } => write!(
                f,
                "analysis policy is inconsistent: {reason}"
            ),
            Self::InvalidDiagnosticContext { reason } => write!(
                f,
                "diagnostic context is inconsistent: {reason}"
            ),
            Self::DuplicateDiagnostic => {
                f.write_str("diagnostic collection contains an exact duplicate")
            }
            Self::NonCanonicalOrder { collection } => write!(
                f,
                "{collection} is not in canonical contract order"
            ),
            Self::Canonical { message } => write!(
                f,
                "could not canonicalize link-analysis package: {message}"
            ),
        }
    }
}

impl std::error::Error for ContractError {}
