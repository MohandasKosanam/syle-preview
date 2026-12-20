//! Validate the narrow stateless AMD64 COFF format accepted by native adapters.
use crate::ir::foreign_symbol;
use std::{collections::BTreeSet, fmt};

pub const MAX_ADAPTER_BYTES: usize = 1024 * 1024;

/// Immutable object bytes whose shape and exported function inventory were checked.
pub struct VerifiedAdapterObject(Vec<u8>);

impl VerifiedAdapterObject {
    pub fn verify(bytes: Vec<u8>, expected: &BTreeSet<&str>) -> Result<Self, AdapterObjectError> {
        let actual = exports(&bytes).map_err(AdapterObjectError::Malformed)?;
        if &actual != expected {
            let missing = expected
                .difference(&actual)
                .map(|&name| name.to_string())
                .collect();
            let extra = actual
                .difference(expected)
                .map(|&name| name.to_string())
                .collect();
            return Err(AdapterObjectError::Exports { missing, extra });
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Debug)]
pub enum AdapterObjectError {
    Malformed(&'static str),
    Exports {
        missing: Vec<String>,
        extra: Vec<String>,
    },
}

impl AdapterObjectError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Malformed(_) => "F006",
            Self::Exports { .. } => "F007",
        }
    }
}

impl fmt::Display for AdapterObjectError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(cause) => write!(formatter, "{cause}"),
            Self::Exports { missing, extra } => write!(
                formatter,
                "export inventory differs; missing {missing:?}, extra {extra:?}"
            ),
        }
    }
}

impl std::error::Error for AdapterObjectError {}

#[derive(Clone, Copy)]
struct Section<'a> {
    name: &'a str,
    size: usize,
    flags: u32,
}
impl Section<'_> {
    fn code(self) -> bool {
        matches!(self.name, ".text" | ".text$mn")
    }
    fn comdat(self) -> bool {
        self.flags & 0x1000 != 0
    }
}

fn u16_at(bytes: &[u8], index: usize) -> u16 {
    u16::from_le_bytes(bytes[index..index + 2].try_into().unwrap())
}

fn u32_at(bytes: &[u8], index: usize) -> u32 {
    u32::from_le_bytes(bytes[index..index + 4].try_into().unwrap())
}

fn name(bytes: &[u8]) -> Result<&str, &'static str> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    if end == 0 || bytes[end..].iter().any(|&b| b != 0) {
        return Err("invalid short COFF name");
    }
    std::str::from_utf8(&bytes[..end]).map_err(|_| "invalid COFF name")
}

fn sections(
    bytes: &[u8],
    count: usize,
    symbol_start: usize,
) -> Result<Vec<Section<'_>>, &'static str> {
    let section_end = 20 + count * 40;
    if section_end > symbol_start {
        return Err("overlapping COFF section and symbol tables");
    }
    let mut result = Vec::with_capacity(count);
    let mut ranges = Vec::new();
    for header in bytes[20..section_end].as_chunks::<40>().0 {
        let name = name(&header[..8])?;
        let size = u32_at(header, 16) as usize;
        let start = u32_at(header, 20) as usize;
        let flags = u32_at(header, 36);
        if header[8..16].iter().chain(&header[24..36]).any(|&b| b != 0) {
            return Err("COFF section addresses, relocations and line records are unsupported");
        }
        let plain = flags & !0x00f0_0000;
        if flags & 0x00f0_0000 == 0x00f0_0000 {
            return Err("invalid COFF section alignment");
        }
        match name {
            ".text" | ".text$mn" if size != 0 && matches!(plain, 0x6000_0020 | 0x6000_1020) => {}
            ".debug$S" if plain == 0x4200_0040 => {}
            ".chks64" | ".drectve" if plain == 0x0000_0a00 => {}
            _ => return Err("unsupported COFF section or flags"),
        }
        if size != 0 {
            let end = start
                .checked_add(size)
                .ok_or("COFF raw data size overflow")?;
            if start < section_end || end > symbol_start {
                return Err("COFF section lies outside raw data");
            }
            if name == ".drectve" && !bytes[start..end].iter().all(u8::is_ascii_whitespace) {
                return Err("adapter linker directives are unsupported");
            }
            ranges.push(start..end);
        } else if start != 0 {
            return Err("invalid empty COFF section");
        }
        result.push(Section { name, size, flags });
    }
    ranges.sort_by_key(|range| range.start);
    if ranges.windows(2).any(|pair| pair[0].end > pair[1].start) {
        return Err("overlapping COFF raw sections");
    }
    Ok(result)
}

