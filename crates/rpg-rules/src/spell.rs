use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastError {
    Level,
    Mana,
    Reagents,
}

/// Validate the entire cost without changing the character. Recalculate at
/// commit time after targeting, as inventory may have changed in the meantime.
/// Deductions follow the host's stable stack order.
pub fn payment<I: Ord, K: Copy + Ord>(
    level: u32,
    mana: u32,
    required_level: u32,
    cost: u32,
    reagents: &BTreeMap<I, u32>,
    bag: &BTreeMap<K, usize>,
    item: impl Fn(K) -> I,
) -> Result<Vec<(K, usize)>, CastError> {
    if level < required_level {
        return Err(CastError::Level);
    }
    if mana < cost {
        return Err(CastError::Mana);
    }
    let mut plan = Vec::new();
    for (id, &count) in reagents {
        let mut need = count as usize;
        if need == 0 {
            continue;
        }
        for (&key, &amount) in bag {
            if &item(key) != id || amount == 0 {
                continue;
            }
            let used = amount.min(need);
            plan.push((key, used));
            need -= used;
            if need == 0 {
                break;
            }
        }
        if need > 0 {
            return Err(CastError::Reagents);
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payment_preserves_variants_and_checks_every_cost() {
        let mut bag = BTreeMap::from([((1, 0), 2), ((1, 1), 3), ((2, 0), 1)]);
        let recipe = BTreeMap::from([(1, 4), (2, 1)]);
        let plan = |level, mp, bag: &BTreeMap<_, _>| {
            payment(level, mp, 2, 3, &recipe, bag, |k: (i32, i32)| k.0)
        };
        assert_eq!(plan(1, 0, &bag), Err(CastError::Level));
        assert_eq!(plan(2, 2, &bag), Err(CastError::Mana));
        assert_eq!(
            plan(2, 3, &bag),
            Ok(vec![((1, 0), 2), ((1, 1), 2), ((2, 0), 1)])
        );
        bag.remove(&(2, 0));
        assert_eq!(plan(2, 3, &bag), Err(CastError::Reagents));
        assert_eq!(bag[&(1, 1)], 3);
    }
}
