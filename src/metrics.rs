use crate::{
    Error, Result,
    binary::{Reader, word_at},
    sfnt::{Tables, table},
};
pub fn x_mins(t: &Tables) -> Result<Vec<u16>> {
    let slices = crate::glyph::records(t)?;
    slices
        .iter()
        .map(|g| if g.is_empty() { Ok(0) } else { word_at(g, 2) })
        .collect()
}
fn count(t: &Tables, n: usize) -> Result<usize> {
    let m = usize::from(word_at(table(t, b"hhea")?, 34)?);
    if m == 0 || m > n {
        return Err(Error::InvalidData);
    }
    Ok(m)
}
pub fn encode(t: &Tables, x: &[u16]) -> Result<Option<Vec<u8>>> {
    let m = count(t, x.len())?;
    let mut r = Reader(table(t, b"hmtx")?);
    let mut widths = Vec::new();
    let mut bearings = Vec::new();
    for i in 0..x.len() {
        if i < m {
            widths.extend_from_slice(r.take(2)?)
        }
        bearings.push(r.word()?);
    }
    if !r.0.is_empty() {
        return Ok(None);
    }
    let omit_first = bearings[..m] == x[..m];
    let omit_rest = (omit_first || m < x.len()) && bearings[m..] == x[m..];
    let flags = u8::from(omit_first) | (u8::from(omit_rest) << 1);
    if flags == 0 {
        return Ok(None);
    }
    let mut out = vec![flags];
    out.extend(widths);
    for (i, b) in bearings.into_iter().enumerate() {
        if !(if i < m { omit_first } else { omit_rest }) {
            out.extend(b.to_be_bytes());
        }
    }
    Ok(Some(out))
}
pub fn decode(t: &Tables, data: &[u8], original: usize) -> Result<Vec<u8>> {
    let x = x_mins(t)?;
    let m = count(t, x.len())?;
    let reconstructed = 2 * (m + x.len());
    // Some authoring tools retain trailing sfnt padding in origLength.
    if original < reconstructed {
        return Err(Error::InvalidData);
    }
    let mut r = Reader(data);
    let flags = r.byte()?;
    if !(1..=3).contains(&flags) {
        return Err(Error::InvalidData);
    }
    let mut widths = Reader(r.take(m * 2)?);
    let mut out = Vec::with_capacity(reconstructed);
    for (i, xmin) in x.into_iter().enumerate() {
        let mask = if i < m {
            out.extend(widths.take(2)?);
            1
        } else {
            2
        };
        let bearing = if flags & mask != 0 { xmin } else { r.word()? };
        out.extend(bearing.to_be_bytes());
    }
    if !r.0.is_empty() {
        return Err(Error::InvalidData);
    }
    Ok(out)
}
