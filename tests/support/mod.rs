//! Independent reader for the bundled, single-face fixtures. Invalid data
//! should fail the test immediately. Do not use the codec's own table reader.
use std::collections::BTreeMap;

fn word(data: &[u8], at: usize) -> u16 {
    u16::from_be_bytes(data[at..at + 2].try_into().unwrap())
}

fn uint32(data: &[u8], at: usize) -> usize {
    u32::from_be_bytes(data[at..at + 4].try_into().unwrap()) as usize
}

pub struct Font<'a> {
    flavor: [u8; 4],
    tables: BTreeMap<[u8; 4], &'a [u8]>,
}

impl<'a> Font<'a> {
    pub fn parse(data: &'a [u8]) -> Self {
        let flavor = data[..4].try_into().unwrap();
        assert!(matches!(&flavor, b"\0\x01\0\0" | b"OTTO"));
        let end = 12 + 16 * usize::from(word(data, 4));
        let mut tables = BTreeMap::new();
        for record in data[12..end].chunks_exact(16) {
            let tag = record[..4].try_into().unwrap();
            let start = uint32(record, 8);
            assert!(start >= end && start % 4 == 0);
            let table = &data[start..][..uint32(record, 12)];
            assert!(tables.insert(tag, table).is_none(), "duplicate {tag:?}");
        }
        let font = Self { flavor, tables };
        let head = font.table(b"head");
        assert!(head.len() >= 54);
        assert_eq!(uint32(head, 12), 0x5f0f3cf5);
        assert!((16..=16384).contains(&word(head, 18)));
        assert!(word(head, 50) <= 1);
        assert!(matches!(uint32(font.table(b"maxp"), 0), 0x5000 | 0x10000));
        let glyphs = font.glyphs();
        assert!(glyphs > 0);
        if &font.flavor != b"OTTO" {
            let width = if word(head, 50) == 0 { 2 } else { 4 };
            assert_eq!(font.table(b"loca").len(), width * (glyphs + 1));
        }
        let metrics = font.metrics();
        assert!((1..=glyphs).contains(&metrics));
        assert_eq!(
            font.table(b"hmtx").len(),
            4 * metrics + 2 * (glyphs - metrics)
        );
        font
    }

    pub fn table(&self, tag: &[u8; 4]) -> &'a [u8] {
        self.tables[tag]
    }

    pub fn glyphs(&self) -> usize {
        usize::from(word(self.table(b"maxp"), 4))
    }

    fn metrics(&self) -> usize {
        usize::from(word(self.table(b"hhea"), 34))
    }

    fn advance(&self, id: usize) -> u16 {
        // Trailing glyphs share the last long metric's advance width.
        word(self.table(b"hmtx"), 4 * id.min(self.metrics() - 1))
    }

    pub fn outline(&self, id: usize) -> Option<Outline<'a>> {
        let loca = self.table(b"loca");
        let short = word(self.table(b"head"), 50) == 0;
        let position = |i| {
            if short {
                2 * usize::from(word(loca, 2 * i))
            } else {
                uint32(loca, 4 * i)
            }
        };
        let glyph = &self.table(b"glyf")[position(id)..position(id + 1)];
        (!glyph.is_empty()).then(|| Outline::read(glyph))
    }

    // The short-loca fixture uses a Windows Unicode BMP format 4 subtable.
    pub fn bmp_glyph(&self, code: u16) -> u16 {
        let cmap = self.table(b"cmap");
        let records = &cmap[4..4 + 8 * usize::from(word(cmap, 2))];
        let record = records
            .chunks_exact(8)
            .find(|r| r[..4] == [0, 3, 0, 1])
            .unwrap();
        let sub = &cmap[uint32(record, 4)..];
        assert_eq!(word(sub, 0), 4);
        let sub = &sub[..usize::from(word(sub, 2))];
        let stride = usize::from(word(sub, 6)); // segCountX2
        for i in (0..stride).step_by(2) {
            let start = word(sub, 16 + stride + i);
            if !(start..=word(sub, 14 + i)).contains(&code) {
                continue;
            }
            let delta = word(sub, 16 + 2 * stride + i);
            let at = 16 + 3 * stride + i;
            let range = usize::from(word(sub, at));
            if range == 0 {
                return code.wrapping_add(delta);
            }
            let glyph = word(sub, at + range + 2 * usize::from(code - start));
            return if glyph == 0 {
                0
            } else {
                glyph.wrapping_add(delta)
            };
        }
        0
    }

    pub fn assert_matches(&self, other: &Self) {
        assert_eq!(self.flavor, other.flavor);
        assert_eq!(self.glyphs(), other.glyphs());
        assert!(self.table(b"cmap") == other.table(b"cmap"), "cmap changed");
        for id in 0..self.glyphs() {
            assert_eq!(self.advance(id), other.advance(id), "advance of glyph {id}");
            if &self.flavor != b"OTTO" {
                assert_eq!(self.outline(id), other.outline(id), "outline of glyph {id}");
            }
        }
        assert!(self.table(b"hmtx") == other.table(b"hmtx"), "hmtx changed");
        if &self.flavor == b"OTTO" {
            // CFF stores the entire outline program, including shared subroutines.
            // Verify even changes that would leave every bounding box unchanged.
            assert!(self.table(b"CFF ") == other.table(b"CFF "), "CFF changed");
        }
    }
}

