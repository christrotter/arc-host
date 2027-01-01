//! The small packets that say something and get no answer. The keyboard says what it shows and does, and the computer says
//! that it's there, the time, and how a meeting stands. In the firmware's `hid_functionality.h`.

use model::{Effect, HapticMotor};

use crate::ident::Product;
use crate::packet::{HOST, Packet, u16_at};
use crate::settings::motor_bytes;

const LAYER_KEY: u8 = 0x02;
const ONE_SHOT: u8 = 0x03;
const LAYER: u8 = 0x05;
const HEARTBEAT: u8 = 0x06;
const MOUSE: u8 = 0x07;
const SCREENSAVER: u8 = 0x08;
const CLOCK: u8 = 0x09;
const SLEEP: u8 = 0x0B;
const DRAG_SCROLL: u8 = 0x0D;
const MEETING: u8 = 0x0E;
const PALETTE: u8 = 0x0F;
const LAYER_STATE: u8 = 0x14;
const TELEMETRY: u8 = 0x15;
const DEMO: u8 = 0x16;
const HAPTIC: u8 = 0x17;
const INACTIVE: u8 = 0x18;
const VOLUME: u8 = 0x19;
const MOTION: u8 = 0x1A;
/// How a packet of [`Motion`] is laid out.
const MOTION_FORMAT: u8 = 1;

pub type Rgb = [u8; 3];

/// What a keyboard says by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// how the highest layer that's on looks. It's never the trackball's
    Layer(LayerLook),
    Mouse(Mouse),
    DragScroll(bool),
    /// it sleeps, and how. It says this and [`Signal::Awake`] on a change, and every 2 s with
    /// its layers
    Asleep(Sleep),
    /// it doesn't, and whether its demo runs: sleep ends that
    Awake {
        is_demo: bool,
    },
    /// its sleep key was pressed, so the computer's screensaver should start
    Screensaver,
    MeetingKey(MeetingKey),
    /// its own colours, on a change and now and then. The number is its place in the keyboard's menu
    Palette(u8, Palette),
    /// how its last second went
    Telemetry(Telemetry),
    /// how many keys were pressed since it last said so, and never which, from firmware 6.16. It says so every 10 s
    Keys(u32),
    /// how its trackballs and mouse buttons move, while its setting for that is on
    Motion(Motion),
}

/// The most readings of a trackball in a packet.
pub const READINGS: usize = 5;
/// How many ms are from one to the next.
pub const READING_MS: u32 = 10;

/// What a trackball or the mouse buttons did, from firmware 6.6 (its `motion_packets.c`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    /// one more than that of the packet before, so that a lost one is noticed
    pub number: u8,
    /// of the first reading, or of the change, in ms by the keyboard's clock
    pub time: u32,
    pub what: Moved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Ball(Roll),
    /// the mouse buttons that are down from now on, a bit for each
    Buttons(u8),
}

/// How a trackball moved, before anything is made of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub is_left: bool,
    /// its half is the one with the USB cable
    pub has_cable: bool,
    /// the ball is still after this
    pub is_last: bool,
    pub cpi: u16,
    /// how many of the readings there are
    pub count: u8,
    /// what the sensor counted since the reading before, as x and y
    pub readings: [[i16; 2]; READINGS],
}

