//! The pedals' share of a setup: what each of them does on each of the keyboard's layers. From firmware 2.0 they take a
//! layer at a time as the keyboard does, and before that all of them in one block. They keep it themselves, so they only
//! need another one when the setup changes, or another keyboard is in use.

use std::sync::Arc;
use std::time::Instant;

use model::Pedals;
use wire::ident::Feature;
use wire::layers;
use wire::packet::{Packet, Status};
use wire::pedals::{Info, Taken, ask_info, ask_keycode, begin, commit, crc_of, piece, read_info, read_taken};

use crate::desk::{Level, Shared, Stage, Tag};
use crate::keyboard::LAYER_FILES;
use crate::line::Line;
use crate::loaded::Loaded;
use crate::start::{Again, Trouble, ask_builds, halves, need, own_keycodes, too_old, while_it};
use crate::whole_layers::{has_layer, send_layer};

/// How often a block is sent before it waits for the next look.
const TRIES: u32 = 3;
/// The version of [`Feature::FirmwareInfo`] that can say which feet belong together: from 1.8.0.
const KNOWS_BOTH_FEET: u8 = 2;

pub struct Keeper<'a> {
    pub shared: &'a Shared,
    pub key: u64,
    pub line: &'a Line,
}

impl Keeper<'_> {
    /// Until the pedals are gone or the engine stops.
    pub fn run(self) {
        let mut again = Again::new(&self.shared.timing);
        while let Err(Trouble::Failed(why)) = self.work() {
            again.failed(self.shared, self.key, &why);
            if again.wait(self.shared, self.key, self.line).is_err() {
                return;
            }
        }
    }

    fn work(&self) -> Result<(), Trouble> {
        let ident = self.shared.greet(self.key, self.line)?;
        if ident.is_too_old() {
            return Err(too_old(&ident));
        }
        let takes_layers = ident.feature(Feature::Layers) >= LAYER_FILES;
        let (layout_id, ask) = match takes_layers {
            true => (self.layers_info()?.layout_id, layers::ask_keycode as fn(u8, u16) -> Packet),
            false => (self.info()?.layout_id, ask_keycode as _),
        };
        let keycodes = own_keycodes(self.line, self.shared.timing.answer, ask);
        let keycodes = while_it("ask for their keycodes", keycodes)?;
        let pedals = Arc::new(Pedals { layout_id, keycodes, takes_layers });
        // for the app layers and the app, while they're unplugged
        self.shared.keep(self.shared.store.remember(|remembered| remembered.pedals = Some((*pedals).clone())));
        self.shared.change(|desk| {
            if let Some(seat) = desk.seat(self.key) {
                seat.pedals = Some(pedals.clone());
                seat.stage = Stage::Ready;
            }
        });
        if ident.feature(Feature::FirmwareInfo) >= KNOWS_BOTH_FEET {
            let serial = self.shared.desk().seat(self.key).ok_or(Trouble::Gone)?.found.serial.clone();
            let halves = halves(self.line, self.shared.timing.answer, &serial, ident.is_left)?;
            self.shared.change(|desk| {
                if let Some(seat) = desk.seat(self.key) {
                    seat.halves = Some(halves);
                }
            });
        }
        let mut has = None;
        loop {
            let (loaded, is_check) = self.wait_for_setup(has.as_ref())?;
            if let Some(loaded) = &loaded {
                match takes_layers {
                    true => self.give_layers(loaded, &pedals, is_check)?,
                    false => self.give(loaded, &pedals, is_check)?,
                }
            }
            if is_check || has.is_none() {
                ask_builds(self.shared, self.key, self.line, &[])?;
            }
            has = Some((loaded, Instant::now() + self.shared.timing.check));
        }
    }

    /// The setup in use, once it's another one than before or it's time to look whether they still have it.
    fn wait_for_setup(
        &self,
        has: Option<&(Option<Arc<Loaded>>, Instant)>,
    ) -> Result<(Option<Arc<Loaded>>, bool), Trouble> {
        let mut desk = self.shared.desk();
        loop {
            self.line.works();
            if desk.is_closing || desk.seat(self.key).is_none() {
                return Err(Trouble::Gone);
            }
            let Some((before, next_check)) = has else { return Ok((desk.in_use.clone(), false)) };
            let is_same = match (before, &desk.in_use) {
                (Some(before), Some(now)) => Arc::ptr_eq(before, now),
                (before, now) => before.is_none() && now.is_none(),
            };
            let is_due = Instant::now() >= *next_check;
            if !is_same || is_due {
                return Ok((desk.in_use.clone(), is_same));
            }
            desk = self.shared.wait(desk, *next_check);
        }
    }

    fn info(&self) -> Result<Info, Trouble> {
        need(self.line, self.shared.timing.answer, ask_info(self.line.number())).map(|reply| read_info(&reply))
    }

    /// The same from firmware 2.0 on.
    fn layers_info(&self) -> Result<layers::Info, Trouble> {
        let ask = layers::ask_info(self.line.number());
        need(self.line, self.shared.timing.answer, ask).map(|reply| layers::read_info(&reply))
    }

    /// Gives them the layers that aren't as this setup has them.
    fn give_layers(&self, loaded: &Loaded, pedals: &Pedals, is_check: bool) -> Result<(), Trouble> {
        let info = self.layers_info()?;
        if info.layout_id != pedals.layout_id {
            return Err(Trouble::Failed("they have other firmware now".into()));
        }
        if info.status == Some(Status::SafeStart) {
            // that's what somebody wanted who held a pedal down while plugging them in. They take nothing until next time
            return Ok(());
        }
        let mut last = 0;
        for (layer, cells) in loaded.pedal_layers(pedals) {
            if has_layer(self.shared, self.line, layer, &cells)? {
                continue;
            }
            let name = &loaded.board.layers[layer as usize].name;
            if is_check {
                let text = format!("the pedals had something else on {name}, so they get theirs again");
                self.shared.log(None, Level::Info, &[Tag::Pedals], text);
            }
            if !send_layer(self.shared, self.line, &mut last, pedals.layout_id, layer, &cells)? {
                return Err(Trouble::Failed(format!("they didn't take what they do on {name}")));
            }
        }
        Ok(())
    }

    /// Sees to it that they have this setup's block.
    fn give(&self, loaded: &Loaded, pedals: &Pedals, is_check: bool) -> Result<(), Trouble> {
        let block = loaded.block(pedals);
        let has_it = |info: &Info| (info.crc, info.keyboard_layout_id) == (crc_of(&block), loaded.board.layout_id);
        for _ in 0..TRIES {
            let info = self.info()?;
            if info.layout_id != pedals.layout_id {
                return Err(Trouble::Failed("they have other firmware now".into()));
            }
            // while one's pressed down they keep the block they have, and take no other
            if has_it(&info) || info.is_waiting {
                return Ok(());
            }
            if is_check {
                self.shared.log(
                    None,
                    Level::Info,
                    &[Tag::Pedals],
                    "the pedals had another block, so they get theirs again",
                );
            }
            self.send(&block)?;
        }
        Err(Trouble::Failed("they don't keep what they're given".into()))
    }

    fn send(&self, block: &[u8]) -> Result<(), Trouble> {
        let ask = |request: Packet| need(self.line, self.shared.timing.answer, request).map(|reply| read_taken(&reply));
        let refused = |taken| Err(Trouble::Failed(format!("they didn't take their keys: {taken:?}")));
        match ask(begin(block, self.line.number()))? {
            Taken::Yes => {}
            // a pedal was pressed just now
            Taken::Busy => return Ok(()),
            taken => return refused(taken),
        }
        let mut from = 0;
        while let Some((packet, next)) = piece(block, from, self.line.number()) {
            from = match ask(packet)? {
                Taken::Yes => next,
                // it had this piece already, and its reply got lost
                Taken::From(at) if at as usize == next => next,
                taken => return refused(taken),
            };
        }
        // only asked once: a second time there's nothing to commit any more, and the caller looks anyway
        let id = self.line.number();
        self.line.ask(&[commit(id)], self.shared.timing.answer, move |reply| {
            (reply[2..6] == commit(id)[2..6]).then_some(())
        })?;
        Ok(())
    }
}
