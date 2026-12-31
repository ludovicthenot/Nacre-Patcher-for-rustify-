//! Films the page about what was listened to, the story and the picture to share, with invented music.
use super::*;
use crate::ledger::{Ledger, Play, Song, DAY};

/// A year of somebody who does not exist. The numbers are the same every time.
pub fn year(desk: &mut Desk) -> Ledger {
    let today = ledger::clock().div_euclid(DAY);
    let songs: Vec<Track> = lab::fixture::all_tracks();
    let mut all = Ledger { songs: songs.iter().map(Song::from).collect(), ..Default::default() };
    let mut seed = 7u64;
    let mut dice = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for back in (0..360).rev() {
        let day = today - back;
        if back > 9 && dice(5) == 0 {
            continue;
        }
        for _ in 0..4 + dice(26) {
            let hour = [8, 9, 12, 17, 18, 20, 21, 21, 22, 22, 23][dice(11) as usize];
            let song = (dice(songs.len() as u64) * dice(songs.len() as u64) / songs.len() as u64) as u32;
            all.plays.push(Play { at: day * DAY + hour * 3600 + dice(3600) as i64, ms: 120_000 + dice(110_000) as u32, song })
        }
    }
    let now = ledger::clock();
    all.plays.retain(|p| p.at < now);
    all.plays.sort_by_key(|p| p.at);
    desk.v.stats.ledger = Some(Arc::new(all.clone()));
    all
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the stats into RUSTIFY_DEMO_DIR"]
async fn stats_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    host.ctx.set_accessibility(true);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("52-stats-{name}.png"))).unwrap()
    };
    let mut now = 28_000u64;
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = playing(6, now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
        }
    };
    app.desk.v.stats.ledger = Some(Arc::default());
    app.desk.go(Route::Stats);
    to(&mut host, &mut app, 2_600, &[E::Focus(true), E::PointerMoved(vec2(40., 20.))]);
    save(&host, "0-empty");
    year(&mut app.desk);
    app.desk.v.stats.digest = None;
    app.desk.v.stats.span = ledger::Span::Month;
    for n in 0..4 {
        to(&mut host, &mut app, 160, &[]);
        save(&host, &format!("1-month-{n}"));
    }
    to(&mut host, &mut app, 1_800, &[]);
    save(&host, "1-month-9");
    app.desk.v.stats.span = ledger::Span::Year;
    to(&mut host, &mut app, 2_200, &[E::PointerMoved(vec2(620., 520.))]);
    save(&host, "2-year");
    for n in 0..3 {
        to(&mut host, &mut app, 1_200, &[E::Scroll(vec2(0., -560.))]);
        save(&host, &format!("3-down-{n}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the picture to share into RUSTIFY_DEMO_DIR"]
async fn card_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    host.ctx.set_accessibility(true);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("53-card-{name}.png"))).unwrap()
    };
    let mut now = 28_000u64;
    app.state = playing(6, now);
    sung_lyrics(&mut app, 20_000, "SYLLABLE_SYNCED");
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = playing(6, now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
        }
    };
    to(&mut host, &mut app, 800, &[E::Focus(true), E::PointerMoved(vec2(40., 20.))]);
    let song = app.state.now_playing.clone().unwrap();
    app.desk.share_song(&mut host.ctx, &song, None);
    for n in 0..3 {
        to(&mut host, &mut app, 90, &[]);
        std::thread::sleep(Duration::from_millis(60));
        save(&host, &format!("0-opens-{n}"));
    }
    let cover = lab::fixture::image("fixture:ferry.jpg").expect("a drawn cover");
    app.desk.shot_arrived(&mut host.ctx, card::Shot::of(&cover).map(Arc::new));
    to(&mut host, &mut app, 1_200, &[]);
    save(&host, "1-song");
    let press = |host: &mut Headless, app: &mut Scripted, label: &str, to: &mut dyn FnMut(&mut Headless, &mut Scripted, u64, &[E])| {
        let at = host.ctx.access_nodes().iter().rev().find(|n| n.label == label).map(|n| n.rect.center()).unwrap_or_else(|| panic!("{label}"));
        to(host, app, 48, &[E::PointerMoved(at)]);
        to(host, app, 48, &[E::PointerDown]);
        to(host, app, 120, &[E::PointerUp]);
    };
    press(&mut host, &mut app, "Lyrics", &mut to);
    save(&host, "2-lines-0");
    to(&mut host, &mut app, 900, &[]);
    save(&host, "2-lines-9");
    press(&mut host, &mut app, "Square", &mut to);
    save(&host, "3-square-0");
    press(&mut host, &mut app, "Mother-of-pearl", &mut to);
    to(&mut host, &mut app, 900, &[]);
    save(&host, "3-square-9");
    // What the file holds, in every shape and look.
    let shot = app.desk.v.card.as_ref().and_then(card::Share::shot).expect("the cover");
    let all = year(&mut app.desk);
    let clock = ledger::clock();
    let digest = all.digest(ledger::Period::of(ledger::Span::Year, clock.div_euclid(DAY), 0), clock);
    let lines = ["Lanterns along the quiet water", "Every colour learns to breathe"].map(String::from).to_vec();
    let kinds = [("song", card::Kind::Song), ("lines", card::Kind::Lines(lines)), ("recap", card::Kind::Recap(Box::new(wrapped::recap(&all, &digest, wrapped::Story::Record))))];
    for (name, kind) in kinds {
        let title = if name == "recap" { "My 2026".into() } else { song.title.clone() };
        let card = card::Card { kind, title, names: song.artist_names.clone(), color: Color::hex(shot.color) };
        for shape in card::Shape::ALL {
            for dress in card::Dress::ALL.into_iter().chain(wrapped::Story::ALL.map(card::Dress::Story)).filter(|d| name == "recap" || !matches!(d, card::Dress::Story(_))) {
                let img = card::paint(&card, shape, dress, Some(&shot), Language::English).unwrap();
                img.save(dir.join(format!("54-{name}-{shape:?}-{dress:?}.png"))).unwrap()
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the concerts of an artist into RUSTIFY_DEMO_DIR"]
async fn gigs_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    host.ctx.set_accessibility(true);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("55-gigs-{name}.png"))).unwrap()
    };
    let mut now = 28_000u64;
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = playing(6, now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
        }
    };
    app.desk.go(Route::item("spotify:artist:vera"));
    to(&mut host, &mut app, 2_600, &[E::Focus(true), E::PointerMoved(vec2(700., 420.))]);
    let find = |host: &Headless, what: &str| host.ctx.access_nodes().iter().find(|n| n.label.contains(what)).map(|n| n.rect);
    for _ in 0..12 {
        if find(&host, "The Glasshouse").is_some_and(|r| r.bottom() < 620.) {
            break;
        }
        to(&mut host, &mut app, 500, &[E::Scroll(vec2(0., -90.))]);
    }
    save(&host, "0-shelf");
    let card = find(&host, "The Glasshouse").expect("a ticket").center();
    to(&mut host, &mut app, 500, &[E::PointerMoved(card)]);
    save(&host, "1-hover");
    to(&mut host, &mut app, 80, &[E::PointerDown]);
    to(&mut host, &mut app, 120, &[E::PointerUp]);
    save(&host, "2-opens");
    to(&mut host, &mut app, 900, &[E::PointerMoved(vec2(60., 60.))]);
    save(&host, "3-asks");
    // What the shop says. The demo has no network.
    let told = |app: &mut Scripted, host: &mut Headless, n: usize, status: &str, shops: &[&str]| {
        use rustify_core::concerts::*;
        let concert = lab::fixture::concerts().remove(n);
        let guest = |id: &str, name: &str, art: &str| Guest { uri: format!("spotify:artist:{id}"), name: name.into(), art: lab::fixture::art(art) };
        let evening = Evening {
            country: "BE".into(),
            doors: "18:30".into(),
            guests: vec![guest("vera", "Vera Lund", "p_vera"), guest("teo", "Teo Marsh", "p_teo")],
            offers: shops.iter().map(|s| Offer { name: (*s).into(), url: "https://example.com".into(), price: Some(("32.50 EUR".into(), String::new())), from: String::new() }).collect(),
            status: status.into(),
            concert: concert.clone(),
        };
        app.desk.evening_arrived(&mut host.ctx, concert.uri, Some(evening))
    };
    told(&mut app, &mut host, 1, "", &["Billetweb"]);
    app.desk.concerts_arrived(&mut host.ctx, "spotify:artist:vera".into(), Vec::new());
    to(&mut host, &mut app, 900, &[]);
    save(&host, "4-told");
    let line = find(&host, "Kraków").expect("a date").center();
    to(&mut host, &mut app, 300, &[E::PointerMoved(line)]);
    to(&mut host, &mut app, 80, &[E::PointerDown]);
    to(&mut host, &mut app, 130, &[E::PointerUp]);
    save(&host, "5-glides");
    told(&mut app, &mut host, 4, "RESCHEDULED", &["Bileteria", "Kasa Starej Papierni"]);
    to(&mut host, &mut app, 900, &[]);
    save(&host, "6-two-shops");
    to(&mut host, &mut app, 40, &[E::Key(Key::Escape)]);
    to(&mut host, &mut app, 600, &[]);
    assert!(app.desk.v.gigs.is_none(), "it closes");
    for (skin, name) in [(Skin::Spotify, "spotify"), (Skin::Apple, "apple")] {
        app.desk.set_skin(&mut host.ctx, skin);
        app.desk.go(Route::home());
        to(&mut host, &mut app, 500, &[E::PointerMoved(vec2(700., 420.))]);
        app.desk.go(Route::item("spotify:artist:vera"));
        to(&mut host, &mut app, 1_500, &[]);
        for _ in 0..14 {
            if find(&host, "The Glasshouse").is_some_and(|r| r.bottom() < 620.) {
                break;
            }
            to(&mut host, &mut app, 500, &[E::Scroll(vec2(0., -90.))]);
        }
        let card = find(&host, "The Glasshouse").expect("a ticket").center();
        to(&mut host, &mut app, 500, &[E::PointerMoved(card)]);
        save(&host, &format!("7-{name}-shelf"));
        to(&mut host, &mut app, 80, &[E::PointerDown]);
        to(&mut host, &mut app, 100, &[E::PointerUp]);
        told(&mut app, &mut host, 1, "", &["Billetweb"]);
        to(&mut host, &mut app, 1_200, &[]);
        save(&host, &format!("8-{name}-window"));
        app.desk.v.gigs = None
    }
    css::set_skin(Skin::Glass);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films a note on a song into RUSTIFY_DEMO_DIR"]
