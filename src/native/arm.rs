use object::{
    elf,
    read::elf::{FileHeader, SectionHeader},
    Object, ObjectKind,
};
use parc::contract::{
    Architecture, Endian, Environment, ObjectFormat, OperatingSystem, TargetSpec,
};
use std::path::Path;

use super::{NativeError, NativeResult};

pub(super) const TRIPLE: &str = "thumbv7em-unknown-none-eabi";

const CPU_ARCH: usize = 6;
const CPU_PROFILE: usize = 7;
const ARM_ISA: usize = 8;
const THUMB_ISA: usize = 9;
const FP_ARCH: usize = 10;
const WMMX_ARCH: usize = 11;
const SIMD_ARCH: usize = 12;
const PCS_R9: usize = 14;
const HARD_FP_USE: usize = 27;
const VFP_ARGS: usize = 28;
const WMMX_ARGS: usize = 29;

pub(super) fn is_cortex_m4_base(target: &TargetSpec) -> bool {
    target.triple() == TRIPLE
        && target.architecture() == Architecture::Arm
        && target.operating_system() == OperatingSystem::None
        && target.environment() == Environment::Eabi
        && target.object_format() == ObjectFormat::Elf
        && target.endian() == Endian::Little
        && target.pointer_width() == 32
}

pub(super) fn gcc_base_profile(target: &TargetSpec) -> bool {
    let matches = |expected: &[&str]| {
        target
            .abi_flags()
            .iter()
            .map(|flag| flag.as_str())
            .eq(expected.iter().copied())
    };
    matches(&[
        "-mcpu=cortex-m4",
        "-mthumb",
        "-mfloat-abi=soft",
        "-ffreestanding",
    ]) || matches(&[
        "-mcpu=cortex-m4",
        "-mthumb",
        "-mfpu=fpv4-sp-d16",
        "-mfloat-abi=softfp",
        "-ffreestanding",
    ])
}

pub(super) fn validate_provider(
    path: &Path,
    file: &object::File<'_>,
    member: Option<&[u8]>,
) -> NativeResult<()> {
    let subject = |reason: &str| match member {
        Some(name) => format!(
            "ARM archive member {:?}: {reason}",
            String::from_utf8_lossy(name)
        ),
        None => reason.to_owned(),
    };
    let unsupported = |reason: &str| NativeError::UnsupportedArtifact {
        path: path.to_owned(),
        detail: subject(reason),
    };
    let corrupt = |error: object::Error| NativeError::CorruptArtifact {
        path: path.to_owned(),
        detail: subject(&format!("invalid .ARM.attributes: {error}")),
    };
    let mismatch = |observed: &str| NativeError::TargetMismatch {
        path: path.to_owned(),
        requested: format!("{TRIPLE} (Cortex-M4, base AAPCS)"),
        observed: subject(observed),
    };
    let object::File::Elf32(file) = file else {
        return Err(mismatch("provider is not ELF32"));
    };
    if file.architecture() != object::Architecture::Arm || !file.is_little_endian() {
        return Err(mismatch("provider is not little-endian EM_ARM"));
    }
    if file.kind() != ObjectKind::Relocatable {
        return Err(unsupported(
            "Cortex-M providers must be relocatable ELF objects",
        ));
    }
    let endian = file.endian();
    let flags = file.elf_header().e_flags(endian);
    if flags & elf::EF_ARM_ABI_FLOAT_HARD != 0 {
        return Err(mismatch(
            "ELF header declares the hard-float procedure call standard",
        ));
    }
    if flags & !elf::EF_ARM_ABI_FLOAT_SOFT != elf::EF_ARM_EABI_VER5 {
        return Err(mismatch("ELF flags are not compatible with EABI version 5"));
    }
    let mut sections = file
        .elf_section_table()
        .iter()
        .filter(|section| section.sh_type(endian) == elf::SHT_ARM_ATTRIBUTES);
    let section = sections
        .next()
        .ok_or_else(|| unsupported("missing .ARM.attributes"))?;
    if sections.next().is_some() {
        return Err(unsupported("multiple ARM attributes sections"));
    }
    let attributes = section.attributes(endian, file.data()).map_err(corrupt)?;
    let mut aeabi = None;
    for vendor in attributes.subsections().map_err(corrupt)? {
        let vendor = vendor.map_err(corrupt)?;
        if vendor.vendor() != b"aeabi" {
            continue;
        }
        if aeabi.replace(vendor).is_some() {
            return Err(unsupported("multiple aeabi attribute subsections"));
        }
    }
    let aeabi = aeabi.ok_or_else(|| unsupported("missing aeabi build attributes"))?;
    let mut file_scope = None;
    for scope in aeabi.subsubsections() {
        let scope = scope.map_err(corrupt)?;
        if scope.tag() != elf::Tag_File || file_scope.replace(scope).is_some() {
            return Err(unsupported(
                "expected one file-scope aeabi attribute group without overrides",
            ));
        }
    }
    let file_scope =
        file_scope.ok_or_else(|| unsupported("missing file-scope aeabi attributes"))?;
    let mut input = file_scope.attributes();
    let mut values = [None; 64];
    while let Some(tag) = input.read_tag().map_err(corrupt)? {
        match tag {
            4 | 5 | 65 | 67 => {
                input.read_string().map_err(corrupt)?;
            }
            32 => {
                let flag = input.read_integer().map_err(corrupt)?;
                input.read_string().map_err(corrupt)?;
                if flag != 0 {
                    return Err(unsupported(
                        "aeabi compatibility tag requires an additional ABI",
                    ));
                }
            }
            6..=31 | 34 | 36 | 38 | 42 | 44 | 46 | 48 | 50 | 52 => {
                let value = input.read_integer().map_err(corrupt)?;
                if values[tag as usize].replace(value).is_some() {
                    return Err(unsupported(&format!("duplicate aeabi attribute tag {tag}")));
                }
            }
            64 => return Err(unsupported("attribute defaults disabled by Tag_nodefaults")),
            // Optional public tags encode even tags as integers and odd tags as strings.
            _ if tag % 128 >= 64 && tag % 2 == 0 => {
                input.read_integer().map_err(corrupt)?;
            }
            _ if tag % 128 >= 64 => {
                input.read_string().map_err(corrupt)?;
            }
            _ => {
                return Err(unsupported(&format!(
                    "unknown required aeabi attribute tag {tag}"
                )))
            }
        }
    }
    let value = |tag: usize| values[tag].unwrap_or(0);
    if value(CPU_ARCH) != 13
        || value(CPU_PROFILE) != u64::from(b'M')
        || value(ARM_ISA) != 0
        || !matches!(value(THUMB_ISA), 1..=3)
    {
        return Err(mismatch(
            "attributes do not specify Thumb v7E-M microcontroller code",
        ));
    }
    if !matches!(value(VFP_ARGS), 0 | 3) || value(WMMX_ARGS) != 0 {
        return Err(mismatch(
            "attributes require a non-base floating-point procedure call standard",
        ));
    }
    if !matches!((value(FP_ARCH), value(HARD_FP_USE)), (0, 0) | (6, 1))
        || value(WMMX_ARCH) != 0
        || value(SIMD_ARCH) != 0
        || !matches!(value(PCS_R9), 0 | 3)
        || value(48) != 0
        || value(50) != 0
        || value(52) != 0
    {
        return Err(mismatch(
            "attributes require hardware or a register convention outside the Cortex-M4F profile",
        ));
    }
    Ok(())
}
