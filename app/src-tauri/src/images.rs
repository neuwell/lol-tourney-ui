//! Data Dragon's images, kept on disk.
//!
//! The pages load them from the app's server (`/ddragon/<path>`) rather than
//! from Riot's CDN, so a request that fails mid-broadcast can't leave a
//! broken image: a file fetched once is served from disk from then on, and one
//! that isn't there yet is tried a few times. At launch every champion's icon
//! and default art are fetched ahead ([`ImageCache::prefetch`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde::Deserialize;

const DDRAGON: &str = "https://ddragon.leagueoflegends.com";

/// Waits before each further try of a failed request.
const RETRY_DELAYS: [Duration; 2] = [Duration::from_millis(500), Duration::from_millis(1500)];
/// How long an image Data Dragon doesn't have isn't asked for again (a
/// chroma's art, say, which the overlay asks for on every rotation).
const MISSING_FOR: Duration = Duration::from_secs(60);
/// Art without a version in its path can change: fetched again after this
/// long, in the background, while the copy on disk is served.
const STALE_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Images fetched at once by the prefetch.
const PREFETCH_WORKERS: usize = 4;
/// Until the prefetch tries again what it couldn't get.
const PREFETCH_RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ImageError {
    #[error("not an image path")]
    BadPath,
    /// Data Dragon has no such image.
    #[error("no such image")]
    Missing,
    #[error("{0}")]
    Unreachable(String),
}

pub struct ImageCache {
    dir: PathBuf,
    base_url: String,
    http: reqwest::Client,
    /// Images Data Dragon doesn't have, and when it said so.
    missing: Mutex<HashMap<String, Instant>>,
    /// Numbers the temporary files, so two downloads of an image don't mix.
    downloads: AtomicU64,
}

impl ImageCache {
    pub fn new(dir: PathBuf) -> Result<Self, reqwest::Error> {
        Self::with_base_url(dir, DDRAGON.to_string())
    }