impl Roll {
    pub fn readings(&self) -> &[[i16; 2]] {
        &self.readings[..self.count as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerLook {
    pub layer: u8,
    pub colour: Rgb,
    /// the layer's own animation, if it's to show on WLED
    pub animation: Option<LookAnimation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookAnimation {
    pub effect: Effect,
    /// in ms
    pub period: u16,
    /// how far it goes from the layer's colour, in percent
    pub depth: u8,
    pub stagger: bool,
    /// the colour that it goes to instead of a darker one
    pub colour2: Option<Rgb>,
}

/// What the layer that a trackball turns on does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    On,
    /// on until it's turned off
    Toggled,
    /// it goes off over this many ms
    Off(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeetingKey {
    Mic,
    Camera,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Palette {
    pub is_rainbow: bool,
    pub colours: [Rgb; 3],
}

/// How a keyboard sleeps, so that the pedals and WLED do the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sleep {
    /// it sparkles in these
    pub palette: Palette,
    /// how long its normal look takes to be replaced, led by led. 0 is at once, as with firmware before 6.4
    pub replace_ms: u16,
    /// how long that takes to fade in again
    pub wake_ms: u16,
}

/// A keyboard's last second, as its `telemetry.c` counts it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Telemetry {
    pub second: u16,
    pub scans: u16,
    pub longest_us: u16,
    /// what the time went to, in tenths of a ms
    pub storage: u16,
    pub idle: u16,
    pub other: u16,
    /// written to its flash
    pub pages: u16,
    pub erases: u16,
    pub host_packets: u16,
    pub split_rpcs: u16,
    pub copy: Copy,
    pub reads: u16,
    /// in sixteens of bytes
    pub read: u16,
    /// the longest that its storage worked at once, in tenths of a ms
    pub storage_run: u16,
    pub cache_hits: Option<u8>,
}

/// How far the copy of the files to the keyboard's other half is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Copy {
    #[default]
    Unknown,
    Same,
    Copying,
    Failed,
}

/// The computer's own time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Time {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    /// 1 is Monday
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// How the meeting on the computer stands, for the two meeting keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Meeting {
    /// 0 none, 1 Zoom, 2 Teams, 3 Slack, 4 Meet
    pub app: u8,
    pub mic: OnOff,
    pub camera: OnOff,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum OnOff {
    #[default]
    Unknown,
    Off,
    Live,
}

/// How loud the computer is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Volume {
    /// 255 is as loud as it goes
    pub level: u8,
    pub is_muted: bool,
}

impl OnOff {
    pub fn read(number: u8) -> OnOff {
        [OnOff::Unknown, OnOff::Off, OnOff::Live].get(number as usize).copied().unwrap_or_default()
    }
}

/// For the board that a packet from another one has to go on to, as it is.
pub fn passes_to(packet: &Packet) -> Option<Product> {
    match packet[2] {
        // the pedals show the keyboard's layers
        LAYER_STATE => Some(Product::Pedals),
        // a pedal's key for the keyboard to do
        LAYER_KEY | ONE_SHOT => Some(Product::Keyboard),
        _ => None,
    }
}

fn from_host(kind: u8, sub: u8, payload: &[u8]) -> Packet {
    let mut packet = [0; 32];
    packet[..2].copy_from_slice(&HOST);
    packet[2] = kind;
    packet[3] = sub;
    packet[4..4 + payload.len()].copy_from_slice(payload);
    packet
}

/// Every second, to the keyboard that's in use. After 2.5 s without one it shows that the computer is gone, and says
/// nothing by itself any more.
pub fn heartbeat() -> Packet {
    from_host(HEARTBEAT, 0, &[])
}

/// Every second, to a keyboard that's plugged in while another one is in use.
pub fn inactive() -> Packet {
    from_host(INACTIVE, 0, &[])
}

pub fn clock(time: Time) -> Packet {
    let Time { year, month, day, weekday, hour, minute, second } = time;
    from_host(CLOCK, 0, &[year.saturating_sub(2000) as u8, month, day, weekday, hour, minute, second])
}

/// On a change, and every 2 s in a meeting: the keyboard forgets it after 5.
pub fn meeting(Meeting { app, mic, camera }: Meeting) -> Packet {
    from_host(MEETING, 0, &[mic as u8, camera as u8, app])
}

/// On a change, and every 2 s: the keyboard forgets it after 5. `None` if what the computer plays on has no volume of its
/// own.
pub fn volume(volume: Option<Volume>) -> Packet {
    let Volume { level, is_muted } = volume.unwrap_or_default();
    from_host(VOLUME, u8::from(volume.is_some()), &[level, u8::from(is_muted)])
}

/// The other way, for the pretend keyboard.
pub fn read_volume(packet: &Packet) -> Option<Volume> {
    (packet[3] == 1).then_some(Volume { level: packet[4], is_muted: packet[5] == 1 })
}

/// Where to play a haptic effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Half {
    Left,
    Right,
    Both,
}

/// Plays a haptic effect once, by its number, to try it out. The keyboard only does it while its haptics are on.
pub fn haptic(effect: u8, half: Half) -> Packet {
    from_host(HAPTIC, 1, &[effect, half as u8])
}

/// The same on both halves as if they had these motors, from firmware 6.3. It goes back to its own after a while, so
/// nothing has to end it.
pub fn haptic_as(motor: &HapticMotor, effect: u8) -> Packet {
    from_host(HAPTIC, 2, &[[effect, Half::Both as u8].as_slice(), &motor_bytes(motor)].concat())
}

/// What a keyboard can show off, by its number in the packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Demo {
    /// every one of its animations in turn
    Animations = 1,
    /// a rainbow from left to right over every led of both halves, to test them
    Wave,
}

