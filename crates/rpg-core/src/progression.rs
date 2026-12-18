//! Character experience: the level curve and kill rewards. Shared by Layer 2 (live level-ups)
//! and Layer 1 (persisting the XP a checkpoint awards).

use serde::{Deserialize, Serialize};

use crate::monsters::{MonsterDef, MonsterRank};
use crate::stats::MAX_CHARACTER_LEVEL;

/// Largest XP a single checkpoint award may carry (a boss kill is ~1–100k).
pub const XP_MAX_PER_AWARD: u64 = 5_000_000;

/// XP needed to go from `level` to `level + 1` (0 at the cap).
pub fn xp_to_next_level(level: u8) -> u64 {
    if level >= MAX_CHARACTER_LEVEL {
        return 0;
    }
    let l = level.max(1) as u64;
    60 + 40 * l + 8 * l * l
}

/// Total XP a character holds when it reaches `level` (0 at level 1).
pub fn total_xp_for_level(level: u8) -> u64 {
    (1..level.clamp(1, MAX_CHARACTER_LEVEL))
        .map(xp_to_next_level)
        .sum()
}

/// XP a character can ever hold: reaching the cap stops the bar.
pub fn max_total_xp() -> u64 {
    total_xp_for_level(MAX_CHARACTER_LEVEL)
}

/// Level a character with `total_xp` has earned, never lower than `current` (levels set by
/// other means are not taken away).
pub fn level_for_xp(current: u8, total_xp: u64) -> u8 {
    let mut level = 1u8;
    let mut needed = 0u64;
    while level < MAX_CHARACTER_LEVEL {
        needed += xp_to_next_level(level);
        if total_xp < needed {
            break;
        }
        level += 1;
    }
    level.max(current.clamp(1, MAX_CHARACTER_LEVEL))
}

/// Where a character stands inside its current level, for XP bars.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct XpProgress {
    pub level: u8,
    pub total_xp: u64,
    /// XP earned since reaching `level`.
    pub into_level: u64,
    /// XP needed for the next level (0 at the cap).
    pub to_next: u64,
}

impl XpProgress {
    pub fn new(level: u8, total_xp: u64) -> Self {
        let level = level.clamp(1, MAX_CHARACTER_LEVEL);
        let to_next = xp_to_next_level(level);
        let into_level = total_xp
            .saturating_sub(total_xp_for_level(level))
            .min(to_next);
        Self {
            level,
            total_xp,
            into_level,
            to_next,
        }
    }
}

/// Result of crediting XP to a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XpGain {
    pub total_xp: u64,
    pub level: u8,
    pub levels_gained: u8,
}

/// Credits `amount` XP: the total is capped at `max_total_xp()` and the level follows the curve.
pub fn apply_xp(level: u8, total_xp: u64, amount: u64) -> XpGain {
    let total_xp = total_xp.saturating_add(amount).min(max_total_xp());
    let new_level = level_for_xp(level, total_xp);
    XpGain {
        total_xp,
        level: new_level,
        levels_gained: new_level.saturating_sub(level.clamp(1, MAX_CHARACTER_LEVEL)),
    }
}

impl MonsterRank {
    pub fn xp_multiplier(self) -> u64 {
        match self {
            Self::Normal => 1,
            Self::Elite => 3,
            Self::Boss => 20,
        }
    }
}

impl MonsterDef {
    /// XP for killing this monster at `level` before the level-difference adjustment:
    /// `xp_reward` from the data file, or a curve on level and rank.
    pub fn base_xp(&self, level: u8) -> u64 {
        self.xp_reward
            .unwrap_or_else(|| (10 + 8 * level.max(1) as u64) * self.rank.xp_multiplier())
    }
}

/// XP one participant earns from a kill: tougher foes pay up to +50%, weaker ones fade to 10%.
pub fn kill_xp(base_xp: u64, monster_level: u8, player_level: u8) -> u64 {
    if base_xp == 0 {
        return 0;
    }
    let diff = monster_level as i32 - player_level as i32;
    let percent: u64 = if diff >= 0 {
        100 + 10 * diff.min(5) as u64
    } else {
        (100 - 10 * (-diff).min(9)) as u64
    };
    (base_xp * percent / 100).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_grows_and_round_trips() {
        assert_eq!(total_xp_for_level(1), 0);
        assert_eq!(total_xp_for_level(2), xp_to_next_level(1));
        for level in 1..MAX_CHARACTER_LEVEL {
            assert!(
                xp_to_next_level(level + 1) > xp_to_next_level(level)
                    || level + 1 == MAX_CHARACTER_LEVEL
            );
            assert_eq!(level_for_xp(1, total_xp_for_level(level)), level);
            assert_eq!(level_for_xp(1, total_xp_for_level(level + 1) - 1), level);
        }
        assert_eq!(xp_to_next_level(MAX_CHARACTER_LEVEL), 0);
        assert_eq!(level_for_xp(1, u64::MAX), MAX_CHARACTER_LEVEL);
    }

    #[test]
    fn xp_never_lowers_a_level_and_stops_at_the_cap() {
        assert_eq!(level_for_xp(10, 0), 10);
        let gain = apply_xp(1, 0, total_xp_for_level(4) + 5);
        assert_eq!((gain.level, gain.levels_gained), (4, 3));
        let capped = apply_xp(99, max_total_xp() - 1, 1_000_000);
        assert_eq!(capped.level, MAX_CHARACTER_LEVEL);
        assert_eq!(capped.total_xp, max_total_xp());
        let progress = XpProgress::new(MAX_CHARACTER_LEVEL, capped.total_xp);
        assert_eq!((progress.into_level, progress.to_next), (0, 0));
    }

    #[test]
    fn progress_reports_xp_inside_the_level() {
        let p = XpProgress::new(2, total_xp_for_level(2) + 30);
        assert_eq!(p.into_level, 30);
        assert_eq!(p.to_next, xp_to_next_level(2));
    }

    #[test]
    fn level_difference_scales_kill_xp() {
        assert_eq!(kill_xp(100, 5, 5), 100);
        assert_eq!(kill_xp(100, 7, 5), 120);
        assert_eq!(kill_xp(100, 30, 5), 150);
        assert_eq!(kill_xp(100, 3, 5), 80);
        assert_eq!(kill_xp(100, 1, 60), 10);
        assert_eq!(kill_xp(3, 1, 60), 1);
        assert_eq!(kill_xp(0, 1, 1), 0);
    }
}
