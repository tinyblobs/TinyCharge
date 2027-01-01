// Pack four PNG sizes into one Windows resource.
use std::fs::{read, write};
fn main() {
    let mut ico = vec![0, 0, 1, 0, 4, 0];
    let mut data = vec![];
    for n in [16, 20, 24, 32] {
        let png = read(format!("icon{n}.png")).unwrap();
        ico.extend([n, n, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((70 + data.len() as u32).to_le_bytes());
        data.extend(png);
    }
    ico.extend(data);
    write("app.ico", ico).unwrap();
}