async fn notes_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    host.ctx.set_accessibility(true);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("56-notes-{name}.png"))).unwrap()
    };
    let mut now = 28_000u64;
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = playing(6, now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
        }
    };
    let find = |host: &Headless, what: &str| host.ctx.access_nodes().iter().find(|n| n.label.contains(what)).map(|n| n.rect);
    let list = "spotify:playlist:m_road";
    app.desk.go(Route::item(list));
    to(&mut host, &mut app, 2_600, &[E::Focus(true), E::PointerMoved(vec2(700., 420.))]);
    let Some(Page::List(page)) = app.desk.pages.get(&Route::item(list)).map(|p| (**p).clone()) else { panic!("a playlist") };
    let (one, two, three) = (page.tracks[2].clone(), page.tracks[4].clone(), page.tracks[5].clone());
    app.desk.set_note(list, &two.uri, "Teo put this on when we crossed the border at five in the morning.");
    app.desk.set_note(list, &three.uri, "Windows down.");
    to(&mut host, &mut app, 300, &[]);
    save(&host, "0-marks");
    let row = find(&host, &one.title).expect("a song").center();
    to(&mut host, &mut app, 200, &[E::PointerMoved(vec2(row.x - 120., row.y))]);
    to(&mut host, &mut app, 60, &[E::SecondaryDown]);
    to(&mut host, &mut app, 700, &[]);
    save(&host, "1-menu");
    let entry = find(&host, tr("Add a note")).expect("the entry").center();
    to(&mut host, &mut app, 300, &[E::PointerMoved(entry)]);
    to(&mut host, &mut app, 60, &[E::PointerDown]);
    to(&mut host, &mut app, 90, &[E::PointerUp]);
    save(&host, "2-opens-a");
    to(&mut host, &mut app, 90, &[]);
    save(&host, "2-opens-b");
    to(&mut host, &mut app, 700, &[]);
    save(&host, "3-empty");
    to(&mut host, &mut app, 400, &[E::Text("The first song of the first evening. We had no idea where we were going.".into())]);
    save(&host, "4-written");
    let keep = find(&host, tr("Keep")).expect("a button").center();
    to(&mut host, &mut app, 200, &[E::PointerMoved(keep)]);
    to(&mut host, &mut app, 60, &[E::PointerDown]);
    to(&mut host, &mut app, 130, &[E::PointerUp]);
    save(&host, "5-folds-a");
    to(&mut host, &mut app, 130, &[]);
    save(&host, "5-folds-b");
    to(&mut host, &mut app, 700, &[]);
    save(&host, "6-kept");
    assert!(app.desk.v.paper.is_none(), "it lands");
    assert!(app.desk.note(list, &one.uri).is_some_and(|n| n.starts_with("The first song")));
    let mark = find(&host, "crossed the border").expect("a mark").center();
    to(&mut host, &mut app, 130, &[E::PointerMoved(mark)]);
    save(&host, "7-unfolds-a");
    to(&mut host, &mut app, 700, &[]);
    save(&host, "7-unfolds-b");
    to(&mut host, &mut app, 60, &[E::PointerDown]);
    to(&mut host, &mut app, 900, &[E::PointerUp]);
    save(&host, "8-again");
    let bin = find(&host, tr("Remove the note")).expect("a bin").center();
    to(&mut host, &mut app, 300, &[E::PointerMoved(bin)]);
    to(&mut host, &mut app, 60, &[E::PointerDown]);
    to(&mut host, &mut app, 130, &[E::PointerUp]);
    save(&host, "9-falls");
    to(&mut host, &mut app, 700, &[]);
    assert!(app.desk.note(list, &two.uri).is_none(), "it is gone");
    for (skin, name) in [(Skin::Spotify, "spotify"), (Skin::Apple, "apple")] {
        app.desk.set_skin(&mut host.ctx, skin);
        to(&mut host, &mut app, 1_500, &[E::PointerMoved(vec2(700., 20.))]);
        let mark = find(&host, "The first song").expect("a mark").center();
        to(&mut host, &mut app, 1_000, &[E::PointerMoved(mark)]);
        save(&host, &format!("a-{name}-unfolds"));
        to(&mut host, &mut app, 60, &[E::PointerDown]);
        to(&mut host, &mut app, 900, &[E::PointerUp]);
        save(&host, &format!("b-{name}-paper"));
        to(&mut host, &mut app, 700, &[E::Key(Key::Escape)]);
        assert!(app.desk.v.paper.is_none(), "it closes")
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films a shared playlist into RUSTIFY_DEMO_DIR"]
async fn table_film() {
    use rustify_core::together::Member;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    host.ctx.set_accessibility(true);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("57-table-{name}.png"))).unwrap()
    };
    let mut now = 28_000u64;
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = playing(6, now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
        }
    };
    let find = |host: &Headless, what: &str| host.ctx.access_nodes().iter().rev().find(|n| n.label.contains(what)).map(|n| n.rect);
    let list = "spotify:playlist:m_road";
    app.desk.jobs.user = "mira".into();
    app.desk.go(Route::item(list));
    to(&mut host, &mut app, 2_600, &[E::Focus(true), E::PointerMoved(vec2(700., 420.))]);
    let person = |username: &str, name: &str, art: &str, owner: bool| Member { username: username.into(), name: name.into(), art: if art.is_empty() { String::new() } else { format!("fixture:{art}.jpg") }, owner };
    let seated = |app: &mut Scripted, list: &str, all: Vec<Member>, own: bool| {
        let Some(Page::List(l)) = app.desk.pages.get_mut(&Route::item(list)).map(Arc::make_mut) else { panic!("a playlist") };
        (l.members, l.shared, l.invites) = (all, true, own)
    };
    let mira = || person("mira", "Mira", "", true);
    seated(&mut app, list, vec![mira()], true);
    // Alone: from the menu.
    let more = find(&host, tr("More options")).expect("the menu").center();
    to(&mut host, &mut app, 100, &[E::PointerMoved(more)]);
    let rect = Rect::from_center_size(more, Vec2::splat(30.));
    app.desk.open_table(&mut host.ctx, list.into(), "Дорога домой".into(), rect);
    to(&mut host, &mut app, 170, &[]);
    save(&host, "0-opens");
    to(&mut host, &mut app, 1_000, &[]);
    save(&host, "1-alone");
    app.desk.v.table = None;
    seated(&mut app, list, vec![mira(), person("teo", "Teo Marsh", "p_teo", false), person("vera", "Vera Lund", "p_vera", false), person("juno", "Juno Vale", "p_juno", false)], true);
    to(&mut host, &mut app, 700, &[]);
    save(&host, "2-faces");
    let pile = find(&host, tr("Who fills this playlist")).expect("the pile").center();
    to(&mut host, &mut app, 500, &[E::PointerMoved(pile)]);
    save(&host, "3-faces-hover");
    to(&mut host, &mut app, 60, &[E::PointerDown]);
    to(&mut host, &mut app, 1_200, &[E::PointerUp]);
    save(&host, "4-table");
    let b = find(&host, tr("Copy an invitation")).expect("a button").center();
    to(&mut host, &mut app, 200, &[E::PointerMoved(b)]);
    to(&mut host, &mut app, 60, &[E::PointerDown]);
    to(&mut host, &mut app, 100, &[E::PointerUp]);
    app.desk.invited(&mut host.ctx, list.into(), Some("https://open.spotify.com/playlist/m_road?pt=demo".into()));
    to(&mut host, &mut app, 420, &[]);
    save(&host, "5-copied");
    let teo = find(&host, "Teo Marsh").expect("a face").center();
    to(&mut host, &mut app, 100, &[E::PointerMoved(teo)]);
    to(&mut host, &mut app, 60, &[E::PointerDown]);
    to(&mut host, &mut app, 700, &[E::PointerUp]);
    save(&host, "6-picked");
    app.desk.parted(&mut host.ctx, list.into(), "teo".into(), true);
    to(&mut host, &mut app, 200, &[E::PointerMoved(vec2(60., 60.))]);
    save(&host, "7-parted");
    to(&mut host, &mut app, 1_500, &[E::Key(Key::Escape)]);
    assert!(app.desk.v.table.is_none(), "it closes");
    // An invitation of somebody else.
    let other = "spotify:playlist:m_gym";
    app.desk.open_invitation(&mut host.ctx, table::invitation("https://open.spotify.com/playlist/m_gym?pt=demo").unwrap(), rect);
    to(&mut host, &mut app, 900, &[]);
    seated(&mut app, other, vec![person("loop", "Loop Collective", "loop", true), person("teo", "Teo Marsh", "p_teo", false)], false);
    to(&mut host, &mut app, 900, &[]);
    save(&host, "8-invited");
    app.desk.joined(&mut host.ctx, other.into(), true);
    to(&mut host, &mut app, 180, &[]);
    save(&host, "9-sits-down");
    to(&mut host, &mut app, 1_600, &[]);
    save(&host, "a-in");
    app.desk.joined(&mut host.ctx, other.into(), false);
    to(&mut host, &mut app, 600, &[]);
    save(&host, "b-too-late");
    to(&mut host, &mut app, 700, &[E::Key(Key::Escape)]);
    for (skin, name) in [(Skin::Spotify, "spotify"), (Skin::Apple, "apple")] {
        app.desk.set_skin(&mut host.ctx, skin);
        to(&mut host, &mut app, 1_500, &[E::PointerMoved(vec2(700., 20.))]);
        save(&host, &format!("c-{name}-faces"));
        let pile = find(&host, tr("Who fills this playlist")).expect("the pile").center();
        to(&mut host, &mut app, 300, &[E::PointerMoved(pile)]);
        to(&mut host, &mut app, 60, &[E::PointerDown]);
        to(&mut host, &mut app, 1_200, &[E::PointerUp]);
        save(&host, &format!("d-{name}-table"));
        to(&mut host, &mut app, 700, &[E::Key(Key::Escape)])
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the cover on its way to the panel, and the window about an artist, into RUSTIFY_DEMO_DIR"]
async fn panel_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    host.ctx.set_accessibility(true);
    let dressed = |ms: u64| {
        let mut s = playing(6, ms);
        Arc::make_mut(&mut s).now_playing.as_mut().unwrap().art = lab::fixture::art("ember");
        s
    };
    app.state = dressed(20_000);
    let song = app.state.now_playing.clone().unwrap();
    let artist = "spotify:artist:vera";
    if let Some(page) = lab::fixture::artist("vera") {
        app.desk.pages.insert(Route::item(artist), Arc::new(page));
    }
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("58-panel-{name}.png"))).unwrap()
    };
    let mut now = 28_000u64;
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = dressed(now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
            std::thread::sleep(Duration::from_millis(1))
        }
    };
    let press = |host: &mut Headless, app: &mut Scripted, to: &mut dyn FnMut(&mut Headless, &mut Scripted, u64, &[E]), at: Vec2| {
        to(host, app, 80, &[E::PointerMoved(at)]);
        to(host, app, 40, &[E::PointerDown]);
        to(host, app, 8, &[E::PointerUp])
    };
    let name = |host: &Headless| host.ctx.access_nodes().iter().filter(|n| n.label == song.title && n.rect.height() < 40. && n.rect.top() > 700.).map(|n| n.rect).next().expect("the name in the bar");
    let covers = |host: &Headless| host.ctx.access_nodes().iter().filter(|n| n.label == "Expand player" && n.rect.width() > 30.).map(|n| n.rect).collect::<Vec<_>>();
    for (skin, look) in [(Skin::Glass, "glass"), (Skin::Spotify, "spotify"), (Skin::Apple, "apple")] {
        app.desk.set_skin(&mut host.ctx, skin);
        app.desk.v.pane = Pane::None;
        app.desk.go(Route::item(artist));
        to(&mut host, &mut app, 2_200, &[E::Focus(true), E::PointerMoved(vec2(760., 420.))]);
        let before = name(&host);
        press(&mut host, &mut app, &mut to, before.center() - vec2(before.width() * 0.25, 0.));
        assert!(app.desk.v.pane == Pane::Details && !app.desk.v.expanded, "{look}: the name opens the panel");
        for (n, ms) in [40, 100, 140].into_iter().enumerate() {
            to(&mut host, &mut app, ms, &[]);
            save(&host, &format!("{look}-0-flies-{n}"))
        }
        to(&mut host, &mut app, 1_400, &[E::PointerMoved(vec2(600., 30.))]);
        save(&host, &format!("{look}-1-there"));
        let after = name(&host);
        assert!(after.left() < before.left() - 30., "{look}: the name moves up to where the cover was");
        assert!(covers(&host).iter().all(|r| r.top() < 700.), "{look}: the cover is on the right only");
        press(&mut host, &mut app, &mut to, after.center() - vec2(after.width() * 0.25, 0.));
        to(&mut host, &mut app, 160, &[]);
        save(&host, &format!("{look}-2-back"));
        to(&mut host, &mut app, 1_400, &[E::PointerMoved(vec2(600., 30.))]);
        save(&host, &format!("{look}-3-home"));
        assert!((name(&host).left() - before.left()).abs() < 1., "{look}: everything is as before");
        assert!(app.desk.v.pane == Pane::None && app.desk.cover_home().top() > 700.);
        if skin == Skin::Apple {
            continue;
        }
        // The window about the artist.
        to(&mut host, &mut app, 80, &[E::PointerMoved(vec2(1150., 500.))]);
        app.desk.open_artist_modal(artist, host.ctx.time);
        to(&mut host, &mut app, 168, &[]);
        save(&host, &format!("{look}-4-artist-opens"));
        to(&mut host, &mut app, 400, &[]);
        save(&host, &format!("{look}-5-artist-climbs"));
        to(&mut host, &mut app, 2_000, &[]);
        save(&host, &format!("{look}-6-artist"));
        to(&mut host, &mut app, 200, &[E::Key(Key::Right)]);
        save(&host, &format!("{look}-7-artist-turns"));
        to(&mut host, &mut app, 1_300, &[]);
        save(&host, &format!("{look}-8-artist-wide-photo"));
        to(&mut host, &mut app, 1_300, &[E::PointerMoved(vec2(960., 500.)), E::Scroll(vec2(0., -900.))]);
        save(&host, &format!("{look}-9-artist-below"));
        to(&mut host, &mut app, 700, &[E::Key(Key::Escape)]);
        assert!(app.desk.v.artist_modal.is_none(), "{look}: Escape closes it")
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the window about an artist in a narrow window into RUSTIFY_DEMO_DIR"]
async fn narrow_artist_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (820u32, 760u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    let artist = "spotify:artist:vera";
    app.desk.pages.insert(Route::item(artist), Arc::new(lab::fixture::artist("vera").expect("the demo artist")));
    let mut now = 28_000u64;
    app.state = playing(6, now);
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = playing(6, now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
            std::thread::sleep(Duration::from_millis(1))
        }
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap()
    };
    to(&mut host, &mut app, 900, &[E::Focus(true), E::PointerMoved(vec2(400., 420.))]);
    app.desk.open_artist_modal(artist, host.ctx.time);
    to(&mut host, &mut app, 2_400, &[]).save(dir.join("58-panel-narrow-0.png")).unwrap();
    to(&mut host, &mut app, 1_200, &[E::Scroll(vec2(0., -320.))]).save(dir.join("58-panel-narrow-1.png")).unwrap();
    // A theme whose cover is a part of the scenery keeps it while the panel is open.
    app.desk.v.artist_modal = None;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the page of a listener and who is behind the song into RUSTIFY_DEMO_DIR"]
async fn people_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    let faces = ["p_juno", "p_kess", "p_mint", "p_ode", "p_teo", "p_vera"];
    let model = demo_me(&app, "spotify:user:model").top_artists[0].clone();
    let face = |n: usize| Card { uri: format!("spotify:artist:face{n}"), title: ["Juno Marsh", "Kess", "Mint Parade", "Ode Lindqvist", "Teo Brandt", "Vera Lund"][n % 6].into(), art: lab::fixture::art(faces[n % 6]), round: true, ..model.clone() };
    let own = "spotify:user:demo";
    let mut me = demo_me(&app, own);
    me.recent_artists = (0..6).map(face).collect();
    me.top_artists = (1..7).map(face).collect();
    let other = "spotify:user:somebody";
    let mut they = me.clone();
    (they.uri, they.display_name, they.is_current_user) = (other.into(), "Somebody With A Rather Long Name".into(), false);
    (they.top_artists, they.top_tracks, they.recent_artists) = Default::default();
    app.desk.pages.insert(Route::User(own.into()), Arc::new(Page::User(me)));
    app.desk.pages.insert(Route::User(other.into()), Arc::new(Page::User(they)));
    let artist = "spotify:artist:vera";
    app.desk.pages.insert(Route::item(artist), Arc::new(lab::fixture::artist("vera").expect("the demo artist")));
    let sung = |ms: u64| {
        let mut s = playing(6, ms);
        let t = Arc::make_mut(&mut s).now_playing.as_mut().unwrap();
        t.uri = "spotify:track:billing".into();
        t.artists = vec![ArtistRef { name: "Vera Lund".into(), uri: artist.into() }];
        s
    };
    let person = |name: &str, role: &str, uri: Option<&str>| CreditPerson { name: name.into(), role: role.into(), uri: uri.map(String::from) };
    let people = vec![person("Vera Lund", "Main artist", Some(artist)), person("Ode Lindqvist", "Composer", None), person("Teo Brandt", "Lyricist", None), person("Kess Moreau", "Producer", None)];
    app.desk.v.side_credits = ("spotify:track:billing".into(), Some(TrackCredits { groups: vec![CreditGroup { name: "All".into(), people }], sources: Vec::new() }));
    let mut now = 28_000u64;
    app.state = sung(now);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("59-people-{name}.png"))).unwrap()
    };
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = sung(now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
            std::thread::sleep(Duration::from_millis(1))
        }
    };
    for (skin, look) in [(Skin::Glass, "glass"), (Skin::Spotify, "spotify"), (Skin::Apple, "apple")] {
        app.desk.set_skin(&mut host.ctx, skin);
        app.desk.go(Route::home());
        to(&mut host, &mut app, 900, &[E::Focus(true), E::PointerMoved(vec2(12., 420.))]);
        app.desk.go(Route::User(own.into()));
        for (n, ms) in [240, 160, 300].into_iter().enumerate() {
            to(&mut host, &mut app, ms, &[]);
            save(&host, &format!("{look}-0-comes-{n}"))
        }
        to(&mut host, &mut app, 1_600, &[]);
        save(&host, &format!("{look}-1-own"));
        to(&mut host, &mut app, 1_000, &[E::PointerMoved(vec2(800., 500.)), E::Scroll(vec2(0., -420.))]);
        save(&host, &format!("{look}-2-below"));
        app.desk.go(Route::User(other.into()));
        to(&mut host, &mut app, 2_200, &[E::PointerMoved(vec2(12., 420.))]);
        save(&host, &format!("{look}-3-other"));
        if skin == Skin::Apple {
            continue;
        }
        app.desk.v.expanded = true;
        app.desk.show_mode(0);
        to(&mut host, &mut app, 1_400, &[]);
        app.desk.v.stage.jump = true;
        for (n, ms) in [200, 160, 240].into_iter().enumerate() {
            to(&mut host, &mut app, ms, &[]);
            save(&host, &format!("{look}-4-behind-{n}"))
        }
        to(&mut host, &mut app, 1_800, &[]);
        save(&host, &format!("{look}-5-behind"));
        app.desk.v.expanded = false;
        to(&mut host, &mut app, 900, &[])
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the page of an artist into RUSTIFY_DEMO_DIR"]
async fn arena_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (size, (w, h)) in [("wide", (1340u32, 844u32)), ("small", (900, 700))] {
        let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
        if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
            i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
        }
        for id in ["vera", "juno", "teo"] {
            app.desk.pages.insert(Route::item(&format!("spotify:artist:{id}")), Arc::new(lab::fixture::artist(id).expect("the demo artist")));
        }
        let mut now = 28_000u64;
        app.state = playing(6, now);
        let save = |host: &Headless, name: &str| {
            let px = host.pixels();
            image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("60-arena-{size}-{name}.png"))).unwrap()
        };
        let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
            for n in 0..ms / 8 {
                now += 8;
                app.state = playing(6, now);
                host.step(app, 0.008, if n == 0 { first } else { &[] });
                std::thread::sleep(Duration::from_millis(1))
            }
        };
        for (skin, look, id, face) in [(Skin::Glass, "glass", "vera", "p_vera"), (Skin::Spotify, "spotify", "juno", "p_juno")] {
            app.desk.set_skin(&mut host.ctx, skin);
            app.desk.go(Route::home());
            to(&mut host, &mut app, 900, &[E::Focus(true), E::PointerMoved(vec2(12., 420.))]);
            // From a card at the left, and the page has to load first.
            let route = Route::item(&format!("spotify:artist:{id}"));
            let page = app.desk.pages.remove(&route).expect("the page");
            let from = Rect::from_min_size(vec2(260., 460.), Vec2::splat(150.));
            if !app.desk.morph_open_overlay(route.clone(), lab::fixture::art(face), true, Icon::User, from) {
                app.desk.go(route.clone())
            }
            to(&mut host, &mut app, 160, &[]);
            save(&host, &format!("{look}-0-waits"));
            to(&mut host, &mut app, 340, &[]);
            app.desk.pages.insert(route, page);
            for (n, ms) in [80, 80, 120, 160, 240, 320].into_iter().enumerate() {
                to(&mut host, &mut app, ms, &[]);
                save(&host, &format!("{look}-0-comes-{n}"))
            }
            to(&mut host, &mut app, 1_600, &[]);
            save(&host, &format!("{look}-1-there"));
            for n in 2..6 {
                to(&mut host, &mut app, 1_300, &[E::PointerMoved(vec2(w as f32 * 0.6, 500.)), E::Scroll(vec2(0., -430.))]);
                save(&host, &format!("{look}-{n}-below"))
            }
            app.desk.go(Route::item("spotify:artist:teo"));
            to(&mut host, &mut app, 2_400, &[E::PointerMoved(vec2(12., 420.))]);
            save(&host, &format!("{look}-6-no-banner"))
        }
    }
}

