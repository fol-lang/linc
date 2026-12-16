//! ELF32 and ELF64 reader for objects, shared libraries and their relocations.

use super::{
    find_nul, read_bytes_at, Architecture, Endianness, Error, ObjectKind, Result, SectionIndex,
    SymbolIndex, SymbolKind,
};

pub(crate) const STB_LOCAL: u8 = 0;
pub(crate) const STB_WEAK: u8 = 2;
pub(crate) const STV_INTERNAL: u8 = 1;
pub(crate) const STV_HIDDEN: u8 = 2;
pub(crate) const STV_PROTECTED: u8 = 3;
pub(crate) const DT_NULL: u32 = 0;
pub(crate) const DT_NEEDED: u32 = 1;
pub(crate) const DT_SONAME: u32 = 14;
pub(crate) const EF_ARM_ABI_FLOAT_SOFT: u32 = 0x200;
pub(crate) const EF_ARM_ABI_FLOAT_HARD: u32 = 0x400;
pub(crate) const EF_ARM_EABI_VER5: u32 = 0x0500_0000;
pub(crate) const SHT_ARM_ATTRIBUTES: u32 = 0x7000_0003;
pub(crate) const TAG_FILE: u8 = 1;
pub(crate) const R_ARM_THM_PC22: u32 = 10;
pub(crate) const R_ARM_THM_JUMP24: u32 = 30;

const ELFMAG: [u8; 4] = [0x7f, b'E', b'L', b'F'];
const ELFCLASS32: u8 = 1;
const ELFCLASS64: u8 = 2;
const ELFDATA2LSB: u8 = 1;
const ELFDATA2MSB: u8 = 2;
const EV_CURRENT: u8 = 1;
const PN_XNUM: u16 = 0xffff;
const ET_REL: u16 = 1;
const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;
const ET_CORE: u16 = 4;
const SHN_UNDEF: u16 = 0;
const SHN_LORESERVE: u16 = 0xff00;
const SHN_XINDEX: u16 = 0xffff;
const SHT_SYMTAB: u32 = 2;
const SHT_STRTAB: u32 = 3;
const SHT_RELA: u32 = 4;
const SHT_NOBITS: u32 = 8;
const SHT_REL: u32 = 9;
const SHT_DYNSYM: u32 = 11;
const SHT_SYMTAB_SHNDX: u32 = 18;
const SHT_CREL: u32 = 0x4000_0014;
const STT_NOTYPE: u8 = 0;
const STT_OBJECT: u8 = 1;
const STT_FUNC: u8 = 2;
const STT_SECTION: u8 = 3;
const STT_FILE: u8 = 4;
const STT_COMMON: u8 = 5;
const STT_TLS: u8 = 6;
const STT_GNU_IFUNC: u8 = 10;
const TAG_SECTION: u8 = 2;
const TAG_SYMBOL: u8 = 3;
const EF_MIPS_ABI2: u32 = 32;
const EM_SPARC: u16 = 2;
const EM_386: u16 = 3;
const EM_68K: u16 = 4;
const EM_MIPS: u16 = 8;
const EM_PARISC: u16 = 15;
const EM_SPARC32PLUS: u16 = 18;
const EM_PPC: u16 = 20;
const EM_PPC64: u16 = 21;
const EM_S390: u16 = 22;
const EM_ARM: u16 = 40;
const EM_SH: u16 = 42;
const EM_SPARCV9: u16 = 43;
const EM_X86_64: u16 = 62;
const EM_AVR: u16 = 83;
const EM_XTENSA: u16 = 94;
const EM_MSP430: u16 = 105;
const EM_SHARC: u16 = 133;
const EM_HEXAGON: u16 = 164;
const EM_MCST_ELBRUS: u16 = 175;
const EM_AARCH64: u16 = 183;
const EM_RISCV: u16 = 243;
const EM_BPF: u16 = 247;
const EM_CSKY: u16 = 252;
const EM_LOONGARCH: u16 = 258;
const EM_SBF: u16 = 263;
const EM_ALPHA: u16 = 0x9026;

/// Copy `N` bytes at `offset`, or zeros when the range is outside `bytes`.
fn array<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    let mut out = [0; N];
    if let Some(source) = offset.checked_add(N).and_then(|end| bytes.get(offset..end)) {
        out.copy_from_slice(source);
    }
    out
}

/// ELF class and byte order shared by every structure in one file.
#[derive(Debug, Clone, Copy)]
struct Layout {
    is_64: bool,
    endian: Endianness,
}

impl Layout {
    fn u16(self, bytes: &[u8], offset: usize) -> u16 {
        self.endian.u16(array(bytes, offset))
    }

    fn u32(self, bytes: &[u8], offset: usize) -> u32 {
        self.endian.u32(array(bytes, offset))
    }

