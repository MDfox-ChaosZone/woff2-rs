use crate::{
    Error, Result,
    binary::{Reader, align4, limit, word_at},
};
use std::{borrow::Cow, collections::BTreeMap};
pub type Tag = [u8; 4];
// Keep pass-through tables in the original sfnt or inflated Brotli buffer.
pub type Tables<'a> = BTreeMap<Tag, Cow<'a, [u8]>>;
pub fn flavor(tag: Tag) -> Result<Tag> {
    match &tag {
        b"OTTO" | b"true" | b"\0\x01\0\0" => Ok(tag),
        _ => Err(Error::UnsupportedFormat),
    }
}
pub fn table<'a>(tables: &'a Tables<'_>, tag: &Tag) -> Result<&'a [u8]> {
    tables.get(tag).map(AsRef::as_ref).ok_or(Error::InvalidData)
}
pub fn parse(data: &[u8]) -> Result<(Tag, Tables<'_>)> {
    let mut r = Reader(data);
    let kind = flavor(r.arr()?)?;
    let n = usize::from(r.word()?);
    if !(1..4096).contains(&n) {
        return Err(Error::InvalidData);
    }
    r.take(6)?;
    let end_dir = 12 + 16 * n;
    let mut entries = BTreeMap::new();
    let mut spans = Vec::new();
    for _ in 0..n {
        let tag = r.arr()?;
        r.long()?;
        let offset = r.long()? as usize;
        let len = r.long()? as usize;
        let end = offset.checked_add(len).ok_or(Error::InvalidData)?;
        if offset < end_dir
            || end > data.len()
            || entries
                .insert(tag, Cow::Borrowed(&data[offset..end]))
                .is_some()
        {
            return Err(Error::InvalidData);
        }
        if len > 0 {
            spans.push((offset, end));
        }
    }
    spans.sort_unstable();
    if spans.windows(2).any(|p| p[0].1 > p[1].0) {
        return Err(Error::InvalidData);
    }
    entries.remove(b"DSIG");
    Ok((kind, entries))
}
pub fn size(tables: &Tables) -> Result<usize> {
    tables.values().try_fold(12 + 16 * tables.len(), |n, v| {
        n.checked_add(align4(v.len())?).ok_or(Error::LimitExceeded)
    })
}
fn checksum(bytes: &[u8]) -> u32 {
    let words = bytes.chunks_exact(4);
    let tail = words.remainder();
    let mut padded = [0; 4];
    padded[..tail.len()].copy_from_slice(tail);
    words.fold(u32::from_be_bytes(padded), |sum, word| {
        sum.wrapping_add(u32::from_be_bytes(word.try_into().unwrap()))
    })
}
pub fn validate(t: &Tables) -> Result<()> {
    if table(t, b"head")?.len() < 54
        || word_at(table(t, b"maxp")?, 4)? == 0
        || t.contains_key(b"glyf") != t.contains_key(b"loca")
    {
        return Err(Error::InvalidData);
    }
    Ok(())
}
pub fn serialize(kind: Tag, mut tables: Tables, max: usize) -> Result<Vec<u8>> {
    validate(&tables)?;
    let len = size(&tables)?;
    limit(len, max.min(u32::MAX as usize))?;
    tables.get_mut(b"head").ok_or(Error::InvalidData)?.to_mut()[8..12].fill(0);
    let count = tables.len() as u16;
    let power = count.ilog2() as u16;
    let search = (1u16 << power) * 16;
    let mut out = Vec::with_capacity(len);
    out.extend(kind);
    for v in [count, search, power, count * 16 - search] {
        out.extend(v.to_be_bytes());
    }
    let directory_end = 12 + 16 * tables.len();
    out.resize(directory_end, 0);
    let mut table_sum = 0u32;
    let mut head = 0;
    for (i, (tag, bytes)) in tables.into_iter().enumerate() {
        let pos = 12 + i * 16;
        let offset = out.len();
        out[pos..pos + 4].copy_from_slice(&tag);
        let sum = checksum(&bytes);
        table_sum = table_sum.wrapping_add(sum);
        out[pos + 4..pos + 8].copy_from_slice(&sum.to_be_bytes());
        out[pos + 8..pos + 12].copy_from_slice(&(offset as u32).to_be_bytes());
        out[pos + 12..pos + 16].copy_from_slice(&(bytes.len() as u32).to_be_bytes());
        if &tag == b"head" {
            head = offset;
        }
        out.extend_from_slice(&bytes);
        out.resize(align4(out.len())?, 0);
    }
    // Every table starts on a word boundary and has zero padding.
    let sum = 0xb1b0afbau32.wrapping_sub(checksum(&out[..directory_end]).wrapping_add(table_sum));
    out[head + 8..head + 12].copy_from_slice(&sum.to_be_bytes());
    Ok(out)
}
