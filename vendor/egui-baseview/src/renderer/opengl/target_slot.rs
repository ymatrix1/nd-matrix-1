//! Which offscreen target exists and at what size (nd matrix 1, issue #994). No GL and no window,
//! so `nord-plugin` runs these tests on every platform.

/// A render target kept for one size.
pub struct Slot<T> {
    held: Option<((u32, u32), T)>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self { held: None }
    }
}

impl<T: Copy> Slot<T> {
    /// The target for `size`: the held one, else a new one from `create`. `None` if it cannot be
    /// used. A target that is not `complete` is freed, so the next call builds it again instead of
    /// keeping a dead one until the size changes.
    pub fn ensure(
        &mut self,
        size: (u32, u32),
        create: impl FnOnce() -> Option<T>,
        complete: impl FnOnce(T) -> bool,
        mut free: impl FnMut(T),
    ) -> Option<T> {
        // A minimised window has no pixels to draw into.
        if size.0 == 0 || size.1 == 0 {
            return None;
        }
        if self.held.map(|(held, _)| held) != Some(size) {
            self.clear(&mut free);
            self.held = create().map(|target| (size, target));
        }
        let (_, target) = self.held?;
        if complete(target) {
            return Some(target);
        }
        self.clear(free);
        None
    }

    /// The size of the held target.
    pub fn size(&self) -> Option<(u32, u32)> {
        self.held.map(|(size, _)| size)
    }

    pub fn clear(&mut self, mut free: impl FnMut(T)) {
        if let Some((_, target)) = self.held.take() {
            free(target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Slot;

    #[test]
    fn a_complete_target_is_kept_for_its_size() {
        let mut slot = Slot::default();
        assert_eq!(slot.ensure((8, 6), || Some(1), |_| true, |_| {}), Some(1));
        let again = slot.ensure((8, 6), || panic!("rebuilt"), |_| true, |_| {});
        assert_eq!(again, Some(1));
        let mut freed = Vec::new();
        let next = slot.ensure((9, 6), || Some(2), |_| true, |t| freed.push(t));
        assert_eq!((next, freed, slot.size()), (Some(2), vec![1], Some((9, 6))));
    }

    #[test]
    fn an_incomplete_target_is_freed_and_built_again_at_the_same_size() {
        let mut slot = Slot::default();
        let mut freed = Vec::new();
        let failed = slot.ensure((8, 6), || Some(1), |_| false, |t| freed.push(t));
        assert_eq!((failed, slot.size()), (None, None));
        assert_eq!(freed, [1]);
        assert_eq!(slot.ensure((8, 6), || Some(2), |_| true, |_| {}), Some(2));
    }

    #[test]
    fn a_failed_creation_holds_nothing() {
        let mut slot = Slot::<u8>::default();
        slot.ensure((8, 6), || Some(1), |_| true, |_| {});
        let mut freed = Vec::new();
        let none = slot.ensure((9, 9), || None, |_| true, |t| freed.push(t));
        assert_eq!((none, slot.size(), freed), (None, None, vec![1]));
    }

    #[test]
    fn an_empty_window_gets_no_target() {
        let mut slot = Slot::<u8>::default();
        let none = slot.ensure((0, 6), || panic!("created"), |_| true, |_| {});
        assert_eq!(none, None);
    }
}
