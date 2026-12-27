//! What the player picks up, as soon as the game knows it: the game saves only every minute or so. The page sends the numbers
//! of the items it follows, the game is asked which are found, and the page gets those found since. Nothing is changed in the
//! game or in the save. The next save says the same, and stays the reference.
//!
//! The text of the page: `leonida-watch 1`, then the numbers, 8 hexadecimal digits each.

use std::path::Path;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const FILE: &str = "leonida-watch.txt";
const FIRST_LINE: &str = "leonida-watch 1";
const MAX_ITEMS: usize = 6000;
/// More at once, or one less: another save was loaded.
const MOST_AT_ONCE: usize = 8;

/// None when the text is not one of the page's.
pub fn parse(text: &str) -> Option<Vec<u32>> {
    let (first, rest) = text.split_once('\n')?;
    if first.trim_end() != FIRST_LINE {
        return None;
    }
    let list = numbers(rest)?;
    (list.len() <= MAX_ITEMS).then_some(list)
}

/// Numbers of 8 hexadecimal digits, with spaces between them.
pub fn numbers(text: &str) -> Option<Vec<u32>> {
    text.split_ascii_whitespace().map(|w| u32::from_str_radix(w, 16).ok().filter(|_| w.len() == 8 && !w.starts_with('+'))).collect()
}

/// The list of the last time: the page sends it again only when it reads a save.
pub fn read(folder: &Path) -> Vec<u32> {
    std::fs::read_to_string(folder.join(FILE)).ok().and_then(|t| parse(&t)).unwrap_or_default()
}

pub fn write(folder: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(folder.join(FILE), text)
}

/// Asks the game about every item, a few at a time, again and again.
#[derive(Default)]
pub struct Watch {
    items: Vec<u32>,
    /// What the game said the time before, and what it says this time.
    had: Vec<bool>,
    has: Vec<bool>,
    /// The first time only tells what the player had already.
    known: bool,
    found: Vec<u32>,
}

impl Watch {
    pub fn items(&mut self, items: Vec<u32>) {
        if items != self.items {
            *self = Watch { items, found: std::mem::take(&mut self.found), ..Watch::default() };
        }
    }

    /// The player left the world: what was asked so far may be of another save.
    pub fn start_over(&mut self) {
        self.has.clear();
    }

    /// Asks about `count` items. Some: the items found while the game ran have changed, here they are.
    pub fn ask(&mut self, count: usize, mut found: impl FnMut(u32) -> bool) -> Option<&[u32]> {
        let from = self.has.len();
        let to = self.items.len().min(from + count);
        self.has.extend(self.items[from..to].iter().map(|item| found(*item)));
        if to < self.items.len() || self.items.is_empty() {
            return None;
        }
        let has = std::mem::take(&mut self.has);
        let had = std::mem::replace(&mut self.had, has);
        if !std::mem::replace(&mut self.known, true) {
            return None;
        }
        let new: Vec<u32> = (0..self.items.len()).filter(|i| self.had[*i] && !had[*i]).map(|i| self.items[i]).collect();
        let lost = (0..self.items.len()).any(|i| had[i] && !self.had[i]);
        if lost || new.len() > MOST_AT_ONCE {
            let before = std::mem::take(&mut self.found);
            return (!before.is_empty()).then_some(&self.found);
        }
        self.found.extend(&new);
        (!new.is_empty()).then_some(&self.found)
    }
}

/// The items found while the game ran, for the page, and the number of that list, 0 while there is none.
static FOUND: Mutex<(u64, Vec<u32>)> = Mutex::new((0, Vec::new()));
static CHANGED: Condvar = Condvar::new();

fn lock() -> MutexGuard<'static, (u64, Vec<u32>)> {
    FOUND.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set(list: &[u32]) {
    let mut found = lock();
    // The time, so a list never has the number of one from before the game was started again
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    *found = (now.max(found.0 + 1), list.to_vec());
    CHANGED.notify_all();
}

/// The list, once it is not the one with this number any more. None when that takes too long.
pub fn wait(since: u64, most: Duration) -> Option<(u64, Vec<u32>)> {
    let (found, _) = CHANGED.wait_timeout_while(lock(), most, |f| f.0 == since).unwrap_or_else(|e| e.into_inner());
    (found.0 != since).then(|| found.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_the_page() {
        assert_eq!(parse("leonida-watch 1\n3a2885ac 000000ff\nE2E7DE31\n"), Some(vec![0x3a28_85ac, 0xff, 0xe2e7_de31]));
        assert_eq!(parse("leonida-watch 1\n"), Some(vec![]));
        for bad in ["", "leonida-watch 1", "3a2885ac", "leonida-watch 2\n3a2885ac", "leonida-watch 1\n3a2885a", "leonida-watch 1\n+a2885ac", "leonida-watch 1\nzz2885ac"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(parse(&format!("leonida-watch 1\n{}", "3a2885ac ".repeat(MAX_ITEMS + 1))), None);
    }

    /// Asks about everything once.
    fn round(watch: &mut Watch, found: &[u32]) -> Option<Vec<u32>> {
        let mut out = None;
        for _ in 0..4 {
            out = out.or(watch.ask(7, |i| found.contains(&i)).map(<[u32]>::to_vec)); // 4 times 7 for 25 items
        }
        out
    }

    #[test]
    fn what_is_picked_up_while_playing() {
        let mut watch = Watch::default();
        assert_eq!(watch.ask(7, |_| true), None, "no list yet");
        watch.items((1..=25).collect());
        assert_eq!(round(&mut watch, &[1, 2]), None, "found before");
        assert_eq!(round(&mut watch, &[1, 2]), None);
        assert_eq!(round(&mut watch, &[1, 2, 20]), Some(vec![20]));
        assert_eq!(round(&mut watch, &[1, 2, 20]), None, "said once");
        assert_eq!(round(&mut watch, &[1, 2, 3, 20]), Some(vec![20, 3]));
        watch.items((1..=25).collect());
        assert_eq!(round(&mut watch, &[1, 2, 3, 4, 20]), Some(vec![20, 3, 4]), "the same list again changes nothing");
    }

    #[test]
    fn another_save_is_not_a_find() {
        let mut watch = Watch::default();
        watch.items((1..=25).collect());
        round(&mut watch, &[1, 2]);
        round(&mut watch, &[1, 2, 3]);
        assert_eq!(round(&mut watch, &[1, 2]), Some(vec![]), "an older save: the find is lost");
        assert_eq!(round(&mut watch, &(1..=20).collect::<Vec<_>>()), None, "a save much further");
        assert_eq!(round(&mut watch, &(1..=21).collect::<Vec<_>>()), Some(vec![21]));
        assert_eq!(round(&mut watch, &[]), Some(vec![]), "the game loads");
        assert_eq!(round(&mut watch, &(1..=21).collect::<Vec<_>>()), None);
    }

    #[test]
    fn the_page_waits_for_the_next_find() {
        let short = Duration::from_millis(20);
        assert_eq!(wait(0, short), None);
        set(&[5]);
        let (first, list) = wait(0, short).unwrap();
        assert_eq!((list, wait(first, short)), (vec![5], None));
        let waiting = std::thread::spawn(move || wait(first, Duration::from_secs(5)));
        std::thread::sleep(short);
        set(&[5, 6]);
        let (second, list) = waiting.join().unwrap().unwrap();
        assert!(second > first && list == [5, 6]);
    }
}
