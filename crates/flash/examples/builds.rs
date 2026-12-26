//! Reads every build in a folder of the firmware's, and says what it makes of each:
//! `cargo run -p flash --example builds -- FOLDER`. It changes nothing.

use std::path::Path;
use std::{env, fs};

use flash::{Chip, Image, Plan, Record};

fn main() {
    let folder = env::args().nth(1).expect("the folder with the builds");
    let mut files: Vec<_> = fs::read_dir(&folder).expect("a folder").map(|file| file.unwrap().path()).collect();
    files.retain(|file| file.extension().is_some_and(|end| end == "uf2"));
    files.sort();
    let mut before: Option<Record> = None;
    for file in files {
        let name = file.file_stem().unwrap().to_string_lossy().into_owned();
        let is_pedal = name.ends_with("_left") || name.ends_with("_right");
        let chip = if is_pedal { Chip::Pedals } else { Chip::Keyboard };
        let image = match Image::read(&fs::read(&file).unwrap(), chip) {
            Ok(image) => image,
            Err(why) => {
                println!("{name}: {why}");
                continue;
            }
        };
        let record =
            fs::read(Path::new(&folder).join(format!("{name}.json"))).ok().and_then(|text| Record::read(&text));
        let Some(record) = record else {
            println!("{name}: {} bytes, no record", image.bytes.len());
            continue;
        };
        let is_its = image.build(record.size, record.crc).is_some();
        let kept = before.map(|before| Plan::new(&before.settings, &record.settings).kept);
        println!(
            "{name}: {} bytes, as recorded: {is_its}, {} remarks, settings {kept:?}",
            record.size,
            record.remarks.len()
        );
        before = Some(record);
    }
}
