//! Bounded readers for the native artifact formats LINC inspects.

mod archive;
pub(crate) mod elf;

use std::fmt;

pub(crate) use archive::ArchiveFile;
pub(crate) use elf::ElfFile;

/// A malformed or unsupported input, described by a fixed message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Error(pub(crate) &'static str);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Error {}

pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    Archive,
    Coff,
    CoffBig,
    CoffImport,
    DyldCache,
    Elf32,
    Elf64,
    MachO32,
    MachO64,
    MachOFat32,
    MachOFat64,
    Pe32,
    Pe64,
    Xcoff32,
    Xcoff64,
}

const PE_OPTIONAL_MAGIC_32: u16 = 0x10b;
const PE_OPTIONAL_MAGIC_64: u16 = 0x20b;
const BIGOBJ_CLASS_ID: [u8; 16] = [
    0xc7, 0xa1, 0xba, 0xd1, 0xee, 0xba, 0xa9, 0x4b, 0xaf, 0x20, 0xfa, 0xf6, 0x6a, 0xa4, 0xdc, 0xb8,
];

impl FileKind {
    /// Classify a file by the magic bytes at its start.
    pub(crate) fn parse(data: &[u8]) -> Result<FileKind> {
        let magic = data.get(..16).ok_or(Error("Could not read file magic"))?;
        let kind = match magic {
            [b'!', b'<', b'a', b'r', b'c', b'h', b'>', b'\n', ..]
            | [b'!', b'<', b't', b'h', b'i', b'n', b'>', b'\n', ..] => FileKind::Archive,
            [b'd', b'y', b'l', b'd', b'_', b'v', b'1', b' ', ..] => FileKind::DyldCache,
            [0x7f, b'E', b'L', b'F', 1, ..] => FileKind::Elf32,
            [0x7f, b'E', b'L', b'F', 2, ..] => FileKind::Elf64,
            [0xfe, 0xed, 0xfa, 0xce, ..] | [0xce, 0xfa, 0xed, 0xfe, ..] => FileKind::MachO32,
            [0xfe, 0xed, 0xfa, 0xcf, ..] | [0xcf, 0xfa, 0xed, 0xfe, ..] => FileKind::MachO64,
            [0xca, 0xfe, 0xba, 0xbe, ..] => FileKind::MachOFat32,
            [0xca, 0xfe, 0xba, 0xbf, ..] => FileKind::MachOFat64,
            [b'M', b'Z', ..] => match pe_optional_header_magic(data) {
                Some(PE_OPTIONAL_MAGIC_32) => FileKind::Pe32,
                Some(PE_OPTIONAL_MAGIC_64) => FileKind::Pe64,
                _ => return Err(Error("Unknown MS-DOS file")),
            },
            [0xc4, 0x01, ..]
            | [0x64, 0xaa, ..]
            | [0x41, 0xa6, ..]
            | [0xf0, 0x01, ..]
            | [0xf1, 0x01, ..]
            | [0xf2, 0x01, ..]
            | [0x4c, 0x01, ..]
            | [0x64, 0x86, ..] => FileKind::Coff,
            [0x00, 0x00, 0xff, 0xff, 0x00, 0x00, ..] => FileKind::CoffImport,
            [0x00, 0x00, 0xff, 0xff, 0x02, 0x00, ..] => {
                if data.get(12..28) == Some(&BIGOBJ_CLASS_ID[..]) && data.len() >= 32 {
                    FileKind::CoffBig
                } else {
                    return Err(Error("Unknown anon object file"));
                }
            }
            [0x01, 0xdf, ..] => FileKind::Xcoff32,
            [0x01, 0xf7, ..] => FileKind::Xcoff64,
            _ => return Err(Error("Unknown file magic")),
        };
        Ok(kind)
    }
}

