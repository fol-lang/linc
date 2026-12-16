use super::archive::ArchiveFile;
use super::{find_nul, File, FileKind};

fn padded(magic: &[u8]) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.resize(64, 0);
    bytes
}

#[test]
fn nul_search_matches_a_bytewise_scan() {
    for length in 0..40 {
        for position in 0..=length {
            let mut bytes = vec![b'x'; length];
            if position < length {
                bytes[position] = 0;
            }
            let expected = bytes.iter().position(|byte| *byte == 0);
            assert_eq!(find_nul(&bytes), expected);
        }
    }
}

#[test]
fn file_kind_follows_magic_bytes_and_reports_short_input() {
    assert_eq!(
        FileKind::parse(b"\x7fELF").unwrap_err().0,
        "Could not read file magic"
    );
    assert_eq!(
        FileKind::parse(&padded(b"!<arch>\n")),
        Ok(FileKind::Archive)
    );
    assert_eq!(
        FileKind::parse(&padded(b"!<thin>\n")),
        Ok(FileKind::Archive)
    );
    assert_eq!(
        FileKind::parse(&padded(b"\x7fELF\x01")),
        Ok(FileKind::Elf32)
    );
    assert_eq!(
        FileKind::parse(&padded(b"\x7fELF\x02")),
        Ok(FileKind::Elf64)
    );
    assert_eq!(
        FileKind::parse(&padded(&[0xcf, 0xfa, 0xed, 0xfe])),
        Ok(FileKind::MachO64)
    );
    assert_eq!(FileKind::parse(&padded(&[0x64, 0x86])), Ok(FileKind::Coff));
    assert_eq!(
        FileKind::parse(&padded(b"MZ")).unwrap_err().0,
        "Unknown MS-DOS file"
    );
    assert_eq!(
        FileKind::parse(&padded(b"\0asm\x01\0\0\0")).unwrap_err().0,
        "Unknown file magic"
    );
    assert_eq!(
        File::parse(&padded(b"!<arch>\n")).unwrap_err().0,
        "Unsupported file format"
    );
}

#[test]
fn elf_header_checks_reject_truncation_and_bad_identity() {
    let mut header = padded(b"\x7fELF\x02\x01\x01");
    assert!(File::parse(&header).unwrap().elf().is_some());
    header[6] = 2;
    assert_eq!(
        File::parse(&header).unwrap_err().0,
        "Unsupported ELF header"
    );
    assert_eq!(
        File::parse(&header[..40]).unwrap_err().0,
        "Invalid ELF header size or alignment"
    );
}

fn member(name: &str, body: &[u8]) -> Vec<u8> {
    let mut bytes = format!(
        "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
        0,
        0,
        0,
        644,
        body.len()
    )
    .into_bytes();
    bytes.extend_from_slice(body);
    if body.len() % 2 == 1 {
        bytes.push(b'\n');
    }
    bytes
}

#[test]
fn archive_members_resolve_gnu_and_bsd_names() {
    let mut archive = b"!<arch>\n".to_vec();
    archive.extend(member("/", &[0, 0, 0, 0]));
    archive.extend(member("//", b"a-very-long-member-name.o/\n"));
    archive.extend(member("/0", b"one"));
    archive.extend(member("short.o/", b"two!"));
    archive.extend(member("#1/6", b"bsd.o\0three"));
    let parsed = ArchiveFile::parse(&archive).unwrap();
    let members = parsed
        .members()
        .map(|member| {
            let member = member.unwrap();
            (
                member.name().to_vec(),
                member.data(&archive).unwrap().to_vec(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        members,
        [
            (b"a-very-long-member-name.o".to_vec(), b"one".to_vec()),
            (b"short.o".to_vec(), b"two!".to_vec()),
            (b"bsd.o".to_vec(), b"three".to_vec()),
        ]
    );
}

#[test]
fn archive_member_errors_stop_iteration() {
    let mut archive = b"!<arch>\n".to_vec();
    archive.extend(member("a.o/", b"ab"));
    archive.extend(member("/9", b"x"));
    let parsed = ArchiveFile::parse(&archive).unwrap();
    let mut members = parsed.members();
    assert_eq!(members.next().unwrap().unwrap().name(), b"a.o");
    assert_eq!(
        members.next().unwrap().unwrap_err().0,
        "Invalid archive extended name offset"
    );
    assert!(members.next().is_none());
}
