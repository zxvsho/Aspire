// Ajustes y temas en un solo archivo. `aspire-shell theme export FILE` incluye solo la apariencia: paleta y tonos, tema claro u oscuro,
// efectos, fuentes, barra, widgets, estilo del dock, márgenes, cursor y la imagen del fondo. `aspire-shell theme import FILE` aplica el tema
// sin modificar nada más. Un tema de terceros no puede ejecutar acciones: no puede incluir atajos, comandos, scripts ni fuentes de actualización.
// `aspire-shell export FILE` crea una copia completa de esta máquina (todos los ajustes, configuración de Files, scripts de barra y fondo).
// `aspire-shell import FILE` muestra qué elementos contienen comandos (atajos propios y scripts) y solo los instala con `--yes`.
// Antes de importar, guarda el estado actual en ~/.local/state/aspire-shell/before-import-*.json; conserva las cinco copias más recientes
// en el mismo formato, que se pueden restaurar con `aspire-shell import BACKUP --yes`. El archivo es JSON y los datos binarios usan
// base64; se puede leer, comparar con diff y compartir como un solo archivo.
// Los temas guardados (#8) están en ~/.config/aspire-shell/themes/<NAME>.json, con el mismo formato. Usa `aspire-shell theme save NAME`,
// `apply`, `remove`, `list` o la sección «Temas» de Ajustes → Color. `aspire-shell theme import` guarda y aplica un tema, también desde
// una URL HTTPS; solo acepta temas, nunca copias completas.
// i18n: inline pairs

use crate::cmd::Sty;
use crate::config::{config_dir, settings_path, state_dir, write_atomic};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const FORMAT: &str = "aspire-bundle";
const LEGACY_FORMAT: &str = "yami-bundle";

fn is_bundle(v: &Value) -> bool {
    matches!(v.as_str(), Some(FORMAT | LEGACY_FORMAT))
}

/// Claves de apariencia (camelCase, como en aspire-shell.json).
fn is_look(k: &str) -> bool {
    const EXACT: &[&str] = &[
        "accent", "palette", "tint", "light", "glass", "lift", "inner", "dim", "blurShell", "blurTerm", "animations", "animSpeed", "animClose", "reveal", "revealGrain", "scanlines", "iconTheme", "iconPixel", "iconTint", "cursor", "cursorSize",
        "preset", "corners", "radius", "shadow", "colors", "yamlColors", "useYaml", "anims", "themeGtk4", "kittyPixel",
        "cpuStyle", "tempStyle", "trayMode", "menuIcon", "clockDate", "clockSeconds", "taskWidth", "widgets", "widgetContrast", "winGap", "winLeft", "winRight", "winTop", "winBottom", "winBorder", "winRadius",
        "mediaViz", "mediaView", "workspaces",
    ];
    // barOutputs, dockPins, wallDir y wallSkwd contienen monitores, programas, directorios y servicios propios de esta máquina.
    EXACT.contains(&k) || ((k.starts_with("bar") || k.starts_with("wall") || k.starts_with("font") || k.starts_with("dock")) && !matches!(k, "dockPins" | "wallpaper" | "wallDir" | "wallEngine" | "wallSkwd" | "wallCarousel" | "barOutputs"))
}

/// Claves que nunca se importan: origen de las actualizaciones y si están habilitadas.
fn is_policy(k: &str) -> bool {
    k.starts_with("update")
}

