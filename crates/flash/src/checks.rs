//! What's looked at before a build goes on a keyboard. One that fails stops it, and a warning is the user's to accept.

use std::fmt::{self, Display};

use wire::firmware::{Build, Field};

use crate::image::{Chip, Image};
use crate::plan::{Kept, Plan};
use crate::record::Record;

/// The first firmware whose half can write the other one, and the first that lets itself be written that way.
const WRITES_OTHER: [u8; 3] = [5, 14, 0];
const LETS_OTHER: [u8; 3] = [5, 13, 0];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Remark {
    /// the file isn't firmware for a keyboard: why
    NotForIt(String),
    /// the file isn't the one that its record is about
    Changed,
    /// there's no record beside it, so it can't be checked once it's on the keyboard
    NoRecord,
    /// one of the checks when it was built failed, or had something to say
    WhenBuilt { check: String, words: String, has_failed: bool },
    /// both halves have it already
    IsOnIt,
    /// it has these settings in another way, and would take them for something else
    Misreads(Vec<String>),
    /// these settings go back to what's built in
    Loses(Vec<String>),
    /// nothing says what becomes of the settings
    UnknownSettings,
    /// between the two halves' flashes they can't talk to each other
    CutsLink,
    /// the older one goes on over a newer one
    IsOlder,
    /// the user has to start the bootloader, as the firmware can't
    ByHand,
    /// the other half can't be written through the cable between them, so the USB cable has to be moved
    ByCable(ByCable),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByCable {
    /// the build can't write the other half
    BuildIsTooOld,
    /// the other half's firmware can't be written that way
    OtherIsTooOld,
    /// the half with the cable hasn't heard from it
    OtherIsSilent,
    /// its settings have to be written back, which only works for the half with the USB cable
    Settings,
}

impl Display for ByCable {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            ByCable::BuildIsTooOld => "this firmware can't write the other half",
            ByCable::OtherIsTooOld => {
                "the other half's firmware is too old to be written through the cable between them"
            }
            ByCable::OtherIsSilent => "nothing is heard from the other half",
            ByCable::Settings => "the other half's settings may have to be written back",
        })
    }
}

/// A sentence for the user.
impl Display for Remark {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Remark::NotForIt(why) => write!(f, "This can't go on the board: {why}."),
            Remark::Changed => write!(f, "The file isn't the one that was built: its checksum is another one."),
            Remark::NoRecord => write!(f, "The build has no record with its checksum, so it can't be checked."),
            Remark::WhenBuilt { check, words, has_failed: true } => {
                write!(f, "A check failed when it was built ({check}): {words}")
            }
            Remark::WhenBuilt { check, words, has_failed: false } => {
                write!(f, "A check had a warning when it was built ({check}): {words}")
            }
            Remark::IsOnIt => write!(f, "The board has this firmware already."),
            Remark::Misreads(names) => {
                write!(f, "It would take settings for something else, as they've moved: {}.", names.join(", "))
            }
            Remark::Loses(names) => {
                write!(
                    f,
                    "These settings go back to what's built in, as they mean something else now: {}.",
                    names.join(", ")
                )
            }
            Remark::UnknownSettings => write!(f, "Nothing says what becomes of the keyboard's settings."),
            Remark::CutsLink => write!(f, "The halves can't talk to each other until both have it."),
            Remark::IsOlder => write!(f, "It's older than the firmware that's on the board."),
            Remark::ByHand => write!(
                f,
                "You'll start the bootloader yourself, as the firmware on the board can't: only once the page says \"Action \
                 needed\"."
            ),
            Remark::ByCable(why) => write!(f, "You'll move the USB cable to the other half: {why}."),
        }
    }
}

impl Remark {
    /// The page says so already, or will once it's time.
    pub fn is_known(&self) -> bool {
        matches!(self, Remark::IsOnIt | Remark::IsOlder | Remark::ByHand | Remark::ByCable(_))
    }

