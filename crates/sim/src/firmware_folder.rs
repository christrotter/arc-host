//! Made-up firmware, and a folder like the one that it's built in.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flash::Chip;
use serde_json::{Value, json};
use wire::firmware::Field;
use wire::packet::crc32;

/// A `.uf2` with these bytes.
fn uf2(chip: Chip, bytes: &[u8]) -> Vec<u8> {
    let (start, family) = match chip {
        Chip::Keyboard => (0x0801_0000, 0x5775_5A57),
        Chip::Pedals => (0x1000_0000, 0xE48B_FF56u32),
    };
    let of = bytes.len().div_ceil(256) as u32;
    let blocks = bytes.chunks(256).zip(0..).flat_map(|(piece, index)| {
        let mut block = vec![0xFF; 512];
        let words = [0x0A32_4655, 0x9E5D_5157, 0x2000, start + 256 * index, 256, index, of, family];
        block[..32].copy_from_slice(words.map(u32::to_le_bytes).as_flattened());
        block[32..32 + piece.len()].copy_from_slice(piece);
        block[508..].copy_from_slice(&0x0AB1_6F30u32.to_le_bytes());
        block
    });
    blocks.collect()
}

/// A build for the pretend keyboard: its `.uf2`, and what's in it. It starts with its version, as a pretend board has it.
pub fn keyboard_build(version: [u8; 3]) -> (Vec<u8>, Vec<u8>) {
    let mut bytes: Vec<u8> = (0..1000u32).map(|at| (at * 7) as u8).collect();
    bytes[..3].copy_from_slice(&version);
    (uf2(Chip::Keyboard, &bytes), bytes)
}

/// The same for a pedal.
pub fn pedal_build(version: [u8; 3], is_left: bool) -> Vec<u8> {
    let [major, minor, patch] = version;
    uf2(Chip::Pedals, &[major, minor, patch, 1 + u8::from(is_left)])
}

/// The record that `build.sh` puts beside a build, with where the pretend keyboard has its settings.
pub fn record(version: [u8; 3], bytes: &[u8], format: u32) -> Vec<u8> {
    let field = |Field { name, at, size, block, format }| json!({"name": name, "offset": at, "size": size, "block": block, "format": format});
    let fields: Vec<Value> = crate::keyboard::fields(version, format).into_iter().map(field).collect();
    let record = json!({
        "version": version.map(|part| part.to_string()).join("."),
        "image": {"length": bytes.len(), "crc": format!("0x{:08x}", crc32(bytes))},
        "split_fingerprint": "0x1",
        "settings": {"fields": fields},
        "checks": [{"check": "uncommitted", "result": "WARN", "message": "made up"}],
    });
    record.to_string().into()
}

/// A bootloader that nothing could start.
pub const BOOTLOADER: &[u8] = b"TinyUF2 Bootloader 0.0.0 - made up";

/// Stands in for `dfu-util`. The chip's flash is `chip.bin` beside it, if one is plugged in, and `chip.txt` its serial. It
/// takes only what's asked for in the way that the real one needs.
const DFU_UTIL: &str = r#"#!/usr/bin/env python3
import pathlib, sys
here, args = pathlib.Path(__file__).parent, sys.argv[1:]
chip, serial = here / "chip.bin", here / "chip.txt"
line = 'Found DFU: [0483:df11] ver=2200, devnum=5, cfg=1, intf=0, path="1-1", alt=%d, name="@%s", serial="%s"'
if args == ["-l"]:
    for one in serial.read_text().split() if chip.exists() else []:
        print(line % (1, "Option Bytes  /0x1FFFC000/01*016 e", one))
        print(line % (0, "Internal Flash  /0x08000000/04*016Kg,01*064Kg,07*128Kg", one))
    sys.exit()
assert args[:2] == ["-d", "0483:df11"] and args[2:6] == ["-S", serial.read_text().strip(), "-a", "0"] and args[6] == "-s", args
at, *more = args[7].split(":")
at, flash = int(at, 16) - 0x08000000, bytearray(chip.read_bytes())
if args[8] == "-U":
    with open(args[9], "xb") as out:
        out.write(flash[at:at + int(more[0])])
    sys.exit()
assert args[8] == "-D", args
if (here / "fails").exists():
    chip.write_bytes(b"\0" * 100 + flash[100:])
    sys.exit("Error during download")
if more == ["mass-erase", "force"]:
    flash = bytearray(b"\xff" * len(flash))
new = pathlib.Path(args[9]).read_bytes()
assert set(flash[at:at + len(new)]) <= {0xFF}, "it wasn't erased"
flash[at:at + len(new)] = new
chip.write_bytes(flash)
"#;