/// Every look with the parts that came last: the button and the bubble in the toolbar, both profiles and
/// the two views of an artist.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the newest pages in every look into RUSTIFY_DEMO_DIR"]
async fn every_look_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1500u32, 940u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    let own = "spotify:user:me";
    let me = demo_me(&app, own);
    app.desk.pages.insert(Route::User(own.into()), Arc::new(Page::User(me)));
    let artist = "spotify:artist:juno";
    app.desk.pages.insert(Route::item(artist), Arc::new(lab::fixture::artist("juno").expect("the demo artist")));
    let sung = |ms: u64| {
        let mut s = playing(6, ms);
        let t = Arc::make_mut(&mut s).now_playing.as_mut().unwrap();
        t.uri = "spotify:track:look".into();
        t.art = lab::fixture::art("p_juno");
        t.artists = vec![ArtistRef { name: "Juno Vale".into(), uri: artist.into() }];
        s
    };
    let mut now = 28_000u64;
    app.state = sung(now);
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = sung(now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
            std::thread::sleep(Duration::from_millis(1))
        }
    };
    let only = std::env::var("NACRE_LOOK").ok();
    for look in ["glass", "spotify", "apple", "orbit", "ink", "eclipse", "horizon", "rain", "blade", "ascii"] {
        if only.as_ref().is_some_and(|o| o != look) {
            continue;
        }
        let save = |host: &Headless, name: &str| {
            let px = host.pixels();
            image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("61-look-{look}-{name}.png"))).unwrap()
        };
        match look {
            "glass" => app.desk.set_skin(&mut host.ctx, Skin::Glass),
            "spotify" => app.desk.set_skin(&mut host.ctx, Skin::Spotify),
            "apple" => app.desk.set_skin(&mut host.ctx, Skin::Apple),
            theme => {
                app.desk.allow_themes(&mut host.ctx, true);
                app.desk.use_theme_named(&mut host.ctx, theme)
            }
        }
        app.desk.go(Route::home());
        to(&mut host, &mut app, 2_200, &[E::Focus(true), E::PointerMoved(vec2(12., 420.))]);
        save(&host, "0-home");
        if let Some(at) = app.desk.v.me_at {
            to(&mut host, &mut app, 700, &[E::PointerMoved(at.center())]);
            save(&host, "1-over")
        }
        app.desk.go(Route::User(own.into()));
        to(&mut host, &mut app, 360, &[E::PointerMoved(vec2(12., 420.))]);
        save(&host, "2-own-comes");
        to(&mut host, &mut app, 1_900, &[]);
        save(&host, "3-own");
        app.desk.go(Route::item(artist));
        to(&mut host, &mut app, 720, &[]);
        save(&host, "4-artist-comes");
        to(&mut host, &mut app, 1_900, &[]);
        save(&host, "5-artist");
        app.desk.v.pane = Pane::Details;
        to(&mut host, &mut app, 1_600, &[]);
        save(&host, "6-details");
        app.desk.v.pane = Pane::None;
        app.desk.v.expanded = true;
        app.desk.show_mode(0);
        to(&mut host, &mut app, 1_500, &[]);
        app.desk.v.stage.jump = true;
        to(&mut host, &mut app, 1_900, &[]);
        save(&host, "7-behind");
        app.desk.v.expanded = false;
        to(&mut host, &mut app, 900, &[])
    }
}

