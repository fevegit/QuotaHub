pub fn from_wide(buf:&[u16])->String{String::from_utf16_lossy(&buf[..buf.iter().position(|&v|v==0).unwrap_or(buf.len())])}
