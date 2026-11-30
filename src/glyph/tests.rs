use super::*;
#[test]
fn promote_short_loca_before_reference_decoder_alignment_overflows() {
    let n = 6800usize;
    let mut tables = Tables::new();
    let mut head = vec![0; 54];
    head[50..52].copy_from_slice(&0u16.to_be_bytes());
    tables.insert(*b"head", head);
    let mut maxp = vec![0; 6];
    maxp[4..6].copy_from_slice(&(n as u16).to_be_bytes());
    tables.insert(*b"maxp", maxp);
    // One point at the origin, with two instruction bytes. Its sfnt
    // record occupies 18 bytes with two-byte alignment or 20 with four.
    let record = [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 49, 0];
    tables.insert(*b"glyf", record.repeat(n));
    let loca = (0..=n)
        .flat_map(|i| ((i * 9) as u16).to_be_bytes())
        .collect();
    tables.insert(*b"loca", loca);
    let encoded = encode(&tables, 1 << 20).unwrap().unwrap();
    assert_eq!(encoded.format, 1);
    let decoded = decode(&encoded.bytes, n, (n + 1) * 4, 1 << 20).unwrap();
    assert_eq!(decoded.format, 1);
    assert_eq!(decoded.glyf.len(), n * 20);
    assert_eq!(
        decoded.loca[(n - 1) * 4..n * 4],
        (((n - 1) * 20) as u32).to_be_bytes()
    );
    assert_eq!(decoded.loca[n * 4..], ((n * 20) as u32).to_be_bytes());
}