/// The settings of the sound, with the song on its way around the head.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the 8D settings into RUSTIFY_DEMO_DIR"]
async fn eight_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1500u32, 940u32), (700, 820)] {
        let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
        app.desk.go(Route::Settings);
        app.desk.v.settings_query = "8D".into();
        let mut now = 20_000u64;
        let mut to = |host: &mut Headless, app: &mut Scripted, n: usize, ms: u64, first: &[E]| {
            for k in 0..ms / 8 {
                now += 8;
                app.state = playing(6, now);
                host.step(app, 0.008, if k == 0 { first } else { &[] });
                std::thread::sleep(Duration::from_millis(1))
            }
            let px = host.pixels();
            image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("63-8d-{w}-{n}.png"))).unwrap()
        };
        app.desk.extra.eq_enabled = true;
        // The line of the effects is the last of the card, which lies at the end of the page or above.
        let out = vec2(w as f32 - 30., 420.);
        to(&mut host, &mut app, 0, 900, &[E::Focus(true), E::PointerMoved(out)]);
        to(&mut host, &mut app, 0, 1_200, &[E::PointerMoved(vec2(w as f32 * 0.5, 420.)), E::Scroll(vec2(0., -900.))]);
        app.desk.extra.eq_effect = 8;
        to(&mut host, &mut app, 1, 160, &[E::PointerMoved(out)]);
        to(&mut host, &mut app, 2, 1_500, &[]);
        to(&mut host, &mut app, 3, 2_600, &[]);
        let button = app.desk.v.eq_effect_at.center();
        to(&mut host, &mut app, 4, 80, &[E::PointerMoved(button), E::PointerDown]);
        to(&mut host, &mut app, 4, 700, &[E::PointerUp]);
    }
}