    fn u64(self, bytes: &[u8], offset: usize) -> u64 {
        self.endian.u64(array(bytes, offset))
    }

    fn word(self, bytes: &[u8], offset32: usize, offset64: usize) -> u64 {
        if self.is_64 {
            self.u64(bytes, offset64)
        } else {
            u64::from(self.u32(bytes, offset32))
        }
    }

    fn pick(self, size32: usize, size64: usize) -> usize {
        if self.is_64 {
            size64
        } else {
            size32
        }
    }

    fn section_size(self) -> usize {
        self.pick(40, 64)
    }

    fn symbol_size(self) -> usize {
        self.pick(16, 24)
    }
}

/// `count` entries of `size` bytes at `offset`.
fn read_slice(data: &[u8], offset: u64, count: usize, size: usize) -> Option<&[u8]> {
    let total = u64::try_from(count.checked_mul(size)?).ok()?;
    read_bytes_at(data, offset, total)
}

/// A NUL-terminated string table bounded by `start..end` of the file.
#[derive(Debug, Clone, Copy, Default)]
struct StringTable<'data> {
    data: Option<&'data [u8]>,
    start: u64,
    end: u64,
}

impl<'data> StringTable<'data> {
    fn new(data: &'data [u8], start: u64, end: u64) -> Self {
        Self {
            data: Some(data),
            start,
            end,
        }
    }

    fn get(&self, offset: u32) -> Option<&'data [u8]> {
        let data = self.data?;
        let start = usize::try_from(self.start.checked_add(u64::from(offset))?).ok()?;
        let end = usize::try_from(self.end).ok()?;
        let bytes = data.get(start..end)?;
        bytes.get(..find_nul(bytes)?)
    }
}

/// One decoded section header.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SectionHeader {
    sh_name: u32,
    sh_type: u32,
    sh_addr: u64,
    sh_offset: u64,
    sh_size: u64,
    sh_link: u32,
    sh_info: u32,
}

impl SectionHeader {
    fn parse(layout: Layout, entry: &[u8]) -> Self {
        Self {
            sh_name: layout.u32(entry, 0),
            sh_type: layout.u32(entry, 4),
            sh_addr: layout.word(entry, 12, 16),
            sh_offset: layout.word(entry, 16, 24),
            sh_size: layout.word(entry, 20, 32),
            sh_link: layout.u32(entry, layout.pick(24, 40)),
            sh_info: layout.u32(entry, layout.pick(28, 44)),
        }
    }

    pub(crate) fn sh_type(&self) -> u32 {
        self.sh_type
    }

    fn file_range(&self) -> Option<(u64, u64)> {
        (self.sh_type != SHT_NOBITS).then_some((self.sh_offset, self.sh_size))
    }

    fn data<'data>(&self, data: &'data [u8]) -> Result<&'data [u8]> {
        match self.file_range() {
            Some((offset, size)) => {
                read_bytes_at(data, offset, size).ok_or(Error("Invalid ELF section size or offset"))
            }
            None => Ok(&[]),
        }
    }

    fn entries<'data>(&self, data: &'data [u8], size: usize) -> Option<&'data [u8]> {
        self.data(data).ok().filter(|bytes| bytes.len() % size == 0)
    }

    fn strings<'data>(&self, data: &'data [u8]) -> Result<Option<StringTable<'data>>> {
        if self.sh_type != SHT_STRTAB {
            return Ok(None);
        }
        let end = self
            .sh_offset
            .checked_add(self.sh_size)
            .ok_or(Error("Invalid ELF string section offset or size"))?;
        Ok(Some(StringTable::new(data, self.sh_offset, end)))
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct SymbolTable<'data> {
    section: usize,
    symbols: &'data [u8],
    strings: StringTable<'data>,
    shndx: &'data [u8],
}

/// A validated ELF file whose tables are decoded on access.
#[derive(Debug)]
pub(crate) struct ElfFile<'data> {
    data: &'data [u8],
    layout: Layout,
    header: &'data [u8],
    sections: &'data [u8],
    section_count: usize,
    section_names: StringTable<'data>,
    symbols: SymbolTable<'data>,
    dynamic_symbols: SymbolTable<'data>,
    relocations: Vec<usize>,
}

