//! What the app walked past fades behind it: covers and pages nobody came back
//! to are let go of, and load again when somebody does.
use super::*;
use sillage::{process, Pace, Sillage};

/// From this much RAM on, traces fade in a hurry.
const ENOUGH: u64 = 150 * 1024 * 1024;
pub const COVERS: Pace = Pace {
    calm: Duration::from_secs(5 * 60),
    hurry: Duration::from_secs(90),
    above: ENOUGH,
};
/// Pages are small and take longer to come back than covers.
const PAGES: Pace = Pace {
    calm: Duration::from_secs(20 * 60),
    hurry: Duration::from_secs(5 * 60),
    above: ENOUGH,
};
/// The covers that were shown, by their address.
pub struct Covers(pub Sillage<String>);
impl Default for Covers {
    fn default() -> Self {
        Self(Sillage::new(COVERS))
    }
}
/// Between two looks back.
const LOOK_BACK: Duration = Duration::from_secs(5);
/// When memory is put aside: after the start, once nobody has seen the window
/// for a while, and not again before `AGAIN`. The graphics driver needs some
/// time to let go first.
const STARTED: Duration = Duration::from_secs(60);
const UNSEEN: Duration = Duration::from_secs(40);
const AGAIN: Duration = Duration::from_secs(10 * 60);

pub struct Traces {
    pages: Sillage<Route>,
    looked: Instant,
    seen: bool,
    /// Memory was given to the game that is ahead.
    gave: bool,
    /// When memory may be put aside next, and when it last was.
    aside: Instant,
    last: Instant,
}
impl Default for Traces {
    fn default() -> Self {
        let now = Instant::now();
        Self { pages: Sillage::new(PAGES), looked: now, seen: true, gave: false, aside: now + STARTED, last: now }
    }
}
impl Traces {
    pub fn step(&mut self, page: &Route) {
        self.pages.step(page, Instant::now())
    }
    fn faded(&mut self, all: &Pages, now: Instant, used: Option<u64>, stays: impl Fn(&Route) -> bool) -> Vec<Route> {
        for page in all.keys() {
            if stays(page) {
                self.pages.step(page, now);
            } else {
                self.pages.meet(page, now);
            }
        }
        self.pages.fade(now, used)
    }
    /// Whether it is time to put the memory aside. `seen` tells whether anybody
    /// can see the window.
    fn put_aside(&mut self, seen: bool, used: Option<u64>, now: Instant) -> bool {
        if seen != self.seen {
            self.seen = seen;
            self.aside = self.aside.max(self.last + AGAIN);
            if !seen {
                self.aside = now + UNSEEN;
            }
        }
        // Most of what a start or a long walk needed is not touched again. In
        // use that is worth a slower frame only when there is much of it.
        let due = now >= self.aside && (!seen || used.is_some_and(|b| b > ENOUGH));
        if due {
            (self.last, self.aside) = (now, now + AGAIN);
        }
        due
    }
}

impl Desk {
    /// Whether an answer is on its way that somebody waits for. It is taken in a frame.
    pub fn expects(&self) -> bool {
        !self.loading.is_empty() || self.pending.is_some() || self.v.pending_play.is_some() || self.dj.busy() || self.audio.audio_loading
    }
    /// Pages that stay, whether somebody looks at them or not.
    pub fn page_stays(&self, k: &Route) -> bool {
        *k == self.route
            || *k == Route::Profile
            || matches!(k, Route::Home(_) | Route::Library(_))
            || k.uri() == LIKED
            // "Show all" pages are made of a shelf, and searches of what was typed.
            || (matches!(k, Route::Search(_) | Route::Cards(_)) && (self.v.past.contains(k) || self.v.forward.contains(k)))
            || Some(k) == self.v.wall_route.as_ref()
            || Some(k) == self.v.restore.as_ref()
            || Some(k) == self.v.pending_play.as_ref()
            || self.v.apple.wants.contains(k)
    }

    /// Looks back now and then, and lets go of what has faded.
    pub fn fade_traces(&mut self, ctx: &mut Context, seen: bool) {
        // A window at rest draws nothing, and its traces fade all the same.
        ctx.request_repaint_after(6 * LOOK_BACK);
        let now = Instant::now();
        // A game that starts needs the room at once.
        if self.v.in_game != self.traces.gave {
            self.traces.gave = self.v.in_game;
            if self.v.in_game && !self.extra.games.keep_memory {
                self.look_back(ctx, now, Some(u64::MAX));
                process::put_aside();
            }
        }
        if now.duration_since(self.traces.looked) < LOOK_BACK {
            return;
        }
        self.traces.looked = now;
        let used = process::used();
        self.look_back(ctx, now, used);
        if self.traces.put_aside(seen, used, now) {
            process::put_aside();
        }
    }

    fn look_back(&mut self, ctx: &mut Context, now: Instant, used: Option<u64>) {
        self.art.fade(ctx, now, used);
        // An open window with an artist, or a menu, uses a page without asking.
        let busy = self.v.artist_modal.is_some() || self.v.menu.is_some();
        let mut traces = std::mem::take(&mut self.traces);
        let gone = traces.faded(&self.pages, now, used, |p| busy || self.page_stays(p));
        self.traces = traces;
        for page in gone {
            self.pages.remove(&page);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_is_put_aside_when_there_is_much_or_nobody_looks() {
        let mut t = Traces::default();
        let now = t.last;
        let (much, little) = (Some(ENOUGH + 1), Some(ENOUGH / 2));
        assert!(!t.put_aside(true, much, now), "it is starting");
        assert!(!t.put_aside(true, little, now + STARTED));
        assert!(t.put_aside(true, much, now + STARTED));
        assert!(!t.put_aside(true, much, now + STARTED * 2), "not again and again");
        let hidden = now + STARTED * 2;
        assert!(!t.put_aside(false, little, hidden));
        assert!(!t.put_aside(false, little, hidden + UNSEEN / 2));
        assert!(t.put_aside(false, little, hidden + UNSEEN));
        assert!(!t.put_aside(false, little, hidden + UNSEEN * 2));
        assert!(t.put_aside(false, little, hidden + UNSEEN + AGAIN));
        let back = hidden + UNSEEN + AGAIN * 2;
        assert!(!t.put_aside(true, much, back - Duration::from_secs(1)), "nor right after it is back");
        assert!(t.put_aside(true, much, back));
    }

    #[test]
    fn pages_fade_behind_the_one_that_is_open() {
        let (here, left, back) = (Route::item("a:here"), Route::item("a:left"), Route::item("a:back"));
        let page = || Arc::new(Page::List(PlaylistPage::default()));
        let mut all: Pages = [&here, &left, &back].map(|r| (r.clone(), page())).into_iter().collect();
        let (mut t, now) = (Traces::default(), Instant::now());
        let stays = |r: &Route| *r == here;
        assert!(t.faded(&all, now, Some(0), stays).is_empty());
        t.pages.step(&back, now + PAGES.hurry);
        let later = now + PAGES.hurry + Duration::from_secs(1);
        assert!(t.faded(&all, later, Some(0), stays).is_empty(), "there is room");
        assert_eq!(t.faded(&all, later, Some(ENOUGH + 1), stays), [left.clone()]);
        all.remove(&left);
        assert_eq!(t.faded(&all, now + PAGES.calm * 2, None, stays), [back]);
    }
}
