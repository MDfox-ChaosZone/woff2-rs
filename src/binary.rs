use crate::{Error, Result};
pub(crate) fn limit(n: usize, max: usize) -> Result<()> {
    if n > max {
        Err(Error::LimitExceeded)
    } else {
        Ok(())
    }
}
pub(crate) fn align4(n: usize) -> Result<usize> {
    Ok(n.checked_add(3).ok_or(Error::LimitExceeded)? & !3)
}
#[derive(Clone, Copy)]
pub(crate) struct Reader<'a>(pub &'a [u8]);
impl<'a> Reader<'a> {
    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n).ok_or(Error::InvalidData)?;
        self.0 = b;
        Ok(a)
    }
    pub fn arr<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Error::InvalidData)
    }
    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.arr::<1>()?[0])
    }
    pub fn word(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.arr()?))
    }
    pub fn long(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.arr()?))
    }
    pub fn base128(&mut self) -> Result<usize> {
        let mut value = 0u32;
        for i in 0..5 {
            let b = self.byte()?;
            if (i == 0 && b == 128) || value > u32::MAX >> 7 {
                return Err(Error::InvalidData);
            }
            value = (value << 7) | u32::from(b & 127);
            if b & 128 == 0 {
                return Ok(value as usize);
            }
        }
        Err(Error::InvalidData)
    }
    pub fn short255(&mut self) -> Result<u16> {
        Ok(match self.byte()? {
            253 => self.word()?,
            254 => 506 + u16::from(self.byte()?),
            255 => 253 + u16::from(self.byte()?),
            n => n.into(),
        })
    }
}
pub(crate) fn word_at(data: &[u8], pos: usize) -> Result<u16> {
    Reader(data.get(pos..).ok_or(Error::InvalidData)?).word()
}
pub(crate) fn put255(out: &mut Vec<u8>, n: u16) {
    match n {
        0..253 => out.push(n as u8),
        253..506 => out.extend([255, (n - 253) as u8]),
        506..762 => out.extend([254, (n - 506) as u8]),
        _ => {
            out.push(253);
            out.extend(n.to_be_bytes());
        }
    }
}
pub(crate) fn put128(out: &mut Vec<u8>, n: usize) -> Result<()> {
    let n = u32::try_from(n).map_err(|_| Error::LimitExceeded)?;
    for shift in [28, 21, 14, 7] {
        if n >> shift != 0 {
            out.push(((n >> shift) as u8 & 127) | 128);
        }
    }
    out.push(n as u8 & 127);
    Ok(())
}
