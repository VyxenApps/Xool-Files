//! Turns the platform's time-and-position click count into an item-scoped pair.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileClickScope {
    pub pane: usize,
    pub tab: u64,
    pub folder: PathBuf,
    pub view: u8,
}

struct PendingClick {
    scope: FileClickScope,
    path: PathBuf,
    down: u64,
    platform_count: usize,
}

#[derive(Default)]
pub(crate) struct FileClickTracker {
    down: u64,
    unconsumed_left_down: bool,
    pending: Option<PendingClick>,
}

impl FileClickTracker {
    // Observe all mouse downs (including ones outside the file view) before hit-testing.
    pub fn mouse_down(&mut self, left: bool) {
        self.down = self.down.wrapping_add(1);
        self.unconsumed_left_down = left;
        if !left {
            self.invalidate();
        }
    }

    pub fn invalidate(&mut self) {
        self.pending = None;
    }

    pub fn retain_scope(&mut self, scope: &FileClickScope) {
        if self.pending.as_ref().is_some_and(|click| &click.scope != scope) {
            self.invalidate();
        }
    }

    pub fn should_open(
        &mut self,
        scope: FileClickScope,
        path: &Path,
        platform_count: usize,
        physical_mouse: bool,
        modified: bool,
        single_click: bool,
    ) -> bool {
        let previous = self.pending.take();
        let physical_down = std::mem::take(&mut self.unconsumed_left_down);
        if modified || platform_count == 0 {
            return false;
        }
        if single_click {
            // Keep the existing opt-in behavior, including for a keyboard-generated click.
            return platform_count == 1 && (!physical_mouse || physical_down);
        }
        if !physical_mouse || !physical_down {
            return false;
        }
        if previous.is_some_and(|click| {
            click.scope == scope
                && click.path == path
                && click.down.wrapping_add(1) == self.down
                && click.platform_count.checked_add(1) == Some(platform_count)
        }) {
            return true; // A completed pair cannot be reused for a third click.
        }

        self.pending = Some(PendingClick {
            scope,
            path: path.to_path_buf(),
            down: self.down,
            platform_count,
        });
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> FileClickScope {
        FileClickScope { pane: 0, tab: 17, folder: PathBuf::from("Parent"), view: 3 }
    }

    fn click(t: &mut FileClickTracker, at: FileClickScope, path: &str, count: usize) -> bool {
        t.mouse_down(true);
        t.should_open(at, Path::new(path), count, true, false, false)
    }

    #[test]
    fn opens_only_on_the_second_click_and_consumes_the_pair() {
        let mut t = FileClickTracker::default();
        assert!(!click(&mut t, scope(), "Parent/Folder", 1));
        assert!(click(&mut t, scope(), "Parent/Folder", 2));
        assert!(!click(&mut t, scope(), "Parent/Folder", 3));
    }

    #[test]
    fn click_after_opening_a_folder_does_not_open_the_item_under_the_pointer() {
        let mut t = FileClickTracker::default();
        let mut child = scope();
        child.folder.push("Folder");
        assert!(!click(&mut t, scope(), "Parent/Folder", 1));
        assert!(click(&mut t, scope(), "Parent/Folder", 2));
        assert!(!click(&mut t, child.clone(), "Parent/Folder/Item", 3));
        assert!(click(&mut t, child, "Parent/Folder/Item", 4));
    }

    #[test]
    fn cannot_double_click_two_different_items() {
        let mut t = FileClickTracker::default();
        assert!(!click(&mut t, scope(), "Parent/A", 1));
        assert!(!click(&mut t, scope(), "Parent/B", 2));
        assert!(click(&mut t, scope(), "Parent/B", 3));
    }

    #[test]
    fn pane_tab_folder_and_view_each_scope_the_pair() {
        for field in 0..4 {
            let mut t = FileClickTracker::default();
            let mut other = scope();
            match field {
                0 => other.pane = 1,
                1 => other.tab = 29,
                2 => other.folder.push("Another"),
                3 => other.view = 1,
                _ => unreachable!(),
            }
            assert!(!click(&mut t, scope(), "Search/Same item", 1));
            assert!(!click(&mut t, other, "Search/Same item", 2));
        }
    }

    #[test]
    fn returning_to_a_scope_does_not_reuse_a_prior_click() {
        let mut t = FileClickTracker::default();
        assert!(!click(&mut t, scope(), "Parent/A", 1));
        let mut other = scope();
        other.folder.push("Another");
        t.retain_scope(&other);
        t.retain_scope(&scope());
        assert!(!click(&mut t, scope(), "Parent/A", 2));
    }

    #[test]
    fn intervening_mouse_down_and_platform_count_reset_break_the_pair() {
        let mut t = FileClickTracker::default();
        assert!(!click(&mut t, scope(), "Parent/A", 1));
        t.mouse_down(true); // Element outside the file view.
        assert!(!click(&mut t, scope(), "Parent/A", 2));
        assert!(!click(&mut t, scope(), "Parent/A", 1));
        assert!(click(&mut t, scope(), "Parent/A", 2));
    }

    #[test]
    fn selection_modifiers_and_nonphysical_clicks_do_not_open_or_start_pairs() {
        let mut t = FileClickTracker::default();
        let p = Path::new("Parent/A");
        t.mouse_down(true);
        assert!(!t.should_open(scope(), p, 1, true, true, false));
        assert!(!click(&mut t, scope(), "Parent/A", 2));
        assert!(!t.should_open(scope(), p, 3, false, false, false));
        t.mouse_down(false);
        assert!(!t.should_open(scope(), p, 3, true, false, false));
    }

    #[test]
    fn opt_in_single_click_is_kept_but_does_not_seed_double_clicks() {
        let mut t = FileClickTracker::default();
        let p = Path::new("Parent/A");
        t.mouse_down(true);
        assert!(t.should_open(scope(), p, 1, true, false, true));
        assert!(!click(&mut t, scope(), "Parent/A", 2));
        t.mouse_down(true);
        assert!(!t.should_open(scope(), p, 1, true, true, true));
    }
}

