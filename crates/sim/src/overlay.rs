//! What a pretend keyboard has over its built-in layers, as its `layers_overlay.c` keeps it: `layers.bin`, and the live
//! edits that no file has yet.

use model::{Board, Lookup};
use wire::layers_bin::{Cell, LayersBin, read_keycodes};
use wire::memory::Memory;
use wire::packet::{Packet, Status, u32_at};

const MAX_BATCHES: usize = 4;
const MAX_CELLS: usize = 64;
const KEY: u8 = 1;
const ENCODER: u8 = 4;

// how a live edit went
const FULL: u8 = 1;
const BAD: u8 = 2;
const REFUSED: u8 = 3;
const OTHER_FIRMWARE: u8 = 4;

/// One save's changed cells.
#[derive(Clone, Debug)]
struct Batch {
    number: u8,
    to: u32,
    from: u32,
    cells: Vec<Option<Cell>>,
    /// it's one that's held already, sent again: only its end is answered
    is_repeat: bool,
    is_shown: bool,
    is_done: bool,
    other_half_is_done: bool,
}

pub struct Overlay {
    built_in: Memory,
    /// the layers as they are now
    pub shown: Memory,
    /// the crc of the `layers.json` that the file in use was made from
    pub in_use: Option<u32>,
    status: Status,
    /// loaded, and waiting for no key to be down
    pending: Option<Result<LayersBin, Status>>,
    batches: Vec<Batch>,
    staging: Option<Batch>,
    cells: u16,
    behaviours: u8,
}

/// What `layers.bin` is checked against.
pub struct Files<'a> {
    pub layers_bin: Option<&'a [u8]>,
    /// the crcs of `layers.json` and of the factory's
    pub layers: Option<u32>,
    pub factory: u32,
}

impl Overlay {
    pub fn new(factory: &Lookup) -> Overlay {
        let built_in = Memory::built_in(factory);
        let behaviours = factory.behaviours.len() as u8;
        let shown = built_in.clone();
        Overlay {
            built_in,
            shown,
            in_use: None,
            status: Status::None,
            pending: None,
            batches: vec![],
            staging: None,
            cells: 0,
            behaviours,
        }
    }

    fn check(&self, files: &Files, board: &Board) -> Result<LayersBin, Status> {
        let bytes = files.layers_bin.ok_or(Status::None)?;
        // the firmware looks at the numbers in its header before anything else
        if bytes.len() < 28 || !bytes.starts_with(b"ALAY\x04") {
            return Err(Status::Damaged);
        }
        if u32_at(bytes, 8) != board.layout_id || u32_at(bytes, 20) != files.factory {
            return Err(Status::OtherFirmware);
        }
        if files.layers != Some(u32_at(bytes, 16)) {
            return Err(Status::Stale);
        }
        let file = LayersBin::read(bytes).map_err(|_| Status::Damaged)?;
        let mut memory = self.built_in.clone();
        memory.take(&file.cells, board).map_err(|_| Status::Damaged)?;
        read_keycodes(&file.keycodes, self.behaviours).map_err(|_| Status::Damaged)?;
        if !memory.has_way_out(board) && self.built_in.has_way_out(board) {
            return Err(Status::Refused);
        }
        Ok(file)
    }

    /// `layers.bin` or `layers.json` changed, or the storage was just mounted.
    pub fn load(&mut self, files: &Files, board: &Board) {
        self.pending = Some(self.check(files, board));
    }

    /// Takes what's waiting, now that no key is down.
    pub fn settle(&mut self, board: &Board) {
        if let Some(loaded) = self.pending.take() {
            self.swap(loaded, board);
        }
        for batch in self.batches.iter_mut().filter(|batch| !batch.is_shown) {
            let cells: Vec<_> = batch.cells.iter().flatten().copied().collect();
            self.shown.take(&cells, board).expect("they were checked");
            batch.is_shown = true;
        }
    }

    fn swap(&mut self, loaded: Result<LayersBin, Status>, board: &Board) {
        self.status = *loaded.as_ref().err().unwrap_or(&Status::Applied);
        if self.status == Status::Stale && self.in_use.is_some() {
            return; // the one in use stays until the other file is here too
        }
        self.shown = self.built_in.clone();
        self.in_use = None;
        self.cells = 0;
        if let Ok(file) = loaded {
            self.shown.take(&file.cells, board).expect("they were checked");
            self.in_use = Some(file.from);
            self.cells = file.cells.len() as u16;
            self.applied(file.from);
        }
        if self.status == Status::None {
            self.batches.clear();
        }
        self.batches.iter_mut().for_each(|batch| batch.is_shown = false);
    }