impl Demo {
    /// The version of [`crate::ident::Feature::Demo`] that has it. From 2 on, firmware 6.12, starting one also wakes
    /// the keyboard, and before that nothing happens while it sleeps.
    pub fn since(self) -> u8 {
        self as u8
    }
}

/// Starts one of the keyboard's demos, or ends the one that runs. So does any key.
pub fn demo(demo: Option<Demo>) -> Packet {
    from_host(DEMO, demo.map_or(0, |demo| demo as u8), &[])
}

fn read_palette(bytes: &[u8]) -> Palette {
    let rgb = |at: usize| [bytes[at], bytes[at + 1], bytes[at + 2]];
    Palette { is_rainbow: bytes[0] == 1, colours: [rgb(1), rgb(4), rgb(7)] }
}

impl Palette {
    fn bytes(&self) -> Vec<u8> {
        [[u8::from(self.is_rainbow)].as_slice(), &self.colours.concat()].concat()
    }
}

impl Sleep {
    fn read(at: &[u8]) -> Sleep {
        let ms = |i| u16::from_be_bytes([at[i], at[i + 1]]);
        Sleep { palette: read_palette(at), replace_ms: ms(10), wake_ms: ms(12) }
    }

    /// As it is in a packet.
    pub fn bytes(&self) -> Vec<u8> {
        [self.palette.bytes(), self.replace_ms.to_be_bytes().into(), self.wake_ms.to_be_bytes().into()].concat()
    }
}

// a layer's animation, in its flags
const STAGGER: u8 = 1;
const HAS_COLOUR2: u8 = 4;
// among the flags that go with its layers
const IS_DEMO: u8 = 2;
const IS_ASLEEP: u8 = 4;

// what's true of a trackball's motion, below how many readings there are
const IS_LEFT: u8 = 1;
const HAS_CABLE: u8 = 2;
const IS_LAST: u8 = 4;

impl Motion {
    /// `None` for what a later firmware may add.
    fn read(packet: &Packet) -> Option<Motion> {
        if packet[4] != MOTION_FORMAT {
            return None;
        }
        let what = match packet[3] {
            1 => {
                let (flags, count) = (packet[5], packet[5] >> 4);
                if !(1..=READINGS as u8).contains(&count) || packet[7] == 0 {
                    return None;
                }
                let at = |at| u16_at(packet, at) as i16;
                Moved::Ball(Roll {
                    is_left: flags & IS_LEFT != 0,
                    has_cable: flags & HAS_CABLE != 0,
                    is_last: flags & IS_LAST != 0,
                    cpi: u16::from(packet[7]) * 100,
                    count,
                    readings: std::array::from_fn(|i| [at(12 + 4 * i), at(14 + 4 * i)]),
                })
            }
            2 => Moved::Buttons(packet[5]),
            _ => return None,
        };
        let time = u32::from(u16_at(packet, 8)) << 16 | u32::from(u16_at(packet, 10));
        Some(Motion { number: packet[6], time, what })
    }

    /// Its kind, and what comes after that.
    fn bytes(&self) -> (u8, Vec<u8>) {
        let (kind, first, cpi, readings) = match self.what {
            Moved::Ball(roll) => {
                let flags = [(roll.is_left, IS_LEFT), (roll.has_cable, HAS_CABLE), (roll.is_last, IS_LAST)];
                let flags = flags.into_iter().filter(|(is_so, _)| *is_so).map(|(_, flag)| flag).sum::<u8>();
                (1, roll.count << 4 | flags, (roll.cpi / 100) as u8, roll.readings)
            }
            Moved::Buttons(down) => (2, down, 0, Default::default()),
        };
        let mut out = vec![MOTION_FORMAT, first, self.number, cpi];
        out.extend(self.time.to_be_bytes());
        out.extend(readings.into_iter().flatten().flat_map(i16::to_be_bytes));
        (kind, out)
    }
}