/// Choosing the keys of the dock, and its font.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the keys and the fonts of the dock into RUSTIFY_DEMO_DIR"]
async fn dock_keys_film() {
    use rust_glass::input::Modifiers;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1500u32, 940u32), (700, 820)] {
        let (mut host, mut app, ..) = demo_set(w, h, 1.).await;
        i18n::set(i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
        let run = |host: &mut Headless, app: &mut Scripted, seconds: f32, first: &[E]| {
            for n in 0..(seconds * 120.).round() as usize {
                host.step(app, 1. / 120., if n == 0 { first } else { &[] });
            }
        };
        let save = |h: &Headless, name: &str| {
            image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap().save(dir.join(format!("64-keys-{w}-{name}.png"))).unwrap()
        };
        app.desk.extra.dock.on = true;
        app.desk.go(Route::Studio);
        let middle = vec2(w as f32 * 0.6, h as f32 * 0.5);
        run(&mut host, &mut app, 1., &[E::Focus(true), E::PointerMoved(middle)]);
        app.desk.v.studio.as_mut().unwrap().show(5, false);
        run(&mut host, &mut app, 0.5, &[]);
        for _ in 0..60 {
            let y = app.desk.v.dock_keys.at.center().y;
            if y > 0. && (y - middle.y).abs() < 130. {
                break;
            }
            run(&mut host, &mut app, 0.25, &[E::Scroll(vec2(0., -120.))]);
        }
        run(&mut host, &mut app, 1., &[]);
        save(&host, "0-shut");
        let a = app.desk.v.dock_keys.at;
        run(&mut host, &mut app, 0.1, &[E::PointerMoved(vec2(a.right() - 40., a.top() + 35.)), E::PointerDown]);
        run(&mut host, &mut app, 0.9, &[E::PointerUp, E::PointerMoved(vec2(w as f32 - 12., 300.))]);
        assert!(app.desk.v.dock_keys.open);
        save(&host, "1-open");
        let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
        let more = Modifiers { alt: true, ..ctrl };
        let none = Modifiers::default();
        run(&mut host, &mut app, 0.5, &[E::Key(Key::Char('d'))]);
        save(&host, "2-without");
        run(&mut host, &mut app, 0.5, &[E::Modifiers(ctrl)]);
        save(&host, "3-held");
        run(&mut host, &mut app, 0.07, &[E::Key(Key::Char('c'))]);
        save(&host, "4-lands");
        run(&mut host, &mut app, 0.8, &[E::Modifiers(none)]);
        save(&host, "5-copy");
        assert_eq!(app.desk.extra.dock.combo, None, "it asks first");
        for (n, key) in [(6, 'm'), (7, 'e')] {
            run(&mut host, &mut app, 0.7, &[E::Modifiers(more), E::Key(Key::Char(key))]);
            save(&host, &format!("{n}-{key}"));
        }
        run(&mut host, &mut app, 0.7, &[E::Modifiers(more), E::Key(Key::Char('d'))]);
        save(&host, "8-free");
        assert_eq!(app.desk.extra.dock.combo.as_deref(), Some("Ctrl+Alt+D"));
        run(&mut host, &mut app, 2.5, &[E::Modifiers(none)]);
        save(&host, "9-done");
        assert!(!app.desk.v.dock_keys.open, "it folds up by itself");

        app.desk.go(Route::Studio);
        run(&mut host, &mut app, 1., &[]);
        app.desk.v.studio.as_mut().unwrap().show(2, false);
        std::thread::sleep(Duration::from_millis(300));
        run(&mut host, &mut app, 1., &[E::PointerMoved(middle), E::Scroll(vec2(0., -260.))]);
        save(&host, "a-font");
        app.desk.extra.dock.font = "Georgia".into();
        run(&mut host, &mut app, 0.14, &[]);
        save(&host, "b-font");
        run(&mut host, &mut app, 0.9, &[]);
        save(&host, "c-font");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the five stories into RUSTIFY_DEMO_DIR, NACRE_STORY picks one and NACRE_WIDE another window"]
async fn stories_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let only: Option<usize> = std::env::var("NACRE_STORY").ok().and_then(|s| s.parse().ok());
    let (w, h) = std::env::var("NACRE_WIDE").ok().and_then(|s| s.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap()))).unwrap_or((1340u32, 844u32));
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    host.ctx.set_accessibility(true);
    app.state = playing(6, 30_000);
    let all = year(&mut app.desk);
    app.desk.v.stats.ledger = Some(Arc::new(all));
    app.desk.v.stats.span = if std::env::var_os("NACRE_WEEK").is_some() { ledger::Span::Week } else { ledger::Span::Year };
    app.desk.go(Route::Stats);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("70-story-{w}-{name}.png"))).unwrap()
    };
    let to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            host.step(app, 0.008, if n == 0 { first } else { &[] });
            std::thread::sleep(Duration::from_micros(300))
        }
    };
    to(&mut host, &mut app, 1_600, &[E::Focus(true), E::PointerMoved(vec2(w as f32 * 0.5, 60.))]);
    app.desk.open_wrapped(&mut host.ctx);
    if only.is_none() {
        // The light walks, finds the one of this account, and that one grows.
        for n in 0..14 {
            to(&mut host, &mut app, 420, &[]);
            save(&host, &format!("unveil-{n:02}"))
        }
        assert_ne!(app.desk.extra.story, 0, "it is unveiled once")
    }
    for (k, story) in wrapped::Story::ALL.into_iter().enumerate().filter(|s| only.is_none_or(|o| o == s.0)) {
        app.desk.tell(host.ctx.time, story);
        for part in 0..7 {
            for (n, ms) in [320u64, 480, 2_700].into_iter().enumerate() {
                to(&mut host, &mut app, ms, &[]);
                save(&host, &format!("{k}-{part}-{n}"));
            }
            to(&mut host, &mut app, 16, &[E::Key(Key::Right)])
        }
        if k == 1 || only.is_some() {
            // The picture opens in the same look.
            let button = host.ctx.access_nodes().iter().find(|n| n.label == tr("Share as a picture")).map(|n| n.rect.center()).expect("the button");
            to(&mut host, &mut app, 80, &[E::PointerMoved(button)]);
            to(&mut host, &mut app, 80, &[E::PointerDown]);
            to(&mut host, &mut app, 1_500, &[E::PointerUp]);
            save(&host, &format!("{k}-share"));
            to(&mut host, &mut app, 500, &[E::Key(Key::Escape)])
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the statistics of the whole account into RUSTIFY_DEMO_DIR"]
async fn account_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = std::env::var("NACRE_WIDE").ok().and_then(|s| s.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap()))).unwrap_or((1340u32, 844u32));
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    if let Some(locale) = std::env::var_os("RUSTIFY_SHOTS_LANG") {
        i18n::set(i18n::Language::from_locale(&locale.to_string_lossy()));
    }
    host.ctx.set_accessibility(true);
    app.state = playing(6, 30_000);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("71-account-{w}-{name}.png"))).unwrap()
    };
    let to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            host.step(app, 0.008, if n == 0 { first } else { &[] });
            std::thread::sleep(Duration::from_micros(300))
        }
    };
    let mut here = year(&mut app.desk);
    let old = here.clone();
    here.plays.drain(..here.plays.len() - 120);
    app.desk.v.stats.ledger = Some(Arc::new(here.clone()));
    let songs = lab::fixture::all_tracks();
    let mut artists: Vec<rustify_core::catalog::Card> = Vec::new();
    for t in &songs {
        if let Some(a) = t.artists.first().filter(|a| artists.iter().all(|c| c.title != a.name)) {
            artists.push(rustify_core::catalog::Card { uri: a.uri.clone(), kind: EntityKind::Artist, title: a.name.clone(), subtitle: String::new(), art: t.art.clone(), color: None, round: true, track: None })
        }
    }
    let tops = account::Tops { artists, songs: songs.iter().take(12).cloned().collect() };
    app.desk.v.stats.account.tops.insert(account::Reach::Year, Some(Arc::new(tops)));
    app.desk.v.stats.account.tops.insert(account::Reach::Weeks, None);
    app.desk.go(Route::Stats);
    to(&mut host, &mut app, 700, &[E::Focus(true), E::PointerMoved(vec2(w as f32 * 0.5, 60.))]);
    save(&host, "0-comes");
    to(&mut host, &mut app, 2_200, &[]);
    save(&host, "1-there");
    to(&mut host, &mut app, 1_200, &[E::PointerMoved(vec2(w as f32 * 0.5, h as f32 * 0.6)), E::Scroll(vec2(0., -520.))]);
    save(&host, "2-below");
    to(&mut host, &mut app, 1_200, &[E::Scroll(vec2(0., 2_000.))]);
    app.desk.v.stats.account.reach = account::Reach::Weeks;
    to(&mut host, &mut app, 900, &[]);
    save(&host, "3-no-answer");
    app.desk.v.stats.account.read_for_film(43_120);
    to(&mut host, &mut app, 600, &[]);
    save(&host, "4-reads");
    // Nine years arrive at once.
    let mut long = old;
    let (own, day) = (long.plays.clone(), DAY);
    for back in 1..9 {
        long.plays.extend(own.iter().step_by(1 + back % 3).map(|p| Play { at: p.at - back as i64 * 365 * day, ..*p }))
    }
    long.plays.sort_by_key(|p| p.at);
    long.account = Some(account::Extent { from: long.plays[0].at.div_euclid(DAY), plays: long.plays.len() });
    app.desk.history_arrived(&mut host.ctx, Some(Ok(Arc::new(long))));
    for n in 0..3 {
        to(&mut host, &mut app, 240, &[]);
        save(&host, &format!("5-arrives-{n}"));
    }
    to(&mut host, &mut app, 3_000, &[]);
    save(&host, "6-all");
    to(&mut host, &mut app, 1_400, &[E::PointerMoved(vec2(w as f32 * 0.5, h as f32 * 0.6)), E::Scroll(vec2(0., -4_000.))]);
    save(&host, "7-foot");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "times every chapter of every story on a GPU, at the size of a real window"]