impl<'data> ElfFile<'data> {
    pub(crate) fn parse(data: &'data [u8], is_64: bool) -> Result<Self> {
        let header_size = if is_64 { 64 } else { 52 };
        let header = read_bytes_at(data, 0, header_size)
            .ok_or(Error("Invalid ELF header size or alignment"))?;
        let class = if is_64 { ELFCLASS64 } else { ELFCLASS32 };
        let encoding = header[5];
        if header[..4] != ELFMAG
            || header[4] != class
            || !matches!(encoding, ELFDATA2LSB | ELFDATA2MSB)
            || header[6] != EV_CURRENT
        {
            return Err(Error("Unsupported ELF header"));
        }
        let endian = if encoding == ELFDATA2MSB {
            Endianness::Big
        } else {
            Endianness::Little
        };
        let mut file = Self {
            data,
            layout: Layout { is_64, endian },
            header,
            sections: &[],
            section_count: 0,
            section_names: StringTable::default(),
            symbols: SymbolTable::default(),
            dynamic_symbols: SymbolTable::default(),
            relocations: Vec::new(),
        };
        file.check_program_headers()?;
        file.read_section_headers()?;
        file.section_names = file.read_section_names()?;
        file.symbols = file.symbol_table(SHT_SYMTAB)?;
        file.dynamic_symbols = file.symbol_table(SHT_DYNSYM)?;
        file.relocations = file.relocation_sections()?;
        Ok(file)
    }

    fn e_type(&self) -> u16 {
        self.layout.u16(self.header, 16)
    }

    fn e_machine(&self) -> u16 {
        self.layout.u16(self.header, 18)
    }

    fn e_phoff(&self) -> u64 {
        self.layout.word(self.header, 28, 32)
    }

    fn e_shoff(&self) -> u64 {
        self.layout.word(self.header, 32, 40)
    }

    pub(crate) fn e_flags(&self) -> u32 {
        self.layout.u32(self.header, self.layout.pick(36, 48))
    }

    fn header_u16(&self, offset32: usize) -> u16 {
        self.layout
            .u16(self.header, self.layout.pick(offset32, offset32 + 12))
    }

    /// Section zero, which carries the extended header counts.
    fn section_0(&self) -> Result<Option<SectionHeader>> {
        let shoff = self.e_shoff();
        if shoff == 0 {
            return Ok(None);
        }
        let size = self.layout.section_size();
        if usize::from(self.header_u16(46)) != size {
            return Err(Error("Invalid ELF section header entry size"));
        }
        let entry = read_slice(self.data, shoff, 1, size)
            .ok_or(Error("Invalid ELF section header offset or size"))?;
        Ok(Some(SectionHeader::parse(self.layout, entry)))
    }

    fn check_program_headers(&self) -> Result<()> {
        let phoff = self.e_phoff();
        if phoff == 0 {
            return Ok(());
        }
        let e_phnum = self.header_u16(44);
        let count = if e_phnum < PN_XNUM {
            usize::from(e_phnum)
        } else if let Some(section_0) = self.section_0()? {
            section_0.sh_info as usize
        } else {
            return Err(Error("Missing ELF section headers for e_phnum overflow"));
        };
        if count == 0 {
            return Ok(());
        }
        let size = self.layout.pick(32, 56);
        if usize::from(self.header_u16(42)) != size {
            return Err(Error("Invalid ELF program header entry size"));
        }
        read_slice(self.data, phoff, count, size)
            .ok_or(Error("Invalid ELF program header size or alignment"))?;
        Ok(())
    }

    fn read_section_headers(&mut self) -> Result<()> {
        let shoff = self.e_shoff();
        if shoff == 0 {
            return Ok(());
        }
        let e_shnum = self.header_u16(48);
        let count = if e_shnum > 0 {
            usize::from(e_shnum)
        } else if let Some(section_0) = self.section_0()? {
            usize::try_from(section_0.sh_size).map_err(|_| Error("Invalid ELF extended e_shnum"))?
        } else {
            0
        };
        if count == 0 {
            return Ok(());
        }
        let size = self.layout.section_size();
        if usize::from(self.header_u16(46)) != size {
            return Err(Error("Invalid ELF section header entry size"));
        }
        self.sections = read_slice(self.data, shoff, count, size)
            .ok_or(Error("Invalid ELF section header offset/size/alignment"))?;
        self.section_count = count;
        Ok(())
    }

