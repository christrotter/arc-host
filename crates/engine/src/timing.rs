use std::time::Duration;

/// How long things wait. A test has them all shorter.
#[derive(Clone, Debug)]
pub struct Timing {
    /// between two looks at what's plugged in
    pub look: Duration,
    pub heartbeat: Duration,
    /// the heartbeats stop if a part of the program has shown no sign of life for this long
    pub stuck: Duration,
    /// from the connection to the first time that's sent: the keyboard is still starting
    pub first_clock: Duration,
    /// for an answer, before asking again
    pub answer: Duration,
    /// for an answer about a file in all. The keyboard can be busy with its storage
    pub file_answer: Duration,
    /// from one file request to the next, so at most 500 a second. The keyboard still scans over 2,300 times a second
    /// then, and the old host never sent more (its telemetry, half a million seconds of it, 2026-12-24)
    pub file_pace: Duration,
    /// for a board to say that it has an app layer. Just after it's plugged in it can take longer
    pub push_answer: Duration,
    pub first_push_answer: Duration,
    /// for a keyboard's storage after its start, before it counts as missing. The firmware refuses everything about files
    /// until it has tested its chip, 5 to 7 s after it got power
    pub storage: Duration,
    /// between two looks at whether the board still has what it should
    pub check: Duration,
    /// before something that failed is tried again, twice as long each time
    pub retry: Duration,
    pub retry_at_most: Duration,
    /// how long a keyboard prints nothing before it's looked whether another program has its text. It prints every second
    pub console_quiet: Duration,
    /// between two looks whether that program has ended
    pub console_taken: Duration,
    /// how long a live edit can wait for its files to reach both halves before it counts as left behind
    pub left_behind: Duration,
    /// how long a keyboard that starts again is waited for
    pub restart: Duration,
    /// for the next word from a keyboard that writes its other half's firmware
    pub flash_news: Duration,
    /// for the other half to come back with it
    pub flash_back: Duration,
    /// for halves whose link has changed to hear each other all the same, before the cable has to be moved
    pub flash_meet: Duration,
    /// for a bootloader's drive, before the user is asked to start the bootloader
    pub flash_drive: Duration,
    /// for a half to come back with the firmware that was copied to it, and be ready
    pub flash_return: Duration,
    /// for what the user has to do by hand
    pub flash_by_hand: Duration,
}

impl Timing {
    /// All of it, this many times as fast, for tests. Answers get five times as long as that, for when the computer is
    /// busy, and the last word about a file twenty times.
    pub fn faster(by: u32) -> Timing {
        let (real, for_answers) = (Timing::default(), by.div_ceil(5));
        Timing {
            look: real.look / by,
            heartbeat: real.heartbeat / by,
            stuck: real.stuck / for_answers,
            first_clock: real.first_clock / by,
            answer: real.answer / for_answers,
            file_answer: real.file_answer / by.div_ceil(20),
            file_pace: real.file_pace / by,
            push_answer: real.push_answer / for_answers,
            first_push_answer: real.first_push_answer / for_answers,
            storage: real.storage / for_answers,
            check: real.check / by,
            retry: real.retry / by,
            retry_at_most: real.retry_at_most / by,
            console_quiet: real.console_quiet / by,
            console_taken: real.console_taken / by,
            left_behind: real.left_behind / by,
            restart: real.restart / for_answers,
            flash_news: real.flash_news / for_answers,
            flash_back: real.flash_back / for_answers,
            flash_meet: real.flash_meet / for_answers,
            flash_drive: real.flash_drive / for_answers,
            flash_return: real.flash_return / for_answers,
            flash_by_hand: real.flash_by_hand / for_answers,
        }
    }
}

impl Default for Timing {
    fn default() -> Timing {
        let ms = Duration::from_millis;
        Timing {
            look: ms(1000),
            heartbeat: ms(1000),
            stuck: ms(10_000),
            first_clock: ms(1500),
            answer: ms(300),
            file_answer: ms(3000),
            file_pace: ms(2),
            push_answer: ms(250),
            first_push_answer: ms(1000),
            storage: ms(10_000),
            check: ms(5000),
            retry: ms(1000),
            retry_at_most: ms(30_000),
            console_quiet: ms(2500),
            console_taken: ms(3000),
            left_behind: ms(60_000),
            restart: ms(15_000),
            flash_news: ms(30_000),
            flash_back: ms(30_000),
            flash_meet: ms(5000),
            flash_drive: ms(12_000),
            flash_return: ms(90_000),
            flash_by_hand: ms(600_000),
        }
    }
}
