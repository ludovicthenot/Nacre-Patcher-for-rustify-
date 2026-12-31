//! The search field: one drop of glass. It rests small, stretches when it is
//! used and pours down into the search history.
use super::*;
use look::smooth;

pub const HEIGHT: f32 = 42.;
const SIZE: f32 = 15.;
/// Left edge to the text, behind the magnifier.
const TEXT: f32 = 39.;
/// Space between the field and the history.
const GAP: f32 = 10.;
/// Seconds a word stays before the next one takes its place.
const WORD: f64 = 3.6;
const WORDS: [&str; 5] = ["Songs", "Artists", "Albums", "Playlists", "Podcasts"];

/// How far the row `n` of the history has come when the drop is open by `t`.
fn pour(t: f32, n: f32) -> f32 {
    smooth(t * 1.7 - 0.35 - 0.07 * n.min(5.))
}

/// Height of a stretching drop. The faster it moves, the flatter it gets, the
/// way a liquid keeps its volume.
fn squeezed(speed: f32) -> f32 {
    HEIGHT - (speed.abs() * 0.0032).min(6.)
}

impl Desk {
    /// The drop in its place in the toolbar, `a`, in the middle of it or at its `left` end. The history
    /// ends above `bottom`. In the lower half of the window it pours upwards.
    pub fn search_drop(&mut self, ctx: &mut Context, a: Rect, bottom: f32, chrome: f32, words: f32, left: bool) {
        let up = a.center().y > ctx.screen.center().y;
        let still = self.extra.reduce || ctx.theme.reduce_motion;
        let full = a.width();
        // At rest the drop is as wide as the longest word needs, so it keeps
        // still while the words change.
        let name = tr("Search");
        let name_w = ctx.measure(name, SIZE, Weight::Semibold).x;
        let word_w = WORDS.iter().fold(0., |w: f32, s| w.max(ctx.measure(tr(s), SIZE, Weight::Regular).x));
        let rest = (TEXT + name_w + 7. + word_w + 22.).min(full);

        // `editing` starts every frame as false, so the drop keeps its own note.
        let typing_id = Id::new("search-typing");
        let typing = self.v.focus_search || ctx.get::<bool>(typing_id);
        // The keys can go on from the field to the searches below it.
        let used = typing || self.v.search_history_open || !self.v.query.is_empty() || matches!(self.route, Route::Search(_));
        let over = !used && ctx.input.pointer.is_some_and(|p| self.v.search_rect.contains(p));
        let target = if used { full } else { rest + if over { 12. } else { 0. } };
        // It lands with a hint of a wobble when opened and calmly when closed.
        let id = Id::new("search-drop");
        let mut width: Spring = ctx.get(id);
        let tuning = ctx.tuning(if used { Tuning::new(0.44, 0.76) } else { Tuning::new(0.40, 1.) });
        if width.step(target, tuning, ctx.dt) {
            ctx.request_repaint();
        }
        ctx.set(id, width);
        let h = if still { HEIGHT } else { squeezed(width.velocity) };
        let long = width.value.clamp(HEIGHT, a.width().max(HEIGHT));
        let mid = if left { a.left() + long * 0.5 } else { a.center().x };
        let drop = Rect::from_center_size(vec2(mid, a.center().y), vec2(long, h));
        self.v.search_rect = drop;
        // 0 at rest, 1 stretched.
        let wide = ((width.value - rest) / (full - rest).max(1.)).clamp(0., 1.);

        let items = self.history_items();
        let row_h = 64.;
        let pad = 14.;
        let natural = if items.is_empty() {
            GAP + pad + 28. + 6. + 48. + 6. + 36.
        } else {
            GAP + pad + 28. + 6. + items.len() as f32 * row_h + 6. + 36.
        };
        let below = natural.min(if up { drop.top() - ctx.screen.bottom() * 0.28 } else { bottom - 10. - drop.bottom() }.max(112.));
        let poured = |by: f32| if up { Rect { min: drop.min - vec2(0., by), max: drop.max } } else { Rect { min: drop.min, max: drop.max + vec2(0., by) } };
        let mut open = self.v.search_history_open
            && !self.v.expanded
            && !self.v.fullscreen;
        if open {
            let sheet = poured(below);
            let out = ctx
                .input
                .pointer
                .is_some_and(|p| ctx.input.pressed && !sheet.contains(p));
            let blur = !typing && ctx.key_focus().is_none() && !ctx.input.down && !ctx.input.pressed && !ctx.input.released;
            if out || !ctx.input.focused || blur {
                open = false;
                if out || blur {
                    ctx.set_focus(None);
                }
            }
        }
        self.v.search_history_open = open;
        // First it stretches, then it pours.
        let t = ctx
            .animate_bool(Id::new("search-pour"), open && wide > 0.72, Tuning::new(0.42, 0.88))
            .max(0.);
        let sheet = poured(below * t);
        let radius = h * 0.5 + (26. - h * 0.5) * t.min(1.);
        let corner = if t > 0.001 { Corner::Radius(radius) } else { Corner::Capsule };

        let mut remove: Option<String> = None;
        // What the keys can reach: the rows, then all there is.
        let (mut rows, mut reach): (Vec<Id>, Vec<Id>) = Default::default();
        let (mut foot, mut browse) = (None::<Rect>, false);
        let mut clear = false;
        let mut opened: Option<(RecentItem, Rect, bool, Icon)> = None;
        let loading = self.v.history_loading;
        Panel::new("search", sheet)
            .presence(chrome)
            .padding(0.)
            .corner(corner)
            .show(ctx, |ui| {
                let shown = ui.opacity * words;
                let hint = if full < 365. {
                    tr("Search or paste a link")
                } else {
                    tr("Search songs, artists, podcasts or paste a link")
                };
                let (layer, inner) = (ui.layer, ui.id);
                let line = Rect::from_center_size(drop.center(), vec2(drop.width() - 6., 36.));
                let surface = ui.surface;
                let submit = ui.ctx.input.key(Key::Enter) && !self.dj.editing && self.v.menu.is_none();
                let submit = !self.pick_suggestion(ui.ctx) && submit;
                let r = {
                    let mut ui = Ui::new(ui.ctx, layer, inner.with("line"), line);
                    ui.opacity = shown;
                    ui.surface = surface;
                    let field = TextEdit::new(&mut self.v.query).search().text_only();
                    ui.add(field.hint(hint).width(line.width()))
                };
                self.search_words(ui, drop, wide, r.focused, over, hint, name_w);
                ui.ctx.access_label(r.id, tr("Search"));
                ui.ctx.set(typing_id, r.focused);
                self.searched(ui, &r, submit);
                if t > 0.004 {
                    let top = if up { drop.top() - below + pad } else { drop.bottom() + GAP };
                    let list = rect(drop.left() + pad, top, drop.width() - pad * 2., below - GAP - pad);
                    let clip = ui.clip.intersect(sheet);
                    let mut ui = Ui::new(ui.ctx, layer, inner.with("history"), list);
                    let ui = &mut ui;
                    ui.clip = clip;
                    ui.surface = surface;
                    let shown = shown * smooth(t * 1.5 - 0.2);
                    ui.opacity = shown;
                    ui.spacing = 6.;
                    let h = row(ui, 28.);
                    text(ui, h, tr("Search history"), 17., Weight::Bold, WHITE);
                    if items.is_empty() {
                        let a = row(ui, 48.);
                        text(
                            ui,
                            a,
                            if loading {
                                tr("Loading history…")
                            } else {
                                tr("No recent searches yet.")
                            },
                            14.,
                            Weight::Regular,
                            MUTED,
                        );
                    } else {
                        let list_h = (ui.available_height() - 48.).max(30.);
                        ScrollArea::new()
                            .id("search-history-list")
                            .height(list_h)
                            .fade(4., 14.)
                            .show(ui, |ui| {
                                ui.spacing = 0.;
                                for (i, item) in items.iter().enumerate() {
                                    let b = row(ui, row_h);
                                    let come = pour(t, i as f32 + 1.);
                                    let b = b.translate(vec2(0., -14. * (1. - come)));
                                    ui.opacity = shown * come;
                                    if !b.intersects(&ui.clip) {
                                        continue;
                                    }
                                    let (r, hover) = hit(
                                        ui,
                                        ("history-row", i, &item.uri),
                                        b,
                                        item_title(&item.uri, &item.title),
                                    );
                                    let forget = ui.make_id(("history-remove", i, &item.uri));
                                    rows.push(r.id);
                                    reach.extend([r.id, forget]);
                                    let inside = ui
                                        .ctx
                                        .input
                                        .pointer
                                        .is_some_and(|p| r.rect.contains(p) && ui.clip.contains(p))
                                        || ui.ctx.shows_focus(r.id)
                                        || ui.ctx.shows_focus(forget);
                                    ui.painter().fill(
                                        b,
                                        14.,
                                        Color::white(if inside { 1. } else { hover } * 0.09),
                                    );
                                    let round = item.kind == EntityKind::Artist
                                        || item.uri.starts_with("spotify:user:")
                                        || item.uri.starts_with("spotify:author:");
                                    let fallback = if item.uri.starts_with("spotify:user:") {
                                        Icon::User
                                    } else if item.uri == LIKED
                                        || item.uri == COLLECTION_TRACKS_URI
                                        || item.uri == LIKED_SONGS_URI
                                    {
                                        Icon::Heart
                                    } else {
                                        Icon::Music
                                    };
                                    let art_rect = sub(b, 4., 6., 52., 52.);
                                    self.cover(ui, art_rect, &item.art, round, fallback);
                                    text(
                                        ui,
                                        sub(b, 66., 9., (b.width() - 112.).max(80.), 25.),
                                        item_title(&item.uri, &item.title),
                                        15.5,
                                        Weight::Semibold,
                                        WHITE,
                                    );
                                    text(
                                        ui,
                                        sub(b, 66., 34., (b.width() - 112.).max(80.), 21.),
                                        &subtitle(&item.subtitle),
                                        13.,
                                        Weight::Regular,
                                        MUTED,
                                    );
                                    let xa = ui.ctx.animate_bool(
                                        ui.make_id(("history-x", i, &item.uri)),
                                        inside && open,
                                        Tuning::SNAP,
                                    );
                                    // It is there for the keys before it can be seen.
                                    if open {
                                        let old = ui.opacity;
                                        ui.opacity *= xa.clamp(0., 1.);
                                        if icon(
                                            ui,
                                            ("history-remove", i, &item.uri),
                                            sub(b, b.width() - 44., 14., 36., 36.),
                                            Icon::Close,
                                            tr("Remove from recent searches"),
                                            false,
                                        ) {
                                            remove = Some(item.uri.clone());
                                        }
                                        ui.opacity = old;
                                    }
                                    if open && r.clicked() {
                                        opened = Some((item.clone(), art_rect, round, fallback));
                                    }
                                }
                                ui.opacity = shown;
                            });
                        let f = row(ui, 36.);
                        let w = ui.ctx.measure(tr("Clear search history"), 13.5, Weight::Semibold).x + 42.;
                        let f = sub(f, 0., 0., w.min(f.width() * 0.5), 36.);
                        foot = Some(f);
                        let (fr, fh) = hit(ui, "clear-search-history", f, tr("Clear search history"));
                        reach.push(fr.id);
                        ui.painter().fill(f, 12., Color::white(fh * 0.06));
                        ui.painter().icon(
                            vec2(f.left() + 15., f.center().y),
                            16.,
                            Icon::Trash,
                            MUTED.lerp(WHITE, fh),
                        );
                        text(
                            ui,
                            sub(f, 30., 0., f.width() - 34., 36.),
                            tr("Clear search history"),
                            13.5,
                            Weight::Semibold,
                            MUTED.lerp(WHITE, fh),
                        );
                        if open && fr.clicked() {
                            clear = true;
                        }
                    }
                    let f = foot.unwrap_or_else(|| {
                        let a = row(ui, 36.);
                        sub(a, 0., 0., 0., 36.)
                    });
                    let name = tr("Browse categories");
                    let w = button_width(ui, name, 13., 28., 120.).min(list.right() - f.right());
                    let (key, at) = ("browse-from-history", rect(list.right() - w, f.top() + 2., w, 32.));
                    reach.push(ui.make_id(key));
                    browse = chip(ui, key, at, name, 13., false) && open;
                }
            });
        if let Some(field) = self.v.search_id.filter(|_| open) {
            let step = ctx.input.take_key(Key::Down) as i32 - ctx.input.take_key(Key::Up) as i32;
            // The field comes before the first one.
            let at = rows.iter().position(|r| ctx.shows_focus(*r)).map(|n| n as i32);
            let next = at.or(self.v.searching.then_some(-1)).map(|at| at + step).filter(|_| step != 0);
            match next {
                Some(-1) => ctx.focus_with_keys(field),
                Some(n) => {
                    if let Some(row) = usize::try_from(n).ok().and_then(|n| rows.get(n)) {
                        ctx.focus_with_keys(*row)
                    }
                }
                None => {}
            }
            // The button that was pressed goes away.
            if (remove.is_some() || clear) && ctx.key_focus().is_some_and(|f| reach.contains(&f)) {
                ctx.focus_with_keys(field)
            } else if ctx.key_focus().is_some_and(|f| f != field && !reach.contains(&f)) {
                // The keys went on to the page.
                self.v.search_history_open = false;
                ctx.request_repaint()
            }
        }
        if let Some(uri) = remove {
            self.remove_history_item(&uri);
        }
        if clear {
            self.clear_history();
        }
        if browse {
            self.v.search_history_open = false;
            ctx.set_focus(None);
            self.go(Route::Search(String::new()))
        }
        if let Some((item, from, round, fallback)) = opened {
            self.v.search_history_open = false;
            self.v.editing = false;
            self.v.query.clear();
            ctx.set_focus(None);
            if let Some(route) = Route::link(&item.uri) {
                if !self.morph_open_overlay(route.clone(), item.art.clone(), round, fallback, from)
                {
                    self.go(route);
                }
            } else {
                self.go(Route::Search(item.title));
            }
        }
    }

