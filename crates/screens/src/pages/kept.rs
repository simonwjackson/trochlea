//! A list as the app told it, with what he just removed still in its place, so that he can undo it (R2).

/// Things that have a name of their own, such as an id.
pub(super) trait Same {
    fn same(&self, other: &Self) -> bool;
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kept<T> {
    told: Vec<T>,
    /// What the last event no longer has, and where it stood.
    gone: Vec<(usize, T)>,
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self {
            told: Vec::new(),
            gone: Vec::new(),
        }
    }
}

impl<T: Same + Clone> Kept<T> {
    /// The app told the list again. What `stays` says yes to keeps its place, also when it is no longer there.
    pub fn tell(&mut self, told: Vec<T>, stays: impl Fn(&T) -> bool) {
        let shown = self.shown();
        let missing = |thing: &T| !told.iter().any(|other| other.same(thing));
        self.gone = shown
            .into_iter()
            .enumerate()
            .filter(|(_, thing)| stays(thing) && missing(thing))
            .collect();
        self.told = told;
    }

    /// The time to undo is over.
    pub fn settle(&mut self) {
        self.gone.clear();
    }

    pub fn shown(&self) -> Vec<T> {
        let mut all = self.told.clone();
        for (place, thing) in &self.gone {
            if !all.iter().any(|other| other.same(thing)) {
                all.insert((*place).min(all.len()), thing.clone());
            }
        }
        all
    }

    pub fn change(&mut self, mut change: impl FnMut(&mut T)) {
        self.told.iter_mut().for_each(&mut change);
        self.gone.iter_mut().for_each(|(_, thing)| change(thing));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Same for u8 {
        fn same(&self, other: &Self) -> bool {
            self == other
        }
    }

    #[test]
    fn r2_what_he_removed_stands_where_it_was_until_the_time_is_over() {
        let mut list = Kept::default();
        list.tell(vec![1, 2, 3, 4], |_| false);
        list.tell(vec![1, 3, 4], |thing| *thing == 2);
        assert_eq!(list.shown(), [1, 2, 3, 4]);
        // Told again for another reason, with one more behind it.
        list.tell(vec![1, 3, 4, 5], |thing| *thing == 2);
        assert_eq!(list.shown(), [1, 2, 3, 4, 5]);
        list.settle();
        assert_eq!(list.shown(), [1, 3, 4, 5]);
    }

    #[test]
    fn r2_what_he_brought_back_is_there_once() {
        let mut list = Kept::default();
        list.tell(vec![1, 2], |_| false);
        list.tell(vec![1], |thing| *thing == 2);
        list.tell(vec![1, 2], |thing| *thing == 2);
        assert_eq!(list.shown(), [1, 2]);
    }

    #[test]
    fn what_he_did_not_touch_goes_at_once() {
        let mut list = Kept::default();
        list.tell(vec![1, 2, 3], |_| false);
        list.tell(vec![3], |thing| *thing == 2);
        assert_eq!(list.shown(), [3, 2]);
        list.tell(vec![3], |_| false);
        assert_eq!(list.shown(), [3]);
    }
}
