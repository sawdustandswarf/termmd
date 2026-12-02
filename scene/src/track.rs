//! Playing a track: its value at a time (docs/SCENE.md, "Timelines").

use crate::request::{Ease, Loop, Track};

impl Track {
    /// How long one pass takes: its last key's time.
    pub fn length(&self) -> f64 {
        self.keys.last().map_or(0.0, |k| k.0)
    }

    /// The value at `t` seconds from its start, by its ease and loop.
    pub fn sample(&self, t: f64) -> f64 {
        let len = self.length();
        let t = if len <= 0.0 {
            0.0
        } else {
            match self.looping {
                Loop::Once => t.clamp(0.0, len),
                Loop::Repeat => t.rem_euclid(len),
                Loop::Bounce => {
                    let u = t.rem_euclid(2.0 * len);
                    if u > len { 2.0 * len - u } else { u }
                }
            }
        };
        let k = &self.keys;
        if t <= k[0].0 {
            return k[0].1;
        }
        // The last key at or before t.
        let i = k.iter().rposition(|key| key.0 <= t).unwrap_or(0);
        let Some(&(t1, v1)) = k.get(i + 1) else { return k[i].1 };
        let (t0, v0) = k[i];
        let u = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
        let u = match self.ease {
            Ease::Linear => u,
            Ease::Smooth => u * u * (3.0 - 2.0 * u),
            Ease::Step => 0.0,
        };
        v0 + (v1 - v0) * u
    }
}
