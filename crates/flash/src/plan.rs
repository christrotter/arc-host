//! What a flash does to a half's own settings, by the firmware's list of where each one is (`settings_schema.c`). They
//! aren't in the part that's written. But the new firmware can reset them when it starts, or read them in another way.

use wire::firmware::Field;

const QMK_VERSION: &str = "magic";
const USER_VERSION: &str = "user_version";
const USER_BLOCK: u8 = 2;

/// The firmware writes these itself, or nobody does.
fn is_the_firmwares(field: &Field) -> bool {
    field.name == QMK_VERSION || field.name == USER_VERSION || field.format == 0
}

fn range(field: &Field) -> std::ops::Range<usize> {
    let at = usize::from(field.at);
    at..at + usize::from(field.size)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// they stay where they are
    AsTheyAre,
    /// the firmware resets them, and then they're written back. These can't be, as they mean something else now
    WrittenBack { lost: Vec<String> },
    /// the new firmware would take these for something else, so it can't go on
    Misread(Vec<String>),
    /// the old firmware or the new one doesn't say where they are
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub kept: Kept,
    /// the settings that a half should have after it: where they were, and where they'll be
    moves: Vec<(Field, Field)>,
}

impl Plan {
    pub fn new(old: &[Field], new: &[Field]) -> Plan {
        if old.is_empty() || new.is_empty() {
            return Plan { kept: Kept::Unknown, moves: vec![] };
        }
        let in_old = |name: &str| old.iter().find(|field| field.name == name);
        let format_of =
            |all: &[Field], name: &str| all.iter().find(|field| field.name == name).map(|field| field.format);
        let resets_all = format_of(old, QMK_VERSION) != format_of(new, QMK_VERSION);
        let resets_user = resets_all || format_of(old, USER_VERSION) != format_of(new, USER_VERSION);

        let (mut moves, mut lost, mut misread) = (vec![], vec![], vec![]);
        for field in new.iter().filter(|field| !is_the_firmwares(field)) {
            // one that's new has what's built in
            let Some(was) = in_old(&field.name) else { continue };
            let is_reset = if field.block == USER_BLOCK { resets_user } else { resets_all };
            let means_the_same = (was.size, was.format) == (field.size, field.format);
            match (is_reset, means_the_same) {
                (true, false) => lost.push(field.name.clone()),
                (false, _) if !means_the_same || was.at != field.at => misread.push(field.name.clone()),
                _ => moves.push((was.clone(), field.clone())),
            }
        }
        let kept = if !misread.is_empty() {
            Kept::Misread(misread)
        } else if resets_user {
            Kept::WrittenBack { lost }
        } else {
            Kept::AsTheyAre
        };
        Plan { kept, moves }
    }

    /// Where each setting should be after the flash and its bytes, from all of the memory before it.
    pub fn expected<'a>(&'a self, before: &'a [u8]) -> impl Iterator<Item = (&'a Field, &'a [u8])> {
        self.moves.iter().filter_map(|(was, is)| Some((is, before.get(range(was))?)))
    }

    /// The settings that aren't what they should be after the flash.
    pub fn wrong(&self, before: &[u8], now: &[u8]) -> Vec<String> {
        let is_wrong = |(field, bytes): &(&Field, &[u8])| now.get(range(field)) != Some(*bytes);
        self.expected(before).filter(is_wrong).map(|(field, _)| field.name.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, at: u16, size: u8, block: u8, format: u32) -> Field {
        Field { name: name.into(), at, size, block, format }
    }

    fn fields() -> Vec<Field> {
        vec![
            field(QMK_VERSION, 0, 2, 0, 0xFEE3),
            field("rgb", 2, 2, 0, 7),
            field("cpi", 4, 1, 1, 1),
            field("spare", 5, 1, 1, 0),
            field(USER_VERSION, 6, 2, 2, 1),
            field("haptic", 8, 2, 2, 1),
        ]
    }

    const BEFORE: [u8; 10] = [0xE3, 0xFE, 1, 2, 16, 0, 1, 0, 3, 4];

    #[test]
    fn nothing_changed() {
        let plan = Plan::new(&fields(), &fields());
        assert_eq!(plan.kept, Kept::AsTheyAre);
        let names: Vec<_> = plan.expected(&BEFORE).map(|(field, _)| field.name.as_str()).collect();
        assert_eq!(names, ["rgb", "cpi", "haptic"], "not the versions, nor what nobody uses");
        assert!(plan.wrong(&BEFORE, &BEFORE).is_empty());
        let mut now = BEFORE;
        (now[0], now[5], now[9]) = (0, 9, 9);
        assert_eq!(plan.wrong(&BEFORE, &now), ["haptic"]);
        assert_eq!(plan.wrong(&BEFORE, &now[..9]), ["haptic"], "a shorter memory hasn't got it");
    }

    #[test]
    fn a_reset_is_put_right_by_name() {
        let mut new = fields();
        new[4].format = 2;
        (new[5].at, new[1].at) = (10, 2);
        let plan = Plan::new(&fields(), &new);
        assert_eq!(plan.kept, Kept::WrittenBack { lost: vec![] });
        let haptic = plan.expected(&BEFORE).find(|(field, _)| field.name == "haptic").unwrap();
        assert_eq!((haptic.0.at, haptic.1), (10, &[3, 4][..]));

        new[0].format = 1;
        new[1].format = 8;
        assert_eq!(Plan::new(&fields(), &new).kept, Kept::WrittenBack { lost: vec!["rgb".into()] });
    }

    #[test]
    fn a_change_without_a_reset_stops_it() {
        let (moved, bigger, another) = (
            |field: &mut Field| field.at += 1,
            |field: &mut Field| field.size += 1,
            |field: &mut Field| field.format += 1,
        );
        let changes: [fn(&mut Field); 3] = [moved, bigger, another];
        for change in changes {
            let mut new = fields();
            change(&mut new[2]);
            assert_eq!(Plan::new(&fields(), &new).kept, Kept::Misread(vec!["cpi".into()]));
        }
        // the user's version doesn't reset the keyboard's own
        let mut new = fields();
        (new[2].at, new[4].format) = (12, 2);
        assert_eq!(Plan::new(&fields(), &new).kept, Kept::Misread(vec!["cpi".into()]));
    }

    #[test]
    fn a_new_setting_and_unknown_ones() {
        let mut new = fields();
        new.push(field("later", 10, 1, 2, 1));
        assert_eq!(Plan::new(&fields(), &new).kept, Kept::AsTheyAre);
        assert_eq!(Plan::new(&[], &fields()).kept, Kept::Unknown);
        assert_eq!(Plan::new(&fields(), &[]).kept, Kept::Unknown);
    }
}