impl Signal {
    pub fn read(packet: &Packet) -> Option<Signal> {
        let (sub, rgb) = (packet[3], |at: usize| [packet[at], packet[at + 1], packet[at + 2]]);
        Some(match packet[2] {
            LAYER => {
                let (number, flags) = (packet[7], packet[11]);
                let effect = Effect::ALL.into_iter().map(|(_, effect)| effect).find(|effect| *effect as u8 == number);
                let animation = |effect| LookAnimation {
                    effect,
                    period: u16_at(packet, 8),
                    depth: packet[10],
                    stagger: flags & STAGGER != 0,
                    colour2: (flags & HAS_COLOUR2 != 0).then(|| rgb(12)),
                };
                Signal::Layer(LayerLook { layer: sub, colour: rgb(4), animation: effect.map(animation) })
            }
            MOUSE => Signal::Mouse(match sub {
                1 => Mouse::On,
                2 => Mouse::Toggled,
                _ => Mouse::Off(u16_at(packet, 4)),
            }),
            DRAG_SCROLL => Signal::DragScroll(sub == 1),
            SLEEP if sub == 1 => Signal::Asleep(Sleep::read(&packet[4..])),
            LAYER_STATE if packet[9] & IS_ASLEEP != 0 => Signal::Asleep(Sleep::read(&packet[14..])),
            LAYER_STATE => Signal::Awake { is_demo: packet[9] & IS_DEMO != 0 },
            SLEEP => Signal::Awake { is_demo: false },
            SCREENSAVER => Signal::Screensaver,
            MEETING if sub == 1 => Signal::MeetingKey(MeetingKey::Mic),
            MEETING if sub == 2 => Signal::MeetingKey(MeetingKey::Camera),
            PALETTE => Signal::Palette(sub, read_palette(&packet[4..])),
            TELEMETRY if sub == 1 => Signal::Telemetry(Telemetry::read(packet)),
            TELEMETRY if sub == 2 => Signal::Keys(u32::from_be_bytes(packet[4..8].try_into().expect("it's 4 bytes"))),
            MOTION => Signal::Motion(Motion::read(packet)?),
            _ => return None,
        })
    }

    /// As a keyboard sends it, for the pretend one.
    pub fn packet(&self) -> Packet {
        let (kind, sub, payload) = match self {
            Signal::Layer(LayerLook { layer, colour, animation }) => {
                let mut payload = colour.to_vec();
                if let Some(LookAnimation { effect, period, depth, stagger, colour2 }) = animation {
                    let flags = (u8::from(*stagger) * STAGGER) | (u8::from(colour2.is_some()) * HAS_COLOUR2);
                    let [high, low] = period.to_be_bytes();
                    payload.extend([*effect as u8, high, low, *depth, flags]);
                    payload.extend(colour2.unwrap_or_default());
                }
                (LAYER, *layer, payload)
            }
            Signal::Mouse(Mouse::On) => (MOUSE, 1, vec![]),
            Signal::Mouse(Mouse::Toggled) => (MOUSE, 2, vec![]),
            Signal::Mouse(Mouse::Off(ms)) => (MOUSE, 0, ms.to_be_bytes().to_vec()),
            Signal::DragScroll(on) => (DRAG_SCROLL, u8::from(*on), vec![]),
            Signal::Asleep(sleep) => (SLEEP, 1, sleep.bytes()),
            Signal::Awake { is_demo: false } => (SLEEP, 0, vec![]),
            Signal::Awake { is_demo: true } => (LAYER_STATE, 0, vec![0, 0, 0, 0, 0, IS_DEMO]),
            Signal::Screensaver => (SCREENSAVER, 0, vec![]),
            Signal::MeetingKey(MeetingKey::Mic) => (MEETING, 1, vec![]),
            Signal::MeetingKey(MeetingKey::Camera) => (MEETING, 2, vec![]),
            Signal::Palette(number, palette) => (PALETTE, *number, palette.bytes()),
            Signal::Telemetry(telemetry) => (TELEMETRY, 1, telemetry.bytes()),
            Signal::Keys(pressed) => (TELEMETRY, 2, pressed.to_be_bytes().to_vec()),
            Signal::Motion(motion) => {
                let (kind, payload) = motion.bytes();
                (MOTION, kind, payload)
            }
        };
        let mut packet = from_host(kind, sub, &payload);
        packet[..2].copy_from_slice(&Product::Keyboard.id().to_be_bytes());
        packet
    }
}