    /// The build can't be put on the keyboard.
    pub fn stops(&self) -> bool {
        match self {
            Remark::NotForIt(_) | Remark::Changed | Remark::NoRecord | Remark::Misreads(_) => true,
            Remark::WhenBuilt { has_failed, .. } => *has_failed,
            _ => false,
        }
    }
}

/// The keyboard as it is.
pub struct Now<'a> {
    /// the half with the cable, then the other one
    pub builds: &'a [Option<Build>; 2],
    /// where the half with the cable has its settings
    pub settings: &'a [Field],
    /// where the other one has them, if its firmware has been seen on the half with the cable
    pub other_settings: &'a [Field],
}

pub struct Checked {
    pub remarks: Vec<Remark>,
    /// what's written: only there if nothing stops it
    pub build: Option<Vec<u8>>,
    pub plan: Plan,
}

impl Checked {
    /// Whether the other half is written through the cable between them.
    pub fn is_by_link(&self) -> bool {
        !self.remarks.iter().any(|remark| matches!(remark, Remark::ByCable(_)))
    }
}

pub fn check(file: &[u8], record: Option<&Record>, now: &Now) -> Checked {
    let mut remarks = vec![];
    let image = match Image::read(file, Chip::Keyboard) {
        Ok(image) => Some(image),
        Err(why) => {
            remarks.push(Remark::NotForIt(why.to_string()));
            None
        }
    };
    let Some(record) = record else {
        remarks.push(Remark::NoRecord);
        return Checked { remarks, build: None, plan: Plan::new(&[], &[]) };
    };
    let build = image.and_then(|image| {
        let build = image.build(record.size, record.crc).map(<[u8]>::to_vec);
        if build.is_none() {
            remarks.push(Remark::Changed);
        }
        build
    });
    remarks.extend(record.remarks.iter().map(|remark| Remark::WhenBuilt {
        check: remark.check.clone(),
        words: remark.words.clone(),
        has_failed: remark.has_failed,
    }));

    let [this, other] = now.builds;
    let has_it = |half: &Option<Build>| half.as_ref().is_some_and(|half| half.crc == Some(record.crc));
    if has_it(this) && has_it(other) {
        remarks.push(Remark::IsOnIt);
    }
    if [this, other].into_iter().flatten().any(|half| half.version > record.version) {
        remarks.push(Remark::IsOlder);
    }
    if this.as_ref().is_some_and(|this| this.link != record.link) {
        remarks.push(Remark::CutsLink);
    }

    let plan = Plan::new(now.settings, &record.settings);
    match &plan.kept {
        Kept::AsTheyAre => {}
        Kept::WrittenBack { lost } if lost.is_empty() => {}
        Kept::WrittenBack { lost } => remarks.push(Remark::Loses(lost.clone())),
        Kept::Misread(names) => remarks.push(Remark::Misreads(names.clone())),
        Kept::Unknown => remarks.push(Remark::UnknownSettings),
    }
    let by_cable = match other {
        _ if record.version < WRITES_OTHER => Some(ByCable::BuildIsTooOld),
        None => Some(ByCable::OtherIsSilent),
        Some(other) if other.version < LETS_OTHER => Some(ByCable::OtherIsTooOld),
        // it can't be told to put them back, as it isn't the one on USB
        _ if Plan::new(now.other_settings, &record.settings).kept != Kept::AsTheyAre => Some(ByCable::Settings),
        _ => None,
    };
    remarks.extend(by_cable.map(Remark::ByCable));

    let is_stopped = remarks.iter().any(Remark::stops);
    Checked { remarks, build: build.filter(|_| !is_stopped), plan }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::tests::keyboard_file;
    use crate::record;

    fn fields() -> Vec<Field> {
        let field = |name: &str, at, format| Field { name: name.into(), at, size: 2, block: 0, format };
        vec![field("magic", 0, 1), field("keymap", 2, 1)]
    }

    fn good() -> (Vec<u8>, Record, [Option<Build>; 2]) {
        let file = keyboard_file(3);
        let bytes = Image::read(&file, Chip::Keyboard).unwrap().bytes;
        let crc = wire::packet::crc32(&bytes[..700]);
        let record = Record { version: [5, 49, 0], size: 700, crc, link: 1, settings: fields(), remarks: vec![] };
        let half = |is_left| {
            Some(Build { version: [5, 48, 0], is_left, crc: Some(1), size: 700, link: 1, qmk: String::new() })
        };
        (file, record, [half(true), half(false)])
    }

    fn remarks(change: impl FnOnce(&mut Vec<u8>, &mut Record, &mut [Option<Build>; 2])) -> Vec<Remark> {
        let (mut file, mut record, mut builds) = good();
        change(&mut file, &mut record, &mut builds);
        let checked =
            check(&file, Some(&record), &Now { builds: &builds, settings: &fields(), other_settings: &fields() });
        let is_stopped = checked.remarks.iter().any(Remark::stops);
        assert_eq!(checked.build.is_none(), is_stopped, "{:?}", checked.remarks);
        checked.remarks
    }

    #[test]
    fn a_good_one_has_no_remarks() {
        let (file, record, builds) = good();
        let checked =
            check(&file, Some(&record), &Now { builds: &builds, settings: &fields(), other_settings: &fields() });
        assert_eq!((checked.remarks.len(), checked.build.as_ref().map(Vec::len)), (0, Some(700)));
        assert!(checked.is_by_link());
    }

    #[test]
    fn what_stops_it() {
        assert!(matches!(remarks(|file, _, _| file.truncate(9))[..], [Remark::NotForIt(_)]));
        assert_eq!(remarks(|file, _, _| file[40] ^= 1), [Remark::Changed]);
        assert_eq!(
            remarks(|_, record, _| record.settings[1].at = 9),
            [Remark::Misreads(vec!["keymap".into()]), Remark::ByCable(ByCable::Settings)]
        );
        let failed = |has_failed| record::Remark { check: "lint".into(), words: "no".into(), has_failed };
        assert!(remarks(|_, record, _| record.remarks = vec![failed(true)])[0].stops());
        assert!(!remarks(|_, record, _| record.remarks = vec![failed(false)])[0].stops());

        let (file, _, builds) = good();
        let checked = check(&file, None, &Now { builds: &builds, settings: &fields(), other_settings: &fields() });
        assert_eq!((checked.remarks, checked.build), (vec![Remark::NoRecord], None));
    }

    #[test]
    fn what_the_user_should_know() {
        let has = |builds: &mut [Option<Build>; 2], at: usize, crc| builds[at].as_mut().unwrap().crc = Some(crc);
        assert_eq!(
            remarks(|_, record, builds| {
                has(builds, 0, record.crc);
                has(builds, 1, record.crc);
            }),
            [Remark::IsOnIt]
        );
        assert_eq!(remarks(|_, record, builds| has(builds, 0, record.crc)), [], "the other half still needs it");
        assert_eq!(remarks(|_, record, _| record.link = 2), [Remark::CutsLink]);
        assert_eq!(remarks(|_, record, _| record.version = [5, 47, 9]), [Remark::IsOlder]);
        assert_eq!(remarks(|_, record, _| record.settings[0].format = 2), [Remark::ByCable(ByCable::Settings)]);
    }

    #[test]
    fn when_the_cable_has_to_be_moved() {
        let by_cable = |why| Remark::ByCable(why);
        assert_eq!(remarks(|_, _, builds| builds[1] = None), [by_cable(ByCable::OtherIsSilent)]);
        assert_eq!(
            remarks(|_, _, builds| builds[1].as_mut().unwrap().version = [5, 12, 9]),
            [by_cable(ByCable::OtherIsTooOld)]
        );
        assert_eq!(
            remarks(|_, record, _| record.version = [5, 13, 0]),
            [Remark::IsOlder, by_cable(ByCable::BuildIsTooOld)]
        );
    }
}