// Both TrueType fixtures contain only simple glyphs. Compare decoded points
// independently of flag packing, coordinate encoding and alignment padding.
#[derive(Debug, PartialEq)]
pub struct Outline<'a> {
    ends: &'a [u8],
    instructions: &'a [u8],
    points: Vec<(i16, i16, bool)>,
    pub bounds: [i16; 4],
}

impl<'a> Outline<'a> {
    fn read(glyph: &'a [u8]) -> Self {
        let contours = word(glyph, 0) as i16;
        assert!(contours > 0, "expected a simple fixture glyph");
        let end = 10 + 2 * contours as usize;
        let ends = &glyph[10..end];
        let count = usize::from(word(glyph, end - 2)) + 1;
        let start = end + 2 + usize::from(word(glyph, end));
        let instructions = &glyph[end + 2..start];
        let mut bytes = glyph[start..].iter().copied();
        let mut flags = Vec::with_capacity(count);
        while flags.len() < count {
            let flag = bytes.next().unwrap();
            let repeat = if flag & 8 != 0 {
                bytes.next().unwrap()
            } else {
                0
            };
            flags.extend(std::iter::repeat_n(flag, usize::from(repeat) + 1));
        }
        assert_eq!(flags.len(), count);

        // X deltas precede Y deltas. The same bit means positive for a
        // one-byte delta, or unchanged when the short bit is clear.
        let mut axis = |short, same| {
            let mut value = 0i16;
            flags
                .iter()
                .map(|&flag| {
                    let delta = match (flag & short != 0, flag & same != 0) {
                        (true, true) => i16::from(bytes.next().unwrap()),
                        (true, false) => -i16::from(bytes.next().unwrap()),
                        (false, true) => 0,
                        (false, false) => {
                            i16::from_be_bytes([bytes.next().unwrap(), bytes.next().unwrap()])
                        }
                    };
                    value = value.checked_add(delta).unwrap();
                    value
                })
                .collect::<Vec<_>>()
        };
        let x = axis(0x02, 0x10);
        let y = axis(0x04, 0x20);
        let bounds = [
            *x.iter().min().unwrap(),
            *y.iter().min().unwrap(),
            *x.iter().max().unwrap(),
            *y.iter().max().unwrap(),
        ];
        let declared = std::array::from_fn(|i| word(glyph, 2 + 2 * i) as i16);
        assert_eq!(bounds, declared, "outline disagrees with glyph header");
        let points = (0..count)
            .map(|i| (x[i], y[i], flags[i] & 1 != 0))
            .collect();
        Self {
            ends,
            instructions,
            points,
            bounds,
        }
    }
}

#[test]
#[should_panic(expected = "outline disagrees with glyph header")]
fn detects_changed_coordinates_with_unchanged_header() {
    // Triangle with declared extent 64 x 64, but the second point moved to x=65.
    Outline::read(&[
        0, 1, 0, 0, 0, 0, 0, 64, 0, 64, // contour count and bounds
        0, 2, 0, 0, // final point and instruction length
        0x31, 0x33, 0x27, // flags
        65, 65, 64, // x deltas (+65, -65) and y delta (+64)
    ]);
}

#[test]
#[should_panic(expected = "CFF changed")]
fn detects_changed_cff_data() {
    let original = Font::parse(super::OTF);
    let mut cff = original.table(b"CFF ").to_vec();
    let middle = cff.len() / 2;
    cff[middle] ^= 1;
    let mut changed = Font::parse(super::OTF);
    changed.tables.insert(*b"CFF ", &cff);
    original.assert_matches(&changed);
}

#[test]
#[should_panic(expected = "advance of glyph 1")]
fn detects_changed_advance() {
    let original = Font::parse(super::TTF);
    let mut hmtx = original.table(b"hmtx").to_vec();
    hmtx[5] ^= 1;
    let mut changed = Font::parse(super::TTF);
    changed.tables.insert(*b"hmtx", &hmtx);
    original.assert_matches(&changed);
}