impl Telemetry {
    fn read(packet: &Packet) -> Telemetry {
        let at = |at| u16_at(packet, at);
        Telemetry {
            second: at(4),
            scans: at(6),
            longest_us: at(8),
            storage: at(10),
            idle: at(12),
            other: at(14),
            pages: at(16),
            erases: at(18),
            host_packets: at(20),
            split_rpcs: at(22),
            copy: [Copy::Unknown, Copy::Same, Copy::Copying, Copy::Failed]
                .get(packet[24] as usize)
                .copied()
                .unwrap_or_default(),
            reads: at(25),
            read: at(27),
            storage_run: at(29),
            cache_hits: Some(packet[31]).filter(|share| *share <= 100),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let first = [
            self.second,
            self.scans,
            self.longest_us,
            self.storage,
            self.idle,
            self.other,
            self.pages,
            self.erases,
            self.host_packets,
            self.split_rpcs,
        ];
        let mut out: Vec<u8> = first.into_iter().flat_map(u16::to_be_bytes).collect();
        out.push(self.copy as u8);
        out.extend([self.reads, self.read, self.storage_run].into_iter().flat_map(u16::to_be_bytes));
        out.push(self.cache_hits.unwrap_or(255));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_reads_as_it_was_sent() {
        let palette = Palette { is_rainbow: true, colours: [[1, 2, 3], [4, 5, 6], [7, 8, 9]] };
        let plain = LayerLook { layer: 4, colour: [10, 20, 30], animation: None };
        let animation =
            LookAnimation { effect: Effect::Rainbow, period: 2000, depth: 60, stagger: true, colour2: Some([9, 8, 7]) };
        let telemetry = Telemetry {
            second: 1,
            scans: 3168,
            longest_us: 900,
            storage: 4,
            idle: 5,
            other: 6,
            pages: 7,
            erases: 8,
            host_packets: 9,
            split_rpcs: 10,
            copy: Copy::Copying,
            reads: 11,
            read: 12,
            storage_run: 13,
            cache_hits: Some(97),
        };
        let roll = Roll {
            is_left: true,
            has_cable: false,
            is_last: true,
            cpi: 1_600,
            count: 2,
            readings: [[1, -2], [-300, 4_000], [0; 2], [0; 2], [0; 2]],
        };
        let all = [
            Signal::Motion(Motion { number: 255, time: 0x0102_0304, what: Moved::Ball(roll) }),
            Signal::Motion(Motion { number: 0, time: 9, what: Moved::Buttons(5) }),
            Signal::Layer(plain),
            Signal::Layer(LayerLook { animation: Some(animation), ..plain }),
            Signal::Layer(LayerLook { animation: Some(LookAnimation { colour2: None, ..animation }), ..plain }),
            Signal::Mouse(Mouse::On),
            Signal::Mouse(Mouse::Toggled),
            Signal::Mouse(Mouse::Off(650)),
            Signal::DragScroll(true),
            Signal::DragScroll(false),
            Signal::Asleep(Sleep { palette, replace_ms: 10_000, wake_ms: 2000 }),
            Signal::Awake { is_demo: false },
            Signal::Awake { is_demo: true },
            Signal::Screensaver,
            Signal::MeetingKey(MeetingKey::Mic),
            Signal::MeetingKey(MeetingKey::Camera),
            Signal::Palette(3, palette),
            Signal::Telemetry(telemetry),
            Signal::Keys(70_000),
            Signal::Telemetry(Telemetry { cache_hits: None, ..telemetry }),
        ];
        for signal in all {
            assert_eq!(Signal::read(&signal.packet()), Some(signal));
        }
        assert_eq!(Signal::read(&heartbeat()), None);
    }

    /// The bytes are the firmware's, written out here from its `hid_functionality.h` and `telemetry.c`.
    #[test]
    fn the_bytes() {
        let packet = |start: &[u8]| -> Packet {
            let mut packet = [0; 32];
            packet[..start.len()].copy_from_slice(start);
            packet
        };
        let time = Time { year: 2026, month: 12, day: 25, weekday: 5, hour: 9, minute: 30, second: 1 };
        assert_eq!(clock(time), packet(&[0xBA, 0xCE, 9, 0, 26, 12, 25, 5, 9, 30, 1]));
        let state = Meeting { app: 4, mic: OnOff::Live, camera: OnOff::Off };
        assert_eq!(meeting(state), packet(&[0xBA, 0xCE, 0x0E, 0, 2, 1, 4]));
        assert_eq!(heartbeat(), packet(&[0xBA, 0xCE, 6]));
        assert_eq!(inactive(), packet(&[0xBA, 0xCE, 0x18]));
        let loud = Volume { level: 128, is_muted: false };
        assert_eq!(volume(Some(loud)), packet(&[0xBA, 0xCE, 0x19, 1, 128, 0]));
        assert_eq!(volume(Some(Volume { is_muted: true, ..loud })), packet(&[0xBA, 0xCE, 0x19, 1, 128, 1]));
        assert_eq!(volume(None), packet(&[0xBA, 0xCE, 0x19]));
        assert_eq!(demo(None), packet(&[0xBA, 0xCE, 0x16]));
        assert_eq!(demo(Some(Demo::Animations)), packet(&[0xBA, 0xCE, 0x16, 1]));
        assert_eq!(demo(Some(Demo::Wave)), packet(&[0xBA, 0xCE, 0x16, 2]));
        assert_eq!(haptic(27, Half::Both), packet(&[0xBA, 0xCE, 0x17, 1, 27, 2]));

        let rolled = packet(&[0xF0, 0x22, 0x1A, 1, 1, 0x26, 7, 5, 0, 1, 0, 2, 0, 3, 0xFF, 0xFF, 0, 0, 0x80, 0]);
        let mut roll =
            Roll { is_left: false, has_cable: true, is_last: true, cpi: 500, count: 2, readings: Default::default() };
        roll.readings[..2].copy_from_slice(&[[3, -1], [0, i16::MIN]]);
        let motion = Motion { number: 7, time: 65_538, what: Moved::Ball(roll) };
        assert_eq!(Signal::read(&rolled), Some(Signal::Motion(motion)));
        let pressed = packet(&[0xF0, 0x22, 0x1A, 2, 1, 1, 8, 0, 0, 1, 0, 9]);
        let motion = Motion { number: 8, time: 65_545, what: Moved::Buttons(1) };
        assert_eq!(Signal::read(&pressed), Some(Signal::Motion(motion)));
        for (at, wrong) in [(3, 3), (4, 2), (5, 0x02), (5, 0x62), (7, 0)] {
            let mut packet = rolled;
            packet[at] = wrong;
            assert_eq!(Signal::read(&packet), None, "byte {at} is {wrong}");
        }

        let look = packet(&[0xF0, 0x22, 5, 4, 1, 2, 3, 2, 0x07, 0xD0, 60, 4, 7, 8, 9]);
        let animation =
            LookAnimation { effect: Effect::Pulse, period: 2000, depth: 60, stagger: false, colour2: Some([7, 8, 9]) };
        let read = Signal::Layer(LayerLook { layer: 4, colour: [1, 2, 3], animation: Some(animation) });
        assert_eq!(Signal::read(&look), Some(read));
        let palette = Palette { is_rainbow: false, colours: [[1, 2, 3], [4, 5, 6], [7, 8, 9]] };
        let asleep = packet(&[0xF0, 0x22, 0x14, 0, 0, 0, 0, 2, 0, 5, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let mut sleep = Sleep { palette, replace_ms: 0, wake_ms: 0 };
        assert_eq!(Signal::read(&asleep), Some(Signal::Asleep(sleep)), "firmware before 6.4");
        let mut timed = asleep;
        timed[24..28].copy_from_slice(&[0x27, 0x10, 0x07, 0xD0]);
        (sleep.replace_ms, sleep.wake_ms) = (10_000, 2000);
        assert_eq!(Signal::read(&timed), Some(Signal::Asleep(sleep)));
        // the same from both packets, or WLED would be told twice
        assert_eq!(Signal::read(&Signal::Asleep(sleep).packet()), Some(Signal::Asleep(sleep)));
        // in a demo, with its animation in the same place
        let awake = packet(&[0xF0, 0x22, 0x14, 0, 0, 0, 0, 2, 0, 3, 0, 0, 0, 0, 1, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(Signal::read(&awake), Some(Signal::Awake { is_demo: true }));
        let off = packet(&[0xF0, 0x22, 7, 0, 0x02, 0x8A]);
        assert_eq!(Signal::read(&off), Some(Signal::Mouse(Mouse::Off(650))));

        assert_eq!(passes_to(&packet(&[0xF0, 0x22, 0x14])), Some(Product::Pedals));
        assert_eq!(passes_to(&packet(&[0xF0, 0x01, 2, 0x10, 1, 4])), Some(Product::Keyboard));
        assert_eq!(passes_to(&packet(&[0xF0, 0x01, 3, 2])), Some(Product::Keyboard));
        assert_eq!(passes_to(&look), None);
    }
}
