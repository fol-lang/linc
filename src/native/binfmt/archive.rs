//! Reader for GNU, BSD, COFF and thin `ar` archives.

use super::{read_bytes_at, Error, Result};

const MAGIC: &[u8; 8] = b"!<arch>\n";
const THIN_MAGIC: &[u8; 8] = b"!<thin>\n";
const TERMINATOR: &[u8; 2] = b"`\n";
const HEADER_SIZE: u64 = 60;

/// An archive whose members are parsed lazily from the original bytes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ArchiveFile<'data> {
    data: &'data [u8],
    members_offset: u64,
    members_end: u64,
    names: &'data [u8],
    thin: bool,
}

impl<'data> ArchiveFile<'data> {
    pub(crate) fn parse(data: &'data [u8]) -> Result<Self> {
        let len = data.len() as u64;
        let magic =
            read_bytes_at(data, 0, MAGIC.len() as u64).ok_or(Error("Invalid archive size"))?;
        let thin = if magic == THIN_MAGIC {
            true
        } else if magic == MAGIC {
            false
        } else {
            return Err(Error("Unsupported archive identifier"));
        };
        let mut tail = MAGIC.len() as u64;
        let mut file = Self {
            data,
            members_offset: tail,
            members_end: len,
            names: &[],
            thin,
        };
        if tail < len {
            let member = ArchiveMember::parse(data, &mut tail, &[], thin)?;
            if member.name == b"/" {
                file.members_offset = tail;
                if tail < len {
                    let member = ArchiveMember::parse(data, &mut tail, &[], thin)?;
                    if member.name == b"/" {
                        file.members_offset = tail;
                        if tail < len {
                            let member = ArchiveMember::parse(data, &mut tail, &[], thin)?;
                            if member.name == b"//" {
                                file.names = member.data(data)?;
                                file.members_offset = tail;
                            }
                        }
                        if tail < len {
                            let member = ArchiveMember::parse(data, &mut tail, file.names, thin)?;
                            if member.name == b"/<ECSYMBOLS>/" {
                                file.members_offset = tail;
                            }
                        }
                    } else if member.name == b"//" {
                        file.names = member.data(data)?;
                        file.members_offset = tail;
                    }
                }
            } else if member.name == b"/SYM64/" {
                file.members_offset = tail;
                if tail < len {
                    let member = ArchiveMember::parse(data, &mut tail, &[], thin)?;
                    if member.name == b"//" {
                        file.names = member.data(data)?;
                        file.members_offset = tail;
                    }
                }
            } else if member.name == b"//" {
                file.names = member.data(data)?;
                file.members_offset = tail;
            } else if matches!(
                member.name,
                b"__.SYMDEF" | b"__.SYMDEF SORTED" | b"__.SYMDEF_64" | b"__.SYMDEF_64 SORTED"
            ) {
                file.members_offset = tail;
            }
        }
        Ok(file)
    }

    /// Ordinary members after the symbol and long-name tables.
    pub(crate) fn members(&self) -> ArchiveMembers<'data> {
        ArchiveMembers {
            data: self.data,
            offset: self.members_offset,
            end: self.members_end,
            names: self.names,
            thin: self.thin,
        }
    }
}

pub(crate) struct ArchiveMembers<'data> {
    data: &'data [u8],
    offset: u64,
    end: u64,
    names: &'data [u8],
    thin: bool,
}

impl<'data> Iterator for ArchiveMembers<'data> {
    type Item = Result<ArchiveMember<'data>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.offset >= self.end {
            return None;
        }
        let member = ArchiveMember::parse(self.data, &mut self.offset, self.names, self.thin);
        if member.is_err() {
            self.offset = self.end;
        }
        Some(member)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ArchiveMember<'data> {
    name: &'data [u8],
    offset: u64,
    size: u64,
}

