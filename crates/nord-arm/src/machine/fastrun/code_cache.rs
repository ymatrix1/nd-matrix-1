//! [`CodeCache`]: the decoded pages of the cached run loop, and the pool of page buffers that
//! keeps a re-decode off the heap.
//!
//! Firmware stores into pages that also hold code, so decodes go stale all the time (about one
//! page per timer tick on OS v1.66, `docs/research/lle-live-backend.md`). A dropped page's buffer
//! is kept and filled again by the next decode.

use crate::cpu::predecode::{fill_page, new_page, ArmPage, ENTRIES};

/// Decoded pages by guest page number.
#[derive(Clone)]
pub struct CodeCache {
    pages: Vec<Option<Box<ArmPage>>>,
    /// Buffers of dropped pages and of [`CodeCache::reserve_spare`]; contents are meaningless.
    spare: Vec<Box<ArmPage>>,
    /// Pages decoded (including re-decodes after a change).
    pub decoded_pages: u64,
    /// Pages dropped because their code changed or got a hook.
    pub invalidated: u64,
}

impl Default for CodeCache {
    fn default() -> Self {
        Self {
            pages: vec![None; 1 << 20],
            spare: Vec::new(),
            decoded_pages: 0,
            invalidated: 0,
        }
    }
}

impl CodeCache {
    /// Pages currently holding decoded code.
    pub fn live_pages(&self) -> usize {
        self.pages.iter().filter(|p| p.is_some()).count()
    }

    /// Allocates buffers now until `pages` are free, so the first decode of that many pages
    /// does not allocate (a real-time caller does this before its first block). The pool also
    /// gets room for the buffer of every live page, so dropping them does not grow it.
    pub fn reserve_spare(&mut self, pages: usize) {
        let room = pages + self.live_pages();
        self.spare.reserve(room.saturating_sub(self.spare.len()));
        while self.spare.len() < pages {
            self.spare.push(new_page());
        }
    }

    pub(super) fn drop_page(&mut self, page: u32) {
        if let Some(buffer) = self.pages[page as usize].take() {
            self.spare.push(buffer);
            self.invalidated += 1;
        }
    }

    pub(super) fn has(&self, page: u32) -> bool {
        self.pages[page as usize].is_some()
    }

    /// The decode of `page`, if there is one.
    #[inline(always)]
    pub(super) fn get(&self, page: u32) -> Option<&ArmPage> {
        self.pages[page as usize].as_deref()
    }

    /// Decodes `words` as `page`, into a spare buffer when there is one.
    pub(super) fn decode(&mut self, page: u32, words: &[u32; ENTRIES]) {
        let mut buffer = self.spare.pop().unwrap_or_else(new_page);
        fill_page(words, &mut buffer);
        if let Some(old) = self.pages[page as usize].replace(buffer) {
            self.spare.push(old);
        }
        self.decoded_pages += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(c: &CodeCache, page: u32) -> *const ArmPage {
        c.get(page).unwrap()
    }

    #[test]
    fn a_dropped_page_buffer_is_filled_again_with_the_new_code() {
        let mut c = CodeCache::default();
        c.decode(5, &[0xE3A0_0005; ENTRIES]);
        let buffer = at(&c, 5);
        c.drop_page(5);
        assert!(!c.has(5) && c.live_pages() == 0);
        c.decode(9, &[0xEAFF_FFFE; ENTRIES]);
        assert_eq!(at(&c, 9), buffer, "no new buffer");
        let mut fresh = new_page();
        fill_page(&[0xEAFF_FFFE; ENTRIES], &mut fresh);
        assert_eq!(c.get(9).unwrap(), &*fresh, "nothing of the old decode");
        assert_eq!((c.decoded_pages, c.invalidated), (2, 1));
    }

    #[test]
    fn dropping_every_page_after_a_reservation_does_not_grow_the_pool() {
        let mut c = CodeCache::default();
        for page in 0..5 {
            c.decode(page, &[0; ENTRIES]);
        }
        c.reserve_spare(3);
        let capacity = c.spare.capacity();
        for page in 0..5 {
            c.drop_page(page);
        }
        assert_eq!((c.spare.len(), c.spare.capacity()), (8, capacity));
    }

    #[test]
    fn reserved_buffers_serve_first_decodes() {
        let mut c = CodeCache::default();
        c.reserve_spare(2);
        c.reserve_spare(1);
        assert_eq!(c.spare.len(), 2);
        let reserved: Vec<*const ArmPage> = c.spare.iter().map(|p| &**p as *const _).collect();
        c.decode(1, &[0; ENTRIES]);
        c.decode(2, &[0; ENTRIES]);
        assert!(reserved.contains(&at(&c, 1)) && reserved.contains(&at(&c, 2)));
        assert!(c.spare.is_empty());
        // decoding over a live page keeps its old buffer
        c.decode(2, &[0; ENTRIES]);
        assert_eq!((c.spare.len(), c.live_pages()), (1, 2));
    }
}
