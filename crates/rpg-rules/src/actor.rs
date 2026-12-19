//! Default adventure progression. Hosts own how points are earned and spent.
pub const LEVEL_XP: [u32; 5] = [0, 100, 250, 450, 700];

pub fn level(xp: u32) -> u32 {
    LEVEL_XP.partition_point(|&threshold| xp >= threshold) as u32
}

pub fn max_hp(xp: u32) -> u32 {
    20 + 5 * (level(xp) - 1)
}

/// Return the actual change. A lowered cap must never turn healing into damage.
pub fn heal(hp: &mut u32, cap: u32, amount: u32) -> u32 {
    let restored = amount.min(cap.saturating_sub(*hp));
    *hp += restored;
    restored
}

/// A percentile roll in 0..100. Ranged attacks get no strength bonus.
pub fn physical_damage(
    strength: u8,
    dexterity: u8,
    defender_dexterity: u8,
    melee: bool,
    damage: u32,
    armor: u32,
    roll: u32,
) -> Option<u32> {
    let delta = i32::from(dexterity) - i32::from(defender_dexterity);
    let chance = (75 + 3 * delta).clamp(20, 95) as u32;
    let bonus = if melee { u32::from(strength) / 4 } else { 0 };
    (roll < chance).then(|| damage.saturating_add(bonus).saturating_sub(armor).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progression_and_caps() {
        assert_eq!(
            [0, 99, 100, 249, 250, 450, 700, u32::MAX].map(level),
            [1, 1, 2, 2, 3, 4, 5, 5]
        );
        let mut hp = 18;
        assert_eq!(heal(&mut hp, max_hp(0), 8), 2);
        assert_eq!(heal(&mut hp, 10, 8), 0);
        assert_eq!(hp, 20);
    }
    #[test]
    fn explicit_roll_and_armor() {
        assert_eq!(physical_damage(12, 10, 10, true, 5, 2, 74), Some(6));
        assert_eq!(physical_damage(12, 10, 10, false, 5, 2, 74), Some(3));
        assert_eq!(physical_damage(12, 10, 10, false, 5, 2, 75), None);
        assert_eq!(physical_damage(0, 0, 255, true, 0, 20, 19), Some(1));
        assert_eq!(physical_damage(0, 255, 0, true, 1, 0, 95), None);
    }
}