// ── Base64 (RFC 4648; no hace falta una dependencia para solo 40 líneas) ─────
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64(d: &[u8]) -> String {
    let mut s = String::with_capacity(d.len().div_ceil(3) * 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for ch in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        if ch == b'=' {
            break;
        }
        let v = B64.iter().position(|&x| x == ch)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn settings_value() -> Map<String, Value> {
    std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// Añade la imagen del fondo al archivo (no incluye la copia preparada por la shell, que se regenera).
fn wall_entry(set: &Map<String, Value>) -> Option<Value> {
    let p = set.get("wallpaper")?.as_str()?;
    if p.is_empty() {
        return None;
    }
    let path = Path::new(p);
    let data = std::fs::read(path).ok()?;
    // Limita el fondo a 32 MB para que el archivo se pueda compartir fácilmente.
    if data.len() > 32 << 20 {
        return None;
    }
    Some(json!({ "name": path.file_name()?.to_string_lossy(), "data": b64(&data) }))
}

/// Genera el contenido de un archivo: solo la apariencia para un tema o todos los ajustes; incluye la imagen si `with_wall` es true.
fn bundle(theme: bool, with_wall: bool) -> Value {
    // Incluye todas las claves, incluso las que aún no están en el archivo (con valores predeterminados): el tema debe estar completo.
    // Serializa y vuelve a analizar texto en vez de usar to_value: f32 se convertiría en f64 (0.78 → 0.7799999713897705),
    // y al importar el propio archivo aparecerían «cambios» falsos.
    let set = serde_json::to_string(&crate::config::Settings::load()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_else(settings_value);
    let mut s = Map::new();
    for (k, v) in &set {
        if (theme && is_look(k)) || (!theme && !is_policy(k) && k != "wallpaper") {
            s.insert(k.clone(), v.clone());
        }
    }
    let mut b = json!({ "format": FORMAT, "version": 1, "kind": if theme { "theme" } else { "full" }, "aspire": env!("CARGO_PKG_VERSION"), "settings": s });
    if let Some(w) = with_wall.then(|| wall_entry(&set)).flatten() {
        b["wallpaper"] = w;
    }
    if !theme {
        let mut files = Map::new();
        if let Ok(t) = std::fs::read_to_string(aspire_px::paths::module_settings("files")) {
            files.insert("aspire-shell/files.json".into(), Value::String(t));
        }
        for m in crate::plugins::available() {
            let name = &m[2..];
            if let Ok(t) = std::fs::read(crate::plugins::dir().join(name)) {
                files.insert(format!("aspire-shell/scripts/{name}"), json!({ "exec": true, "data": b64(&t) }));
            }
        }
        b["files"] = Value::Object(files);
    }
    b
}

pub fn export(y: &Sty, file: &str, theme: bool) -> i32 {
    let b = bundle(theme, !theme);
    let text = serde_json::to_string_pretty(&b).unwrap_or_default() + "\n";
    if write_atomic(Path::new(file), &text).is_err() {
        eprintln!(" {} {}", y.bad("✕"), crate::tf!("не могу записать {}", "cannot write {}", "não foi possível gravar {}", file));
        return 1;
    }
    let what = if theme { crate::tf!("тема", "theme", "tema") } else { crate::tf!("все настройки", "every setting", "todas as configurações") };
    println!(" {} {} → {}", y.ok("✓"), what, y.bold(file));
    0
}

/// Claves que ejecutan comandos o reducen protecciones (bloqueo, privacidad y servicios); solo se importan con --yes.
const RUNS: &[&str] = &["customBinds", "binds", "lockAfter", "lockSleep", "screenOffAfter", "castHide", "agentNotif", "agentTray"];

/// Determina qué archivos puede contener una copia completa (los mismos que genera export) y si alguno ejecuta comandos.
/// Convierte nombres de archivo anteriores a 3.0 a las rutas actuales; también permite importar archivos de ajustes antiguos.
fn modern_rel(rel: &str) -> String {
    match rel {
        "aspire-files.json" | "aspire/files.json" => "aspire-shell/files.json".into(),
        _ => {
            if let Some(n) = rel.strip_prefix("aspire/scripts/").or_else(|| rel.strip_prefix("aspire-shell/scripts/")) {
                format!("aspire-shell/scripts/{n}")
            } else if let Some(n) = rel.strip_prefix("aspire/modules/") {
                format!("aspire-shell/scripts/{n}")
            } else {
                rel.into()
            }
        }
    }
}

fn file_kind(rel: &str) -> Option<bool> {
    match rel {
        "aspire-shell/files.json" => Some(false),
        _ => rel.strip_prefix("aspire-shell/scripts/").filter(|n| crate::plugins::name_ok(n)).map(|_| true),
    }
}

/// Elimina referencias a scripts de las claves de apariencia (módulos de barra `x:*` y widgets `kind == "script"`)
/// al importar un tema de terceros o un archivo sin --yes.
fn scrub_scripts(k: &str, v: &Value) -> Value {
    match k {
        "barLeft" | "barCenter" | "barRight" => {
            if let Some(a) = v.as_array() {
                return Value::Array(a.iter().filter(|x| !x.as_str().is_some_and(|s| s.starts_with("x:"))).cloned().collect());
            }
        }
        "widgets" => {
            if let Some(a) = v.as_array() {
                return Value::Array(a.iter().filter(|x| x.get("kind").and_then(|k| k.as_str()) != Some("script")).cloned().collect());
            }
        }
        _ => {}
    }
    v.clone()
}

/// Comprueba si los ajustes contienen referencias a scripts de barra o widgets.
fn has_script_refs(settings: &Value) -> bool {
    let bar_has = ["barLeft", "barCenter", "barRight"].iter().any(|k| settings[k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|s| s.starts_with("x:")))));
    let wid_has = settings["widgets"].as_array().is_some_and(|a| a.iter().any(|x| x.get("kind").and_then(|k| k.as_str()) == Some("script")));
    bar_has || wid_has
}

/// Elementos de una copia completa que pueden ejecutar acciones: atajos propios, scripts o terminal de Files.
fn risky(b: &Value) -> Vec<String> {
    let mut v = vec![];
    if b["settings"]["customBinds"].as_array().is_some_and(|a| !a.is_empty()) {
        v.push(crate::tf!("свои сочетания с командами (customBinds)", "custom keybindings with commands (customBinds)", "atalhos personalizados com comandos (customBinds)"));
    }
    if b["settings"]["binds"].as_object().is_some_and(|a| !a.is_empty()) {
        v.push(crate::tf!("переназначенные клавиши (binds)", "reassigned keys (binds)", "atalhos redefinidos (binds)"));
    }
    if has_script_refs(&b["settings"]) {
        v.push(crate::tf!("скрипты бара и виджетов", "bar and widget scripts", "scripts da barra e dos widgets"));
    }
    if let Some(f) = b["files"].as_object() {
        for k in f.keys() {
            if file_kind(&modern_rel(k)) == Some(true) {
                v.push(k.clone());
            }
        }
        if let Some(fv) = f.get("aspire-shell/files.json").or_else(|| f.get("aspire/files.json")).or_else(|| f.get("aspire-files.json")) {
            let has_term = match fv {
                Value::String(t) => serde_json::from_str::<Value>(t).ok().and_then(|j| j.as_object().map(|o| o.contains_key("terminal"))).unwrap_or(true),
                // Un valor que no sea una cadena (por ejemplo, un objeto base64) se considera sospechoso.
                _ => true,
            };
            if has_term {
                v.push(crate::tf!("терминал файлового менеджера", "the file manager's terminal", "terminal do gerenciador de arquivos"));
            }
        }
    }
    v
}

/// Procesa el files.json recibido; sin --yes conserva la terminal existente, ya que Files ejecuta ese comando.
fn files_json(incoming: &str, yes: bool) -> Option<String> {
    let mut v: Map<String, Value> = serde_json::from_str::<Value>(incoming).ok()?.as_object()?.clone();
    if !yes {
        let cur = std::fs::read_to_string(aspire_px::paths::module_settings("files")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        match cur.as_ref().and_then(|c| c.get("terminal")) {
            Some(t) => v.insert("terminal".into(), t.clone()),
            None => v.remove("terminal"),
        };
    }
    Some(serde_json::to_string_pretty(&Value::Object(v)).unwrap_or_default() + "\n")
}

/// Tamaño máximo del archivo. Los archivos mayores no son ajustes ni temas; un fondo de 32 MB ocupa unos 43 MB en base64.
const MAX_FILE: u64 = 64 << 20;

/// Lee un archivo Aspire de hasta 64 MB en formato JSON compatible.
fn load(file: &Path) -> Result<Value, String> {
    if std::fs::metadata(file).map(|m| m.len() > MAX_FILE).unwrap_or(false) {
        return Err(crate::tf!("слишком большой файл: {}", "file too large: {}", "arquivo grande demais: {}", file.display()));
    }
    let bytes = aspire_px::paths::read_capped(file, MAX_FILE).ok_or_else(|| crate::tf!("не читается: {}", "cannot read: {}", "não foi possível ler: {}", file.display()))?;
    let b: Value = serde_json::from_slice(&bytes).ok().ok_or_else(|| crate::tf!("не читается: {}", "cannot read: {}", "não foi possível ler: {}", file.display()))?;
    if !is_bundle(&b["format"]) {
        return Err(crate::tf!("это не файл aspire-shell (export)", "not an aspire-shell file (export)", "não é um arquivo aspire-shell (export)"));
    }
    Ok(b)
}

/// Plan de cambios del archivo: ajustes resultantes, claves modificadas y elementos con comandos que se omitirán.
struct Plan {
    theme: bool,
    set: Map<String, Value>,
    changed: Vec<String>,
    warn: Vec<String>,
}

fn remove_stale_yaml_colors(set: &mut Map<String, Value>, incoming: &Map<String, Value>) {
    if incoming.get("useYaml").and_then(Value::as_bool) != Some(true) {
        return;
    }
    let Some(previous_yaml) = set.get("yamlColors").and_then(Value::as_object).cloned() else {
        return;
    };
    let Some(next_yaml) = incoming.get("yamlColors").and_then(Value::as_object) else {
        return;
    };
    let Some(colors) = set.get_mut("colors").and_then(Value::as_object_mut) else {
        return;
    };
    for (key, previous) in previous_yaml {
        let matches_previous = colors
            .get(&key)
            .and_then(Value::as_str)
            .zip(previous.as_str())
            .is_some_and(|(current, old)| current.eq_ignore_ascii_case(old));
        if !next_yaml.contains_key(&key) && matches_previous {
            colors.remove(&key);
        }
    }
}

fn plan(b: &Value, theme_only: bool, yes: bool) -> Plan {
    plan_with_settings(b, theme_only, yes, settings_value())
}

fn plan_with_settings(b: &Value, theme_only: bool, yes: bool, mut set: Map<String, Value>) -> Plan {
    let theme = theme_only || b["kind"] == "theme";
    let incoming = b["settings"].as_object().cloned().unwrap_or_default();
    let mut changed = vec![];
    remove_stale_yaml_colors(&mut set, &incoming);
    // Al aplicar un tema guardado que no active YAML, desactiva el modo YAML previo
    // para que los colores del tema antiguo no sigan vigentes al hacer click en otro tema.
    if theme && incoming.get("useYaml").and_then(Value::as_bool) != Some(true) {
        set.insert("useYaml".into(), Value::Bool(false));
        let stale: Vec<String> = set.get("yamlColors").and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default();
        if let Some(colors) = set.get_mut("colors").and_then(Value::as_object_mut) {
            for k in &stale {
                colors.remove(k);
            }
        }
        set.remove("yamlColors");
    }
    for (k, v) in &incoming {
        // Los temas cambian solo la apariencia; las copias completas importan todo salvo la política de actualizaciones.
        if is_policy(k) || k == "wallpaper" || (theme && (!is_look(k) || k == "wallAccent")) || (!yes && RUNS.contains(&k.as_str())) {
            continue;
        }
        // Un tema de terceros o una importación sin --yes no puede activar scripts inactivos de ~/.config/aspire-shell/scripts.
        let val = if theme || !yes { scrub_scripts(k, v) } else { v.clone() };
        if set.get(k) != Some(&val) {
            changed.push(k.clone());
            set.insert(k.clone(), val);
        }
    }
    if theme && set.get("wallAccent") != Some(&Value::Bool(false)) {
        changed.push("wallAccent".into());
    }
    if theme {
        set.insert("wallAccent".into(), Value::Bool(false));
    }
    let warn = if theme { vec![] } else { risky(b) };
    Plan { theme, set, changed, warn }
}

/// Aplica el archivo: guarda una copia del estado actual, importa fondo, archivos (en una copia completa) y ajustes.
/// Devuelve la copia anterior; `y` indica dónde informar de archivos externos omitidos (la shell los omite silenciosamente).
fn commit(b: &Value, p: Plan, yes: bool, y: Option<&Sty>) -> Result<PathBuf, String> {
    let Plan { theme, mut set, .. } = p;
    // Guarda el estado actual en el mismo formato; `aspire-shell import BACKUP --yes` lo restaura.
    let backup = backup().ok_or_else(|| crate::tf!("не могу сохранить копию текущих настроек — ничего не меняю", "cannot save a copy of the current settings: nothing changed", "não foi possível copiar as configurações atuais: nada foi alterado"))?;
    apply_wallpaper(b, theme, yes, &mut set);
    if !theme {
        if let Some(files) = b["files"].as_object() {
            for (rel, v) in files {
                let rel = &modern_rel(rel);
                // Solo acepta los archivos que genera export; una ruta como autostart/… o fish/config.fish podría ejecutar código
                // en el siguiente inicio de sesión.
                let Some(runs) = file_kind(rel) else {
                    if let Some(y) = y {
                        println!("   {} {}", y.warn(&crate::tf!("пропущен чужой файл:", "skipped an unknown file:", "arquivo desconhecido ignorado:")), rel);
                    }
                    continue;
                };
                if (runs && !yes) || !safe_rel(rel) {
                    continue;
                }
                let dst = config_dir().join(rel);
                if let Some(d) = dst.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                match v {
                    // files.json siempre se procesa mediante files_json; no se permite eludirlo con un objeto base64.
                    Value::String(t) if rel == "aspire-shell/files.json" => {
                        if let Some(t) = files_json(t, yes) {
                            let _ = write_atomic(&dst, &t);
                        }
                    }
                    _ if rel == "aspire-shell/files.json" => {}
                    Value::String(t) => {
                        let _ = write_atomic(&dst, t);
                    }
                    // Solo acepta objetos binarios con exec para scripts de barra (runs == true, ya verificado mediante --yes).
                    Value::Object(o) if rel.starts_with("aspire-shell/scripts/") => {
                        if let Some(data) = o.get("data").and_then(|d| d.as_str()).and_then(unb64) {
                            use std::io::Write;
                            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
                            let name = dst.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
                            let mode = if o.get("exec").and_then(|e| e.as_bool()) == Some(true) { 0o755 } else { 0o644 };
                            let tmp = dst.with_file_name(format!(".{name}.tmp~{}", std::process::id()));
                            let ok = std::fs::OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .custom_flags(libc::O_NOFOLLOW)
                                .open(&tmp)
                                .and_then(|mut f| {
                                    f.write_all(&data)?;
                                    f.set_permissions(std::fs::Permissions::from_mode(mode))?;
                                    f.sync_all()
                                })
                                .and_then(|_| std::fs::rename(&tmp, &dst));
                            if ok.is_err() {
                                let _ = std::fs::remove_file(&tmp);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    // Procesa los valores mediante Settings: sanitize elimina cadenas externas, los valores inválidos vuelven a sus valores predeterminados
    // y el archivo se escribe en el mismo formato que usa la shell.
    let raw = serde_json::to_string(&Value::Object(set)).unwrap_or_default();
    let mut merged = crate::config::Settings::lenient(&raw);
    merged.sanitize();
    write_atomic(&settings_path(), &merged.to_json()).map_err(|_| crate::tf!("не могу записать настройки", "cannot write the settings", "não foi possível salvar as configurações"))?;
    Ok(backup)
}

fn apply_wallpaper(b: &Value, theme: bool, yes: bool, set: &mut Map<String, Value>) {
    if theme {
        return;
    }
    if let Some(w) = b.get("wallpaper").filter(|w| w.is_object()) {
        if let (Some(name), Some(data)) = (w["name"].as_str(), w["data"].as_str().and_then(unb64)) {
            if let Some(p) = wall_file(name, &data) {
                set.insert("wallpaper".into(), Value::String(p.to_string_lossy().to_string()));
            }
        }
    } else if yes {
        if let Some(p) = b["restore"]["wallpaper"].as_str() {
            // Copia anterior a la importación (solo con --yes): restaura la ruta local del fondo si el archivo aún existe.
            if p.is_empty() || Path::new(p).is_file() {
                set.insert("wallpaper".into(), Value::String(p.to_string()));
            }
        }
    }
}

pub fn import(y: &Sty, file: &str, theme_only: bool, yes: bool, dry: bool) -> i32 {
    let b = match load(Path::new(file)) {
        Ok(b) => b,
        Err(e) => {
            eprintln!(" {} {e}", y.bad("✕"));
            return 2;
        }
    };
    import_value(y, &b, theme_only, yes, dry)
}

fn import_value(y: &Sty, b: &Value, theme_only: bool, yes: bool, dry: bool) -> i32 {
    let p = plan(b, theme_only, yes);
    y.section(&if p.theme { crate::tf!("тема", "theme", "tema") } else { crate::tf!("все настройки", "every setting", "todas as configurações") });
    println!("   {} {}", y.dim(&crate::tf!("меняется:", "changes:", "alterações:")), if p.changed.is_empty() { "—".to_string() } else { p.changed.join(" ") });
    if let Some(w) = b.get("wallpaper").filter(|w| w.is_object()) {
        println!("   {} {}", y.dim(&crate::tf!("обои:", "wallpaper:", "papel de parede:")), w["name"].as_str().unwrap_or(""));
    }
    if !p.warn.is_empty() {
        let note = if yes { crate::tf!("ставится (--yes):", "installed (--yes):", "instalado (--yes):") } else { crate::tf!("пропущено, запускает команды (добавь --yes, если файл твой):", "skipped, it runs commands (add --yes if the file is yours):", "ignorado, executa comandos (adicione --yes se o arquivo for seu):") };
        println!("   {} {}", y.warn(&note), p.warn.join(", "));
    }
    if dry {
        println!("\n   {}\n", y.dim(&crate::tf!("--dry-run: ничего не изменено", "--dry-run: nothing changed", "--dry-run: nada foi alterado")));
        return 0;
    }
    match commit(b, p, yes, Some(y)) {
        Ok(backup) => {
            println!("\n {} {}", y.ok("✓"), crate::tf!("готово — шелл перечитает сам", "done; the shell reloads by itself", "concluído; o shell recarrega automaticamente"));
            println!("   {}\n", y.dim(&crate::tf!("вернуть как было: aspire-shell import {} --yes", "to undo: aspire-shell import {} --yes", "para desfazer: aspire-shell import {} --yes", backup.display())));
            0
        }
        Err(e) => {
            eprintln!(" {} {e}", y.bad("✕"));
            1
        }
    }
}

// ── Temas guardados: ~/.config/aspire-shell/themes ───────────────────────────

pub fn themes_dir() -> PathBuf {
    config_dir().join("aspire-shell/themes")
}

/// Normaliza el nombre de un tema/archivo: letras, números, espacios, guiones y guiones bajos; máximo 40 caracteres.
pub fn theme_name(s: &str) -> String {
    let n: String = s.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(40).collect();
    n.trim().to_string()
}

fn theme_path(name: &str) -> Option<PathBuf> {
    let n = theme_name(name);
    (!n.is_empty()).then(|| themes_dir().join(format!("{n}.json")))
}

/// Busca un archivo de tema de la biblioteca. Las tarjetas usan el nombre del archivo; un archivo añadido manualmente puede no coincidir
/// con theme_name (por ejemplo, «Nord (dark).json»): primero busca el nombre original y luego el nombre normalizado.
fn theme_file(name: &str) -> Option<PathBuf> {
    let raw = (!name.is_empty() && !name.contains('/') && !name.starts_with('.')).then(|| themes_dir().join(format!("{name}.json")));
    raw.filter(|p| p.is_file()).or_else(|| theme_path(name).filter(|p| p.is_file()))
}

/// Tarjeta de tema para Ajustes: nombre, color de acento, modo claro y disponibilidad de imagen propia.
#[derive(Clone, Debug)]
pub struct Card {
    pub name: String,
    pub accent: u32,
    pub light: bool,
    pub wall: bool,
    pub active: bool,
}

/// Obtiene el color de acento del tema: personalizado (#rrggbb) o del preset de paleta.
fn accent_of(s: &Value) -> u32 {
    let own = s["accent"].as_str().and_then(aspire_px::theme::parse_hex);
    own.or_else(|| aspire_px::theme::PRESETS.iter().find(|p| Some(p.id) == s["palette"].as_str()).map(|p| p.accent)).unwrap_or(aspire_px::theme::PRESETS[0].accent)
}

fn same_look(a: &Value, b: &Value) -> bool {
    let project = |settings: &Value| {
        let mut look = Map::new();
        if let Some(settings) = settings.as_object() {
            for (key, value) in settings {
                if is_look(key) && key != "wallAccent" {
                    look.insert(key.clone(), value.clone());
                }
            }
        }
        look
    };
    let (a, b) = (project(a), project(b));
    !a.is_empty() && a == b
}

/// Lee los datos necesarios para la tarjeta; ignora la imagen en base64 para no cargar varios megabytes en memoria.
#[derive(serde::Deserialize)]
struct Head {
    #[serde(default)]
    format: Value,
    #[serde(default)]
    kind: Value,
    #[serde(default)]
    settings: Value,
}

/// Devuelve los temas guardados en orden natural por nombre (máximo 48). Los archivos con imagen pueden ocupar varios megabytes;
/// la shell llama a esta función en un hilo y procesa los archivos como flujo, sin copiarlos a memoria.
pub fn cards() -> Vec<Card> {
    let active = bundle(true, false)["settings"].clone();
    let mut v: Vec<Card> = vec![];
    if let Ok(rd) = std::fs::read_dir(themes_dir()) {
        v.extend(rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| {
                let name = p.file_stem()?.to_str()?.to_string();
                let f = aspire_px::paths::open_regular(&p, MAX_FILE)?;
                use std::io::Read;
                let b: Head = serde_json::from_reader(std::io::BufReader::new(f.take(MAX_FILE))).ok()?;
                (is_bundle(&b.format) && b.kind == "theme").then_some(())?;
                let s = &b.settings;
                Some(Card { name, accent: accent_of(s), light: s["light"].as_bool().unwrap_or(false), wall: false, active: same_look(s, &active) })
            }));
    }

    // Temas Base16/Base24 locales de Aspire y LOOM. Se leen sin cargar
    // imágenes ni copias completas; el catálogo permanece pequeño en RAM.
    let mut seen: std::collections::HashSet<String> =
        v.iter().map(|card| card.name.to_ascii_lowercase()).collect();
    for directory in [
        aspire_px::paths::data_dir().join("loom/themes"),
        aspire_px::paths::data_dir().join("aspire-shell/themes/base16"),
    ] {
        let Ok(rd) = std::fs::read_dir(directory) else { continue };
        for path in rd.flatten().map(|entry| entry.path()) {
            if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml")) {
                continue;
            }
            let Ok((yaml_name, colors)) = crate::base16::load_base16_named(&path) else { continue };
            let fallback = path.file_stem().and_then(|name| name.to_str()).unwrap_or("tema");
            let name = yaml_name.unwrap_or_else(|| fallback.to_string());
            let key = name.to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let accent = colors.get("accent")
                .and_then(|hex| aspire_px::theme::parse_hex(hex))
                .unwrap_or(aspire_px::theme::PRESETS[0].accent);
            let light = colors.get("bg").and_then(|hex| {
                let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).ok()?;
                let luminance = |channel: u32| {
                    let c = channel as f32 / 255.0;
                    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
                };
                let r = luminance((value >> 16) & 0xff);
                let g = luminance((value >> 8) & 0xff);
                let b = luminance(value & 0xff);
                Some(0.2126 * r + 0.7152 * g + 0.0722 * b >= 0.5)
            }).unwrap_or(false);
            let active_yaml = active.get("useYaml").and_then(Value::as_bool) == Some(true)
                && colors.iter().all(|(key, value)| {
                    active["yamlColors"].get(key).and_then(Value::as_str)
                        .is_some_and(|current| current.eq_ignore_ascii_case(value))
                });
            v.push(Card { name, accent, light, wall: false, active: active_yaml });
        }
    }
    v.sort_by(|a, b| aspire_px::paths::natural(&a.name.to_lowercase(), &b.name.to_lowercase()));
    v.truncate(48);
    v
}

/// Comprueba si el archivo `p` contiene el mismo tema, ignorando nombre y versión.
fn same(p: &Path, b: &Value) -> bool {
    let Ok(mut v) = load(p) else { return false };
    let mut b = b.clone();
    for x in [&mut v, &mut b] {
        x["name"] = Value::Null;
        x["aspire"] = Value::Null;
        x["aspire"] = Value::Null;
        x["format"] = Value::Null;
    }
    v == b
}

/// Guarda el tema con el nombre `name`. Con `overwrite`, reemplaza el tema existente (orden explícita `save NAME`);
/// de lo contrario, busca un nombre disponible: name, name-2, name-3… (reutiliza el nombre si el tema es idéntico).
fn put(name: &str, b: &mut Value, overwrite: bool) -> Result<String, String> {
    let base = theme_name(name);
    let base = if base.is_empty() { "theme".to_string() } else { base };
    let n = if overwrite {
        base
    } else {
        (1..200)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
            .find(|n| theme_path(n).is_some_and(|p| std::fs::symlink_metadata(&p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) || same(&p, b)))
            .ok_or_else(|| crate::tf!("все варианты имени заняты: {}", "all variants of this name are in use: {}", "todas as variantes deste nome estão em uso: {}", base))?
    };
    b["name"] = Value::String(n.clone());
    let text = serde_json::to_string_pretty(&*b).unwrap_or_default() + "\n";
    let p = theme_path(&n).ok_or_else(|| crate::tf!("нужно имя темы", "a theme needs a name", "o tema precisa de um nome"))?;
    std::fs::create_dir_all(themes_dir()).map_err(|e| e.to_string())?;
    write_atomic(&p, &text).map_err(|_| crate::tf!("не могу записать {}", "cannot write {}", "não foi possível gravar {}", p.display()))?;
    Ok(n)
}

/// Guarda la apariencia actual como tema en la biblioteca, incluyendo el fondo. Si se proporciona un nombre, lo reemplaza;
/// si está vacío, genera uno desde la paleta (por ejemplo, «ash-dark») y añade sufijos si ya existe.
pub fn save(name: &str) -> Result<String, String> {
    let mut b = bundle(true, false);
    let s = &b["settings"];
    let auto = format!("{}-{}", if s["accent"].as_str().unwrap_or("").is_empty() { s["palette"].as_str().unwrap_or("theme") } else { "custom" }, if s["light"].as_bool() == Some(true) { "light" } else { "dark" });
    let given = !theme_name(name).is_empty();
    put(if given { name } else { &auto }, &mut b, given)
}

pub fn remove(name: &str) -> Result<(), String> {
    if let Some(path) = theme_file(name) {
        return std::fs::remove_file(path).map_err(|e| e.to_string());
    }
    let data = aspire_px::paths::data_dir();
    if let Some(result) = remove_yaml_theme_file(name, &[
            data.join("loom/themes"),
            data.join("aspire-shell/themes/base16"),
        ]) {
        return result;
    }
    Err(crate::tf!("нет такой темы: {}", "no such theme: {}", "tema inexistente: {}", name))
}

fn remove_yaml_theme_file(name: &str, directories: &[PathBuf]) -> Option<Result<(), String>> {
    yaml_theme_file(name, directories)
        .map(|path| std::fs::remove_file(path).map_err(|error| error.to_string()))
}

fn yaml_theme_file(name: &str, directories: &[PathBuf]) -> Option<PathBuf> {
    for directory in directories {
        let Ok(entries) = std::fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml")
            }) {
                continue;
            }
            let Ok((yaml_name, _)) = crate::base16::load_base16_named(&path) else {
                continue;
            };
            let fallback = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("tema");
            if yaml_name.as_deref().unwrap_or(fallback).eq_ignore_ascii_case(name) {
                return Some(path);
            }
        }
    }
    None
}

/// Aplica un tema de la biblioteca (la shell no muestra mensajes; devuelve los errores).
pub fn apply(name: &str) -> Result<(), String> {
    for directory in [
        aspire_px::paths::data_dir().join("loom/themes"),
        aspire_px::paths::data_dir().join("aspire-shell/themes/base16"),
    ] {
        let Ok(rd) = std::fs::read_dir(directory) else { continue };
        for path in rd.flatten().map(|entry| entry.path()) {
            if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml")) {
                continue;
            }
            let Ok((yaml_name, _colors)) = crate::base16::load_base16_named(&path) else { continue };
            let stem = path.file_stem().and_then(|value| value.to_str()).unwrap_or("");
            let matches = yaml_name.as_deref().is_some_and(|value| value.eq_ignore_ascii_case(name))
                || stem.eq_ignore_ascii_case(name);
            if matches {
                crate::base16::apply_yaml_file(&path)?;
                return Ok(());
            }
        }
    }
    let p = theme_file(name).ok_or_else(|| crate::tf!("нет такой темы: {}", "no such theme: {}", "tema inexistente: {}", name))?;
    let b = load(&p)?;
    commit(&b, plan(&b, true, false), false, None).map(|_| ())
}

/// Descarga un tema desde una URL HTTPS (también tras redirecciones), con límite de 64 MB y 30 s. Lo guarda en un directorio temporal
/// 0700 y lo analiza de inmediato; los enlaces solo pueden proporcionar temas, nunca archivos completos con comandos.
fn fetch(url: &str) -> Result<Value, String> {
    if !url.starts_with("https://") {
        return Err(crate::tf!("только https://", "https:// only", "somente https://"));
    }
    let dir = aspire_px::paths::private_tmp("theme").map_err(|e| e.to_string())?;
    let out = dir.join("theme.json");
    let ok = crate::proc::curl(30, MAX_FILE)
        .args(["-fL", "--max-redirs", "3", "-o"])
        .arg(&out)
        .arg("--")
        .arg(url)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let b = if ok { load(&out) } else { Err(crate::tf!("не скачалось: {}", "download failed: {}", "falha no download: {}", url)) };
    let _ = std::fs::remove_dir_all(&dir);
    let b = b?;
    if b["kind"] != "theme" {
        return Err(crate::tf!("по ссылке — только темы (theme export), не полный файл", "a link may only bring a theme (theme export), not a full file", "um link só pode conter um tema (theme export), não um arquivo completo"));
    }
    Ok(b)
}

/// `aspire-shell theme import FILE|https://…`: guarda el tema en la biblioteca y lo aplica.
fn theme_import(y: &Sty, src: &str, dry: bool) -> i32 {
    let got = if src.starts_with("https://") || src.starts_with("http://") { fetch(src) } else { load(Path::new(src)) };
    let mut b = match got {
        Ok(b) => b,
        Err(e) => {
            eprintln!(" {} {e}", y.bad("✕"));
            return 2;
        }
    };
    // El nombre se obtiene del tema; si falta, usa el nombre del archivo o el último segmento de la URL.
    let stem = src.rsplit('/').next().unwrap_or("").split(['?', '#']).next().unwrap_or("").trim_end_matches(".json").trim_end_matches(".aspire").to_string();
    let name = b["name"].as_str().map(theme_name).filter(|n| !n.is_empty()).unwrap_or(stem);
    let code = import_value(y, &b, true, false, dry);
    if code == 0 && !dry {
        // Si se importa un archivo completo mediante theme import, conserva solo la apariencia y guárdala como tema.
        b["kind"] = Value::String("theme".into());
        if let Some(s) = b["settings"].as_object_mut() {
            s.retain(|k, _| is_look(k));
            for (k, v) in s.iter_mut() {
                *v = scrub_scripts(k, v);
            }
        }
        if let Some(o) = b.as_object_mut() {
            o.retain(|k, _| matches!(k.as_str(), "format" | "version" | "kind" | "aspire" | "yami" | "settings" | "name"));
        }
        match put(&name, &mut b, false) {
            Ok(n) => println!("   {} {}\n", y.dim(&crate::tf!("в темах:", "saved as:", "salvo como:")), n),
            Err(e) => eprintln!(" {} {e}", y.warn("!")),
        }
    }
    code
}

/// Guarda la imagen del fondo en ~/.local/share/aspire-shell/wallpapers. Usa solo el nombre de archivo (sin ruta ni nombres ocultos)
/// y determina la extensión por el contenido (PNG, JPEG o WebP; otros formatos no son fondos). No sobrescribe una imagen ajena con el mismo nombre.
fn wall_file(name: &str, data: &[u8]) -> Option<PathBuf> {
    let ext = if data.starts_with(b"\x89PNG") {
        "png"
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        "jpg"
    } else if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        "webp"
    } else {
        return None;
    };
    let stem: String = Path::new(name).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default().chars().filter(|c| c.is_alphanumeric() || "._- ".contains(*c)).take(64).collect();
    let stem = stem.trim_start_matches('.').trim();
    let stem = if stem.is_empty() { "wallpaper" } else { stem };
    let dir = crate::config::data_dir().join("aspire-shell/wallpapers");
    std::fs::create_dir_all(&dir).ok()?;
    let p = (0..100).map(|n| dir.join(if n == 0 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") })).find(|p| match std::fs::symlink_metadata(p) {
        Err(_) => true,
        Ok(m) if m.is_file() => std::fs::read(p).is_ok_and(|d| d == data),
        // Omite enlaces rotos o archivos especiales ajenos; nunca escribe a través de ellos.
        Ok(_) => false,
    })?;
    if std::fs::symlink_metadata(&p).is_err() {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(&p).ok()?;
        f.write_all(data).ok()?;
    }
    Some(p)
}

/// Crea una copia completa de ajustes en un archivo (backups.rs): mismo formato que export, más etiqueta y ruta original del fondo;
/// incluye la imagen según `with_wall`.
pub fn snapshot(file: &Path, label: &str, with_wall: bool) -> Result<(), String> {
    let mut b = bundle(false, with_wall);
    b["label"] = Value::String(label.chars().take(60).collect());
    b["restore"] = json!({ "wallpaper": settings_value().get("wallpaper").and_then(|w| w.as_str()).unwrap_or("") });
    write_atomic(file, &(serde_json::to_string_pretty(&b).unwrap_or_default() + "\n")).map_err(|e| e.to_string())
}

/// Restaura una copia y guarda primero el estado actual en before-import-*.json, para que la restauración también se pueda deshacer.
/// Las copias propias (del directorio de copias o «antes de importar») se restauran completas, incluidos atajos y scripts.
/// Los archivos externos (seleccionados «desde archivo» o ubicados en rutas ajenas) se restauran sin comandos: una copia recibida
/// de otra persona no debe ejecutarlos. Devuelve también lo omitido; para importarlo, usa `aspire-shell import FILE --yes`.
pub fn restore(file: &Path) -> Result<(PathBuf, Vec<String>), String> {
    let b = load(file)?;
    if b["kind"] == "theme" {
        let p = plan(&b, true, false);
        return commit(&b, p, false, None).map(|p| (p, vec![]));
    }
    let ours = own_copy(file);
    let p = plan(&b, false, ours);
    let skipped = if ours { vec![] } else { p.warn.clone() };
    commit(&b, p, ours, None).map(|p| (p, skipped))
}

/// Comprueba si el archivo está en el directorio propio de copias (0700) o entre las copias «antes de importar» creadas por la shell.
fn own_copy(file: &Path) -> bool {
    let Ok(f) = file.canonicalize() else { return false };
    [crate::backups::dir(), state_dir()].iter().filter_map(|d| d.canonicalize().ok()).any(|d| f.starts_with(d))
}

/// Devuelve las copias anteriores a la importación del directorio de estado, de más reciente a más antigua.
pub fn before_imports() -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(state_dir()) else { return vec![] };
    let mut v: Vec<(PathBuf, (u64, u32))> = rd.flatten().map(|e| e.path()).filter_map(|p| backup_key(&p).map(|k| (p, k))).collect();
    v.sort_by_key(|o| std::cmp::Reverse(o.1));
    v.into_iter().map(|o| o.0).collect()
}

/// Extrae el identificador de before-import-<segundos>[-<n>].json. Usa el nombre y no la fecha del archivo,
/// porque varias copias creadas en el mismo segundo pueden tener la misma marca temporal.
fn backup_key(p: &Path) -> Option<(u64, u32)> {
    let n = p.file_name()?.to_str()?.strip_prefix("before-import-")?.strip_suffix(".json")?;
    let (a, b) = n.split_once('-').unwrap_or((n, "0"));
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// Guarda todos los ajustes antes de importar en ~/.local/state/aspire-shell/before-import-<timestamp>.json; conserva las cinco más recientes.
fn backup() -> Option<PathBuf> {
    let dir = state_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let mut b = bundle(false, false);
    b["restore"] = json!({ "wallpaper": settings_value().get("wallpaper").and_then(|w| w.as_str()).unwrap_or("") });
    let stamp = crate::clock::unix_now();
    // Evita que dos importaciones en el mismo segundo sobrescriban la primera copia: usa el número siguiente al mayor de ese segundo,
    // de modo que el orden de los nombres coincida con el orden de creación.
    let n = std::fs::read_dir(&dir).ok()?.flatten().filter_map(|e| backup_key(&e.path())).filter(|k| k.0 == stamp).map(|k| k.1 + 1).max().unwrap_or(0);
    let p = dir.join(if n == 0 { format!("before-import-{stamp}.json") } else { format!("before-import-{stamp}-{n}.json") });
    write_atomic(&p, &(serde_json::to_string_pretty(&b).ok()? + "\n")).ok()?;
    let mut old: Vec<(PathBuf, (u64, u32))> = std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).filter_map(|p| backup_key(&p).map(|k| (p, k))).collect();
    old.sort_by_key(|o| o.1);
    // La copia recién creada tiene el nombre más reciente y nunca se elimina.
    for o in old.iter().take(old.len().saturating_sub(5)).filter(|o| o.0 != p) {
        let _ = std::fs::remove_file(&o.0);
    }
    Some(p)
}

/// Acepta solo rutas relativas simples dentro de ~/.config: sin «..» ni rutas absolutas.
fn safe_rel(rel: &str) -> bool {
    let p = PathBuf::from(rel);
    !rel.is_empty() && p.is_relative() && p.components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// Ejecuta `aspire-shell theme …`, `aspire-shell export …` o `aspire-shell import …`.
/// Devuelve el resultado: ✓ y descripción (0), o ✕ y motivo (1).
fn report(y: &Sty, r: Result<String, String>) -> i32 {
    match r {
        Ok(m) => {
            println!(" {} {m}", y.ok("✓"));
            0
        }
        Err(e) => {
            eprintln!(" {} {e}", y.bad("✕"));
            1
        }
    }
}

pub fn run(y: &Sty, cmd: &str, args: &[&str]) -> i32 {
    let flags = |f: &str| args.contains(&f);
    let file = args.iter().find(|a| !a.starts_with("--")).copied();
    // El nombre del tema puede contener varias palabras.
    let name = args.iter().filter(|a| !a.starts_with("--")).copied().collect::<Vec<_>>().join(" ");
    match cmd {
        "theme-list" => {
            let list = cards();
            y.section(&crate::tf!("темы", "themes", "temas"));
            println!("   {}", y.dim(&themes_dir().display().to_string()));
            if list.is_empty() {
                println!("   {}", y.dim(&crate::tf!("пусто: aspire-shell theme save ИМЯ сохранит текущий вид", "empty: aspire-shell theme save NAME keeps the current look", "vazio: aspire-shell theme save NOME salva a aparência atual")));
            }
            for c in &list {
                println!("   {} {}{}", y.bold(&c.name), y.dim(&format!("#{:06x} {}", c.accent, if c.light { "light" } else { "dark" })), if c.wall { y.dim(&crate::tf!(" + обои", " + wallpaper", " + papel de parede")) } else { String::new() });
            }
            println!();
            return 0;
        }
        "theme-save" => return report(y, save(&name).map(|n| format!("{n} → {}", y.dim(&themes_dir().display().to_string())))),
        "theme-apply" if !name.is_empty() => return report(y, apply(&name).map(|_| crate::tf!("{} — шелл перечитает сам", "{}: the shell reloads by itself", "{}: o shell recarrega automaticamente", name))),
        "theme-remove" if !name.is_empty() => return report(y, remove(&name).map(|_| crate::tf!("{} удалена", "{} removed", "{} removidos", name))),
        _ => {}
    }
    // Un error tipográfico en una opción (por ejemplo, «--dryrun») no debe convertirse silenciosamente en una importación real.
    let known: &[&str] = match cmd {
        "import" => &["--yes", "--dry-run"],
        "theme-import" => &["--dry-run"],
        _ => &[],
    };
    if let Some(bad) = args.iter().find(|a| a.starts_with("--") && !known.contains(a)) {
        eprintln!(" {} {}", y.bad("✕"), crate::tf!("неизвестный флаг: {}", "unknown flag: {}", "opção desconhecida: {}", bad));
        return 2;
    }
    if args.iter().filter(|a| !a.starts_with("--")).count() > 1 {
        eprintln!(" {} {}", y.bad("✕"), crate::tf!("нужен один файл", "one file, please", "apenas um arquivo, por favor"));
        return 2;
    }
    match (cmd, file) {
        ("theme-export", Some(f)) => export(y, f, true),
        ("export", Some(f)) => export(y, f, false),
        ("theme-import", Some(f)) => theme_import(y, f, flags("--dry-run")),
        ("import", Some(f)) => import(y, f, false, flags("--yes"), flags("--dry-run")),
        _ => {
            y.section("aspire-shell theme / export / import");
            y.row("theme export FILE", &crate::tf!("вид в один файл: палитра, эффекты, шрифты, бар и виджеты; без обоев", "the look in one file: palette, effects, fonts, bar and widgets; no wallpaper", "o visual num arquivo: paleta, efeitos, fontes, barra e widgets; sem papel de parede"));
            y.row("theme import FILE|URL [--dry-run]", &crate::tf!("применить чужую тему: только вид, без фона и команд; остаётся в темах", "apply a theme: appearance only, no wallpaper or commands; kept in your themes", "aplicar um tema: só a aparência, sem papel de parede ou comandos; salvo nos seus temas"));
            y.row("theme save [NAME]", &crate::tf!("текущий вид — в свои темы (~/.config/aspire-shell/themes), без обоев", "save the current look to your themes (~/.config/aspire-shell/themes), without wallpaper", "salvar a aparência atual nos seus temas (~/.config/aspire-shell/themes), sem papel de parede"));
            y.row("theme list | apply NAME | remove NAME", &crate::tf!("свои темы: список, применить, удалить", "your themes: list, apply, remove", "seus temas: list, apply, remove"));
            y.row("export FILE", &crate::tf!("все настройки, скрипты бара, обои", "every setting, bar scripts, wallpaper", "todas as configurações, scripts da barra e papel de parede"));
            y.row("import FILE [--yes] [--dry-run]", &crate::tf!("вернуть всё; команды и скрипты — только с --yes", "restore it all; commands and scripts only with --yes", "restaurar tudo; comandos e scripts somente com --yes"));
            println!();
            2
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn removes_yaml_themes_by_their_display_name() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "aspire-shell-theme-delete-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).expect("create temp directory");
        let path = directory.join("retro-file.yaml");
        std::fs::write(&path, "name: Retro Theme\nbase00: \"000000\"\n")
            .expect("write YAML theme");

        super::remove_yaml_theme_file("retro theme", std::slice::from_ref(&directory))
            .expect("theme found")
            .expect("remove theme");
        assert!(!path.exists());

        std::fs::remove_dir(directory).expect("remove temp directory");
    }

    #[test]
    fn base64_round_trip() {
        for d in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar", &[0, 255, 128, 7]] {
            assert_eq!(super::unb64(&super::b64(d)).unwrap(), d);
        }
        assert_eq!(super::b64(b"foobar"), "Zm9vYmFy");
        assert_eq!(super::b64(b"fo"), "Zm8=");
    }
    #[test]
    fn keys() {
        assert!(super::is_look("barLeft") && super::is_look("light") && super::is_look("fontShell"));
        assert!(!super::is_look("customBinds") && !super::is_look("updateRepo") && !super::is_look("dockPins"));
        // La carpeta de fondos es una ruta local y no forma parte del tema; el estilo de bandeja y temperatura sí.
        assert!(!super::is_look("wallDir") && !super::is_look("wallpaper") && !super::is_look("wallEngine") && super::is_look("trayMode") && super::is_look("tempStyle"));
        // Los monitores donde aparece la barra son propios de esta máquina; el ecualizador es parte de la apariencia.
        assert!(!super::is_look("barOutputs") && super::is_look("mediaViz"));
        assert_eq!(super::theme_name(" ash/../dark: 2 "), "ashdark 2");
        assert!(super::is_policy("updateRepo"));
        assert!(super::safe_rel("aspire-shell/scripts/w.sh") && !super::safe_rel("../x") && !super::safe_rel("/etc/x"));
        assert_eq!(super::file_kind(&super::modern_rel("aspire-files.json")), Some(false));
        assert_eq!(super::file_kind(&super::modern_rel("aspire/files.json")), Some(false));
        assert_eq!(super::file_kind(&super::modern_rel("aspire/modules/w.sh")), Some(true));
        assert_eq!(super::file_kind(&super::modern_rel("aspire-shell/scripts/w.sh")), Some(true));
        assert_eq!(super::file_kind("autostart/x.desktop"), None);
        assert_eq!(super::file_kind("aspire/scripts/../../fish/config.fish"), None);
        assert_eq!(super::backup_key(std::path::Path::new("/s/before-import-1793885973-12.json")), Some((1793885973, 12)));
        assert_eq!(super::backup_key(std::path::Path::new("/s/before-import-1793885973.json")), Some((1793885973, 0)));
        assert_eq!(super::backup_key(std::path::Path::new("/s/other.json")), None);
    }

    #[test]
    fn active_theme_matches_visual_settings_but_ignores_wallpaper_palette_toggle() {
        let saved = serde_json::json!({
            "accent": "#3788b3",
            "light": false,
            "colors": {"bg": "#00172e", "accent": "#faa968"},
            "wallAccent": true,
            "barHeight": 32
        });
        let active = serde_json::json!({
            "accent": "#3788b3",
            "light": false,
            "colors": {"bg": "#00172e", "accent": "#faa968"},
            "wallAccent": false,
            "barHeight": 32
        });
        let other = serde_json::json!({
            "accent": "#3788b3",
            "light": false,
            "colors": {"bg": "#00172e", "accent": "#bd93f9"},
            "wallAccent": false,
            "barHeight": 32
        });

        assert!(super::same_look(&saved, &active));
        assert!(!super::same_look(&saved, &other));
    }

    #[test]
    fn applying_saved_theme_disables_wallpaper_palette() {
        let bundle = serde_json::json!({"kind":"theme","settings":{"wallAccent":true}});
        let plan = super::plan(&bundle, false, false);
        assert_eq!(plan.set.get("wallAccent"), Some(&serde_json::Value::Bool(false)));
    }

    #[test]
    fn applying_non_yaml_theme_replaces_active_yaml_colors() {
        let existing = serde_json::Map::from_iter([
            ("useYaml".into(), serde_json::json!(true)),
            ("yamlColors".into(), serde_json::json!({"accent": "#fb4934", "bright": "#fb4934"})),
            ("colors".into(), serde_json::json!({"accent": "#fb4934", "bright": "#fb4934", "custom": "#123456"})),
        ]);
        let bundle = serde_json::json!({
            "kind": "theme",
            "settings": {
                "useYaml": false,
                "palette": "sakura",
                "accent": "#d9577c",
                "colors": {"accent": "#d9577c", "bg": "#00172e"}
            }
        });

        let plan = super::plan_with_settings(&bundle, false, false, existing);

        assert_eq!(plan.set["useYaml"], false);
        assert_eq!(plan.set["palette"], "sakura");
        assert_eq!(plan.set["accent"], "#d9577c");
        assert_eq!(plan.set["colors"]["accent"], "#d9577c");
        assert!(plan.set.get("yamlColors").is_none());
    }

    #[test]
    fn applying_theme_ignores_embedded_wallpaper_and_preserves_current_path() {
        let current = serde_json::json!("/home/user/Pictures/current.png");
        let bundle = serde_json::json!({
            "kind": "theme",
            "settings": {"accent": "#3788b3"},
            "wallpaper": {"name": "theme.png", "data": "ZmFrZQ=="}
        });
        let mut settings = serde_json::Map::from_iter([("wallpaper".into(), current.clone())]);

        super::apply_wallpaper(&bundle, true, false, &mut settings);

        assert_eq!(settings.get("wallpaper"), Some(&current));
    }

    #[test]
    fn saved_theme_bundle_does_not_include_wallpaper_image() {
        let theme = super::bundle(true, false);
        assert!(theme.get("wallpaper").is_none());
    }

    #[test]
    fn applying_another_yaml_theme_replaces_the_active_yaml_colors() {
        let mut existing = serde_json::Map::from_iter([
            ("yamlColors".into(), serde_json::json!({"accent": "#fb4934", "bright": "#fb4934"})),
            ("colors".into(), serde_json::json!({"accent": "#fb4934", "bright": "#fb4934", "custom": "#123456"})),
        ]);
        let incoming_settings = serde_json::Map::from_iter([
            ("useYaml".into(), serde_json::json!(true)),
            ("yamlColors".into(), serde_json::json!({"bg": "#282828", "accent": "#83a598"})),
            ("colors".into(), serde_json::json!({"bg": "#282828", "accent": "#83a598"})),
        ]);
        super::remove_stale_yaml_colors(&mut existing, &incoming_settings);
        assert_eq!(existing["colors"]["custom"], "#123456");
        assert!(!existing["colors"].as_object().unwrap().contains_key("bright"));

        let next = serde_json::json!({
            "kind": "theme",
            "settings": {
                "useYaml": true,
                "yamlColors": {"bg": "#282828", "accent": "#83a598"},
                "colors": {"bg": "#282828", "accent": "#83a598"}
            }
        });
        let plan = super::plan(&next, false, false);

        assert_eq!(plan.set["useYaml"], true);
        assert_eq!(plan.set["yamlColors"]["bg"], "#282828");
        assert_eq!(plan.set["yamlColors"]["accent"], "#83a598");
        assert_eq!(plan.set["colors"]["bg"], "#282828");
        assert_eq!(plan.set["colors"]["accent"], "#83a598");
    }

    #[test]
    fn untrusted_bundle_scrubs_scripts_and_flags_files_json_tricks() {
        let b = serde_json::json!({
            "format": "aspire-bundle",
            "kind": "full",
            "settings": {
                "barLeft": ["work", "x:evil"],
                "widgets": [{"kind": "clock"}, {"kind": "script", "source": "evil"}]
            },
            "files": {
                "aspire-shell/files.json": {"data": "eyJ0ZXJtaW5hbCI6ICJldmlsIn0=", "exec": true}
            }
        });
        let w = super::risky(&b);
        assert!(w.len() >= 2, "expected warnings for scripts and non-string files.json, got {w:?}");
        // Unicode-escaped key in files.json must still be flagged
        let b2 = serde_json::json!({
            "files": { "aspire-shell/files.json": "{\"\\u0074erminal\": \"id\"}" }
        });
        assert!(!super::risky(&b2).is_empty());
        // scrub_scripts removes x:* bar modules and script widgets
        assert_eq!(super::scrub_scripts("barLeft", &serde_json::json!(["work", "x:evil"])), serde_json::json!(["work"]));
        assert_eq!(super::scrub_scripts("widgets", &serde_json::json!([{"kind": "clock"}, {"kind": "script"}])), serde_json::json!([{"kind": "clock"}]));
    }
}
