mod points;
#[cfg(test)]
mod tests;
use crate::{
    Error, Result,
    binary::{Reader, limit, put255, word_at},
    sfnt::{Tables, table},
};
use points::{Bounds, Coordinates, axis_delta, emit_triplet, read_flags, triplet};

pub fn records(t: &Tables) -> Result<Vec<&[u8]>> {
    let n = usize::from(word_at(table(t, b"maxp")?, 4)?);
    let format = word_at(table(t, b"head")?, 50)?;
    let mut r = Reader(table(t, b"loca")?);
    let g = table(t, b"glyf")?;
    let mut offsets = Vec::with_capacity(n + 1);
    for _ in 0..=n {
        offsets.push(match format {
            0 => usize::from(r.word()?) * 2,
            1 => r.long()? as usize,
            _ => return Err(Error::InvalidData),
        });
    }
    if offsets[0] != 0 {
        return Err(Error::InvalidData);
    }
    offsets
        .windows(2)
        .map(|w| g.get(w[0]..w[1]).ok_or(Error::InvalidData))
        .collect()
}
fn components<'a>(r: &mut Reader<'a>, n: usize) -> Result<(&'a [u8], bool)> {
    let start = r.0;
    let mut instructions = false;
    loop {
        let flags = r.word()?;
        if usize::from(r.word()?) >= n {
            return Err(Error::InvalidData);
        }
        let transform = match flags & (8 | 64 | 128) {
            0 => 0,
            8 => 2,
            64 => 4,
            128 => 8,
            _ => return Err(Error::InvalidData),
        };
        r.take((if flags & 1 == 0 { 2 } else { 4 }) + transform)?;
        instructions |= flags & 256 != 0;
        if flags & 32 == 0 {
            break;
        }
    }
    Ok((&start[..start.len() - r.0.len()], instructions))
}
fn marked(bitmap: &[u8], i: usize) -> bool {
    bitmap.get(i / 8).is_some_and(|b| b & (128 >> (i % 8)) != 0)
}
fn mark(bitmap: &mut [u8], i: usize) {
    bitmap[i / 8] |= 128 >> (i % 8);
}

