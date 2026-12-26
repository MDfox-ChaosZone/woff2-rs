use std::{
    env, fs,
    io::{self, Read},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let bad = || io::Error::other("usage: convert INPUT OUTPUT");
    let input = args.next().ok_or_else(bad)?;
    let output = args.next().ok_or_else(bad)?;
    if args.next().is_some() {
        return Err(bad().into());
    }
    let file = fs::File::open(input)?;
    let limit = woff2_rs::Limits::default().input as u64;
    let len = file.metadata()?.len();
    if len > limit {
        return Err(woff2_rs::Error::LimitExceeded.into());
    }
    // Also bound reads if the file grows or does not report its size.
    let mut data = Vec::with_capacity(len as usize);
    file.take(limit + 1).read_to_end(&mut data)?;
    let result = if data.starts_with(b"wOF2") {
        woff2_rs::decode(&data)
    } else {
        woff2_rs::encode(&data)
    }?;
    fs::write(output, result)?;
    Ok(())
}
