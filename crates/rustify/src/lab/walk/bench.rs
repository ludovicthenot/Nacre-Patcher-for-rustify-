//! What the window costs: time of the processor, and memory. Only of use in a release build.
use super::*;

/// The share of one core that motion takes on a display of 240 Hz, in both versions.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs RUSTIFY_FIXTURE and a GPU"]
async fn idle_cost() {
    for skin in [Skin::Glass, Skin::Spotify] {
        let mut w = Walk::scaled((2010, 1266), 1.5).await;
        w.host.ctx.quality = rust_glass::Quality::Reduced;
        w.app.0.set_skin(&mut w.host.ctx, skin);
        w.play("water", 1, 30_000, true).await;
        w.go(Route::home()).await;
        let uri = w.desk().audio.now_playing.as_ref().unwrap().uri.clone();
        w.desk().pages.insert(Route::Lyrics(uri), Arc::new(sung_page()));
        for (name, play, pane, open) in [
            ("paused", false, Pane::None, false),
            ("playing", true, Pane::None, false),
            ("playing, details", true, Pane::Details, false),
            ("playing, lyrics", true, Pane::Lyrics, false),
            ("playing, full screen", true, Pane::None, true),
        ] {
            w.desk().v.pane = pane;
            w.desk().v.expanded = open;
            w.desk().player.send(PlayerCommand::SetPaused(!play));
            w.wait().await;
            w.events(&[E::PointerLeft]);
            w.frames(60);
            let (start, mut drawn) = (Instant::now(), Instant::now());
            let (mut frames, mut ms, mut pixels) = (0, 0., 0u64);
            while start.elapsed().as_secs_f32() < 5. {
                let wait = drawn.elapsed().as_secs_f64();
                let limit = w.desk().pace.interval().map_or(0., |i| i.as_secs_f64()).max(1. / 240.);
                let ctx = &w.host.ctx;
                let due = ctx.wants_repaint() || ctx.repaint_deadline().is_some_and(|at| at <= ctx.time + wait);
                if wait < limit || !due {
                    std::thread::sleep(Duration::from_micros(300));
                    continue;
                }
                drawn = Instant::now();
                w.host.step(&mut w.app, wait, &[]);
                frames += 1;
                ms += w.host.info.last.ui_ms + w.host.info.last.encode_ms;
                pixels += w.host.info.gpu.redrawn_px;
            }
            println!(
                "{skin:?}, {name}: {:.0} frames a second, {:.2} ms each, {:.1} % of a core, {:.0} % of the window drawn",
                frames as f32 / 5.,
                ms / frames.max(1) as f32,
                ms / 50.,
                pixels as f32 * 100. / (2010. * 1266.) / frames.max(1) as f32
            );
        }
        css::set_skin(Skin::Glass);
    }
}

/// What the app keeps in memory while it is used and afterwards.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs RUSTIFY_FIXTURE and a GPU"]
async fn memory_use() {
    use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    let mb = |b: u64| b as f32 / 1048576.;
    let tell = |w: &Walk, name: &str| {
        let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
        let size = size_of_val(&m) as u32;
        unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), size) }.unwrap();
        let (used, kept, kinds) = w.host.memory();
        let kinds: Vec<_> = kinds.iter().take(7).map(|(n, c, b)| format!("{n} {c}x {:.1}", mb(*b))).collect();
        println!(
            "{name:>16}: {:.0} MB in RAM, {:.0} MB in all, GPU {:.0} of {:.0} MB; {} covers, {} pages; {}",
            mb(m.PrivateWorkingSetSize as u64),
            mb(m.PrivateUsage as u64),
            mb(used),
            mb(kept),
            w.app.0.art.count(),
            w.app.0.pages.len(),
            kinds.join(", ")
        );
    };
    let mut w = Walk::scaled((2560, 1504), 1.5).await;
    w.host.ctx.quality = rust_glass::Quality::Reduced;
    w.play("water", 1, 30_000, true).await;
    w.go(Route::home()).await;
    tell(&w, "home");
    // As many covers as a few pages bring.
    for i in 0..150u8 {
        let n = if i % 3 == 0 { 512 } else { 300 };
        let art = (n, n, vec![i; (n * n * 4) as usize], 0, vec![i; 80 * 80 * 4]);
        w.app.0.art.insert(&mut w.host.ctx, format!("more:{i}"), Ok(art));
        if i % 4 == 0 {
            w.frames(3);
        }
    }
    for id in ["m_road", "m_focus"] {
        w.desk().go(list(id));
        w.frames(60);
    }
    for id in ["water", "ferry", "oda", "harbor", "mikro", "quiet"] {
        w.go(Route::item(&format!("spotify:album:{id}"))).await;
    }
    w.go(Route::home()).await;
    tell(&w, "150 covers");
    w.desk().v.expanded = true;
    w.wait().await;
    tell(&w, "full screen");
    w.desk().v.expanded = false;
    w.wait().await;
    let later = Instant::now() + Duration::from_secs(301);
    w.later(later);
    w.frames(10);
    std::thread::sleep(Duration::from_secs(6));
    w.frames(180);
    tell(&w, "5 minutes later");
    w.hide(later);
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(400));
        w.host.rest();
    }
    tell(&w, "out of sight");
    let t = Instant::now();
    w.frames(1);
    println!("the first frame back took {:.1} ms", t.elapsed().as_secs_f32() * 1000.);
    w.wait().await;
    tell(&w, "back");
}
impl Walk {
    /// As if this much time had gone by without a use of anything.
    fn later(&mut self, now: Instant) {
        self.app.0.art.fade(&mut self.host.ctx, now, None);
    }
    /// What happens to a window that nobody has seen for a while.
    fn hide(&mut self, _: Instant) {
        self.app.0.art.rest(&mut self.host.ctx);
        self.host.rest();
        sillage::process::put_aside()
    }
}
