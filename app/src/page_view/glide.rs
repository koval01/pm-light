//! The way a page goes to where a mouse's wheel or a key sends it: as a weight on a spring, off at once and slowing to
//! a stand. A wheel moves in steps, and a page that jumps by each of them is hard to follow. A trackpad needs none of
//! this: the system sends its movement finely cut, and goes on with it after the fingers are off.

/// How stiff the spring is, in one over seconds: at 15 a step is nine tenths done in about a quarter of a second.
const STIFF: f64 = 15.0;
/// The longest a frame may count for, in seconds: after a held-up window the page goes on, and does not leap.
const LONGEST_FRAME: f64 = 0.05;
/// Nearer than this, in the screen's pixels, and slower than this many in a second, the page stands.
const NEAR: f64 = 0.5;
const SLOW: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    at: f64,
    to: f64,
    speed: f64,
}

impl Glide {
    pub const fn from(at: f64) -> Self {
        Self { at, to: at, speed: 0.0 }
    }

    /// Sends the page on by `by`, from where it was already going, and no further than its ends.
    pub fn push(&mut self, by: f64, most: f64) {
        self.to = (self.to + by).clamp(0.0, most.max(0.0));
    }

    /// Moves on by `seconds` on a page that can be scrolled by `most`: where the page is now, and whether it stands.
    pub fn step(&mut self, seconds: f64, most: f64) -> (f64, bool) {
        let most = most.max(0.0);
        self.to = self.to.min(most);
        let seconds = seconds.clamp(0.0, LONGEST_FRAME);
        // A critically damped spring, solved exactly, so that the way does not depend on the frames it is cut into.
        let off = self.at - self.to;
        let fade = (-STIFF * seconds).exp();
        let pull = STIFF.mul_add(off, self.speed) * seconds;
        self.at = (off + pull).mul_add(fade, self.to);
        self.speed = STIFF.mul_add(-pull, self.speed) * fade;
        if !(0.0..=most).contains(&self.at) {
            self.at = self.at.clamp(0.0, most);
            self.speed = 0.0;
        }
        let stands = (self.at - self.to).abs() < NEAR && self.speed.abs() < SLOW;
        if stands {
            *self = Self::from(self.to);
        }
        (self.at, stands)
    }
}

#[cfg(test)]
mod tests;
