//! Submódulo local de fondos. LOOM ya no depende de Wallhaven ni de HTTP.

use crate::store::Store;
use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PAGE_SIZE: u32 = 24;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Search {
    pub query: String,
    pub sorting: usize,
    pub ascending: bool,
    pub categories: u8,
    pub resolution: usize,
}

#[derive(Clone, Deserialize, Debug, Default)]
pub struct Wallpaper {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub resolution: String,
    #[serde(default)]
    pub file_size: u64,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub thumbs: Thumbnails,
}

#[derive(Clone, Deserialize, Debug, Default)]
pub struct Thumbnails {
    #[serde(default)]
    pub small: String,
    #[serde(default)]
    pub large: String,
}

#[derive(Clone, Deserialize, Debug, Default)]
pub struct Page {
    #[serde(default)]
    pub data: Vec<Wallpaper>,
    #[serde(default)]
    pub meta: Meta,
}

#[derive(Clone, Deserialize, Debug, Default)]
pub struct Meta {
    #[serde(default)]
    pub current_page: u32,
    #[serde(default)]
    pub last_page: u32,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub seed: Option<String>,
}

#[derive(Clone, Default)]
pub struct Client {
    agent: Option<ureq::Agent>,
    cache: Arc<Mutex<std::collections::HashMap<String, (Instant, Page)>>>,
}

impl Client {
    pub fn with_timeout(seconds: u64) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(seconds)))
            .max_redirects(0)
            .build()
            .new_agent();
        Self {
            agent: Some(agent),
            cache: Arc::new(Mutex::new(std::collections::HashMap::new())),
        }
    }

    pub fn search(
        &self,
        filters: &Search,
        page: u32,
        seed: Option<&str>,
    ) -> Result<Page, String> {
        let agent = self.agent.as_ref().ok_or_else(|| "Wallhaven no está disponible".to_string())?;
        let categories = [1, 2, 4]
            .map(|bit| if filters.categories & bit != 0 { '1' } else { '0' })
            .into_iter()
            .collect::<String>();
        let sorting = ["date_added", "relevance", "toplist", "random", "views", "favorites"]
            .get(filters.sorting)
            .copied()
            .unwrap_or("date_added");
        let key = format!(
            "{}|{}|{}|{}|{}|{}|{}",
            filters.query.trim(),
            sorting,
            filters.ascending,
            categories,
            filters.resolution,
            page,
            seed.unwrap_or("")
        );
        if let Ok(cache) = self.cache.lock() {
            if let Some((at, page)) = cache.get(&key) {
                if at.elapsed() < Duration::from_secs(300) {
                    return Ok(page.clone());
                }
            }
        }
        let mut request = agent
            .get("https://wallhaven.cc/api/v1/search")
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
        let mut response = request.call().map_err(|error| format!("Wallhaven no disponible: {error}"))?;
        let mut bytes = Vec::new();
        response.body_mut().as_reader().read_to_end(&mut bytes)
            .map_err(|error| format!("No se pudo leer Wallhaven: {error}"))?;
        let mut result: Page = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Respuesta de Wallhaven no válida: {error}"))?;
        if result.meta.seed.is_none() {
            result.meta.seed = seed.map(str::to_owned);
        }
        if let Ok(mut cache) = self.cache.lock() {
            if cache.len() >= 24 {
                cache.clear();
            }
            cache.insert(key, (Instant::now(), result.clone()));
        }
        Ok(result)
    }

    pub fn image(
        &self,
        item: &Wallpaper,
        full: bool,
        store: &Store,
    ) -> Result<PathBuf, String> {
        let agent = self.agent.as_ref().ok_or_else(|| "Wallhaven no está disponible".to_string())?;
        let url = if full { &item.path } else {
            if item.thumbs.small.is_empty() { &item.thumbs.large } else { &item.thumbs.small }
        };
        if url.is_empty() {
            return Err("Wallhaven no devolvió una URL de imagen".into());
        }
        let mut response = agent.get(url).call()
            .map_err(|error| format!("No se pudo descargar la imagen: {error}"))?;
        let mut bytes = Vec::new();
        response.body_mut().as_reader().read_to_end(&mut bytes)
            .map_err(|error| format!("No se pudo leer la imagen: {error}"))?;
        if bytes.len() > if full { 40 * 1024 * 1024 } else { 2 * 1024 * 1024 } {
            return Err("La imagen de Wallhaven supera el límite seguro".into());
        }
        let folder = if full { "downloads" } else { "thumbnails-small" };
        let directory = store.paths().cache.join("wallhaven").join(folder);
        fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        let extension = if bytes.starts_with(&[0xff, 0xd8, 0xff]) { "jpg" }
            else if bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47]) { "png" }
            else if bytes.len() >= 12 && &bytes[8..12] == b"WEBP" { "webp" }
            else { "img" };
        let path = directory.join(format!("{}.{}", item.id, extension));
        fs::write(&path, bytes).map_err(|error| error.to_string())?;
        Ok(path)
    }
}
