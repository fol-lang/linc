use std::collections::BTreeSet;

use parc::contract::{
    CType, CTypeKind, CallingConvention, CompleteSourcePackage, DeclarationId, FunctionPrototype,
    SourceDeclarationKind, SourceFunction,
};

use crate::contract::LayoutEvidence;

use super::{
    validate::{expected_layout, return_type_category, ReturnTypeCategory},
    AapcsLocation, AbiDimension, NativeError, NativeResult, ReturnConvention, ValuePassing,
};

pub(super) fn convention_supported(convention: &CallingConvention) -> bool {
    matches!(
        convention,
        CallingConvention::C | CallingConvention::Cdecl | CallingConvention::Aapcs
    )
}

pub(super) fn classify(
    source: &CompleteSourcePackage,
    function: &SourceFunction,
    layouts: &[LayoutEvidence],
) -> NativeResult<(Vec<AbiDimension>, AbiDimension, ReturnConvention)> {
    if !super::arm::is_cortex_m4_base(source.source().target())
        || !convention_supported(&function.calling_convention)
        || !matches!(
            function.prototype,
            FunctionPrototype::Prototyped { variadic: false }
        )
    {
        return Err(unsupported(
            "requires a complete non-variadic base AAPCS signature",
        ));
    }

    let result_type = &function.return_type;
    let (size, alignment) = checked_layout(source, result_type, layouts, false)?;
    let category = return_type_category(source, result_type, &mut BTreeSet::new())?;
    let (result, convention) = match (category, size) {
        (ReturnTypeCategory::Void, 0) => (
            AbiDimension::try_new(result_type, 0, alignment, ValuePassing::Ignore)?,
            ReturnConvention::Void,
        ),
        (ReturnTypeCategory::Aggregate, 33..) => (
            AbiDimension::try_new_aapcs(
                result_type,
                size,
                alignment,
                AapcsLocation::IndirectResult {
                    address_register: 0,
                },
            )?,
            ReturnConvention::IndirectSret,
        ),
        (_, 1..=32) => (
            AbiDimension::try_new_aapcs(
                result_type,
                size,
                alignment,
                AapcsLocation::Core { first: 0, words: 1 },
            )?,
            ReturnConvention::Direct,
        ),
        (ReturnTypeCategory::Scalar, 64) => (
            AbiDimension::try_new_aapcs(
                result_type,
                size,
                alignment,
                AapcsLocation::Core { first: 0, words: 2 },
            )?,
            ReturnConvention::RegisterPair,
        ),
        _ => return Err(unsupported("unsupported base AAPCS return type or width")),
    };
    let mut call = ArgumentCursor {
        next_register: u8::from(convention == ReturnConvention::IndirectSret),
        stack_bytes: 0,
    };
    let mut parameters = Vec::with_capacity(function.parameters.len());
    for parameter in &function.parameters {
        let (size, alignment) = checked_layout(source, &parameter.ty, layouts, true)?;
        let location = call.allocate(size, alignment)?;
        parameters.push(AbiDimension::try_new_aapcs(
            &parameter.ty,
            size,
            alignment,
            location,
        )?);
    }
    Ok((parameters, result, convention))
}

struct ArgumentCursor {
    next_register: u8,
    stack_bytes: u64,
}

impl ArgumentCursor {
    fn allocate(&mut self, size_bits: u64, alignment_bits: u32) -> NativeResult<AapcsLocation> {
        if size_bits == 0
            || !size_bits.is_multiple_of(8)
            || !matches!(alignment_bits, 8 | 16 | 32 | 64)
        {
            return Err(unsupported(
                "invalid base AAPCS argument width or alignment",
            ));
        }
        let words = size_bits.div_ceil(32);
        if alignment_bits == 64 {
            self.next_register = (self.next_register + 1) & !1;
        }
        let first = self.next_register;
        let available = 4 - first;
        if words <= u64::from(available) {
            self.next_register += words as u8;
            return Ok(AapcsLocation::Core {
                first,
                words: words as u8,
            });
        }
        self.next_register = 4;
        if available > 0 && self.stack_bytes == 0 {
            self.stack_bytes = (words - u64::from(available)) * 4;
            return Ok(AapcsLocation::CoreAndStack {
                first,
                words: available,
                stack_size_bytes: self.stack_bytes,
            });
        }
        let stack_alignment = if alignment_bits == 64 { 8 } else { 4 };
        let padding = (stack_alignment - self.stack_bytes % stack_alignment) % stack_alignment;
        let start = self
            .stack_bytes
            .checked_add(padding)
            .ok_or_else(stack_overflow)?;
        let size = words * 4;
        self.stack_bytes = start.checked_add(size).ok_or_else(stack_overflow)?;
        Ok(AapcsLocation::Stack {
            offset_bytes: start,
            size_bytes: size,
        })
    }
}

fn checked_layout(
    source: &CompleteSourcePackage,
    ty: &CType,
    layouts: &[LayoutEvidence],
    parameter: bool,
) -> NativeResult<(u64, u32)> {
    let mut aliases = BTreeSet::<DeclarationId>::new();
    let mut base = ty;
    while let CTypeKind::AliasRef(id) = base.kind {
        if !aliases.insert(id) {
            return Err(unsupported("cyclic alias in base AAPCS signature"));
        }
        let Some(SourceDeclarationKind::TypeAlias(alias)) =
            source.source().declaration(id).map(|decl| &decl.kind)
        else {
            return Err(unsupported("missing alias in base AAPCS signature"));
        };
        base = &alias.target;
    }
    match base.kind {
        CTypeKind::Complex(_) | CTypeKind::Unsupported { .. } => {
            return Err(unsupported(
                "complex or unsupported types are not certified for base AAPCS",
            ));
        }
        CTypeKind::Array { .. } if !parameter => {
            return Err(unsupported("C functions cannot return arrays by value"));
        }
        CTypeKind::RecordRef(id) => {
            let Some(SourceDeclarationKind::Record(record)) =
                source.source().declaration(id).map(|decl| &decl.kind)
            else {
                return Err(unsupported("missing record in base AAPCS signature"));
            };
            if record.alignment_bytes.is_some() {
                return Err(unsupported(
                    "records with adjusted natural alignment are not certified by value",
                ));
            }
        }
        _ => {}
    }
    let (size, alignment) = expected_layout(source, ty, layouts, parameter, &mut BTreeSet::new())?;
    if !size.is_multiple_of(8) || !matches!(alignment, 8 | 16 | 32 | 64) {
        return Err(unsupported("unsupported base AAPCS size or alignment"));
    }
    Ok((size, alignment))
}

fn stack_overflow() -> NativeError {
    unsupported("base AAPCS argument stack offsets overflow")
}

fn unsupported(detail: &str) -> NativeError {
    NativeError::UnsupportedProbeType {
        detail: detail.to_owned(),
    }
}