    fn read_section_names(&self) -> Result<StringTable<'data>> {
        if self.section_count == 0 {
            return Ok(StringTable::default());
        }
        let e_shstrndx = self.header_u16(50);
        let index = if e_shstrndx != SHN_XINDEX {
            u32::from(e_shstrndx)
        } else if let Some(section_0) = self.section_0()? {
            section_0.sh_link
        } else {
            return Err(Error("Missing ELF section headers for e_shstrndx overflow"));
        };
        if index == 0 {
            return Err(Error("Missing ELF e_shstrndx"));
        }
        let names = self
            .section_header(index as usize)
            .ok_or(Error("Invalid ELF e_shstrndx"))?;
        match names.file_range() {
            Some((offset, size)) => {
                let end = offset
                    .checked_add(size)
                    .ok_or(Error("Invalid ELF shstrtab size"))?;
                Ok(StringTable::new(self.data, offset, end))
            }
            None => Ok(StringTable::default()),
        }
    }

    fn section_header(&self, index: usize) -> Option<SectionHeader> {
        if index >= self.section_count {
            return None;
        }
        let size = self.layout.section_size();
        let start = index.checked_mul(size)?;
        let entry = self.sections.get(start..start.checked_add(size)?)?;
        Some(SectionHeader::parse(self.layout, entry))
    }

    /// Every section header in table order, including the null section.
    pub(crate) fn section_headers(&self) -> impl Iterator<Item = SectionHeader> + '_ {
        self.indexed_sections().map(|(_, header)| header)
    }

    fn indexed_sections(&self) -> impl Iterator<Item = (usize, SectionHeader)> + '_ {
        (0..self.section_count)
            .filter_map(|index| self.section_header(index).map(|header| (index, header)))
    }

    fn symbol_table(&self, sh_type: u32) -> Result<SymbolTable<'data>> {
        let Some((index, section)) = self
            .indexed_sections()
            .find(|(_, section)| section.sh_type == sh_type)
        else {
            return Ok(SymbolTable::default());
        };
        let symbols = section
            .entries(self.data, self.layout.symbol_size())
            .ok_or(Error("Invalid ELF symbol table data"))?;
        let link = section.sh_link as usize;
        let strings = if link == 0 {
            StringTable::default()
        } else {
            self.section_header(link)
                .ok_or(Error("Invalid ELF section index"))?
                .strings(self.data)?
                .ok_or(Error("Invalid ELF string section type"))?
        };
        let mut shndx: &[u8] = &[];
        for candidate in self.section_headers() {
            if candidate.sh_type == SHT_SYMTAB_SHNDX && candidate.sh_link as usize == index {
                shndx = candidate
                    .entries(self.data, 4)
                    .ok_or(Error("Invalid ELF symtab_shndx data"))?;
            }
        }
        Ok(SymbolTable {
            section: index,
            symbols,
            strings,
            shndx,
        })
    }

    /// Map each section to its first relocation section, chaining the rest.
    fn relocation_sections(&self) -> Result<Vec<usize>> {
        let is_relocation = |sh_type| matches!(sh_type, SHT_REL | SHT_RELA | SHT_CREL);
        let mut relocations = vec![0; self.section_count];
        for index in (0..self.section_count).rev() {
            let Some(section) = self.section_header(index) else {
                continue;
            };
            if !is_relocation(section.sh_type) || section.sh_link as usize != self.symbols.section {
                continue;
            }
            let target = section.sh_info as usize;
            if target == 0 {
                continue;
            }
            if target >= relocations.len() {
                return Err(Error("Invalid ELF sh_info for relocation section"));
            }
            let target_type = self
                .section_header(target)
                .ok_or(Error("Invalid ELF section index"))?
                .sh_type;
            if is_relocation(target_type) {
                return Err(Error("Unsupported ELF sh_info for relocation section"));
            }
            let next = relocations[target];
            relocations[target] = index;
            relocations[index] = next;
        }
        Ok(relocations)
    }

    pub(crate) fn architecture(&self) -> Architecture {
        match (self.e_machine(), self.layout.is_64) {
            (EM_AARCH64, true) => Architecture::Aarch64,
            (EM_AARCH64, false) => Architecture::Aarch64_Ilp32,
            (EM_ALPHA, true) => Architecture::Alpha,
            (EM_ARM, _) => Architecture::Arm,
            (EM_AVR, _) => Architecture::Avr,
            (EM_BPF, _) => Architecture::Bpf,
            (EM_CSKY, _) => Architecture::Csky,
            (EM_MCST_ELBRUS, false) => Architecture::E2K32,
            (EM_MCST_ELBRUS, true) => Architecture::E2K64,
            (EM_386, _) => Architecture::I386,
            (EM_X86_64, false) => Architecture::X86_64_X32,
            (EM_X86_64, true) => Architecture::X86_64,
            (EM_HEXAGON, _) => Architecture::Hexagon,
            (EM_LOONGARCH, false) => Architecture::LoongArch32,
            (EM_LOONGARCH, true) => Architecture::LoongArch64,
            (EM_68K, false) => Architecture::M68k,
            (EM_MIPS, false) => {
                if self.e_flags() & EF_MIPS_ABI2 != 0 {
                    Architecture::Mips64_N32
                } else {
                    Architecture::Mips
                }
            }
            (EM_MIPS, true) => Architecture::Mips64,
            (EM_MSP430, _) => Architecture::Msp430,
            (EM_PARISC, _) => Architecture::Hppa,
            (EM_PPC, _) => Architecture::PowerPc,
            (EM_PPC64, _) => Architecture::PowerPc64,
            (EM_RISCV, false) => Architecture::Riscv32,
            (EM_RISCV, true) => Architecture::Riscv64,
            (EM_S390, true) => Architecture::S390x,
            (EM_SBF, _) => Architecture::Sbf,
            (EM_SHARC, false) => Architecture::Sharc,
            (EM_SPARC, false) => Architecture::Sparc,
            (EM_SPARC32PLUS, false) => Architecture::Sparc32Plus,
            (EM_SPARCV9, true) => Architecture::Sparc64,
            (EM_XTENSA, false) => Architecture::Xtensa,
            (EM_SH, false) => Architecture::SuperH,
            _ => Architecture::Unknown,
        }
    }

    pub(crate) fn endianness(&self) -> Endianness {
        self.layout.endian
    }

    pub(crate) fn is_little_endian(&self) -> bool {
        self.layout.endian == Endianness::Little
    }

    pub(crate) fn is_64(&self) -> bool {
        self.layout.is_64
    }

    pub(crate) fn kind(&self) -> ObjectKind {
        match self.e_type() {
            ET_REL => ObjectKind::Relocatable,
            ET_EXEC => ObjectKind::Executable,
            ET_DYN => ObjectKind::Dynamic,
            ET_CORE => ObjectKind::Core,
            _ => ObjectKind::Unknown,
        }
    }

    /// The first section, in table order, with exactly this name.
    pub(crate) fn section_by_name(&self, name: &str) -> Option<Section<'data, '_>> {
        self.indexed_sections()
            .find(|(_, header)| self.section_names.get(header.sh_name) == Some(name.as_bytes()))
            .map(|(index, header)| Section {
                file: self,
                index,
                header,
            })
    }

    pub(crate) fn section_by_index(&self, index: SectionIndex) -> Result<Section<'data, '_>> {
        let header = (index.0 != 0)
            .then(|| self.section_header(index.0))
            .flatten()
            .ok_or(Error("Invalid ELF section index"))?;
        Ok(Section {
            file: self,
            index: index.0,
            header,
        })
    }

    /// Static symbols in table order, skipping the null symbol.
    pub(crate) fn symbols(&self) -> Symbols<'data, '_> {
        Symbols {
            layout: self.layout,
            table: &self.symbols,
            index: 1,
        }
    }

    /// Dynamic symbols in table order, skipping the null symbol.
    pub(crate) fn dynamic_symbols(&self) -> Symbols<'data, '_> {
        Symbols {
            layout: self.layout,
            table: &self.dynamic_symbols,
            index: 1,
        }
    }

    pub(crate) fn attributes(&self, section: &SectionHeader) -> Result<AttributesSection<'data>> {
        Ok(AttributesSection::new(
            self.layout.endian,
            section.data(self.data)?,
        ))
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Section<'data, 'file> {
    file: &'file ElfFile<'data>,
    index: usize,
    header: SectionHeader,
}

