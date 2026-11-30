use std::{env, fs, io};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let bad = || io::Error::other("usage: convert INPUT OUTPUT");
    let data = fs::read(args.next().ok_or_else(bad)?)?;
    let output = args.next().ok_or_else(bad)?;
    if args.next().is_some() {
        return Err(bad().into());
    }
    let result = if data.starts_with(b"wOF2") {
        woff2_rs::decode(&data)
    } else {
        woff2_rs::encode(&data)
    }?;
    fs::write(output, result)?;
    Ok(())
}
