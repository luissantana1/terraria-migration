//! `Chest.UpdateChestFrames` for the window: how far the lids of the chests stand open. The chest the player has open rises, a chest an item flies into
//! opens for it, all others fall shut. It is only for the look; the game keeps its own count and does not send it.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Lid {
    /// `frameCounter`, `eatingAnimationTime`, `frame`.
    counter: i32,
    eating: i32,
    frame: i32,
}

/// By the chest's top left tile; one that is shut is not in it.
#[derive(Debug, Default)]
pub struct ChestLids(HashMap<(i32, i32), Lid>);

impl ChestLids {
    /// `Chest.AskForChestToEatItem`.
    pub fn eat(&mut self, chest: (i32, i32), time: i32) {
        let l = self.0.entry(chest).or_default();
        l.eating = l.eating.max(time);
    }

    /// One tick, with the chest the player has open. Gives the chests that swallow an item now (sound 7).
    pub fn tick(&mut self, open: Option<(i32, i32)>) -> Vec<(i32, i32)> {
        if let Some(at) = open {
            self.0.entry(at).or_default();
        }
        let mut swallow = vec![];
        self.0.retain(|at, l| {
            l.counter += if Some(*at) == open { 1 } else { -1 };
            if l.eating == 9 && l.frame == 1 {
                swallow.push(*at);
            }
            l.eating = (l.eating - 1).max(0);
            l.counter = l.counter.max(l.eating).clamp(0, 10);
            l.frame = match l.counter {
                0 => 0,
                10 => 2,
                _ => 1,
            };
            l.counter > 0
        });
        swallow
    }

    pub fn show(&self, to: &mut HashMap<(i32, i32), i32>) {
        to.clear();
        to.extend(self.0.iter().map(|(at, l)| (*at, l.frame)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lid_rises_falls_and_opens_for_an_item() {
        let mut c = ChestLids::default();
        let at = (5, 7);
        let frame = |c: &ChestLids| {
            let mut m = HashMap::new();
            c.show(&mut m);
            m.get(&at).copied().unwrap_or(0)
        };
        let up: Vec<i32> = (0..12).map(|_| { c.tick(Some(at)); frame(&c) }).collect();
        assert_eq!(up, [1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2]);
        let down: Vec<i32> = (0..11).map(|_| { c.tick(None); frame(&c) }).collect();
        assert_eq!(down, [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0]);
        c.eat(at, 20);
        let sounds: Vec<usize> = (0..25).map(|_| c.tick(None).len()).collect();
        assert_eq!(sounds.iter().sum::<usize>(), 1, "one gulp");
        assert_eq!(frame(&c), 0);
    }
}