impl<'data, 'file> Section<'data, 'file> {
    pub(crate) fn address(&self) -> u64 {
        self.header.sh_addr
    }

    pub(crate) fn size(&self) -> u64 {
        self.header.sh_size
    }

    pub(crate) fn name_bytes(&self) -> Result<&'data [u8]> {
        self.file
            .section_names
            .get(self.header.sh_name)
            .ok_or(Error("Invalid ELF section name offset"))
    }

    pub(crate) fn data(&self) -> Result<&'data [u8]> {
        self.header.data(self.file.data)
    }

    /// Relocations applying to this section, from every chained section.
    pub(crate) fn relocations(&self) -> Relocations<'data, 'file> {
        Relocations {
            file: self.file,
            section_index: self.index,
            entries: None,
        }
    }
}

pub(crate) struct Symbols<'data, 'file> {
    layout: Layout,
    table: &'file SymbolTable<'data>,
    index: usize,
}

impl<'data, 'file> Iterator for Symbols<'data, 'file> {
    type Item = Symbol<'data, 'file>;

    fn next(&mut self) -> Option<Self::Item> {
        let size = self.layout.symbol_size();
        let start = self.index.checked_mul(size)?;
        let entry = self.table.symbols.get(start..start.checked_add(size)?)?;
        let index = self.index;
        self.index += 1;
        Some(Symbol {
            layout: self.layout,
            table: self.table,
            index,
            entry,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Symbol<'data, 'file> {
    layout: Layout,
    table: &'file SymbolTable<'data>,
    index: usize,
    entry: &'data [u8],
}

impl<'data> Symbol<'data, '_> {
    pub(crate) fn index(&self) -> SymbolIndex {
        SymbolIndex(self.index)
    }

    pub(crate) fn st_info(&self) -> u8 {
        array::<1>(self.entry, self.layout.pick(12, 4))[0]
    }

    pub(crate) fn st_other(&self) -> u8 {
        array::<1>(self.entry, self.layout.pick(13, 5))[0]
    }

    fn st_shndx(&self) -> u16 {
        self.layout.u16(self.entry, self.layout.pick(14, 6))
    }

    pub(crate) fn name_bytes(&self) -> Result<&'data [u8]> {
        self.table
            .strings
            .get(self.layout.u32(self.entry, 0))
            .ok_or(Error("Invalid ELF symbol name offset"))
    }

    pub(crate) fn name(&self) -> Result<&'data str> {
        std::str::from_utf8(self.name_bytes()?).map_err(|_| Error("Non UTF-8 ELF symbol name"))
    }

    pub(crate) fn address(&self) -> u64 {
        self.layout.word(self.entry, 4, 8)
    }

    pub(crate) fn size(&self) -> u64 {
        self.layout.word(self.entry, 8, 16)
    }

    pub(crate) fn kind(&self) -> SymbolKind {
        match self.st_info() & 0xf {
            STT_NOTYPE => SymbolKind::Unknown,
            STT_OBJECT | STT_COMMON => SymbolKind::Data,
            STT_FUNC | STT_GNU_IFUNC => SymbolKind::Text,
            STT_SECTION => SymbolKind::Section,
            STT_FILE => SymbolKind::File,
            STT_TLS => SymbolKind::Tls,
            _ => SymbolKind::Unknown,
        }
    }

    pub(crate) fn is_undefined(&self) -> bool {
        self.st_shndx() == SHN_UNDEF
    }

    /// The defining section, resolving extended indices through SHT_SYMTAB_SHNDX.
    pub(crate) fn section_index(&self) -> Option<SectionIndex> {
        match self.st_shndx() {
            SHN_XINDEX => {
                let start = self.index.checked_mul(4)?;
                let entry = self.table.shndx.get(start..start.checked_add(4)?)?;
                match self.layout.u32(entry, 0) {
                    0 => None,
                    index => Some(SectionIndex(index as usize)),
                }
            }
            SHN_UNDEF => None,
            index if index < SHN_LORESERVE => Some(SectionIndex(usize::from(index))),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RelocationTarget {
    Symbol(SymbolIndex),
    Absolute,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Relocation {
    target: RelocationTarget,
    r_type: u32,
}

impl Relocation {
    pub(crate) fn target(&self) -> RelocationTarget {
        self.target
    }

    pub(crate) fn r_type(&self) -> u32 {
        self.r_type
    }
}

/// One relocation as `(offset, symbol, type)`.
type RawRelocation = (u64, u32, u32);

enum RelocationEntries<'data> {
    Fixed {
        entries: &'data [u8],
        rela: bool,
        position: usize,
    },
    Compact(CrelIterator<'data>),
}

pub(crate) struct Relocations<'data, 'file> {
    file: &'file ElfFile<'data>,
    section_index: usize,
    entries: Option<RelocationEntries<'data>>,
}

impl Relocations<'_, '_> {
    fn next_raw(&mut self) -> Option<RawRelocation> {
        let layout = self.file.layout;
        match self.entries.as_mut()? {
            RelocationEntries::Fixed {
                entries,
                rela,
                position,
            } => {
                let size = if *rela {
                    layout.pick(12, 24)
                } else {
                    layout.pick(8, 16)
                };
                let start = position.checked_mul(size)?;
                let entry = entries.get(start..start.checked_add(size)?)?;
                *position += 1;
                let offset = layout.word(entry, 0, 0);
                if !layout.is_64 {
                    let info = layout.u32(entry, 4);
                    return Some((offset, info >> 8, info & 0xff));
                }
                let mut info = layout.u64(entry, 8);
                if *rela && self.file.is_mips64el() {
                    info = (info << 32)
                        | ((info >> 8) & 0xff00_0000)
                        | ((info >> 24) & 0x00ff_0000)
                        | ((info >> 40) & 0x0000_ff00)
                        | ((info >> 56) & 0x0000_00ff);
                }
                Some((offset, (info >> 32) as u32, (info & 0xffff_ffff) as u32))
            }
            RelocationEntries::Compact(iterator) => iterator.next(),
        }
    }
}

impl Iterator for Relocations<'_, '_> {
    type Item = (u64, Relocation);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.entries.is_some() {
                if let Some((offset, symbol, r_type)) = self.next_raw() {
                    let target = match symbol {
                        0 => RelocationTarget::Absolute,
                        symbol => RelocationTarget::Symbol(SymbolIndex(symbol as usize)),
                    };
                    return Some((offset, Relocation { target, r_type }));
                }
                self.entries = None;
            }
            self.section_index = self
                .file
                .relocations
                .get(self.section_index)
                .copied()
                .filter(|index| *index != 0)?;
            let section = self.file.section_header(self.section_index)?;
            let layout = self.file.layout;
            self.entries = match section.sh_type {
                SHT_REL => section
                    .entries(self.file.data, layout.pick(8, 16))
                    .map(|entries| RelocationEntries::Fixed {
                        entries,
                        rela: false,
                        position: 0,
                    }),
                SHT_RELA => section
                    .entries(self.file.data, layout.pick(12, 24))
                    .map(|entries| RelocationEntries::Fixed {
                        entries,
                        rela: true,
                        position: 0,
                    }),
                SHT_CREL => section
                    .data(self.file.data)
                    .ok()
                    .and_then(CrelIterator::new)
                    .map(RelocationEntries::Compact),
                _ => None,
            };
        }
    }
}

impl ElfFile<'_> {
    fn is_mips64el(&self) -> bool {
        self.layout.is_64 && self.is_little_endian() && self.e_machine() == EM_MIPS
    }
}

/// Byte cursor that empties itself when a read fails.
#[derive(Debug, Clone, Copy)]
struct Bytes<'data>(&'data [u8]);

impl<'data> Bytes<'data> {
    fn read_bytes(&mut self, count: usize) -> Option<&'data [u8]> {
        match (self.0.get(..count), self.0.get(count..)) {
            (Some(head), Some(tail)) => {
                self.0 = tail;
                Some(head)
            }
            _ => {
                self.0 = &[];
                None
            }
        }
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        self.read_bytes(count).map(|_| ())
    }