impl<'data> ArchiveMember<'data> {
    fn parse(data: &'data [u8], offset: &mut u64, names: &'data [u8], thin: bool) -> Result<Self> {
        let header = read_bytes_at(data, *offset, HEADER_SIZE)
            .ok_or(Error("Invalid archive member header"))?;
        *offset = offset.wrapping_add(HEADER_SIZE);
        if &header[58..60] != TERMINATOR {
            return Err(Error("Invalid archive terminator"));
        }
        let header_size =
            parse_u64_digits(&header[48..58], 10).ok_or(Error("Invalid archive member size"))?;
        let raw_name = &header[..16];
        let mut file_offset = *offset;
        let mut file_size = header_size;
        let name = if raw_name[0] == b'/' && raw_name[1].is_ascii_digit() {
            parse_sysv_extended_name(&raw_name[1..], names)
                .ok_or(Error("Invalid archive extended name offset"))?
        } else if &raw_name[..3] == b"#1/" && raw_name[3].is_ascii_digit() {
            parse_bsd_extended_name(&raw_name[3..], data, &mut file_offset, &mut file_size)
                .ok_or(Error("Invalid archive extended name length"))?
        } else if raw_name[0] == b'/' {
            let length = raw_name
                .iter()
                .position(|byte| *byte == b' ')
                .unwrap_or(raw_name.len());
            &raw_name[..length]
        } else {
            let length = raw_name
                .iter()
                .position(|byte| *byte == b'/')
                .or_else(|| raw_name.iter().position(|byte| *byte == b' '))
                .unwrap_or(raw_name.len());
            &raw_name[..length]
        };
        if thin && name != b"/" && name != b"//" && name != b"/SYM64/" {
            return Ok(Self {
                name,
                offset: 0,
                size: file_size,
            });
        }
        *offset = offset
            .checked_add(header_size)
            .ok_or(Error("Archive member size is too large"))?;
        if header_size & 1 != 0 {
            *offset = offset.saturating_add(1);
        }
        Ok(Self {
            name,
            offset: file_offset,
            size: file_size,
        })
    }

    pub(crate) fn name(&self) -> &'data [u8] {
        self.name
    }

    /// Member contents; a thin-archive member has none stored inline.
    pub(crate) fn data(&self, data: &'data [u8]) -> Result<&'data [u8]> {
        if self.offset == 0 {
            return Ok(&[]);
        }
        read_bytes_at(data, self.offset, self.size).ok_or(Error("Archive member size is too large"))
    }
}

fn parse_u64_digits(digits: &[u8], radix: u32) -> Option<u64> {
    if let [b' ', ..] = digits {
        return None;
    }
    let mut result: u64 = 0;
    for &digit in digits {
        if digit == b' ' {
            return Some(result);
        }
        let value = char::from(digit).to_digit(radix)?;
        result = result
            .checked_mul(u64::from(radix))?
            .checked_add(u64::from(value))?;
    }
    Some(result)
}

/// A name in the `//` table, ended by `/\n` (GNU) or NUL (COFF).
fn parse_sysv_extended_name<'data>(digits: &[u8], names: &'data [u8]) -> Option<&'data [u8]> {
    let offset = usize::try_from(parse_u64_digits(digits, 10)?).ok()?;
    let name_data = names.get(offset..)?;
    let length = name_data
        .iter()
        .position(|byte| *byte == b'\n' || *byte == 0)?;
    if name_data[length] == b'\n' {
        if length < 1 || name_data[length - 1] != b'/' {
            None
        } else {
            Some(&name_data[..length - 1])
        }
    } else {
        Some(&name_data[..length])
    }
}

/// A BSD `#1/N` name stored at the start of the member data.
fn parse_bsd_extended_name<'data>(
    digits: &[u8],
    data: &'data [u8],
    offset: &mut u64,
    size: &mut u64,
) -> Option<&'data [u8]> {
    let length = parse_u64_digits(digits, 10)?;
    *size = size.checked_sub(length)?;
    let name_data = read_bytes_at(data, *offset, length)?;
    *offset = offset.wrapping_add(length);
    let end = name_data
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(name_data.len());
    Some(&name_data[..end])
}