    fn with_base_url(dir: PathBuf, base_url: String) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            dir,
            base_url,
            http,
            missing: Mutex::default(),
            downloads: AtomicU64::new(0),
        })
    }

    /// The image at `path` (what follows `/cdn/` on Data Dragon): from disk,
    /// else downloaded and kept.
    pub async fn get(self: &Arc<Self>, path: &str) -> Result<Vec<u8>, ImageError> {
        if content_type(path).is_none() {
            return Err(ImageError::BadPath);
        }
        let file = self.dir.join(path);
        if let Ok(bytes) = tokio::fs::read(&file).await {
            if !is_versioned(path) && is_stale(&file).await {
                let (cache, path) = (self.clone(), path.to_string());
                tauri::async_runtime::spawn(async move { cache.download(&path).await });
            }
            return Ok(bytes);
        }
        self.download(path).await
    }

    async fn download(&self, path: &str) -> Result<Vec<u8>, ImageError> {
        let known_missing = |at: &Instant| at.elapsed() < MISSING_FOR;
        if self
            .missing
            .lock()
            .unwrap()
            .get(path)
            .is_some_and(known_missing)
        {
            return Err(ImageError::Missing);
        }
        let mut delays = RETRY_DELAYS.iter();
        let bytes = loop {
            match self.request(path).await {
                Ok(bytes) => break bytes,
                Err(ImageError::Unreachable(e)) => {
                    log::warn!("image {path}: {e}");
                    match delays.next() {
                        Some(delay) => tokio::time::sleep(*delay).await,
                        None => return Err(ImageError::Unreachable(e)),
                    }
                }
                Err(e) => {
                    log::warn!("image {path}: {e}");
                    let mut missing = self.missing.lock().unwrap();
                    missing.insert(path.to_string(), Instant::now());
                    return Err(e);
                }
            }
        };
        // Not kept is no reason not to show it.
        if let Err(e) = self.store(path, &bytes).await {
            log::warn!("image {path} not saved: {e}");
        }
        Ok(bytes)
    }

    async fn request(&self, path: &str) -> Result<Vec<u8>, ImageError> {
        let unreachable = |e: reqwest::Error| ImageError::Unreachable(e.to_string());
        let url = format!("{}/cdn/{path}", self.base_url);
        let res = self.http.get(url).send().await.map_err(unreachable)?;
        match res.status() {
            StatusCode::OK => {}
            // Data Dragon answers 403 for a file it doesn't have.
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => return Err(ImageError::Missing),
            status => return Err(ImageError::Unreachable(status.to_string())),
        }
        // Something else answering in its place (a Wi-Fi sign-in page) must not be kept.
        let is_image = res
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|t| t.to_str().ok())
            .is_some_and(|t| t.starts_with("image/"));
        if !is_image {
            return Err(ImageError::Unreachable("the answer is no image".into()));
        }
        // A body cut short is an error here, so half an image is never kept.
        let bytes = res.bytes().await.map_err(unreachable)?;
        if bytes.is_empty() {
            return Err(ImageError::Unreachable("the answer is empty".into()));
        }
        Ok(bytes.to_vec())
    }

    /// Written beside its place and then moved there, so a file is always whole.
    async fn store(&self, path: &str, bytes: &[u8]) -> std::io::Result<()> {
        let file = self.dir.join(path);
        if let Some(parent) = file.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let n = self.downloads.fetch_add(1, Ordering::Relaxed);
        let part = file.with_extension(format!("{}-{n}.part", std::process::id()));
        let written = match tokio::fs::write(&part, bytes).await {
            Ok(()) => tokio::fs::rename(&part, &file).await,
            Err(e) => Err(e),
        };
        if written.is_err() {
            let _ = tokio::fs::remove_file(&part).await;
        }
        written
    }

    /// Fetches every champion's icon and default art, until all are on disk.
    pub async fn prefetch(self: Arc<Self>) {
        loop {
            match self.prefetch_once().await {
                Ok(0) => {
                    log::info!("champion images are all on disk");
                    return;
                }
                Ok(failed) => log::warn!("{failed} champion images couldn't be fetched yet"),
                Err(e) => log::warn!("champion list: {e}"),
            }
            tokio::time::sleep(PREFETCH_RETRY).await;
        }
    }

    /// How many images couldn't be fetched (those Data Dragon lacks don't count).
    async fn prefetch_once(self: &Arc<Self>) -> Result<usize, reqwest::Error> {
        #[derive(Deserialize)]
        struct Champions {
            data: HashMap<String, serde::de::IgnoredAny>,
        }
        let versions: Vec<String> = self.json("api/versions.json").await?;
        let Some(version) = versions.first() else {
            return Ok(0);
        };
        let champions: Champions = self
            .json(&format!("cdn/{version}/data/en_US/champion.json"))
            .await?;
        let paths: Vec<String> = champions
            .data
            .keys()
            .flat_map(|key| {
                // Data Dragon spells this one's centred art differently, and only that.
                let centered = match key.as_str() {
                    "Fiddlesticks" => "FiddleSticks",
                    key => key,
                };
                [
                    format!("{version}/img/champion/{key}.png"),
                    format!("img/champion/loading/{key}_0.jpg"),
                    format!("img/champion/centered/{centered}_0.jpg"),
                ]
            })
            .collect();
        let queue = Arc::new(Mutex::new(paths));
        let workers: Vec<_> = (0..PREFETCH_WORKERS)
            .map(|_| {
                let (cache, queue) = (self.clone(), queue.clone());
                tauri::async_runtime::spawn(async move {
                    let mut failed = 0;
                    loop {
                        let Some(path) = queue.lock().unwrap().pop() else {
                            return failed;
                        };
                        if let Err(ImageError::Unreachable(_)) = cache.get(&path).await {
                            failed += 1;
                        }
                    }
                })
            })
            .collect();
        let mut failed = 0;
        for worker in workers {
            failed += worker.await.unwrap_or(1);
        }
        Ok(failed)
    }

    /// The latest `champion.json` in a language.
    pub async fn champion_list(&self, locale: &str) -> Result<String, reqwest::Error> {
        let versions: Vec<String> = self.json("api/versions.json").await?;
        let version = versions.first().map_or("", String::as_str);
        let url = format!(
            "{}/cdn/{version}/data/{locale}/champion.json",
            self.base_url
        );
        let res = self.http.get(url).send().await?.error_for_status()?;
        res.text().await
    }

    async fn json<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, reqwest::Error> {
        let url = format!("{}/{path}", self.base_url);
        let res = self.http.get(url).send().await?.error_for_status()?;
        res.json().await
    }
}

/// The image type of a path, or `None` if it isn't a plain path to an image
/// (it names a file on disk, so nothing may lead out of the cache's folder).
pub fn content_type(path: &str) -> Option<&'static str> {
    let plain = path.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    });
    match path.rsplit_once('.') {
        Some((_, "png")) if plain => Some("image/png"),
        Some((_, "jpg")) if plain => Some("image/jpeg"),
        _ => None,
    }
}

/// `16.23.1/img/...` never changes; `img/...` can.
fn is_versioned(path: &str) -> bool {
    path.starts_with(|c: char| c.is_ascii_digit())
}