    fn read_u8(&mut self) -> Option<u8> {
        self.read_bytes(1).map(|bytes| bytes[0])
    }

    fn read_u32(&mut self, endian: Endianness) -> Option<u32> {
        self.read_bytes(4).map(|bytes| endian.u32(array(bytes, 0)))
    }

    fn read_string(&mut self) -> Option<&'data [u8]> {
        let Some(length) = find_nul(self.0) else {
            self.0 = &[];
            return None;
        };
        let string = self.read_bytes(length)?;
        self.skip(1)?;
        Some(string)
    }

    fn read_uleb128(&mut self) -> Option<u64> {
        let mut result = 0;
        let mut shift = 0;
        loop {
            let byte = self.read_u8()?;
            if shift == 63 && byte != 0x00 && byte != 0x01 {
                return None;
            }
            result |= u64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                return Some(result);
            }
        }
    }

    fn read_sleb128(&mut self) -> Option<i64> {
        let mut result = 0;
        let mut shift = 0;
        loop {
            let byte = self.read_u8()?;
            if shift == 63 && byte != 0x00 && byte != 0x7f {
                return None;
            }
            result |= i64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                if shift < 64 && (byte & 0x40) != 0 {
                    result |= !0 << shift;
                }
                return Some(result);
            }
        }
    }
}

