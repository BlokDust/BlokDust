//! What the player is holding, so a newly loaded patch starts where the hands are.

const KEYS: usize = 128;
const LOWER_MASTER: usize = 0;
const UPPER_MASTER: usize = 15;
const ZONE_NUMBER: u8 = 6;
const BEND_RANGE_NUMBER: u8 = 0;

#[derive(Clone, Copy, Debug)]
struct Key {
    /// 0: not held.
    velocity: u8,
    /// Later presses have larger numbers.
    pressed: u32,
    pressure: Option<u8>,
}

#[derive(Clone, Copy, Debug)]
struct Channel {
    keys: [Key; KEYS],
    /// LSB, then MSB.
    bend: [u8; 2],
    pressure: Option<u8>,
    slide: Option<u8>,
    rpn_msb: u8,
    rpn_lsb: u8,
    bend_range: u8,
    /// `bend_range` was set while the channel was a zone's master.
    master_range: bool,
    /// When the range was set; 0 when none still counts.
    range_order: u32,
}

impl Channel {
    fn new() -> Self {
        Self {
            keys: [Key { velocity: 0, pressed: 0, pressure: None }; KEYS],
            bend: [0, 64],
            pressure: None,
            slide: None,
            rpn_msb: 127,
            rpn_lsb: 127,
            bend_range: 0,
            master_range: false,
            range_order: 0,
        }
    }

    fn holding(&self) -> bool {
        self.keys.iter().any(|key| key.velocity > 0)
    }
}

#[derive(Clone, Debug)]
pub struct HeldMidi {
    channels: [Channel; 16],
    /// Members of the lower and upper zones, as the parser counts them.
    lower: u8,
    upper: u8,
    zoned: bool,
    messages: u32,
}

impl Default for HeldMidi {
    fn default() -> Self {
        Self { channels: [Channel::new(); 16], lower: 15, upper: 0, zoned: false, messages: 0 }
    }
}

fn select_rpn(channel: usize, number: u8, value: u8, out: &mut impl FnMut([u8; 3])) {
    let status = 0xB0 | channel as u8;
    out([status, 101, 0]);
    out([status, 100, number]);
    out([status, 6, value]);
}

impl HeldMidi {
    pub fn message(&mut self, [status, d1, d2]: [u8; 3]) {
        let ch = usize::from(status & 0x0F);
        let channel = &mut self.channels[ch];
        let key = usize::from(d1) % KEYS;
        match status & 0xF0 {
            0x90 if d2 > 0 => {
                self.messages += 1;
                channel.keys[key] = Key { velocity: d2, pressed: self.messages, pressure: None };
            }
            0x80 | 0x90 => {
                channel.keys[key].velocity = 0;
                channel.keys[key].pressure = None;
                if !channel.holding() {
                    channel.pressure = None;
                }
            }
            0xE0 => channel.bend = [d1, d2],
            0xD0 => {
                channel.pressure = Some(d1);
                for key in &mut channel.keys {
                    key.pressure = None;
                }
            }
            0xA0 if channel.keys[key].velocity > 0 => channel.keys[key].pressure = Some(d2),
            0xB0 => self.control(ch, d1, d2),
            _ => {}
        }
    }

    fn control(&mut self, ch: usize, control: u8, value: u8) {
        let master = self.is_master(ch);
        let channel = &mut self.channels[ch];
        match (control, channel.rpn_msb, channel.rpn_lsb) {
            (74, ..) => channel.slide = Some(value),
            (101, ..) => channel.rpn_msb = value,
            (100, ..) => channel.rpn_lsb = value,
            (6, 0, ZONE_NUMBER) if ch == LOWER_MASTER || ch == UPPER_MASTER => {
                self.configure_zone(ch, value.min(15));
            }
            (6, 0, BEND_RANGE_NUMBER) => {
                self.messages += 1;
                channel.bend_range = value;
                channel.master_range = master;
                channel.range_order = self.messages;
            }
            (123, ..) => {
                for key in &mut channel.keys {
                    key.velocity = 0;
                    key.pressure = None;
                }
            }
            _ => {}
        }
    }

    fn is_master(&self, ch: usize) -> bool {
        (ch == LOWER_MASTER && self.lower > 0) || (ch == UPPER_MASTER && self.upper > 0)
    }

    /// As the parser does: the other zone shrinks to fit, and the ranges this resets (its own
    /// master's, every member's, and a master's whose zone is gone) stop counting.
    fn configure_zone(&mut self, ch: usize, members: u8) {
        if ch == LOWER_MASTER {
            self.lower = members;
            self.upper = self.upper.min(15 - members);
        } else {
            self.upper = members;
            self.lower = self.lower.min(15 - members);
        }
        self.zoned = true;
        for other in 0..self.channels.len() {
            let keeps = other != ch && self.is_master(other) && self.channels[other].master_range;
            if !keeps {
                self.channels[other].range_order = 0;
            }
        }
    }

    /// The messages that bring a fresh parser to this state: zones, bend ranges in the order they
    /// arrived, each channel's controllers, then notes in the order pressed.
    pub fn replay(&self, out: &mut impl FnMut([u8; 3])) {
        if self.zoned {
            select_rpn(LOWER_MASTER, ZONE_NUMBER, self.lower, out);
            select_rpn(UPPER_MASTER, ZONE_NUMBER, self.upper, out);
        }
        let mut after = 0;
        while let Some((order, ch)) = self.next_range(after) {
            select_rpn(ch, BEND_RANGE_NUMBER, self.channels[ch].bend_range, out);
            after = order;
        }
        for ch in 0..self.channels.len() {
            self.replay_controllers(ch, out);
        }
        let mut after = 0;
        while let Some((order, ch, key)) = self.next_note(after) {
            let held = &self.channels[ch].keys[usize::from(key)];
            out([0x90 | ch as u8, key, held.velocity]);
            if let Some(pressure) = held.pressure {
                out([0xA0 | ch as u8, key, pressure]);
            }
            after = order;
        }
    }

    fn next_range(&self, after: u32) -> Option<(u32, usize)> {
        let orders = (0..).zip(&self.channels).map(|(ch, channel)| (channel.range_order, ch));
        orders.filter(|&(order, _)| order > after).min()
    }

    fn next_note(&self, after: u32) -> Option<(u32, usize, u8)> {
        let channels = self.channels.iter().enumerate();
        let notes = channels.flat_map(|(ch, channel)| {
            let keys = (0u8..).zip(&channel.keys).filter(|(_, held)| held.velocity > 0);
            keys.map(move |(key, held)| (held.pressed, ch, key))
        });
        notes.filter(|&(order, ..)| order > after).min()
    }

    fn replay_controllers(&self, ch: usize, out: &mut impl FnMut([u8; 3])) {
        let channel = &self.channels[ch];
        let controller = 0xB0 | ch as u8;
        let zone_master = self.zoned && (ch == LOWER_MASTER || ch == UPPER_MASTER);
        let selected = zone_master || channel.range_order > 0;
        if selected || channel.rpn_msb != 127 || channel.rpn_lsb != 127 {
            out([controller, 101, channel.rpn_msb]);
            out([controller, 100, channel.rpn_lsb]);
        }
        if channel.bend != [0, 64] {
            out([0xE0 | ch as u8, channel.bend[0], channel.bend[1]]);
        }
        if let Some(slide) = channel.slide {
            out([controller, 74, slide]);
        }
        if let Some(pressure) = channel.pressure {
            out([0xD0 | ch as u8, pressure, 0]);
        }
    }
}

#[cfg(test)]
mod tests;
