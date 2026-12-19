//! Hosts choose the stack key. Fuel, quality and similar state may distinguish
//! two stacks with the same item definition.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryError {
    Overflow,
    Insufficient,
}

/// Return the new count. Zero amounts never create an empty stack.
pub fn give<K: Ord>(
    bag: &mut BTreeMap<K, usize>,
    key: K,
    amount: usize,
) -> Result<usize, InventoryError> {
    let old = bag.get(&key).copied().unwrap_or_default();
    let next = old.checked_add(amount).ok_or(InventoryError::Overflow)?;
    if amount != 0 {
        bag.insert(key, next);
    }
    Ok(next)
}

/// Remove an exhausted stack so callers can discard its animation state too.
pub fn take<K: Ord>(
    bag: &mut BTreeMap<K, usize>,
    key: &K,
    amount: usize,
) -> Result<usize, InventoryError> {
    let held = bag.get(key).copied().unwrap_or_default();
    let next = held
        .checked_sub(amount)
        .ok_or(InventoryError::Insufficient)?;
    if next == 0 {
        bag.remove(key);
    } else if let Some(value) = bag.get_mut(key) {
        *value = next;
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_changes_are_atomic() {
        let mut bag = BTreeMap::new();
        assert_eq!(give(&mut bag, 1, 0), Ok(0));
        assert!(bag.is_empty());
        assert_eq!(give(&mut bag, 1, 2), Ok(2));
        assert_eq!(give(&mut bag, 1, usize::MAX), Err(InventoryError::Overflow));
        assert_eq!(take(&mut bag, &1, 3), Err(InventoryError::Insufficient));
        assert_eq!(take(&mut bag, &1, 2), Ok(0));
        assert!(bag.is_empty());
    }
}
