//! Network and blocking work live outside the render loop. Each signed-in
//! session owns a separate channel, so a late reply cannot reach a new account.
use super::*;
use native::decode_canvas;

pub enum Event {
    Outputs(Vec<(String, String)>),
    Account(String, String),
    Saved(String, u64, bool),
    Page(Route, u64, Result<Arc<Page>, &'static str>),
    SearchMore(Route, SearchGroup, u64, Result<SearchData, &'static str>),
    Art(String, Option<Cover>),
    Canvas(String, u64, Result<Option<canvas::CanvasInfo>, ()>),
    Movie(String, u64, Vec<Arc<Vec<u8>>>),
    History(Option<Vec<RecentItem>>),
    Changed(Result<Option<String>, &'static str>),
    /// A photo for the profile, or none when the person picked none.
    Portrait(Option<Result<portrait::Import, &'static str>>),
    /// Spotify shows the new name and photo of the profile now.
    Settled(String),
    Picked(Option<String>),
    /// A new picture for the cursor, or none when the file was not readable.
    Cursor(Option<cursor::Import>),
    /// Whether the picture for the dock could be read.
    DockPicture(bool),
    /// The name of a font that was added.
    DockFont(Option<String>),
    Scanned(bool),
    Cache(Option<u64>),
    ArtistYear(String, Option<u32>),
    DjAccess(Option<bool>),
    Radio(String, String, Result<Vec<Track>, &'static str>),
    LibraryFolder(String, u64, Result<Vec<LibraryItem>, &'static str>),
    Credits(String, Result<TrackCredits, &'static str>),
    ConnectTracks(Vec<String>, Vec<Track>),
}
/// Width, height, pixels, average colour and the blurred picture.
pub type Cover = (u32, u32, Vec<u8>, u32, Vec<u8>);

pub fn cover(img: image::DynamicImage) -> Cover {
    let avg = img.thumbnail_exact(1, 1).to_rgb8().get_pixel(0, 0).0;
    let mut backdrop = img.thumbnail_exact(80, 80).blur(3.2).to_rgba8().into_raw();
    // Lift dark covers and preserve the original hue under the contrast scrim.
    for px in backdrop.chunks_exact_mut(4) {
        let l = (px[0] as f32 + px[1] as f32 + px[2] as f32) / 3.;
        for c in &mut px[..3] {
            *c = (l * 1.12 + (*c as f32 - l) * 1.62).clamp(0., 255.) as u8
        }
    }
    let (w, h, rgba) = if img.width().max(img.height()) > 600 {
        let thumb = img.thumbnail(600, 600);
        drop(img);
        (thumb.width(), thumb.height(), thumb.into_rgba8().into_raw())
    } else {
        (img.width(), img.height(), img.into_rgba8().into_raw())
    };
    (w, h, rgba, u32::from_be_bytes([0, avg[0], avg[1], avg[2]]), backdrop)
}

#[derive(Clone)]
pub struct Jobs {
    pub api: ApiClient,
    pub user: String,
    pub tx: mpsc::Sender<Event>,
    pub limit: Arc<tokio::sync::Semaphore>,
    pub tracks: Arc<std::sync::Mutex<HashMap<String, Track>>>,
}
impl Jobs {
    pub fn send(&self, event: Event) {
        let _ = self.tx.send(event);
    }
    pub fn dj_access(&self) {
        let j = self.clone();
        tokio::spawn(async move {
            let available = rustify_core::dj::available(&j.api).await;
            j.send(Event::DjAccess(available))
        });
    }
    pub fn artist_year(&self, uri: String, total: u64) {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let year = rustify_core::catalog::load_artist_first_year(&pf, &uri, total).await;
            j.send(Event::ArtistYear(uri, year));
        });
    }
    pub fn load(&self, r: Route, id: u64) {
        let j = self.clone();
        if r == Route::Profile {
            let profile = self.clone();
            tokio::spawn(async move {
                if let Ok((plan, market)) = actions::account_summary(&profile.api).await {
                    profile.send(Event::Account(plan, market))
                }
            });
        }
        tokio::spawn(async move {
            let data = tokio::time::timeout(Duration::from_secs(40), j.fetch(&r))
                .await
                .map_err(|_| tr("Request timed out. Try again."))
                .and_then(|x| x.map(Arc::new).map_err(|e| friendly(&e.to_string())));
            j.send(Event::Page(r, id, data));
        });
    }
    /// Lyrics from Spotify, or from the `others` when it has no good ones.
    pub fn lyrics(&self, uri: String, id: u64, song: Option<lyrics_more::Song>, others: bool) {
        let j = self.clone();
        tokio::spawn(async move {
            let load = lyrics_more::load(&j.api, &uri, song, others);
            let data = tokio::time::timeout(Duration::from_secs(40), load)
                .await
                .map_err(|_| tr("Request timed out. Try again."))
                .and_then(|x| {
                    x.map(|l| Arc::new(Page::Lyrics(l))).map_err(|e| friendly(&e.to_string()))
                });
            j.send(Event::Page(Route::Lyrics(uri), id, data));
        });
    }
    pub fn search_more(&self, r: Route, query: String, group: SearchGroup, offset: u64) {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let data = tokio::time::timeout(
                Duration::from_secs(40),
                load_search_page(&pf, &query, group, offset),
            )
            .await
            .map_err(|_| tr("Request timed out. Try again."))
            .and_then(|x| x.map_err(|e| friendly(&e.to_string())));
            j.send(Event::SearchMore(r, group, offset, data));
        });
    }
    pub(crate) async fn fetch(&self, r: &Route) -> Result<Page, SpotifyError> {
        let api = &self.api;
        let pf = Pathfinder::new(api.clone());
        let sp = SpClient::new(api.clone());
        let user = (!self.user.is_empty()).then_some(self.user.as_str());
        Ok(match r {
            Route::Home(f) => Page::Home(load_home(&pf, f).await?),
            Route::Search(q) if q.is_empty() => Page::Browse(load_browse(&pf).await?),
            Route::Search(q) => {
                let (s, shows) = load_search_with_shows(&pf, q).await?;
                Page::Search(s, shows)
            }
            Route::Library(f) => Page::Library(if f.is_empty() {
                load_library_v3(&pf, user).await?
            } else {
                load_library_folder(&pf, user, Some(f)).await?
            }),
            Route::Item(u, offset) => match u.split(':').nth(1) {
                Some("album") => Page::Album(load_album(&pf, u).await?),
                Some("artist") => Page::Artist(load_artist(&pf, u).await?),
                Some("show") => {
                    let p = podcast::load_show(&pf, u, *offset, 40).await?;
                    let tracks = p.episodes.iter().map(|e| e.as_track()).collect();
                    Page::Show(p, tracks)
                }
                Some("episode") => Page::Episode(podcast::load_episode(&pf, u).await?),
                Some("track") => Page::Track(load_track(&pf, u).await?),
                Some("collection") if u == LIKED => {
                    Page::List(load_liked_songs_for(&sp, api, user).await?)
                }
                _ => Page::List(load_playlist_for(&sp, api, u, user).await?),
            },
            Route::User(u) => {
                let mine = u.strip_prefix("spotify:user:").is_some_and(|name| name == self.user);
                let top = async {
                    if mine { load_top_content(api).await.ok() } else { None }
                };
                let (profile, follow, top) = tokio::join!(
                    load_user_profile(&sp, u),
                    actions::is_following_users(api, std::slice::from_ref(u)),
                    top
                );
                let mut profile = profile?;
                // The page is worth showing without them, too.
                let top = match top {
                    None if profile.is_current_user && !mine => load_top_content(api).await.ok(),
                    top => top,
                };
                if let Some((artists, tracks)) = top {
                    profile.top_artists = artists;
                    profile.top_tracks = tracks;
                }
                if let Ok(f) = follow {
                    if let Some((_, on)) = f.first() {
                        profile.is_following = *on;
                    }
                }
                Page::User(profile)
            }
            Route::Recents(n) => Page::Recent(load_recents(&pf, *n, 50).await?),
            Route::Profile | Route::Settings | Route::Nacre | Route::Bars | Route::Studio => Page::Profile(actions::load_profile(api).await?),
            Route::Files => Page::Files(
                tokio::task::spawn_blocking(local_files::all_tracks)
                    .await
                    .unwrap_or_default(),
            ),
            Route::Lyrics(u) => Page::Lyrics(lyrics::load_lyrics(api, u).await?),
        })
    }
    /// Loads the cover of the song that plays for the dock.
    pub fn dock_cover(&self, url: String, link: Arc<dock::Link>) -> tokio::task::JoinHandle<()> {
        let api = self.api.clone();
        tokio::spawn(async move {
            for wait in [0, 2, 6] {
                tokio::time::sleep(Duration::from_secs(wait)).await;
                let load = api.get_public_bytes(&url, &[("User-Agent", "Spotify/1.3.14.3042")]);
                let Ok(Ok(data)) = tokio::time::timeout(Duration::from_secs(14), load).await else { continue };
                let small = link.clone();
                let cover = tokio::task::spawn_blocking(move || {
                    let picture = image::load_from_memory(&data).ok()?;
                    Some(dock::Cover::new(picture, small.side()))
                });
                link.show_cover(cover.await.ok().flatten());
                return;
            }
            link.show_cover(None);
        })
    }
    pub fn image(&self, url: String, avatar: bool) {
        let j = self.clone();
        tokio::spawn(async move {
            // The profile photo has its own slot, even while Home is fetching covers.
            let _slot = if avatar {
                None
            } else {
                let Ok(slot) = j.limit.acquire().await else {
                    return;
                };
                Some(slot)
            };
            let data = tokio::time::timeout(
                Duration::from_secs(14),
                j.api
                    .get_public_bytes(&url, &[("User-Agent", "Spotify/1.3.14.3042")]),
            )
            .await
            .ok()
            .and_then(Result::ok);
            let img = tokio::task::spawn_blocking(move || {
                let data = data?;
                let img = image::load_from_memory(&data).ok()?;
                drop(data);
                Some(cover(img))
            })
            .await
            .ok()
            .flatten();
            j.send(Event::Art(url, img));
        });
    }
    pub fn outputs(&self) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || j.send(Event::Outputs(Player::outputs())));
    }
    pub fn scan(&self, dirs: Vec<String>) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || {
            let paths: Vec<_> = dirs.into_iter().map(PathBuf::from).collect();
            j.send(Event::Scanned(
                local_files::scan_and_register(&paths).is_ok(),
            ));
        });
    }
    pub fn pick_folder(&self) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || j.send(Event::Picked(native::pick_folder())));
    }
    pub fn pick_portrait(&self, path: Option<PathBuf>) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || {
            let path = path.or_else(|| native::pick_picture().map(PathBuf::from));
            j.send(Event::Portrait(path.map(|p| portrait::import(&p))))
        });
    }
    /// Waits until Spotify gives out the new `name`, and another photo than
    /// `old`. Asked right away it often still answers with the former ones.
    pub fn settle_profile(&self, uri: String, name: Option<String>, old: Option<ImageSet>) {
        let j = self.clone();
        tokio::spawn(async move {
            let urls = |set: &ImageSet| set.sources.iter().map(|s| s.url.clone()).collect::<Vec<_>>();
            for _ in 0..8 {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                let Ok(now) = actions::load_profile(&j.api).await else { continue };
                if name.as_ref().is_none_or(|n| *n == now.display_name)
                    && old.as_ref().is_none_or(|o| urls(o) != urls(&now.avatar))
                {
                    break;
                }
            }
            j.send(Event::Settled(uri));
        });
    }
    pub fn pick_cursor(&self) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(path) = native::pick_picture() {
                j.send(Event::Cursor(cursor::import(std::path::Path::new(&path))))
            }
        });
    }
    pub fn take_cursor(&self, path: PathBuf) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || j.send(Event::Cursor(cursor::import(&path))));
    }
    /// Without a path the person is asked for one.
    pub fn take_dock_picture(&self, path: Option<PathBuf>) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(path) = path.or_else(|| native::pick_picture().map(PathBuf::from)) {
                j.send(Event::DockPicture(dock::skin::import(&path)))
            }
        });
    }
    pub fn take_dock_font(&self, path: Option<PathBuf>) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(path) = path.or_else(|| native::pick_font().map(PathBuf::from)) {
                j.send(Event::DockFont(dock::skin::import_font(&path)))
            }
        });
    }
    pub fn cache(&self, clear: bool) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || {
            let cache = AudioCache::default_dir();
            let res = (|| -> std::io::Result<u64> {
                let mut bytes = 0;
                if cache.dir().is_dir() {
                    for entry in std::fs::read_dir(cache.dir())? {
                        let entry = entry?;
                        let p = entry.path();
                        if !entry.file_type()?.is_file()
                            || p.extension().and_then(|x| x.to_str()) != Some("ogg")
                            || !p.with_extension("fmt").is_file()
                        {
                            continue;
                        }
                        if clear {
                            std::fs::remove_file(&p)?;
                            std::fs::remove_file(p.with_extension("fmt"))?
                        } else {
                            bytes += entry.metadata()?.len()
                        }
                    }
                }
                Ok(bytes)
            })();
            j.send(Event::Cache(res.ok()))
        });
    }
    pub fn history(&self) {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let searches = load_recent_searches(&pf).await.ok();
            j.send(Event::History(searches));
        });
    }
    pub fn remove_recent_searches(&self, uris: Vec<String>) {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let _ = remove_recent_searches(&pf, &uris).await;
        });
    }
    pub fn save_recent_search(&self, uri: String) {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let _ = save_recent_searches(&pf, &[uri]).await;
        });
    }
    pub fn radio(&self, label: String, context: String, seed: String) {
        let j = self.clone();
        tokio::spawn(async move {
            let sp = SpClient::new(j.api.clone());
            let pf = Pathfinder::new(j.api.clone());
            let mut seed = seed;
            if seed.is_empty() && context.starts_with("spotify:artist:") {
                if let Ok(artist) = load_artist(&pf, &context).await {
                    seed = artist
                        .top_tracks
                        .first()
                        .map(|t| t.uri.clone())
                        .unwrap_or_default();
                }
            }
            if seed.is_empty() {
                seed = context.clone();
            }
            let result = load_autoplay(&sp, &j.api, &context, &seed)
                .await
                .map_err(|_| tr("Couldn't start radio. Try again."));
            j.send(Event::Radio(label, context, result));
        });
    }
    pub fn library_folder(&self, folder: String, request: u64) {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let user = (!j.user.is_empty()).then_some(j.user.as_str());
            let result = load_library_folder(&pf, user, Some(&folder))
                .await
                .map(|library| library.items)
                .map_err(|_| tr("Couldn't load this folder."));
            j.send(Event::LibraryFolder(folder, request, result));
        });
    }
    pub fn credits(&self, uri: String) {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let result = load_track_credits(&pf, &uri)
                .await
                .map_err(|_| tr("Couldn't load credits."));
            j.send(Event::Credits(uri, result));
        });
    }
    pub fn connect_tracks(&self, uris: Vec<String>) {
        let j = self.clone();
        tokio::spawn(async move {
            let mut out = Vec::new();
            let tracks: Vec<String> = uris
                .iter()
                .filter(|u| u.starts_with("spotify:track:"))
                .cloned()
                .collect();
            if !tracks.is_empty() {
                out.extend(
                    load_tracks(&j.api, &tracks)
                        .await
                        .into_iter()
                        .filter(|t| t.playable && t.title != "Unavailable track"),
                );
            }
            let pf = Pathfinder::new(j.api.clone());
            for uri in uris.iter().filter(|u| u.starts_with("spotify:episode:")) {
                if let Ok(ep) = podcast::load_episode(&pf, uri).await {
                    out.push(ep.as_track());
                }
            }
            if let Ok(mut cache) = j.tracks.lock() {
                for track in &out {
                    cache.insert(track.uri.clone(), track.clone());
                }
            }
            j.send(Event::ConnectTracks(uris, out));
        });
    }
    pub fn canvas_meta(&self, u: String, token: u64) -> tokio::task::JoinHandle<()> {
        let j = self.clone();
        tokio::spawn(async move {
            let pf = Pathfinder::new(j.api.clone());
            let result = canvas::load_canvas(&pf, &u).await.map_err(|_| ());
            j.send(Event::Canvas(u, token, result));
        })
    }
    pub fn movie(
        &self,
        u: String,
        info: canvas::CanvasInfo,
        token: u64,
    ) -> tokio::task::JoinHandle<()> {
        let j = self.clone();
        tokio::spawn(async move {
            let frames = async {
                let bytes = canvas::download_canvas(&j.api, &info).await.ok()?;
                if bytes.len() > 24 * 1024 * 1024 {
                    return None;
                }
                tokio::task::spawn_blocking(move || decode_canvas(bytes))
                    .await
                    .ok()?
            }
            .await
            .unwrap_or_default();
            j.send(Event::Movie(u, token, frames));
        })
    }
}

// Only short public Canvas clips. No audio, network protocols or persistent files.
// Native NV12 uploads reuse one GPU texture for the whole loop.
pub const VW: u32 = 288;
pub const VH: u32 = 512;
pub const FPS: f64 = 20.;
