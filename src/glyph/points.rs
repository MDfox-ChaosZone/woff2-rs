use crate::{Error, Result, binary::Reader};

/// The two signs in the triplet tag encode positive components with a set bit.
fn signed(value: i32, flag: u8) -> i32 {
    if flag & 1 == 0 { -value } else { value }
}
pub(super) fn triplet(flag: u8, r: &mut Reader<'_>) -> Result<(i32, i32)> {
    let k = flag & 127;
    let a = i32::from(r.byte()?);
    let (x, y) = match k {
        0..=9 => return Ok((0, signed(i32::from(k / 2) * 256 + a, k))),
        10..=19 => return Ok((signed(i32::from((k - 10) / 2) * 256 + a, k), 0)),
        20..=83 => {
            let group = i32::from(k - 20) / 4;
            (
                1 + 16 * (group / 4) + (a >> 4),
                1 + 16 * (group % 4) + (a & 15),
            )
        }
        84..=119 => {
            let group = i32::from(k - 84) / 4;
            (
                1 + 256 * (group / 3) + a,
                1 + 256 * (group % 3) + i32::from(r.byte()?),
            )
        }
        120..=123 => {
            let middle = i32::from(r.byte()?);
            (
                16 * a + (middle >> 4),
                256 * (middle & 15) + i32::from(r.byte()?),
            )
        }
        _ => {
            let x = 256 * a + i32::from(r.byte()?);
            (x, i32::from(r.word()?))
        }
    };
    Ok((signed(x, k), signed(y, k >> 1)))
}
pub(super) fn emit_triplet(flags: &mut Vec<u8>, data: &mut Vec<u8>, on: bool, dx: i32, dy: i32) {
    let (x, y) = (dx.unsigned_abs(), dy.unsigned_abs());
    let sx = u32::from(dx >= 0);
    let sy = u32::from(dy >= 0);
    let sign = sx + 2 * sy;
    let tag = if x == 0 && y < 1280 {
        data.push(y as u8);
        2 * (y >> 8) + sy
    } else if y == 0 && x < 1280 {
        data.push(x as u8);
        10 + 2 * (x >> 8) + sx
    } else if (1..=64).contains(&x) && (1..=64).contains(&y) {
        let (a, b) = (x - 1, y - 1);
        data.push(((a & 15) * 16 + (b & 15)) as u8);
        20 + 16 * (a / 16) + 4 * (b / 16) + sign
    } else if (1..=768).contains(&x) && (1..=768).contains(&y) {
        let (a, b) = (x - 1, y - 1);
        data.extend([a as u8, b as u8]);
        84 + 12 * (a / 256) + 4 * (b / 256) + sign
    } else if x < 4096 && y < 4096 {
        data.extend([(x >> 4) as u8, ((x & 15) * 16 + (y >> 8)) as u8, y as u8]);
        120 + sign
    } else {
        data.extend((x as u16).to_be_bytes());
        data.extend((y as u16).to_be_bytes());
        124 + sign
    };
    flags.push(tag as u8 | if on { 0 } else { 128 });
}
pub(super) fn read_flags(r: &mut Reader<'_>, count: usize) -> Result<Vec<u8>> {
    let mut flags = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = r.byte()?;
        let n = if flag & 8 != 0 {
            1 + usize::from(r.byte()?)
        } else {
            1
        };
        if n > count - flags.len() {
            return Err(Error::InvalidData);
        }
        flags.resize(flags.len() + n, flag);
    }
    Ok(flags)
}
pub(super) fn axis_delta(r: &mut Reader<'_>, flag: u8, short: u8, same: u8) -> Result<i32> {
    if flag & short != 0 {
        Ok(signed(i32::from(r.byte()?), u8::from(flag & same != 0)))
    } else if flag & same != 0 {
        Ok(0)
    } else {
        Ok(i32::from(r.word()? as i16))
    }
}
fn write_axis(out: &mut Vec<u8>, delta: i32, short: u8, same: u8) -> u8 {
    match delta {
        0 => same,
        -255..=255 => {
            out.push(delta.unsigned_abs() as u8);
            short | if delta > 0 { same } else { 0 }
        }
        _ => {
            out.extend((delta as i16).to_be_bytes());
            0
        }
    }
}
#[derive(Default)]
pub(super) struct Coordinates {
    flags: Vec<u8>,
    x: Vec<u8>,
    y: Vec<u8>,
}
impl Coordinates {
    pub fn push(&mut self, dx: i32, dy: i32, on: bool, overlap: bool) {
        let flag = u8::from(on)
            | if overlap { 64 } else { 0 }
            | write_axis(&mut self.x, dx, 2, 16)
            | write_axis(&mut self.y, dy, 4, 32);
        self.flags.push(flag);
    }
    fn flag_blocks(&self) -> impl Iterator<Item = &[u8]> {
        self.flags
            .chunk_by(|a, b| a == b)
            .flat_map(|run| run.chunks(256))
    }
    pub fn encoded_len(&self) -> usize {
        let flags: usize = self.flag_blocks().map(|block| block.len().min(2)).sum();
        flags + self.x.len() + self.y.len()
    }
    pub fn append(self, out: &mut Vec<u8>) {
        for block in self.flag_blocks() {
            if block.len() > 1 {
                out.extend([block[0] | 8, (block.len() - 1) as u8]);
            } else {
                out.push(block[0]);
            }
        }
        out.extend(self.x);
        out.extend(self.y);
    }
}
#[derive(Default)]
pub(super) struct Bounds {
    last: (i16, i16),
    values: Option<[i16; 4]>,
}
impl Bounds {
    pub fn add(&mut self, dx: i32, dy: i32) -> Result<()> {
        let x = i16::try_from(i32::from(self.last.0) + dx).map_err(|_| Error::InvalidData)?;
        let y = i16::try_from(i32::from(self.last.1) + dy).map_err(|_| Error::InvalidData)?;
        self.last = (x, y);
        let b = self.values.get_or_insert([x, y, x, y]);
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x);
        b[3] = b[3].max(y);
        Ok(())
    }
    pub fn bytes(&self) -> [u8; 8] {
        let mut bytes = [0; 8];
        for (dst, value) in bytes
            .chunks_exact_mut(2)
            .zip(self.values.unwrap_or_default())
        {
            dst.copy_from_slice(&value.to_be_bytes());
        }
        bytes
    }
}
