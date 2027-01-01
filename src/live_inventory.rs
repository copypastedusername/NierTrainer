use std::time::Instant;

use crate::game::Trainer;
use crate::inventory::InventoryView;

pub struct LiveInventory {
    data: Vec<u8>,
    ok: bool,
    dirty: bool,
    batching: bool,
    batch_min: usize,
    batch_max: usize,
    last_refresh: Option<Instant>,
}

impl Default for LiveInventory {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveInventory {
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            ok: false,
            dirty: true,
            batching: false,
            batch_min: usize::MAX,
            batch_max: 0,
            last_refresh: None,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn reset(&mut self) {
        self.data.clear();
        self.ok = false;
        self.dirty = true;
        self.batching = false;
        self.batch_min = usize::MAX;
        self.batch_max = 0;
        self.last_refresh = None;
    }

    pub fn ok(&self) -> bool {
        self.ok
    }

    pub fn sync(&mut self, trainer: &Trainer, interval_sec: f64) -> bool {
        if !self.dirty && self.ok {
            if let Some(prev) = self.last_refresh {
                if prev.elapsed().as_secs_f64() < interval_sec {
                    return true;
                }
            }
        }
        self.ok = trainer.read_inventory_block(&mut self.data);
        self.dirty = !self.ok;
        self.last_refresh = Some(Instant::now());
        self.ok
    }

    pub fn refresh(&mut self, trainer: &Trainer) -> bool {
        self.dirty = true;
        self.sync(trainer, 0.0)
    }

    pub fn view<'a>(&'a mut self, trainer: &'a mut Trainer) -> LiveInventoryView<'a> {
        LiveInventoryView {
            live: self,
            trainer,
        }
    }

    pub fn begin_batch(&mut self) {
        self.batching = true;
        self.batch_min = usize::MAX;
        self.batch_max = 0;
    }

    pub fn end_batch(&mut self, trainer: &mut Trainer) -> bool {
        self.batching = false;
        if self.batch_min >= self.batch_max || self.batch_max > self.data.len() {
            self.batch_min = usize::MAX;
            self.batch_max = 0;
            return true;
        }
        let off = self.batch_min;
        let len = self.batch_max - self.batch_min;
        self.batch_min = usize::MAX;
        self.batch_max = 0;
        let ok = trainer.write_inventory_bytes(off, &self.data[off..off + len]);
        self.dirty = true;
        ok
    }
}

pub struct LiveInventoryView<'a> {
    live: &'a mut LiveInventory,
    trainer: &'a mut Trainer,
}

impl<'a> InventoryView for LiveInventoryView<'a> {
    fn i32_at(&self, at: usize) -> i32 {
        if at + 4 <= self.live.data.len() {
            i32::from_le_bytes(self.live.data[at..at + 4].try_into().unwrap())
        } else {
            -1
        }
    }

    fn put(&mut self, at: usize, bytes: &[u8]) {
        if at + bytes.len() > self.live.data.len() {
            return;
        }
        if self.live.batching {
            self.live.data[at..at + bytes.len()].copy_from_slice(bytes);
            self.live.batch_min = self.live.batch_min.min(at);
            self.live.batch_max = self.live.batch_max.max(at + bytes.len());
            return;
        }
        if !self.trainer.write_inventory_bytes(at, bytes) {
            return;
        }
        self.live.data[at..at + bytes.len()].copy_from_slice(bytes);
        self.live.dirty = true;
    }
}
