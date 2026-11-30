//! Which ghosts to print: each eyes, mouth and texture as often as the
//! rest of its kind, paired at random, but no two ghosts with the same two
//! of them. Drawn again with the same seed, they're the same ghosts: and
//! the same as Python's `random` draws, whose shuffles these are.

use std::collections::HashSet;

use super::face::{EYES, MOUTHS};
use super::sheet::{Style, TEXTURES};

/// Python's random numbers: a Mersenne Twister, seeded with a whole number
/// as `random.Random(seed)` is.
struct Random {
    state: [u32; 624],
    next: usize,
}

impl Random {
    fn new(seed: u32) -> Self {
        let mut state = [0u32; 624];
        state[0] = 19_650_218;
        for i in 1..624 {
            let last = state[i - 1];
            state[i] = 1_812_433_253u32
                .wrapping_mul(last ^ (last >> 30))
                .wrapping_add(i as u32);
        }
        // By a key of the one number.
        let mut i = 1;
        for _ in 0..624 {
            let last = state[i - 1];
            state[i] =
                (state[i] ^ (last ^ (last >> 30)).wrapping_mul(1_664_525)).wrapping_add(seed);
            i += 1;
            if i >= 624 {
                state[0] = state[623];
                i = 1;
            }
        }
        for _ in 0..623 {
            let last = state[i - 1];
            state[i] = (state[i] ^ (last ^ (last >> 30)).wrapping_mul(1_566_083_941))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                state[0] = state[623];
                i = 1;
            }
        }
        state[0] = 0x8000_0000;
        Self { state, next: 624 }
    }

    fn word(&mut self) -> u32 {
        if self.next >= 624 {
            for i in 0..624 {
                let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % 624] & 0x7fff_ffff);
                let twist = if y & 1 == 1 { 0x9908_b0df } else { 0 };
                self.state[i] = self.state[(i + 397) % 624] ^ (y >> 1) ^ twist;
            }
            self.next = 0;
        }
        let mut y = self.state[self.next];
        self.next += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// A whole number below n, each as likely.
    fn below(&mut self, n: u32) -> u32 {
        let bits = 32 - n.leading_zeros();
        loop {
            let r = self.word() >> (32 - bits);
            if r < n {
                return r;
            }
        }
    }

    fn shuffle<T>(&mut self, of: &mut [T]) {
        for i in (1..of.len()).rev() {
            let j = self.below(i as u32 + 1) as usize;
            of.swap(i, j);
        }
    }
}

/// n ghosts, each named after its eyes, which no other has, in the eyes'
/// order: or why there can't be so many.
pub fn styles(n: usize, seed: u32) -> Result<Vec<Style>, String> {
    let kinds: [&[&str]; 3] = [&EYES, &MOUTHS, &TEXTURES];
    if n == 0 || kinds.iter().any(|kind| !n.is_multiple_of(kind.len())) {
        return Err(format!(
            "{n} ghosts can't have each of {} eyes, {} mouths and {} textures as often",
            EYES.len(),
            MOUTHS.len(),
            TEXTURES.len()
        ));
    }
    if n != EYES.len() {
        return Err(format!(
            "{n} ghosts can't each be named for its eyes: there are {}",
            EYES.len()
        ));
    }
    let mut random = Random::new(seed);
    loop {
        let mut picks = Vec::new();
        for kind in kinds {
            let mut pick: Vec<&str> = kind.iter().cycle().take(n).copied().collect();
            random.shuffle(&mut pick);
            picks.push(pick);
        }
        let mut pairs = HashSet::new();
        let alike = (0..n).any(|k| {
            [(0, 1), (0, 2), (1, 2)]
                .into_iter()
                .any(|(i, j)| !pairs.insert((i, j, picks[i][k], picks[j][k])))
        });
        if alike {
            continue;
        }
        let mut drawn: Vec<Style> = (0..n)
            .map(|k| Style {
                eyes: picks[0][k].into(),
                mouth: picks[1][k].into(),
                texture: picks[2][k].into(),
            })
            .collect();
        let place = |style: &Style| EYES.iter().position(|eyes| *eyes == style.eyes);
        drawn.sort_by_key(place);
        return Ok(drawn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Python's, of `styles(20, 1)`.
    #[test]
    #[rustfmt::skip]
    fn the_ghosts_are_pythons() {
        let expect = [
            ("wink", "grin", "pleats"), ("smitten", "oval", "folds"), ("pie", "wavy", "drapes"),
            ("angry", "wavy", "tatters"), ("sad", "frown", "smooth"), ("sleepy", "smirk", "crossed"),
            ("happy", "grin", "rumpled"), ("odd", "frown", "windswept"), ("dead", "smirk", "pleats"),
            ("squint", "wavy", "rumpled"), ("starry", "grin", "coil"), ("asleep", "oval", "tatters"),
            ("deadpan", "wavy", "coil"), ("weepy", "frown", "crossed"), ("startled", "grin", "folds"),
            ("skeptic", "smirk", "swirl"), ("dizzy", "oval", "windswept"), ("lashes", "frown", "drapes"),
            ("glint", "oval", "swirl"), ("stitched", "smirk", "smooth"),
        ];
        let got = styles(20, 1).unwrap();
        let got: Vec<(&str, &str, &str)> = got.iter().map(|s| (&*s.eyes, &*s.mouth, &*s.texture)).collect();
        assert_eq!(got, expect);
        assert!(styles(15, 1).is_err());
    }
}
