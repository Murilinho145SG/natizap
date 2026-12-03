//! A pane's tabs: the chats it holds, one of them on screen, as an
//! editor's pane holds files.

/// The tabs of a pane, and the one shown. A pane may hold none, showing
/// nothing until a chat is opened in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Tabs<T> {
    items: Vec<T>,
    active: usize,
}

impl<T> Default for Tabs<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            active: 0,
        }
    }
}

impl<T: PartialEq> Tabs<T> {
    /// Tabs holding `items`, `active` shown; past the end, the last.
    #[must_use]
    pub fn from_items(items: Vec<T>, active: usize) -> Self {
        let active = active.min(items.len().saturating_sub(1));
        Self { items, active }
    }

    /// Every tab, left to right.
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// Whether there are no tabs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Where the tab shown is.
    #[must_use]
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// The tab shown, if there is one.
    #[must_use]
    pub fn active(&self) -> Option<&T> {
        self.items.get(self.active)
    }

    /// Where `item` is, if it is a tab.
    #[must_use]
    pub fn position(&self, item: &T) -> Option<usize> {
        self.items.iter().position(|known| known == item)
    }

    /// Shows `item` in a tab of its own, right of the one shown; the tab
    /// already holding it when there is one.
    pub fn open(&mut self, item: T) {
        if let Some(at) = self.position(&item) {
            self.active = at;
            return;
        }
        let at = if self.items.is_empty() {
            0
        } else {
            self.active + 1
        };
        self.items.insert(at, item);
        self.active = at;
    }

    /// Shows `item` in place of the tab shown, as a click in the chat list
    /// does; the tab already holding it when there is one.
    pub fn replace_active(&mut self, item: T) {
        if let Some(at) = self.position(&item) {
            self.active = at;
        } else if let Some(shown) = self.items.get_mut(self.active) {
            *shown = item;
        } else {
            self.items.push(item);
            self.active = self.items.len() - 1;
        }
    }

    /// Puts `item` in place of the tab equal to it, keeping it shown or
    /// not, as when what a tab shows is told anew.
    pub fn refresh(&mut self, item: T) {
        if let Some(at) = self.position(&item) {
            self.items[at] = item;
        }
    }

    /// Shows the tab at `index`; whether there is one.
    pub fn activate(&mut self, index: usize) -> bool {
        let there = index < self.items.len();
        if there {
            self.active = index;
        }
        there
    }

    /// Shows the tab `delta` places along, wrapping round the ends.
    pub fn step(&mut self, delta: isize) {
        let count = self.items.len();
        if count == 0 {
            return;
        }
        let count = isize::try_from(count).unwrap_or(isize::MAX);
        let at = isize::try_from(self.active).unwrap_or(0) + delta;
        self.active = usize::try_from(at.rem_euclid(count)).unwrap_or(0);
    }

    /// Takes the tab at `index` out; the tab right of it is shown if it
    /// was, or the one left of it at the end.
    pub fn take(&mut self, index: usize) -> Option<T> {
        if index >= self.items.len() {
            return None;
        }
        let item = self.items.remove(index);
        if index < self.active || self.active >= self.items.len() {
            self.active = self.active.saturating_sub(1);
        }
        Some(item)
    }

    /// Puts `item` in as a tab at `index`, shown; moved there when it is
    /// a tab already.
    pub fn insert(&mut self, index: usize, item: T) {
        if let Some(at) = self.position(&item) {
            let _ = self.take(at);
        }
        let at = index.min(self.items.len());
        self.items.insert(at, item);
        self.active = at;
    }
}

#[cfg(test)]
mod tests {
    use super::Tabs;

    fn holding(items: &[&'static str], active: usize) -> Tabs<&'static str> {
        Tabs::from_items(items.to_vec(), active)
    }

    #[test]
    fn opens_a_tab_beside_the_one_shown_or_shows_the_one_holding_it() {
        let mut tabs = holding(&["a", "b"], 0);
        tabs.open("c");
        assert_eq!(tabs.items(), ["a", "c", "b"]);
        assert_eq!(tabs.active(), Some(&"c"));
        tabs.open("b");
        assert_eq!(tabs.items(), ["a", "c", "b"]);
        assert_eq!(tabs.active(), Some(&"b"));
    }

    #[test]
    fn a_click_in_the_list_replaces_the_tab_shown() {
        let mut empty = Tabs::default();
        empty.replace_active("a");
        assert_eq!(empty.items(), ["a"]);
        let mut tabs = holding(&["a", "b"], 1);
        tabs.replace_active("c");
        assert_eq!(tabs.items(), ["a", "c"]);
        tabs.replace_active("a");
        assert_eq!((tabs.items().len(), tabs.active()), (2, Some(&"a")));
    }

    #[test]
    fn closing_a_tab_shows_its_neighbour() {
        let mut tabs = holding(&["a", "b", "c"], 1);
        assert_eq!(tabs.take(1), Some("b"));
        assert_eq!(tabs.active(), Some(&"c"));
        assert_eq!(tabs.take(1), Some("c"));
        assert_eq!(tabs.active(), Some(&"a"));
        let mut tabs = holding(&["a", "b", "c"], 2);
        let _ = tabs.take(0);
        assert_eq!(tabs.active(), Some(&"c"));
        let _ = tabs.take(0);
        let _ = tabs.take(0);
        assert!(tabs.is_empty());
        assert_eq!(tabs.active(), None);
    }

    #[test]
    fn steps_round_the_ends_and_moves_a_tab() {
        let mut tabs = holding(&["a", "b", "c"], 0);
        tabs.step(-1);
        assert_eq!(tabs.active(), Some(&"c"));
        tabs.step(1);
        assert_eq!(tabs.active(), Some(&"a"));
        tabs.insert(3, "a");
        assert_eq!(tabs.items(), ["b", "c", "a"]);
        assert_eq!(tabs.active(), Some(&"a"));
    }
}