/// Decoder for compact SHT_CREL relocation sections.
struct CrelIterator<'data> {
    data: Bytes<'data>,
    count: usize,
    flag_bits: u64,
    shift: u64,
    is_rela: bool,
    index: usize,
    offset: u64,
    addend: i64,
    symbol: u32,
    r_type: u32,
}

impl<'data> CrelIterator<'data> {
    fn new(data: &'data [u8]) -> Option<Self> {
        let mut data = Bytes(data);
        let header = data.read_uleb128()?;
        let is_rela = header & 4 != 0;
        Some(Self {
            data,
            count: (header >> 3) as usize,
            flag_bits: if is_rela { 3 } else { 2 },
            shift: header & 3,
            is_rela,
            index: 0,
            offset: 0,
            addend: 0,
            symbol: 0,
            r_type: 0,
        })
    }

    fn parse(&mut self) -> Option<RawRelocation> {
        let byte = self.data.read_u8()?;
        let flags = byte & ((1 << self.flag_bits) - 1);
        let mut delta_offset = u64::from(byte & 0x7f) >> self.flag_bits;
        if byte & 0x80 != 0 {
            delta_offset |= self.data.read_uleb128()? << (7 - self.flag_bits);
        }
        self.offset = self.offset.wrapping_add(delta_offset);
        if flags & 1 != 0 {
            self.symbol = self.symbol.wrapping_add(self.data.read_sleb128()? as u32);
        }
        if flags & 2 != 0 {
            self.r_type = self.r_type.wrapping_add(self.data.read_sleb128()? as u32);
        }
        if self.is_rela && flags & 4 != 0 {
            self.addend = self.addend.wrapping_add(self.data.read_sleb128()?);
        }
        self.index += 1;
        Some((self.offset << self.shift, self.symbol, self.r_type))
    }

    fn next(&mut self) -> Option<RawRelocation> {
        if self.index >= self.count {
            return None;
        }
        let relocation = self.parse();
        if relocation.is_none() {
            self.index = self.count;
        }
        relocation
    }
}

/// An ELF build-attributes section such as `.ARM.attributes`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AttributesSection<'data> {
    endian: Endianness,
    version: u8,
    data: &'data [u8],
}