/// Read the optional-header magic of a PE image through its DOS stub.
fn pe_optional_header_magic(data: &[u8]) -> Option<u16> {
    let dos = data.get(..64)?;
    let lfanew = u32::from_le_bytes([dos[60], dos[61], dos[62], dos[63]]);
    let start = usize::try_from(lfanew).ok()?;
    let nt = data.get(start..start.checked_add(120)?)?;
    if nt[..4] != [b'P', b'E', 0, 0] {
        return None;
    }
    Some(u16::from_le_bytes([nt[24], nt[25]]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Endianness {
    Little,
    Big,
}

impl Endianness {
    pub(crate) fn u16(self, bytes: [u8; 2]) -> u16 {
        match self {
            Self::Little => u16::from_le_bytes(bytes),
            Self::Big => u16::from_be_bytes(bytes),
        }
    }

    pub(crate) fn u32(self, bytes: [u8; 4]) -> u32 {
        match self {
            Self::Little => u32::from_le_bytes(bytes),
            Self::Big => u32::from_be_bytes(bytes),
        }
    }

    pub(crate) fn u64(self, bytes: [u8; 8]) -> u64 {
        match self {
            Self::Little => u64::from_le_bytes(bytes),
            Self::Big => u64::from_be_bytes(bytes),
        }
    }
}

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Architecture {
    Unknown,
    Aarch64,
    Aarch64_Ilp32,
    Alpha,
    Arm,
    Avr,
    Bpf,
    Csky,
    E2K32,
    E2K64,
    I386,
    X86_64,
    X86_64_X32,
    Hexagon,
    Hppa,
    LoongArch32,
    LoongArch64,
    M68k,
    Mips,
    Mips64,
    Mips64_N32,
    Msp430,
    PowerPc,
    PowerPc64,
    Riscv32,
    Riscv64,
    S390x,
    Sbf,
    Sharc,
    Sparc,
    Sparc32Plus,
    Sparc64,
    SuperH,
    Xtensa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ObjectKind {
    Unknown,
    Relocatable,
    Executable,
    Dynamic,
    Core,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SymbolKind {
    Unknown,
    Text,
    Data,
    Section,
    File,
    Tls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SectionIndex(pub(crate) usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SymbolIndex(pub(crate) usize);

/// A parsed object file; formats other than ELF are recognized but not read.
#[derive(Debug)]
pub(crate) enum File<'data> {
    Elf32(ElfFile<'data>),
    Elf64(ElfFile<'data>),
    Other,
}

impl<'data> File<'data> {
    pub(crate) fn parse(data: &'data [u8]) -> Result<Self> {
        Ok(match FileKind::parse(data)? {
            FileKind::Elf32 => File::Elf32(ElfFile::parse(data, false)?),
            FileKind::Elf64 => File::Elf64(ElfFile::parse(data, true)?),
            FileKind::MachO32
            | FileKind::MachO64
            | FileKind::Pe32
            | FileKind::Pe64
            | FileKind::Coff
            | FileKind::CoffBig
            | FileKind::Xcoff32
            | FileKind::Xcoff64 => File::Other,
            FileKind::Archive
            | FileKind::CoffImport
            | FileKind::DyldCache
            | FileKind::MachOFat32
            | FileKind::MachOFat64 => return Err(Error("Unsupported file format")),
        })
    }

    pub(crate) fn elf(&self) -> Option<&ElfFile<'data>> {
        match self {
            File::Elf32(file) | File::Elf64(file) => Some(file),
            File::Other => None,
        }
    }
}

/// Bytes at `offset..offset + size`; an empty request always succeeds.
pub(crate) fn read_bytes_at(data: &[u8], offset: u64, size: u64) -> Option<&[u8]> {
    if size == 0 {
        return Some(&[]);
    }
    let offset = usize::try_from(offset).ok()?;
    let size = usize::try_from(size).ok()?;
    data.get(offset..)?.get(..size)
}

/// Index of the first NUL byte, scanning eight bytes per step.
pub(crate) fn find_nul(bytes: &[u8]) -> Option<usize> {
    const LOW: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let mut chunks = bytes.chunks_exact(8);
    let mut base = 0;
    for chunk in chunks.by_ref() {
        let mut word = [0_u8; 8];
        word.copy_from_slice(chunk);
        let value = u64::from_le_bytes(word);
        if value.wrapping_sub(LOW) & !value & HIGH != 0 {
            break;
        }
        base += 8;
    }
    bytes
        .get(base..)?
        .iter()
        .position(|byte| *byte == 0)
        .map(|position| base + position)
}

#[cfg(test)]
mod tests;
