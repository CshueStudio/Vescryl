// SPDX-License-Identifier: MPL-2.0
// Sample one complete frame in sixteen. Check availability before consuming
// old queries. Drain the last samples only after the measured interval ends.
use super::*;
const PASSES: [&str; 20] = [
    "prepare",
    "shadow_static",
    "shadow_restore",
    "shadow_dynamic",
    "sky",
    "terrain_near",
    "occlusion",
    "terrain_far",
    "models",
    "mc_depth",
    "deferred1",
    "water",
    "translucent_models",
    "composite",
    "composite1",
    "composite4",
    "composite5",
    "composite6",
    "composite7",
    "final",
];
const LEN: usize = PASSES.len() + 1;
const BANKS: usize = 8;
struct Bank {
    ids: Vec<gl::Query>,
    valid: bool,
}
pub struct Timers {
    banks: Vec<Bank>,
    active: Option<usize>,
    frame: usize,
    next: usize,
    marks: usize,
    pub samples: u64,
    sums: [u64; LEN - 1],
    max: [u64; LEN - 1],
}
impl Timers {
    pub unsafe fn new(g: &Context) -> Res<Self> {
        let mut banks = vec![];
        for _ in 0..BANKS {
            let mut ids = vec![];
            for _ in 0..LEN {
                ids.push(g.create_query()?);
            }
            banks.push(Bank { ids, valid: false });
        }
        Ok(Self {
            banks,
            frame: 0,
            next: 0,
            active: None,
            marks: 0,
            samples: 0,
            sums: [0; LEN - 1],
            max: [0; LEN - 1],
        })
    }
    pub fn reset(&mut self) {
        for bank in &mut self.banks {
            bank.valid = false;
        }
        self.frame = 0;
        self.samples = 0;
        self.sums.fill(0);
        self.max.fill(0);
    }
    unsafe fn collect(&mut self, g: &Context, slot: usize, finish: bool) -> bool {
        let bank = &mut self.banks[slot];
        if !bank.valid {
            return true;
        }
        if !finish && g.get_query_parameter_u32(bank.ids[LEN - 1], gl::QUERY_RESULT_AVAILABLE) == 0
        {
            return false;
        }
        let mut prev = 0u64;
        for (i, &id) in bank.ids.iter().enumerate() {
            let mut t = 0u64;
            g.get_query_parameter_u64_with_offset(
                id,
                gl::QUERY_RESULT,
                (&mut t as *mut u64) as usize,
            );
            if i > 0 {
                let d = t.saturating_sub(prev);
                self.sums[i - 1] += d;
                self.max[i - 1] = self.max[i - 1].max(d);
            }
            prev = t;
        }
        bank.valid = false;
        self.samples += 1;
        true
    }
    pub unsafe fn start(&mut self, g: &Context) {
        self.frame += 1;
        if self.frame % 16 != 1 || !self.collect(g, self.next, false) {
            return;
        }
        self.active = Some(self.next);
        self.marks = 0;
        self.next = (self.next + 1) % BANKS;
        self.mark(g);
    }
    pub unsafe fn mark(&mut self, g: &Context) {
        if let Some(slot) = self.active {
            g.query_counter(self.banks[slot].ids[self.marks], gl::TIMESTAMP);
            self.marks += 1;
        }
    }
    pub fn end(&mut self) {
        if let Some(slot) = self.active.take() {
            assert_eq!(self.marks, LEN);
            self.banks[slot].valid = true;
        }
    }
    pub unsafe fn report(&mut self, g: &Context) {
        for slot in 0..BANKS {
            self.collect(g, slot, true);
        }
        for (i, stage) in PASSES.iter().enumerate() {
            println!(
                "LAB v9_pass stage={stage} samples={} total_ns={} max_ns={}",
                self.samples, self.sums[i], self.max[i]
            );
        }
    }
    pub unsafe fn delete(self, g: &Context) {
        for bank in self.banks {
            for id in bank.ids {
                g.delete_query(id);
            }
        }
    }
}
