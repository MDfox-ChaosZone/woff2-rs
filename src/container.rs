#[cfg(test)]
mod tests;
use crate::{
    EncodeOptions, Error, Limits, Result,
    binary::{Reader, align4, limit, put128, word_at},
    glyph, metrics,
    sfnt::{self, Tables, Tag, table},
};
use brotli::enc::{BrotliEncoderParams, StandardAlloc, backward_references::BrotliEncoderMode};
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read, Write};
const KNOWN:&[u8;252]=b"cmapheadhheahmtxmaxpnameOS/2postcvt fpgmglyflocaprepCFF VORGEBDTEBLCgasphdmxkernLTSHPCLTVDMXvheavmtxBASEGDEFGPOSGSUBEBSCJSTFMATHCBDTCBLCCOLRCPALSVG sbixacntavarbdatblocbslncvarfdscfeatfmtxfvargvarhstyjustlcarmortmorxopbdproptrakZapfSilfGlatGlocFeatSill";

struct Entry {
    tag: Tag,
    orig: usize,
    length: usize,
    transformed: bool,
}
fn read_entry(r: &mut Reader<'_>) -> Result<Entry> {
    let f = r.byte()?;
    let index = usize::from(f & 63);
    let tag = if index == 63 {
        r.arr()?
    } else {
        Reader(&KNOWN[index * 4..]).arr()?
    };
    let transformed = match (&tag, f >> 6) {
        (b"glyf" | b"loca", 0) | (b"hmtx", 1) => true,
        (b"glyf" | b"loca", 3) => false,
        (b"glyf" | b"loca", _) => return Err(Error::InvalidData),
        (_, 0) => false,
        _ => return Err(Error::InvalidData),
    };
    let orig = r.base128()?;
    let length = if transformed { r.base128()? } else { orig };
    if transformed && tag == *b"loca" && length != 0 {
        return Err(Error::InvalidData);
    }
    Ok(Entry {
        tag,
        orig,
        length,
        transformed,
    })
}
fn check_blocks(
    data: &[u8],
    mut end: usize,
    meta: (usize, usize, usize),
    private: (usize, usize),
) -> Result<()> {
    if (meta.0 == 0) != (meta.2 == 0) {
        return Err(Error::InvalidData);
    }
    for (off, len) in [(meta.0, meta.1), private] {
        if off == 0 && len == 0 {
            continue;
        }
        if off != align4(end)?
            || len == 0
            || data.get(end..off).is_none_or(|p| p.iter().any(|&b| b != 0))
        {
            return Err(Error::InvalidData);
        }
        end = off
            .checked_add(len)
            .filter(|n| *n <= data.len())
            .ok_or(Error::InvalidData)?;
    }
    if (private.0 != 0 && end != data.len())
        || data.len() > align4(end)?
        || data[end..].iter().any(|&b| b != 0)
    {
        return Err(Error::InvalidData);
    }
    Ok(())
}
fn inflate(input: &[u8], size: usize) -> Result<Vec<u8>> {
    let alloc = StandardAlloc::default();
    let mut state = brotli::BrotliState::new_strict(alloc, alloc, alloc);
    let mut out = Vec::new();
    let mut available = input.len();
    let mut input_offset = 0;
    let mut total_out = 0;
    let mut chunk = [0; 16 * 1024];
    loop {
        let mut written = 0;
        let mut space = chunk.len();
        let result = brotli::BrotliDecompressStream(
            &mut available,
            &mut input_offset,
            input,
            &mut space,
            &mut written,
            &mut chunk,
            &mut total_out,
            &mut state,
        );
        if written > size - out.len() {
            return Err(Error::InvalidData);
        }
        out.extend_from_slice(&chunk[..written]);
        match result {
            brotli::BrotliResult::ResultSuccess if available == 0 && out.len() == size => {
                return Ok(out);
            }
            // A stream may consume its final marker on the next call.
            brotli::BrotliResult::NeedsMoreOutput if written > 0 => {}
            _ => return Err(Error::InvalidData),
        }
    }
}
pub fn decode(data: &[u8], limits: &Limits) -> Result<Vec<u8>> {
    let mut r = Reader(data);
    if &r.arr::<4>()? != b"wOF2" {
        return Err(Error::UnsupportedFormat);
    }
    let kind = sfnt::flavor(r.arr()?)?;
    if r.long()? as usize != data.len() {
        return Err(Error::InvalidData);
    }
    let n = usize::from(r.word()?);
    if !(1..4096).contains(&n) {
        return Err(Error::InvalidData);
    }
    r.take(6)?;
    let compressed = r.long()? as usize;
    r.take(4)?;
    let meta = (r.long()? as usize, r.long()? as usize, r.long()? as usize);
    let private = (r.long()? as usize, r.long()? as usize);
    let mut entries = Vec::with_capacity(n);
    let mut seen = BTreeMap::new();
    let mut inflated = 0usize;
    let mut fixed = 12 + 16 * n;
    for _ in 0..n {
        let e = read_entry(&mut r)?;
        if seen.insert(e.tag, e.transformed).is_some()
            || (e.tag == *b"loca" && seen.get(b"glyf") != Some(&e.transformed))
        {
            return Err(Error::InvalidData);
        }
        inflated = inflated.checked_add(e.length).ok_or(Error::LimitExceeded)?;
        if !e.transformed || e.tag == *b"loca" {
            fixed = fixed
                .checked_add(align4(e.orig)?)
                .ok_or(Error::LimitExceeded)?;
        }
        entries.push(e);
    }
    if !seen.contains_key(b"head")
        || !seen.contains_key(b"maxp")
        || seen.contains_key(b"glyf") != seen.contains_key(b"loca")
        || (seen.get(b"hmtx") == Some(&true) && !seen.contains_key(b"glyf"))
    {
        return Err(Error::InvalidData);
    }
    limit(inflated, limits.intermediate)?;
    limit(fixed, limits.decoded)?;
    let stream = r.take(compressed)?;
    check_blocks(data, data.len() - r.0.len(), meta, private)?;
    let bytes = inflate(stream, inflated)?;
    let mut payload = Reader(&bytes);
    let mut t = Tables::new();
    let mut transformed = BTreeMap::new();
    for e in entries {
        let bytes = payload.take(e.length)?;
        if e.transformed {
            transformed.insert(e.tag, (bytes, e.orig));
        } else {
            t.insert(e.tag, bytes.into());
        }
    }
    // Some encoders count extra padding in hmtx.origLength. Charge the
    // actual reconstructed table against the output budget, as for glyf.
    let num = usize::from(word_at(table(&t, b"maxp")?, 4)?);
    let hmtx = if let Some(&(bytes, original)) = transformed.get(b"hmtx") {
        let layout = metrics::Layout::read(&t, num)?;
        if original < layout.len() {
            return Err(Error::InvalidData);
        }
        fixed = fixed
            .checked_add(align4(layout.len())?)
            .ok_or(Error::LimitExceeded)?;
        limit(fixed, limits.decoded)?;
        Some((bytes, layout))
    } else {
        None
    };
    if let Some((g, _)) = transformed.get(b"glyf") {
        let rebuilt = glyph::decode(g, num, transformed[b"loca"].1, limits.decoded - fixed)?;
        let head = t
            .get_mut(b"head")
            .and_then(|h| h.to_mut().get_mut(50..52))
            .ok_or(Error::InvalidData)?;
        head.copy_from_slice(&rebuilt.format.to_be_bytes());
        t.insert(*b"glyf", rebuilt.glyf.into());
        t.insert(*b"loca", rebuilt.loca.into());
    }
    if let Some((bytes, layout)) = hmtx {
        let raw = metrics::decode(&t, bytes, layout)?;
        t.insert(*b"hmtx", raw.into());
    }
    sfnt::serialize(kind, t, limits.decoded)
}
// Supply a contiguous stream to Brotli without copying all tables into a
// second font-sized allocation. Empty tables (notably loca) are not EOF.
struct TableStream<'a>(VecDeque<&'a [u8]>);
impl Read for TableStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut filled = 0;
        while let Some(table) = self.0.front_mut() {
            filled += table.read(&mut buf[filled..])?;
            if !table.is_empty() {
                break;
            }
            self.0.pop_front();
        }
        Ok(filled)
    }
}

