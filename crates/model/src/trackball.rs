/// A layer's trackball settings. What it leaves out comes from the layer below, then from the keyboard's own settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trackball {
    pub right: Ball,
    pub left: Ball,
    pub automouse: Automouse,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ball {
    pub mode: Option<BallMode>,
    /// its speed as a pointer, 100-12,000 in steps of 100. Without the next one it's for scrolling too
    pub cpi: Option<u32>,
    /// its speed while it scrolls, from firmware 6.15
    pub scroll_cpi: Option<u32>,
    /// how far the ball turns for one scroll step, 1-64
    pub divisor: Option<u32>,
    pub invert_x: Option<bool>,
    pub invert_y: Option<bool>,
    pub swap_xy: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BallMode {
    Pointer,
    Scroll,
    Off,
}

/// The mouse layer coming on by itself when a ball moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Automouse {
    pub on: Option<bool>,
    /// 100-10,000 ms
    pub timeout: Option<u32>,
}

impl BallMode {
    pub const ALL: [(&'static str, BallMode); 3] =
        [("pointer", BallMode::Pointer), ("scroll", BallMode::Scroll), ("off", BallMode::Off)];
}

/// The settings as the keyboard has them: the right ball's six, the left's six, the automouse's two, then each ball's speed
/// for scrolling.
pub type TrackballNumbers = [Option<u16>; 16];
/// Those that firmware before 6.15 has.
pub const TRACKBALL_BEFORE_SCROLL: usize = 14;

impl Trackball {
    pub fn numbers(&self) -> Result<TrackballNumbers, String> {
        let mut out = [None; 16];
        for (side, ball) in [("right", &self.right), ("left", &self.left)].into_iter().enumerate() {
            let (name, Ball { mode, cpi, scroll_cpi, divisor, invert_x, invert_y, swap_xy }) = ball;
            let speed = |cpi: Option<u32>, field| {
                if cpi.is_some_and(|n| n % 100 != 0) {
                    return Err(format!("{name} {field}: goes in steps of 100"));
                }
                Ok(within(cpi, 100, 12_000, name, field)?.map(|n| n / 100))
            };
            out[side * 6..side * 6 + 6].copy_from_slice(&[
                mode.map(|m| m as u16),
                speed(*cpi, "cpi")?,
                within(*divisor, 1, 64, name, "divisor")?,
                invert_x.map(u16::from),
                invert_y.map(u16::from),
                swap_xy.map(u16::from),
            ]);
            out[TRACKBALL_BEFORE_SCROLL + side] = speed(*scroll_cpi, "scrollCpi")?;
        }
        let Automouse { on, timeout } = &self.automouse;
        out[12] = on.map(u16::from);
        out[13] = within(*timeout, 100, 10_000, "automouse", "timeout")?;
        Ok(out)
    }
}

fn within(value: Option<u32>, low: u32, high: u32, part: &str, field: &str) -> Result<Option<u16>, String> {
    match value {
        Some(n) if !(low..=high).contains(&n) => Err(format!("{part} {field}: {n} isn't {low}-{high}")),
        other => Ok(other.map(|n| n as u16)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_the_keyboards_order() {
        assert_eq!(Trackball::default().numbers(), Ok([None; 16]));
        let all = Trackball {
            right: Ball { mode: Some(BallMode::Scroll), cpi: Some(1600), divisor: Some(64), ..Default::default() },
            left: Ball {
                mode: Some(BallMode::Off),
                scroll_cpi: Some(300),
                swap_xy: Some(true),
                invert_y: Some(false),
                ..Default::default()
            },
            automouse: Automouse { on: Some(false), timeout: Some(650) },
        };
        let n = |v| Some(v);
        assert_eq!(
            all.numbers(),
            Ok([n(1), n(16), n(64), None, None, None, n(2), None, None, None, n(0), n(1), n(0), n(650), None, n(3)])
        );
    }

    #[test]
    fn out_of_range() {
        let right = |ball| Trackball { right: ball, ..Default::default() }.numbers().unwrap_err();
        assert_eq!(right(Ball { cpi: Some(1650), ..Default::default() }), "right cpi: goes in steps of 100");
        assert_eq!(right(Ball { scroll_cpi: Some(50), ..Default::default() }), "right scrollCpi: goes in steps of 100");
        assert_eq!(right(Ball { divisor: Some(65), ..Default::default() }), "right divisor: 65 isn't 1-64");
    }
}
