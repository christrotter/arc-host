//! What the template's shortcuts are on Windows. The template is made for macOS, and a keyboard's own value for Windows
//! (`on`) comes before these. They count only for a keycode that's as the template has it: one with another meaning is
//! somebody's own, and stays what they made it.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::{Does, Keycode, Mod, Step, TapHold};

/// On macOS, and on Windows.
type Both = (Does, Does);

fn combo(mods: &[Mod], key: &str) -> Does {
    Does::Combo { mods: mods.into(), key: Keycode(key.into()) }
}

fn all() -> BTreeMap<&'static str, Both> {
    use Mod::{Cmd, Ctrl, Option as Alt, Shift};
    // Cmd is the Windows key there
    let mut all: BTreeMap<&str, Both> = [
        ("GDOCZMIN", &[Cmd, Alt][..], "KC_PPLS", &[Ctrl, Alt][..], "KC_PPLS"),
        ("GDOCZMOU", &[Cmd, Alt], "KC_PMNS", &[Ctrl, Alt], "KC_PMNS"),
        // by words
        ("KC_ALTARROW_L", &[Alt], "KC_LEFT", &[Ctrl], "KC_LEFT"),
        ("KC_ALTARROW_R", &[Alt], "KC_RIGHT", &[Ctrl], "KC_RIGHT"),
        ("KC_SFTALTARROW_L", &[Alt, Shift], "KC_LEFT", &[Ctrl, Shift], "KC_LEFT"),
        ("KC_SFTALTARROW_R", &[Alt, Shift], "KC_RIGHT", &[Ctrl, Shift], "KC_RIGHT"),
        // to the end of the line
        ("KC_SFTGUIARROW_L", &[Cmd, Shift], "KC_LEFT", &[Shift], "KC_HOME"),
        ("KC_SFTGUIARROW_R", &[Cmd, Shift], "KC_RIGHT", &[Shift], "KC_END"),
        ("KC_CHRMBACK", &[Cmd], "KC_LBRC", &[Alt], "KC_LEFT"),
        ("KC_CHRMFWD", &[Cmd], "KC_RBRC", &[Alt], "KC_RIGHT"),
        ("KC_TAB_L", &[Cmd, Alt], "KC_LEFT", &[Ctrl], "KC_PGUP"),
        ("KC_TAB_R", &[Cmd, Alt], "KC_RIGHT", &[Ctrl], "KC_PGDN"),
        // Windows Terminal's panes and tabs
        ("KC_ITRMPANE_L", &[Cmd, Shift], "KC_LEFT", &[Alt], "KC_LEFT"),
        ("KC_ITRMPANE_R", &[Cmd, Shift], "KC_RIGHT", &[Alt], "KC_RIGHT"),
        ("KC_ITRMSPCE_L", &[Cmd], "KC_LEFT", &[Ctrl, Shift], "KC_TAB"),
        ("KC_ITRMSPCE_R", &[Cmd], "KC_RIGHT", &[Ctrl], "KC_TAB"),
        ("KC_MACLOCK", &[Cmd, Ctrl], "KC_Q", &[Cmd], "KC_L"),
        ("KC_MACSHOT", &[Cmd, Shift], "KC_4", &[Cmd, Shift], "KC_S"),
        // virtual desktops
        ("KC_SPCLEFT", &[Ctrl], "KC_LEFT", &[Cmd, Ctrl], "KC_LEFT"),
        ("KC_SPCRGHT", &[Ctrl], "KC_RIGHT", &[Cmd, Ctrl], "KC_RIGHT"),
        ("MEET_HAND", &[Cmd, Ctrl], "KC_H", &[Ctrl, Alt], "KC_H"),
        ("MEET_MUTE", &[Cmd], "KC_D", &[Ctrl], "KC_D"),
        ("MEET_VID", &[Cmd], "KC_E", &[Ctrl], "KC_E"),
        ("ZOOM_MUTE", &[Shift, Cmd], "KC_COMM", &[Alt], "KC_A"),
        ("ZOOM_VID", &[Shift, Cmd], "KC_DOT", &[Alt], "KC_V"),
        ("ZOOM_IN", &[Cmd], "KC_PLUS", &[Ctrl], "KC_PLUS"),
        ("ZOOM_OUT", &[Cmd], "KC_MINUS", &[Ctrl], "KC_MINUS"),
        // Rectangle's that Windows can do by itself. It has none for thirds and sixths
        ("REC_50_LEFT", &[Ctrl, Alt], "KC_LEFT", &[Cmd], "KC_LEFT"),
        ("REC_50_RIGHT", &[Ctrl, Alt], "KC_RIGHT", &[Cmd], "KC_RIGHT"),
        ("REC_MAXIMIZE", &[Ctrl, Alt], "KC_ENTER", &[Cmd], "KC_UP"),
        ("REC_MINIMIZE", &[Cmd], "KC_M", &[Cmd], "KC_DOWN"),
    ]
    .into_iter()
    .map(|(name, mods, key, on_windows, its_key)| (name, (combo(mods, key), combo(on_windows, its_key))))
    .collect();
    // Spotlight, and Windows's search
    let taps = |key: &str| Does::Macro(vec![Step::Tap(Keycode(key.into()))]);
    all.insert("KC_FINDER", (taps("LGUI(KC_SPC)"), taps("LGUI(KC_S)")));
    let n = |hold: &str| {
        let (tap, hold) = (Some(Keycode("KC_N".into())), Some(Keycode(hold.into())));
        Does::TapHold(TapHold { tap, hold, ..TapHold::default() })
    };
    all.insert("HOLD_N", (n("LGUI(LSFT(KC_N))"), n("LCTL(LSFT(KC_N))")));
    all
}

/// What a keycode does on Windows, if it's one of the template's and does there what the template has.
pub fn on_windows(name: &str, does: &Does) -> Option<&'static Does> {
    static ALL: LazyLock<BTreeMap<&str, Both>> = LazyLock::new(all);
    let (on_macos, on_windows) = ALL.get(name)?;
    let is_same = match (does, on_macos) {
        // in whichever order
        (Does::Combo { mods, key }, Does::Combo { mods: theirs, key: its }) => {
            key == its && mods.len() == theirs.len() && theirs.iter().all(|one| mods.contains(one))
        }
        (one, other) => one == other,
    };
    is_same.then_some(on_windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_templates_own_change() {
        let back = combo(&[Mod::Cmd], "KC_LBRC");
        assert_eq!(on_windows("KC_CHRMBACK", &back), Some(&combo(&[Mod::Option], "KC_LEFT")));
        assert_eq!(on_windows("MY_BACK", &back), None, "it's somebody's own");
        assert_eq!(on_windows("KC_CHRMBACK", &combo(&[Mod::Cmd], "KC_L")), None, "somebody has changed it");
        let shot = combo(&[Mod::Shift, Mod::Cmd], "KC_4");
        assert_eq!(on_windows("KC_MACSHOT", &shot), Some(&combo(&[Mod::Cmd, Mod::Shift], "KC_S")));
        for (name, (_, does)) in all() {
            assert!(does.check(|_| false).is_ok(), "{name}");
        }
    }
}