    /// What the drop says while nothing is typed, and the magnifier.
    #[allow(clippy::too_many_arguments)]
    fn search_words(
        &mut self,
        ui: &mut Ui,
        drop: Rect,
        wide: f32,
        focused: bool,
        over: bool,
        hint: &str,
        name_w: f32,
    ) {
        let still = self.extra.reduce || self.extra.eco || ui.ctx.theme.reduce_motion;
        let shown = ui.opacity;
        let clip = ui.clip;
        ui.clip = clip.intersect(drop);
        let lit = ui.ctx.animate_bool(Id::new("search-lit"), focused || over, Tuning::SNAP);
        // The magnifier circles while something is being looked for.
        let busy = !self.v.search_loading.is_empty() || self.v.search_at.is_some();
        let busy = ui.ctx.animate_bool(Id::new("search-busy"), busy && !still, Tuning::SMOOTH);
        let mut lens = vec2(drop.left() + 25., drop.center().y);
        if busy > 0.01 {
            ui.ctx.request_repaint();
            let turn = (ui.ctx.time * 7.).rem_euclid(std::f64::consts::TAU) as f32;
            lens += vec2(turn.cos(), turn.sin()) * 2.6 * busy;
        }
        ui.painter().icon(lens, 17. + 1.5 * wide, Icon::Search, look::MUTED.lerp(WHITE, lit));

        if self.v.query.is_empty() {
            let line = |x: f32, w: f32| rect(x, drop.center().y - 12., w, 24.);
            let x = drop.left() + TEXT;
            let small = 1. - smooth(wide * 3.);
            if small > 0.004 {
                ui.opacity = shown * small;
                text(ui, line(x, name_w + 2.), tr("Search"), SIZE, Weight::Semibold, WHITE.fade(0.86 + 0.14 * lit));
                let x = x + name_w + 7.;
                let a = line(x, (drop.right() - 12. - x).max(1.));
                let c = look::MUTED;
                let word = Id::new("search-word");
                if still || !ui.ctx.input.focused {
                    // In a window that is not used the word stays, or it would
                    // draw the whole window for each new one.
                    let n = if still { 0 } else { ui.ctx.try_get::<usize>(word).unwrap_or(0) };
                    text(ui, a, tr(WORDS[n % WORDS.len()]), SIZE, Weight::Regular, c);
                } else {
                    let (n, age) = ((ui.ctx.time / WORD) as usize, (ui.ctx.time % WORD) as f32);
                    ui.ctx.set(word, n);
                    let old = tr(WORDS[(n + WORDS.len() - 1) % WORDS.len()]);
                    look::rise(ui, a, old, SIZE, Weight::Regular, c, age, true, 1.);
                    look::rise(ui, a, tr(WORDS[n % WORDS.len()]), SIZE, Weight::Regular, c, age, false, 1.);
                    ui.ctx.request_repaint_after(Duration::from_secs_f64(WORD - age as f64));
                }
            }
            if wide > 0.35 {
                let age = look::entrance(ui.ctx, "search-hint");
                ui.opacity = shown * smooth((wide - 0.35) * 3.);
                // Room for the caret in front of the first letter.
                let x = x + 4.;
                let a = line(x, (drop.right() - 16. - x).max(1.));
                look::rise(ui, a, hint, SIZE, Weight::Regular, look::MUTED, age, false, 1.);
            }
        }
        ui.opacity = shown;
        ui.clip = clip;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_drop_flattens_while_it_moves() {
        assert_eq!(squeezed(0.), HEIGHT);
        assert!(squeezed(900.) < squeezed(300.));
        assert_eq!(squeezed(900.), squeezed(-900.));
        assert!(squeezed(1e6) >= HEIGHT - 6.);
    }
    #[test]
    fn the_history_pours_from_the_top() {
        for n in 0..8 {
            assert_eq!(pour(0., n as f32), 0.);
            assert_eq!(pour(1., n as f32), 1.);
            assert!(pour(0.5, n as f32) >= pour(0.5, n as f32 + 1.));
        }
    }
}