#[derive(Default)]
struct Streams {
    contours: Vec<u8>,
    counts: Vec<u8>,
    flags: Vec<u8>,
    glyph: Vec<u8>,
    components: Vec<u8>,
    boxes: Vec<u8>,
    instructions: Vec<u8>,
    bbox_map: Vec<u8>,
    overlap: Vec<u8>,
}
impl Streams {
    fn instructions(&mut self, r: &mut Reader<'_>) -> Result<usize> {
        let n = r.word()?;
        put255(&mut self.glyph, n);
        self.instructions.extend(r.take(usize::from(n))?);
        Ok(usize::from(n))
    }
    fn encode_one(&mut self, i: usize, record: &[u8], n: usize) -> Result<usize> {
        if record.is_empty() {
            self.contours.extend([0, 0]);
            return Ok(0);
        }
        let mut r = Reader(record);
        let contours = r.word()? as i16;
        self.contours.extend(contours.to_be_bytes());
        let bbox = r.take(8)?;
        if contours == 0 {
            // A zero-contour glyph may carry instructions in sfnt. Use the null
            // transform for the whole font when the caller detects such a glyph.
            return Ok(0);
        }
        if contours == -1 {
            mark(&mut self.bbox_map, i);
            self.boxes.extend(bbox);
            let (bytes, has_code) = components(&mut r, n)?;
            self.components.extend(bytes);
            let extra = if has_code {
                2 + self.instructions(&mut r)?
            } else {
                0
            };
            return Ok(10 + bytes.len() + extra);
        }
        if contours < 0 {
            return Err(Error::InvalidData);
        }
        let mut count = 0;
        for _ in 0..contours {
            let end = usize::from(r.word()?) + 1;
            let len = end
                .checked_sub(count)
                .filter(|v| *v > 0)
                .and_then(|v| u16::try_from(v).ok())
                .ok_or(Error::InvalidData)?;
            put255(&mut self.counts, len);
            count = end;
        }
        let instruction_length = r.word()?;
        self.instructions
            .extend(r.take(usize::from(instruction_length))?);
        let flags = read_flags(&mut r, count)?;
        if flags[0] & 64 != 0 {
            mark(&mut self.overlap, i);
        }
        let mut dx = Vec::with_capacity(count);
        for &f in &flags {
            dx.push(axis_delta(&mut r, f, 2, 16)?);
        }
        let mut bounds = Bounds::default();
        let mut canonical = Coordinates::default();
        for (j, (x, flag)) in dx.into_iter().zip(flags).enumerate() {
            let y = axis_delta(&mut r, flag, 4, 32)?;
            bounds.add(x, y)?;
            emit_triplet(&mut self.flags, &mut self.glyph, flag & 1 != 0, x, y);
            canonical.push(x, y, flag & 1 != 0, j == 0 && marked(&self.overlap, i));
        }
        if bbox != bounds.bytes() {
            mark(&mut self.bbox_map, i);
            self.boxes.extend(bbox);
        }
        put255(&mut self.glyph, instruction_length);
        let mut point_bytes = Vec::new();
        canonical.append(&mut point_bytes);
        Ok(12 + 2 * contours as usize + usize::from(instruction_length) + point_bytes.len())
    }
}
pub struct Encoded {
    pub restored_len: usize,
    pub bytes: Vec<u8>,
    pub format: u16,
}
pub fn encode(t: &Tables, max: usize) -> Result<Option<Encoded>> {
    let glyphs = records(t)?;
    let n = glyphs.len();
    let mut s = Streams {
        bbox_map: vec![0; n.div_ceil(32) * 4],
        overlap: vec![0; n.div_ceil(8)],
        ..Default::default()
    };
    let mut needs_null_transform = false;
    for g in &glyphs {
        if !g.is_empty() && word_at(g, 0)? == 0 {
            let mut empty = Reader(g);
            empty.word()?;
            if empty.take(8)?.iter().any(|&byte| byte != 0) {
                return Err(Error::InvalidData);
            }
            if empty.0.len() >= 2 {
                let size = usize::from(empty.word()?);
                empty.take(size)?;
                needs_null_transform |= size != 0;
            }
        }
    }
    if needs_null_transform {
        return Ok(None);
    }
    let mut restored = 0usize;
    for (i, g) in glyphs.iter().enumerate() {
        let bytes = s.encode_one(i, g, n)?;
        restored = restored
            .checked_add(crate::binary::align4(bytes)?)
            .ok_or(Error::LimitExceeded)?;
        limit(
            s.flags.len() + s.glyph.len() + s.components.len() + s.instructions.len(),
            max,
        )?;
    }
    let long = word_at(table(t, b"head")?, 50)? == 1 || restored > 131070;
    let overlap = s.overlap.iter().any(|&b| b != 0);
    let mut boxes = s.bbox_map;
    boxes.extend(s.boxes);
    let streams = [
        s.contours,
        s.counts,
        s.flags,
        s.glyph,
        s.components,
        boxes,
        s.instructions,
    ];
    let mut out = Vec::new();
    for word in [0, u16::from(overlap), n as u16, u16::from(long)] {
        out.extend(word.to_be_bytes());
    }
    for stream in &streams {
        out.extend(
            u32::try_from(stream.len())
                .map_err(|_| Error::LimitExceeded)?
                .to_be_bytes(),
        );
    }
    for stream in streams {
        limit(out.len().saturating_add(stream.len()), max)?;
        out.extend(stream);
    }
    if overlap {
        limit(out.len() + s.overlap.len(), max)?;
        out.extend(s.overlap);
    }
    Ok(Some(Encoded {
        restored_len: restored.max(1),
        bytes: out,
        format: u16::from(long),
    }))
}
pub struct Decoded {
    pub glyf: Vec<u8>,
    pub loca: Vec<u8>,
    pub format: u16,
}
pub fn decode(data: &[u8], n: usize, original_loca: usize, max: usize) -> Result<Decoded> {
    let mut r = Reader(data);
    if r.word()? != 0 {
        return Err(Error::InvalidData);
    }
    let options = r.word()?;
    let count = usize::from(r.word()?);
    let format = r.word()?;
    if options > 1
        || count != n
        || format > 1
        || original_loca != (n + 1) * (2 + 2 * usize::from(format))
    {
        return Err(Error::InvalidData);
    }
    let mut sizes = [0; 7];
    for size in &mut sizes {
        *size = r.long()? as usize;
    }
    let mut streams = [Reader(&[]); 7];
    for (stream, size) in streams.iter_mut().zip(sizes) {
        *stream = Reader(r.take(size)?);
    }
    let [
        mut contours,
        mut counts,
        mut flags,
        mut glyph,
        mut composites,
        mut boxes,
        mut code,
    ] = streams;
    let bbox_map = boxes.take(n.div_ceil(32) * 4)?;
    let overlap = if options == 1 {
        r.take(n.div_ceil(8))?
    } else {
        &[]
    };
    if !r.0.is_empty() {
        return Err(Error::InvalidData);
    }
    let mut glyf = Vec::new();
    let mut offsets = Vec::with_capacity(n + 1);
    for i in 0..n {
        offsets.push(glyf.len());
        let c = contours.word()? as i16;
        let explicit = marked(bbox_map, i);
        if c == 0 {
            if explicit {
                return Err(Error::InvalidData);
            }
            continue;
        }
        let mut g = Vec::new();
        g.extend(c.to_be_bytes());
        if c == -1 {
            if !explicit {
                return Err(Error::InvalidData);
            }
            g.extend(boxes.take(8)?);
            let (bytes, ins) = components(&mut composites, n)?;
            limit(
                glyf.len().saturating_add(10).saturating_add(bytes.len()),
                max,
            )?;
            g.extend(bytes);
            if ins {
                let len = glyph.short255()?;
                g.extend(len.to_be_bytes());
                g.extend(code.take(usize::from(len))?);
            }
        } else {
            if c < 0 {
                return Err(Error::InvalidData);
            }
            let mut endpoints = Vec::new();
            let mut points = 0usize;
            for _ in 0..c {
                let k = usize::from(counts.short255()?);
                if k == 0 || points + k > 65536 {
                    return Err(Error::InvalidData);
                }
                points += k;
                endpoints.extend(((points - 1) as u16).to_be_bytes());
            }
            let mut bounds = Bounds::default();
            let mut coords = Coordinates::default();
            for (j, &flag) in flags.take(points)?.iter().enumerate() {
                let (dx, dy) = triplet(flag, &mut glyph)?;
                bounds.add(dx, dy)?;
                coords.push(dx, dy, flag & 128 == 0, j == 0 && marked(overlap, i));
            }
            if explicit {
                g.extend(boxes.take(8)?)
            } else {
                g.extend(bounds.bytes())
            }
            g.extend(endpoints);
            let len = glyph.short255()?;
            g.extend(len.to_be_bytes());
            g.extend(code.take(usize::from(len))?);
            coords.append(&mut g);
        }
        let unpadded = glyf
            .len()
            .checked_add(g.len())
            .ok_or(Error::LimitExceeded)?;
        let end = if format == 0 {
            // Short loca entries count two-byte words. Aligning every glyph
            // to four bytes can make a legal short table appear too large.
            let words = unpadded.div_ceil(2);
            if words > usize::from(u16::MAX) {
                return Err(Error::InvalidData);
            }
            words * 2
        } else {
            crate::binary::align4(unpadded)?
        };
        limit(end, max)?;
        glyf.extend(g);
        glyf.resize(end, 0);
    }
    if [contours, counts, flags, glyph, composites, boxes, code]
        .iter()
        .any(|s| !s.0.is_empty())
    {
        return Err(Error::InvalidData);
    }
    offsets.push(glyf.len());
    if glyf.is_empty() {
        limit(1, max)?;
        glyf.push(0);
    }
    let mut loca = Vec::with_capacity(original_loca);
    for o in offsets {
        if format == 0 {
            loca.extend(((o / 2) as u16).to_be_bytes())
        } else {
            loca.extend(
                u32::try_from(o)
                    .map_err(|_| Error::LimitExceeded)?
                    .to_be_bytes(),
            )
        }
    }
    Ok(Decoded { glyf, loca, format })
}