async fn stories_cost() {
    let (mut host, mut app, _, playing) = demo_set(2560, 1600, 1.5).await;
    host.ctx.quality = Quality::Reduced;
    app.state = playing(6, 30_000);
    let all = year(&mut app.desk);
    app.desk.v.stats.ledger = Some(Arc::new(all));
    app.desk.v.stats.span = ledger::Span::Year;
    host.step(&mut app, 0.016, &[E::Focus(true)]);
    app.desk.go(Route::Stats);
    host.settle(&mut app, 2.);
    let time = |host: &mut Headless, app: &mut Scripted, name: &str, frames: usize| {
        let (mut gpu, mut cpu) = (Vec::new(), Vec::new());
        for _ in 0..frames {
            host.step(app, 1. / 120., &[]);
            gpu.push(host.info.last.gpu_ms.unwrap_or(0.));
            cpu.push(host.info.last.ui_ms + host.info.last.encode_ms)
        }
        gpu.sort_by(f32::total_cmp);
        cpu.sort_by(f32::total_cmp);
        println!("{name}: gpu {:.2} ms, p95 {:.2}; cpu {:.2} ms, p95 {:.2}", gpu[frames / 2], gpu[frames * 95 / 100], cpu[frames / 2], cpu[frames * 95 / 100])
    };
    time(&mut host, &mut app, "the page", 200);
    app.desk.open_wrapped(&mut host.ctx);
    time(&mut host, &mut app, "the unveiling", 500);
    for story in wrapped::Story::ALL {
        app.desk.tell(host.ctx.time, story);
        for part in 0..7 {
            time(&mut host, &mut app, &format!("{story:?} {part}"), 300);
            host.step(&mut app, 0.008, &[E::Key(Key::Right)])
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films how often the songs of an artist were played, in every look and width, into RUSTIFY_DEMO_DIR"]
async fn plays_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1706u32, 1000u32), (1340, 844), (1100, 800), (720, 760)] {
        let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
        let artist = "spotify:artist:vera";
        app.desk.pages.insert(Route::item(artist), Arc::new(lab::fixture::artist("vera").expect("the demo artist")));
        app.state = playing(6, 28_000);
        for skin in [model::Skin::Glass, model::Skin::Spotify, model::Skin::Apple] {
            app.desk.set_skin(&mut host.ctx, skin);
            app.desk.v.pane = Pane::None;
            app.desk.go(Route::item(artist));
            let mut to = |app: &mut Scripted, ms: u64, first: &[E], name: &str| {
                for n in 0..ms / 8 {
                    host.step(app, 0.008, if n == 0 { first } else { &[] });
                    std::thread::sleep(Duration::from_micros(300))
                }
                let px = host.pixels();
                image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("72-plays-{w}-{skin:?}-{name}.png"))).unwrap()
            };
            to(&mut app, 1_800, &[E::Focus(true), E::PointerMoved(vec2(w as f32 * 0.4, h as f32 * 0.6))], "a");
            to(&mut app, 1_500, &[E::Scroll(vec2(0., 9_000.))], "a");
            to(&mut app, 1_200, &[E::Scroll(vec2(0., -330.))], "b");
            app.desk.v.pane = Pane::Lyrics;
            to(&mut app, 180, &[], "c");
            to(&mut app, 1_200, &[], "d");
        }
    }
    css::set_skin(model::Skin::Glass);
}