/// Plugs in a half with nothing on it, with the chip's own bootloader running. `serial` is what that says.
pub fn plug_bare_half(within: &Path, serial: &str) -> io::Result<()> {
    fs::write(within.join("chip.txt"), serial)?;
    fs::write(within.join("chip.bin"), vec![0xFF; 1 << 20])
}

/// The one that this OS can start.
pub fn dfu_util(within: &Path) -> PathBuf {
    within.join(if std::env::consts::OS == "windows" { "dfu-util.cmd" } else { "dfu-util" })
}

/// The firmware's folder in `within`, with a `build.sh` that "builds" 5.49.1 and builds from before. `template` is what the
/// keyboard's factory layers are.
pub fn write(within: &Path, template: &[u8]) -> io::Result<()> {
    let (keyboard, archive) = (within.join("arcboard_mk22"), within.join("userspace/firmware-history"));
    let pedals = archive.join("arcpedals_mk2");
    let templates = keyboard.join("board-templates/made-up");
    for folder in [&templates, &keyboard.join("keymaps/me"), &pedals, &archive.join("known-good")] {
        fs::create_dir_all(folder)?;
    }
    for (name, version, format) in
        [("20261224-100000_v5.49.0_abc", [5, 49, 0], 1), ("known-good/20261220-090000_v5.48.0_abc", [5, 48, 0], 1)]
    {
        let (file, bytes) = keyboard_build(version);
        fs::write(archive.join(format!("{name}.uf2")), file)?;
        fs::write(archive.join(format!("{name}.json")), record(version, &bytes, format))?;
    }
    for (side, is_left) in [("left", true), ("right", false)] {
        let name = format!("20261224-110000_v1.9.0_abc_{side}.uf2");
        fs::write(pedals.join(name), pedal_build([1, 9, 0], is_left))?;
    }
    // what the next one is made from
    let (file, bytes) = keyboard_build([5, 49, 1]);
    fs::write(keyboard.join("next.uf2"), file)?;
    fs::write(keyboard.join("next.json"), record([5, 49, 1], &bytes, 1))?;
    let (tools, bootloaders) = (keyboard.join("tools"), archive.join("bootloader"));
    [&tools, &bootloaders].into_iter().try_for_each(fs::create_dir_all)?;
    let built = json!({
        "name": "made_up", "describe": "0.0.0", "checks": [["size", "PASS", "made up"]],
        "image": {"base": 0x0800_0000, "length": BOOTLOADER.len(), "crc": format!("0x{:08x}", crc32(BOOTLOADER))},
    });
    fs::write(bootloaders.join("made_up.bin"), BOOTLOADER)?;
    fs::write(tools.join("tinyuf2-build.py"), format!("print('it is current')\nprint('''{built}''')\n"))?;
    let dfu_util = within.join("dfu-util");
    fs::write(&dfu_util, DFU_UTIL)?;
    fs::write(within.join("dfu-util.cmd"), "@python \"%~dp0dfu-util\" %*\r\n")?;
    let script = format!(
        "#!/bin/bash\nUSERSPACE_DIR={}\n[ -e broken ] && {{ echo 'ERROR: it is broken'; exit 1; }}\n\
         for part in main keys leds; do echo \"Compiling: $part.c\"; sleep 0.02; done\n\
         for end in uf2 json; do cp next.$end \"$USERSPACE_DIR/firmware-history/20261225-120000_v5.49.1_abc.$end\"; done\n",
        // the shell on Windows takes them this way too
        within.join("userspace").display().to_string().replace('\\', "/")
    );
    fs::write(keyboard.join("build.sh"), script)?;
    // Windows has no such thing, and needs none
    match std::process::Command::new("chmod").arg("+x").arg(keyboard.join("build.sh")).arg(dfu_util).status() {
        Err(why) if why.kind() == io::ErrorKind::NotFound => {}
        status => assert!(status?.success()),
    }
    // a real one's checks take the firmware's source. This one only wants to be able to read it
    let checks = "import json, pathlib, sys\n\
         for path in (pathlib.Path(__file__).parents[2] / 'board-templates').glob('*/template.json'):\n    \
         if json.loads(path.read_text())['layers'] == []: sys.exit('ERROR: there are no layers')\n";
    fs::write(keyboard.join("keymaps/me/gen-layers.py"), checks)?;
    let mut all: Value = serde_json::from_slice(template)?;
    (all["format"], all["version"]) = (json!(1), json!("1.2.0"));
    let id = all["template"]["id"].take();
    all["id"] = if id.is_null() { json!("made-up") } else { id };
    fs::write(templates.join("template.json"), all.to_string())?;
    fs::write(templates.join("CHANGELOG.md"), "# Made up\n\nNewest first.\n\n## 1.2.0 (2026-12-20)\n\n- The first.\n")
}