impl<'data> AttributesSection<'data> {
    fn new(endian: Endianness, data: &'data [u8]) -> Self {
        let (version, data) = match data.split_first() {
            Some((version, rest)) => (*version, rest),
            None => (b'A', data),
        };
        Self {
            endian,
            version,
            data,
        }
    }

    pub(crate) fn subsections(&self) -> Result<AttributesSubsections<'data>> {
        if self.version != b'A' {
            return Err(Error("Unsupported ELF attributes section version"));
        }
        Ok(AttributesSubsections {
            endian: self.endian,
            data: Bytes(self.data),
        })
    }
}

pub(crate) struct AttributesSubsections<'data> {
    endian: Endianness,
    data: Bytes<'data>,
}

impl<'data> AttributesSubsections<'data> {
    fn parse(&mut self) -> Result<AttributesSubsection<'data>> {
        let mut header = self.data;
        let length = header
            .read_u32(self.endian)
            .ok_or(Error("ELF attributes section is too short"))?;
        let mut data = self
            .data
            .read_bytes(length as usize)
            .map(Bytes)
            .ok_or(Error("Invalid ELF attributes subsection length"))?;
        data.skip(4)
            .ok_or(Error("Invalid ELF attributes subsection length"))?;
        let vendor = data
            .read_string()
            .ok_or(Error("Invalid ELF attributes vendor"))?;
        Ok(AttributesSubsection {
            endian: self.endian,
            vendor,
            data,
        })
    }
}

impl<'data> Iterator for AttributesSubsections<'data> {
    type Item = Result<AttributesSubsection<'data>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.data.0.is_empty() {
            return None;
        }
        let result = self.parse();
        if result.is_err() {
            self.data = Bytes(&[]);
        }
        Some(result)
    }
}

pub(crate) struct AttributesSubsection<'data> {
    endian: Endianness,
    vendor: &'data [u8],
    data: Bytes<'data>,
}

impl<'data> AttributesSubsection<'data> {
    pub(crate) fn vendor(&self) -> &'data [u8] {
        self.vendor
    }

    pub(crate) fn subsubsections(&self) -> AttributesSubsubsections<'data> {
        AttributesSubsubsections {
            endian: self.endian,
            data: self.data,
        }
    }
}

pub(crate) struct AttributesSubsubsections<'data> {
    endian: Endianness,
    data: Bytes<'data>,
}

impl<'data> AttributesSubsubsections<'data> {
    fn parse(&mut self) -> Result<AttributesSubsubsection<'data>> {
        let mut header = self.data;
        let too_short = Error("ELF attributes subsection is too short");
        let tag = header.read_u8().ok_or(too_short)?;
        let length = header.read_u32(self.endian).ok_or(too_short)?;
        let mut data = self
            .data
            .read_bytes(length as usize)
            .map(Bytes)
            .ok_or(Error("Invalid ELF attributes sub-subsection length"))?;
        data.skip(1 + 4)
            .ok_or(Error("Invalid ELF attributes sub-subsection length"))?;
        if tag == TAG_SECTION || tag == TAG_SYMBOL {
            data.read_string()
                .ok_or(Error("Missing ELF attributes sub-subsection indices"))?;
        } else if tag != TAG_FILE {
            return Err(Error("Unimplemented ELF attributes sub-subsection tag"));
        }
        Ok(AttributesSubsubsection { tag, data })
    }
}

impl<'data> Iterator for AttributesSubsubsections<'data> {
    type Item = Result<AttributesSubsubsection<'data>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.data.0.is_empty() {
            return None;
        }
        let result = self.parse();
        if result.is_err() {
            self.data = Bytes(&[]);
        }
        Some(result)
    }
}

pub(crate) struct AttributesSubsubsection<'data> {
    tag: u8,
    data: Bytes<'data>,
}

impl<'data> AttributesSubsubsection<'data> {
    pub(crate) fn tag(&self) -> u8 {
        self.tag
    }

    pub(crate) fn attributes(&self) -> AttributeReader<'data> {
        AttributeReader { data: self.data }
    }
}

/// Reader for the tag/value pairs of one attribute group.
pub(crate) struct AttributeReader<'data> {
    data: Bytes<'data>,
}

impl<'data> AttributeReader<'data> {
    pub(crate) fn read_tag(&mut self) -> Result<Option<u64>> {
        if self.data.0.is_empty() {
            return Ok(None);
        }
        self.data
            .read_uleb128()
            .map(Some)
            .ok_or(Error("Invalid ELF attribute tag"))
    }

    pub(crate) fn read_integer(&mut self) -> Result<u64> {
        self.data
            .read_uleb128()
            .ok_or(Error("Invalid ELF attribute integer value"))
    }

    pub(crate) fn read_string(&mut self) -> Result<&'data [u8]> {
        self.data
            .read_string()
            .ok_or(Error("Invalid ELF attribute string value"))
    }
}
