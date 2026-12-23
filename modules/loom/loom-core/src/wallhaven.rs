//! Cliente de la API pública de Wallhaven. No requiere cuenta ni API key.

use crate::store::Store;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const API: &str = "https://wallhaven.cc/api/v1/search";
pub const PAGE_SIZE: u32 = 24;
const LIMIT_IMAGE: u64 = 40 * 1024 * 1024;
const LIMIT_THUMB: u64 = 2 * 1024 * 1024;
const SEARCH_TTL: Duration = Duration::from_secs(300);
const SEARCH_CACHE_LIMIT: usize = 24;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Search {
    pub query: String,
    pub sorting: usize,
    pub ascending: bool,
    pub categories: u8,
    pub resolution: usize,
}

#[derive(Clone, Deserialize, Debug)]
pub struct Wallpaper {
    pub id: String,
    pub resolution: String,
    pub file_size: u64,
    pub path: String,
    pub thumbs: Thumbnails,
}

#[derive(Clone, Deserialize, Debug)]
pub struct Thumbnails {
    #[serde(default)]
    pub small: String,
    pub large: String,
}

#[derive(Clone, Deserialize, Debug)]
pub struct Page {
    pub data: Vec<Wallpaper>,
    pub meta: Meta,
}

#[derive(Clone, Deserialize, Debug)]
pub struct Meta {
    pub current_page: u32,
    pub last_page: u32,
    pub total: u32,
    pub seed: Option<String>,
}

#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    searches: Arc<Mutex<HashMap<String, (Instant, Page)>>>,
}

impl Default for Client {
    fn default() -> Self {
        Self::with_timeout(12)
    }
}

impl Client {
    pub fn with_timeout(seconds: u64) -> Self {
        Self {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(seconds)))
                .max_redirects(0)
                .build()
                .new_agent(),
            searches: Arc::new(Mutex::new(HashMap::new())),
        }
    }
    pub fn search(&self, filters: &Search, page: u32, seed: Option<&str>) -> Result<Page, String> {
        let key = format!(
            "{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}",
            filters.query.trim(),
            filters.sorting,
            filters.ascending,
            filters.categories,
            filters.resolution,
            page,
            seed.unwrap_or("")
        );
        if let Some(cached) = self
            .searches
            .lock()
            .ok()
            .and_then(|cache| cache.get(&key).cloned())
        {
            if cached.0.elapsed() < SEARCH_TTL {
                return Ok(cached.1);
            }
        }
        let categories: String = [1, 2, 4]
            .map(|bit| {
                if filters.categories & bit != 0 {
                    '1'
                } else {
                    '0'
                }
            })
            .into_iter()
            .collect();
        let sorting = [
            "date_added",
            "relevance",
            "toplist",
            "random",
            "views",
            "favorites",
        ]
        .get(filters.sorting)
        .copied()
        .unwrap_or("date_added");
        let mut request = self
            .agent
            .get(API)
            .query("q", filters.query.trim())
            .query("page", page.to_string())
            .query("purity", "100")
            .query("categories", &categories)
            .query("sorting", sorting)
            .query("order", if filters.ascending { "asc" } else { "desc" });
        if let Some(resolution) =
            ["1920x1080", "2560x1440", "3840x2160"].get(filters.resolution.wrapping_sub(1))
        {
            request = request.query("atleast", *resolution);
        }
        if sorting == "random" {
            if let Some(seed) = seed {
                request = request.query("seed", seed);
            }
        }
        let response = request.call().map_err(network_error)?;
        let bytes = read_body(response, 256 * 1024)?;
        let mut result: Page = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Respuesta de Wallhaven no válida: {error}"))?;
        if result.meta.seed.is_none() {
            result.meta.seed = seed.map(str::to_owned);
        }
        if let Ok(mut cache) = self.searches.lock() {
            if cache.len() >= SEARCH_CACHE_LIMIT {
                cache.retain(|_, (at, _)| at.elapsed() < SEARCH_TTL);
                if cache.len() >= SEARCH_CACHE_LIMIT {
                    cache.clear();
                }
            }
            cache.insert(key, (Instant::now(), result.clone()));
        }
        Ok(result)
    }

    pub fn image(&self, item: &Wallpaper, full: bool, store: &Store) -> Result<PathBuf, String> {
        let thumbnail = if item.thumbs.small.is_empty() {
            &item.thumbs.large
        } else {
            &item.thumbs.small
        };
        let (url, prefix, folder, limit) = if full {
            (
                &item.path,
                "https://w.wallhaven.cc/",
                "downloads",
                LIMIT_IMAGE,
            )
        } else {
            (
                thumbnail,
                "https://th.wallhaven.cc/",
                "thumbnails-small",
                LIMIT_THUMB,
            )
        };
        if item.id.len() != 6 || !item.id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Err("Identificador de Wallhaven no válido".into());
        }
        let extension = url
            .rsplit_once('.')
            .map(|(_, ext)| ext)
            .filter(|ext| matches!(*ext, "jpg" | "png" | "webp"))
            .ok_or("Formato de imagen de Wallhaven no compatible")?;
        if !url.starts_with(prefix) || !url.ends_with(&format!("{}.{extension}", item.id)) {
            return Err("URL de imagen de Wallhaven no válida".into());
        }
        if full && item.file_size > limit {
            return Err("La imagen supera el límite de descarga de 40 MiB".into());
        }
        let directory = store.paths().cache.join("wallhaven").join(folder);
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let path = directory.join(format!("wallhaven-{}.{extension}", item.id));
        if !path.is_file() {
            let bytes = read_body(self.agent.get(url).call().map_err(network_error)?, limit)?;
            image::guess_format(&bytes)
                .map_err(|error| format!("Imagen de Wallhaven no válida: {error}"))?;
            let temporary = path.with_extension(format!(
                "{}.{}.tmp",
                std::process::id(),
                NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
            ));
            let result = (|| -> io::Result<()> {
                let mut file = fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&temporary)?;
                file.write_all(&bytes)?;
                fs::rename(&temporary, &path)
            })();
            if let Err(error) = result {
                let _ = fs::remove_file(&temporary);
                return Err(error.to_string());
            }
            if !full {
                trim_thumbnails(&directory, &path);
            }
        }
        Ok(path)
    }
}

fn network_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(429) => {
            "Wallhaven limitó las solicitudes (429). Reintenta en un minuto.".into()
        }
        ureq::Error::StatusCode(code) => format!("Wallhaven respondió HTTP {code}"),
        other => format!("No se pudo conectar con Wallhaven: {other}"),
    }
}

fn read_body(response: ureq::http::Response<ureq::Body>, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("No se pudo completar la descarga: {error}"))?;
    if bytes.len() as u64 > limit {
        return Err("Respuesta de Wallhaven demasiado grande".into());
    }
    Ok(bytes)
}

fn trim_thumbnails(directory: &std::path::Path, keep: &std::path::Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("jpg" | "png" | "webp")
            ) {
                return None;
            }
            let meta = entry.metadata().ok()?;
            Some((
                meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                meta.len(),
                path,
            ))
        })
        .collect();
    files.sort_unstable();
    let mut size = files.iter().map(|(_, len, _)| len).sum::<u64>();
    for (_, len, path) in files {
        if size <= 50 * 1024 * 1024 {
            break;
        }
        if path != keep && fs::remove_file(path).is_ok() {
            size -= len;
        }
    }
}