struct LimitedOutput {
    bytes: Vec<u8>,
    max: usize,
}
impl Write for LimitedOutput {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if b.len() > self.max - self.bytes.len() {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.bytes.extend(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
pub fn encode(data: &[u8], options: &EncodeOptions) -> Result<Vec<u8>> {
    let (kind, mut t) = sfnt::parse(data)?;
    sfnt::validate(&t)?;
    let mut converted = BTreeMap::new();
    let mut loca_len = None;
    let mut total = sfnt::size(&t)?;
    if t.contains_key(b"glyf") {
        let records = glyph::records(&t)?;
        if let Some(g) = glyph::encode(&t, &records, options.limits.intermediate)? {
            if t.contains_key(b"hmtx") {
                if let Some(h) = metrics::encode(&t, &metrics::x_mins(&records)?)? {
                    converted.insert(*b"hmtx", h);
                }
            }
            let len = (records.len() + 1) * (2 + 2 * usize::from(g.format));
            loca_len = Some(len);
            total = (total - align4(t[b"glyf"].len())? - align4(t[b"loca"].len())?)
                .checked_add(align4(g.restored_len)?)
                .and_then(|v| v.checked_add(len.next_multiple_of(4)))
                .ok_or(Error::LimitExceeded)?;
            t.get_mut(b"head").ok_or(Error::InvalidData)?.to_mut()[50..52]
                .copy_from_slice(&g.format.to_be_bytes());
            converted.insert(*b"glyf", g.bytes);
            converted.insert(*b"loca", vec![]);
        }
    }
    let head = t.get_mut(b"head").ok_or(Error::InvalidData)?.to_mut();
    head[8..12].fill(0);
    head[16] |= 8;
    let revision: [u8; 4] = head[4..8].try_into().map_err(|_| Error::InvalidData)?;
    let count = t.len() as u16;
    let mut out = vec![0u8; 48];
    let mut stream = TableStream(VecDeque::with_capacity(t.len()));
    let mut stream_len = 0usize;
    for (&tag, bytes) in &t {
        let changed = converted.get(&tag);
        let version = match (&tag, changed.is_some()) {
            (b"glyf" | b"loca", false) => 3,
            (b"hmtx", true) => 1,
            _ => 0,
        };
        let index = KNOWN.chunks_exact(4).position(|k| k == tag).unwrap_or(63);
        out.push((version << 6) | index as u8);
        if index == 63 {
            out.extend(tag);
        }
        let original = if &tag == b"loca" {
            loca_len.unwrap_or(bytes.len())
        } else {
            bytes.len()
        };
        put128(&mut out, original)?;
        let content: &[u8] = if let Some(v) = changed {
            put128(&mut out, v.len())?;
            v
        } else {
            bytes
        };
        stream_len = stream_len
            .checked_add(content.len())
            .ok_or(Error::LimitExceeded)?;
        limit(stream_len, options.limits.intermediate)?;
        stream.0.push_back(content);
    }
    let start = out.len();
    limit(start, options.limits.encoded)?;
    let mut writer = LimitedOutput {
        bytes: out,
        max: options.limits.encoded,
    };
    let params = BrotliEncoderParams {
        quality: i32::from(options.quality),
        mode: BrotliEncoderMode::BROTLI_MODE_FONT,
        size_hint: stream_len,
        lgwin: 22,
        ..Default::default()
    };
    brotli::BrotliCompress(&mut stream, &mut writer, &params).map_err(|e| {
        if e.kind() == io::ErrorKind::FileTooLarge {
            Error::LimitExceeded
        } else {
            Error::InvalidData
        }
    })?;
    let mut out = writer.bytes;
    let compressed_len = u32::try_from(out.len() - start).map_err(|_| Error::LimitExceeded)?;
    let padded = align4(out.len())?;
    limit(padded, options.limits.encoded)?;
    out.resize(padded, 0);
    let length = u32::try_from(out.len()).map_err(|_| Error::LimitExceeded)?;
    out[..4].copy_from_slice(b"wOF2");
    out[4..8].copy_from_slice(&kind);
    out[8..12].copy_from_slice(&length.to_be_bytes());
    out[12..14].copy_from_slice(&count.to_be_bytes());
    out[16..20].copy_from_slice(
        &u32::try_from(total)
            .map_err(|_| Error::LimitExceeded)?
            .to_be_bytes(),
    );
    out[20..24].copy_from_slice(&compressed_len.to_be_bytes());
    out[24..28].copy_from_slice(&revision);
    Ok(out)
}