async fn is_stale(file: &Path) -> bool {
    let modified = tokio::fs::metadata(file).await.and_then(|m| m.modified());
    modified.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > STALE_AFTER))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{extract::State, http::header, response::IntoResponse, routing::get, Router};
    use std::sync::atomic::AtomicUsize;
    use tauri::async_runtime::block_on;

    const ICON: &str = "16.23.1/img/champion/Seraphine.png";

    /// A Data Dragon that fails its first `failures` requests, and a cache of it.
    struct Setup {
        cache: Arc<ImageCache>,
        requests: Arc<AtomicUsize>,
        dir: PathBuf,
    }

    impl Drop for Setup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    async fn setup(name: &str, failures: usize) -> Setup {
        async fn image(
            State((requests, failures)): State<(Arc<AtomicUsize>, usize)>,
            uri: axum::http::Uri,
        ) -> axum::response::Response {
            if requests.fetch_add(1, Ordering::SeqCst) < failures {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            match uri.path() {
                p if p.contains("_999") => StatusCode::FORBIDDEN.into_response(),
                p if p.contains("signin") => "<html>".into_response(),
                _ => ([(header::CONTENT_TYPE, "image/png")], "pixels").into_response(),
            }
        }
        let requests = Arc::new(AtomicUsize::new(0));
        let router = Router::new()
            .route(
                "/api/versions.json",
                get(|| async { axum::Json(["16.23.1"]) }),
            )
            .route(
                "/cdn/16.23.1/data/en_US/champion.json",
                get(|| async { r#"{"data":{"Seraphine":{"key":"147"},"Ahri":{"key":"103"}}}"# }),
            )
            .fallback(image)
            .with_state((requests.clone(), failures));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tauri::async_runtime::spawn(async move { axum::serve(listener, router).await });
        let dir = std::env::temp_dir().join(format!("ltu-images-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = Arc::new(ImageCache::with_base_url(dir.clone(), url).unwrap());
        Setup {
            cache,
            requests,
            dir,
        }
    }

    #[test]
    fn fetched_once_then_served_from_disk() {
        block_on(async {
            let s = setup("once", 0).await;
            assert_eq!(s.cache.get(ICON).await.unwrap(), b"pixels");
            assert_eq!(s.cache.get(ICON).await.unwrap(), b"pixels");
            assert_eq!(s.requests.load(Ordering::SeqCst), 1);
            // Data Dragon out of reach: still there.
            let offline =
                ImageCache::with_base_url(s.dir.clone(), "http://127.0.0.1:1".into()).unwrap();
            assert_eq!(Arc::new(offline).get(ICON).await.unwrap(), b"pixels");
        });
    }

    #[test]
    fn a_failed_request_is_tried_again() {
        block_on(async {
            let s = setup("retry", 2).await;
            assert_eq!(s.cache.get(ICON).await.unwrap(), b"pixels");
            assert_eq!(s.requests.load(Ordering::SeqCst), 3);
        });
    }

    #[test]
    fn failures_are_not_kept() {
        block_on(async {
            let s = setup("failures", 3).await;
            assert!(matches!(
                s.cache.get(ICON).await,
                Err(ImageError::Unreachable(_))
            ));
            assert_eq!(s.cache.get(ICON).await.unwrap(), b"pixels");
            let page = "img/signin.png";
            assert!(s.cache.get(page).await.is_err());
            assert!(!s.dir.join(page).exists());
        });
    }

    #[test]
    fn a_missing_image_is_asked_for_once() {
        block_on(async {
            let s = setup("missing", 0).await;
            let chroma = "img/champion/loading/Seraphine_999.jpg";
            assert_eq!(s.cache.get(chroma).await, Err(ImageError::Missing));
            assert_eq!(s.cache.get(chroma).await, Err(ImageError::Missing));
            assert_eq!(s.requests.load(Ordering::SeqCst), 1);
        });
    }

    #[test]
    fn prefetch_gets_every_champion() {
        block_on(async {
            let s = setup("prefetch", 0).await;
            assert_eq!(s.cache.prefetch_once().await.unwrap(), 0);
            for key in ["Seraphine", "Ahri"] {
                assert!(s
                    .dir
                    .join(format!("16.23.1/img/champion/{key}.png"))
                    .exists());
                for art in ["loading", "centered"] {
                    assert!(s
                        .dir
                        .join(format!("img/champion/{art}/{key}_0.jpg"))
                        .exists());
                }
            }
            assert_eq!(s.requests.load(Ordering::SeqCst), 6);
        });
    }

    #[test]
    fn only_plain_image_paths() {
        assert_eq!(content_type(ICON), Some("image/png"));
        assert_eq!(
            content_type("img/champion/loading/Seraphine_0.jpg"),
            Some("image/jpeg")
        );
        for bad in [
            "",
            "../secret.png",
            "img/../../secret.png",
            "/etc/x.png",
            "img//x.png",
            "C:/x.png",
            "img\\x.png",
            "img/x.json",
            "img/.png",
        ] {
            assert_eq!(content_type(bad), None, "{bad}");
        }
    }
}