fn exports(bytes: &[u8]) -> Result<BTreeSet<&str>, &'static str> {
    if bytes.len() < 24 || bytes.len() > MAX_ADAPTER_BYTES {
        return Err("adapter object size out of range");
    }
    let section_count = usize::from(u16_at(bytes, 2));
    let symbol_start = u32_at(bytes, 8) as usize;
    let symbol_count = u32_at(bytes, 12) as usize;
    if u16_at(bytes, 0) != 0x8664
        || u32_at(bytes, 16) != 0
        || !(1..=64).contains(&section_count)
        || !(1..=512).contains(&symbol_count)
        || symbol_start > bytes.len()
    {
        return Err("expected a bounded standard AMD64 COFF object");
    }
    let string_start = symbol_start + symbol_count * 18;
    let strings = bytes
        .get(string_start..)
        .filter(|strings| strings.len() >= 4 && u32_at(strings, 0) as usize == strings.len())
        .ok_or("malformed COFF symbol or string table")?;
    let sections = sections(bytes, section_count, symbol_start)?;
    let (symbols, _) = bytes[symbol_start..string_start].as_chunks::<18>();
    let mut seen = BTreeSet::new();
    let mut descriptors = BTreeSet::new();
    let mut code_symbols = BTreeSet::new();
    let mut index = 0;
    while let Some(symbol) = symbols.get(index) {
        let name = if u32_at(symbol, 0) == 0 {
            let start = u32_at(symbol, 4) as usize;
            let tail = strings
                .get(start..)
                .filter(|_| start >= 4)
                .ok_or("invalid COFF string offset")?;
            let end = tail
                .iter()
                .position(|&b| b == 0)
                .ok_or("unterminated COFF string")?;
            name(&tail[..end])?
        } else {
            name(&symbol[..8])?
        };
        let value = u32_at(symbol, 8) as usize;
        let section_index = u16_at(symbol, 12);
        let ty = u16_at(symbol, 14);
        match (symbol[16], symbol[17]) {
            (2, 0) if ty == 0x20 && foreign_symbol(name) => {
                let section = sections
                    .get(usize::from(section_index).wrapping_sub(1))
                    .ok_or("external symbol has no defined section")?;
                if !section.code()
                    || value != 0
                    || value >= section.size
                    || !seen.insert(name)
                    || !code_symbols.insert(section_index)
                {
                    return Err("invalid, aliased or duplicate foreign symbol");
                }
            }
            (3, 0)
                if section_index == 0xffff
                    && ty == 0
                    && matches!(name, "@comp.id" | "@feat.00" | "@vol.md") => {}
            (3, 1) if ty == 0 && value == 0 => {
                let section = sections
                    .get(usize::from(section_index).wrapping_sub(1))
                    .ok_or("invalid COFF section definition")?;
                let auxiliary = symbols
                    .get(index + 1)
                    .ok_or("truncated COFF section auxiliary record")?;
                if name != section.name
                    || !descriptors.insert(section_index)
                    || u32_at(auxiliary, 0) as usize != section.size
                    || u32_at(auxiliary, 4) != 0
                    || u16_at(auxiliary, 12) != 0
                    || auxiliary[14] != u8::from(section.comdat())
                    || auxiliary[15..].iter().any(|&b| b != 0)
                {
                    return Err("invalid COFF section auxiliary record");
                }
            }
            _ => return Err("undefined, weak, non-function or unsupported COFF symbol"),
        }
        index += 1 + usize::from(symbol[17]);
    }
    if descriptors.len() != sections.len()
        || seen.is_empty()
        || code_symbols.len() != sections.iter().filter(|s| s.code()).count()
    {
        return Err("adapter requires one external function per code section");
    }
    Ok(seen)
}
