// El idioma de los agentes usa el mismo mecanismo que la shell: los textos base están en ruso y se traducen al inglés
// mediante una tabla durante el dibujo. El idioma se obtiene de style.json.
// El tercer idioma es portugués brasileño: la tabla PT_BR (i18n_pt_br.rs) parte del inglés y `tf!` usa una tercera plantilla.
// aspire_px::i18n elige el idioma de forma compartida para todos los programas.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub use aspire_px::i18n::{code, pt_br, set, translated};

/// En `shot`, recopila los textos que siguen sin traducir.
static AUDIT: AtomicBool = AtomicBool::new(false);
static MISSED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Traduce una etiqueta completa (inglés mediante PAIRS, portugués mediante PT_BR desde inglés); si no hay traducción, la deja igual.
pub fn tr(s: &str) -> &str {
    if !translated() {
        return s;
    }
    let found = lookup(table(), s);
    let english = found.unwrap_or(s);
    let out = select(s, english);
    if AUDIT.load(Ordering::Relaxed) {
        // Sin traducir: el texto ruso no está en la tabla; para portugués también puede faltar la entrada en su tabla.
        // Los demás idiomas se traducen por partes y muestran inglés cuando falta una entrada.
        let known = found.is_some();
        // Los nombres de idiomas en su forma original se dejan sin traducir intencionadamente.
        let name = aspire_px::i18n::LANGS.iter().any(|l| l.1 == s);
        // El ucraniano también usa el alfabeto cirílico; solo se considera ruso si contiene caracteres exclusivos del ruso.
        let ru = if code() == "uk" { s.chars().any(|c| matches!(c, 'ы' | 'э' | 'ъ' | 'ё' | 'Ы' | 'Э' | 'Ё')) } else { s.chars().any(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')) };
        let missing = (!known && !name && ru) || (pt_br() && known && !lang_table().is_some_and(|t| lookup(t, english).is_some()));
        if missing {
            if let Ok(mut m) = MISSED.lock() {
                if !m.iter().any(|x| x == out) {
                    m.push(out.to_string());
                }
            }
        }
    }
    out
}

/// Par definido directamente en el código (teclas y doctor): ruso e inglés; los demás idiomas parten del inglés.
pub fn select<'a>(ru: &'a str, en: &'a str) -> &'a str {
    if !translated() {
        return ru;
    }
    lang_table().and_then(|t| lookup(t, en)).unwrap_or(en)
}

pub fn audit(on: bool) {
    AUDIT.store(on, Ordering::Relaxed);
}

/// Devuelve los textos sin traducir desde la última llamada.
pub fn take_missed() -> Vec<String> {
    MISSED.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default()
}

/// Texto con marcadores: plantillas en ruso, inglés y portugués juntas (al ser literales, Rust valida los argumentos
/// durante la compilación); los demás idiomas usan la plantilla inglesa y su tabla (`localize`).
#[macro_export]
macro_rules! tf {
    ($ru:literal, $en:literal, $pt:literal $(, $a:expr)* $(,)?) => {
        if $crate::i18n::pt_br() {
            format!($pt $(, $a)*)
        } else if $crate::i18n::translated() {
            $crate::i18n::localize($en, format!($en $(, $a)*))
        } else {
            format!($ru $(, $a)*)
        }
    };
}

type Map = Vec<(&'static str, &'static str)>;

fn sorted(rows: &'static [(&'static str, &'static str)]) -> Map {
    let mut v = rows.to_vec();
    v.sort_unstable_by_key(|&(k, _)| k);
    v
}

fn lookup(m: &[(&'static str, &'static str)], k: &str) -> Option<&'static str> {
    m.binary_search_by_key(&k, |&(x, _)| x).ok().map(|i| m[i].1)
}

fn table() -> &'static [(&'static str, &'static str)] {
    static T: OnceLock<Map> = OnceLock::new();
    T.get_or_init(|| sorted(PAIRS))
}

/// Tabla del idioma actual basada en inglés (portugués y otros); ruso e inglés no necesitan una tabla propia.
fn lang_table() -> Option<&'static [(&'static str, &'static str)]> {
    static T: [OnceLock<Map>; 6] = [const { OnceLock::new() }; 6];
    let (i, rows): (usize, &'static [(&'static str, &'static str)]) = match code() {
        "pt-BR" => (0, PT_BR),
        "es" => (1, ES),
        "de" => (2, DE),
        "fr" => (3, FR),
        "uk" => (4, UK),
        "pl" => (5, PL),
        _ => return None,
    };
    Some(T[i].get_or_init(|| sorted(rows)))
}

/// Localiza un texto `tf!` en un idioma sin plantilla propia en el código: `out` se construye con la plantilla inglesa `en`
/// y los valores se insertan en la plantilla traducida (`aspire_px::i18n::refill`); si falta una entrada, conserva el inglés.
pub fn localize(en: &str, out: String) -> String {
    match lang_table().and_then(|t| lookup(t, en)) {
        Some(to) => aspire_px::i18n::refill(en, &out, to).unwrap_or(out),
        None => out,
    }
}

include!("i18n_pt_br.rs");
include!("i18n_es.rs");
include!("i18n_de.rs");
include!("i18n_fr.rs");
include!("i18n_uk.rs");
include!("i18n_pl.rs");

const PAIRS: &[(&str, &str)] = &[
    ("enter — подтвердить", "enter — confirm"),
    ("enter — показать · esc — отмена", "enter — share · esc — cancel"),
    ("нажми, чтобы ввести пароль", "click to enter the password"),
    ("нет gio (пакет glib2)", "no gio (the glib2 package)"),
    ("нет udisksctl (пакет udisks2)", "no udisksctl (the udisks2 package)"),
    ("нужен пароль", "password required"),
    ("ок", "ok"),
    ("окна", "windows"),
    ("открыть", "open"),
    ("отмена", "cancel"),
    ("пароль", "password"),
    ("показать", "share"),
    ("проверяю…", "checking…"),
    ("разблокируй телефон и выбери «передача файлов»", "unlock the phone and choose “file transfer”"),
    ("что показать", "what to share"),
    ("экраны", "screens"),
];