    /// A file made from this `layers.json` is in use now: the edits that it has are done.
    fn applied(&mut self, crc: u32) {
        if let Some(newest) = self.batches.iter().rposition(|batch| batch.to == crc) {
            self.batches[..=newest].iter_mut().for_each(|batch| batch.is_done = true);
            self.drop_done();
        } else if !self.batches.iter().any(|batch| batch.from == crc) {
            self.batches.clear();
        }
    }

    /// The other half has a file made from this one in use.
    pub fn other_half_has(&mut self, crc: u32) {
        if let Some(newest) = self.batches.iter().rposition(|batch| batch.to == crc) {
            self.batches[..=newest].iter_mut().for_each(|batch| batch.other_half_is_done = true);
            self.drop_done();
        }
    }

    fn drop_done(&mut self) {
        let is_done = |batch: &&Batch| batch.is_done && batch.other_half_is_done;
        let done = self.batches.iter().take_while(is_done).count();
        self.batches.drain(..done);
    }

    fn held(&self) -> usize {
        self.batches.iter().map(|batch| batch.cells.len()).sum()
    }

    pub fn begin(&mut self, request: &Packet, board: &Board) -> u8 {
        let [to, from, layout_id] = [7, 11, 15].map(|at| u32_at(request, at));
        let (number, count) = (request[6], request[19] as usize);
        self.staging = None;
        if layout_id != board.layout_id {
            return OTHER_FIRMWARE;
        }
        if number == 0 || count == 0 {
            return BAD;
        }
        let is_repeat = self.batches.iter().any(|batch| batch.number == number && batch.to == to);
        if !is_repeat {
            while !self.batches.is_empty()
                && (self.batches.len() == MAX_BATCHES || self.held() + count > MAX_CELLS)
                && self.batches[0].is_done
            {
                self.batches.remove(0);
            }
            if self.batches.len() == MAX_BATCHES || self.held() + count > MAX_CELLS {
                return FULL;
            }
        }
        let cells = vec![None; if is_repeat { 0 } else { count }];
        let (is_shown, is_done, other_half_is_done) = (false, false, false);
        self.staging = Some(Batch { number, to, from, cells, is_repeat, is_shown, is_done, other_half_is_done });
        0
    }

    pub fn entries(&mut self, request: &Packet) {
        let Some(staging) = self.staging.as_mut().filter(|staging| staging.number == request[6]) else { return };
        let cells = request[8..].as_chunks::<6>().0.iter().take(4);
        for (cell, at) in cells.zip(request[7] as usize..) {
            if let Some(place) = staging.cells.get_mut(at) {
                *place = Some(*cell);
            }
        }
    }

    pub fn commit(&mut self, request: &Packet, board: &Board) -> u8 {
        let Some(mut staging) = self.staging.take_if(|staging| staging.number == request[6]) else { return BAD };
        if staging.is_repeat {
            return 0;
        }
        let Some(cells) = staging.cells.iter().copied().collect::<Option<Vec<Cell>>>() else {
            self.staging = Some(staging); // it stays open for the rest
            return BAD;
        };
        let mut after = self.shown.clone();
        self.batches.iter().filter(|batch| !batch.is_shown).for_each(|batch| {
            let cells: Vec<_> = batch.cells.iter().flatten().copied().collect();
            after.take(&cells, board).expect("they were checked");
        });
        if after.take(&cells, board).is_err() {
            return BAD;
        }
        let has_keys = cells.iter().any(|cell| cell[1] == KEY);
        if has_keys && !after.has_way_out(board) && self.built_in.has_way_out(board) {
            return REFUSED;
        }
        staging.is_done = self.in_use == Some(staging.to);
        staging.other_half_is_done = !cells.iter().any(|cell| !matches!(cell[1], KEY | ENCODER));
        self.batches.push(staging);
        0
    }

    /// The reply to INFO, from its seventh byte on.
    pub fn info(&self, board: &Board) -> Vec<u8> {
        let status = if matches!(self.pending, Some(Ok(_))) { Status::Pending } else { self.status };
        let last = self.batches.last().map_or(0, |batch| batch.number);
        let mut out = vec![status as u8];
        out.extend(board.layout_id.to_be_bytes());
        out.push(board.layers.len() as u8);
        out.extend(self.cells.to_be_bytes());
        out.extend([self.batches.len() as u8, last]);
        out.extend(self.in_use.unwrap_or(0).to_be_bytes());
        out
    }

    pub fn live_edits(&self) -> usize {
        self.batches.len()
    }
}
