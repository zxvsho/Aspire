// Comprueba estáticamente que cada cadena rusa del código tenga traducción. Revisa la shell y el panel de ajustes o
// las carpetas fuente indicadas como argumentos (tools/check-modules.sh pasa la carpeta de cada módulo). Una cadena se acepta si
// es una clave de PAIRS en i18n.rs, la parte rusa de tf!("…", "…", "…") o está en una línea marcada con `// i18n-ok`. En archivos con
// `// i18n: inline pairs`, también se acepta si el siguiente literal de la línea es su equivalente en inglés. Para portugués,
// cada valor inglés debe tener una entrada en i18n_pt_br.rs, y tf! debe conservar los mismos {campos}. También detecta claves duplicadas
// y caracteres cirílicos en los textos en inglés o portugués. La prueba visual se ejecuta con `shot --lang en` y `--lang pt-BR` en cada aplicación.

use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const S: &str = r#""((?:[^"\\]|\\.)*)""#;
static CYR: LazyLock<Regex> = LazyLock::new(|| Regex::new("[а-яА-ЯёЁ]").unwrap());
static LIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(S).unwrap());
static PAIR: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?m)^\s*\({S}, {S}\),")).unwrap());
static TEMPLATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"tf!\(\s*{S}\s*,\s*{S}\s*,\s*{S}")).unwrap());
static TWO: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^{S}\s*,\s*{S}")).unwrap());
static TF_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"tf!\(\s*$").unwrap());

fn native(s: &str) -> bool {
    s == "Русский"
}

/// Extrae los {campos} de formato: llaves simples, no `{{` ni `}}`.
fn fields(s: &str) -> Vec<String> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'{' && (i == 0 || b[i - 1] != b'{') && b.get(i + 1) != Some(&b'{') {
            if let Some(j) = (i + 1..b.len()).find(|&j| b[j] == b'{' || b[j] == b'}') {
                if b[j] == b'}' && b.get(j + 1) != Some(&b'}') {
                    out.push(s[i..=j].to_string());
                    i = j + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// Devuelve una línea sin su comentario `//`, conservando el contenido de las cadenas y respetando las barras invertidas escapadas `\\`.
fn code_part(line: &str) -> String {
    let (mut out, mut instr, mut esc) = (String::new(), false, false);
    for (at, c) in line.char_indices() {
        if !instr && line[at..].starts_with("//") {
            break;
        }
        if instr {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                instr = false;
            }
        } else if c == '"' {
            instr = true;
        }
        out.push(c);
    }
    out
}

fn pairs_of(text: &str) -> Vec<(String, String)> {
    PAIR.captures_iter(text).map(|m| (m[1].to_string(), m[2].to_string())).collect()
}

fn check(src: &Path) -> (Vec<String>, usize) {
    // Sin tabla (panel de ajustes: todas las parejas están directamente en el código), solo se validan las cadenas.
    let has_table = src.join("i18n.rs").exists();
    let read = |n: &str| if has_table { std::fs::read_to_string(src.join(n)).unwrap_or_default() } else { String::new() };
    let (mut problems, mut seen): (Vec<String>, HashMap<String, String>) = (vec![], HashMap::new());
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    for (ru, en) in pairs_of(&read("i18n.rs")) {
        if let Some(old) = seen.get(&ru) {
            // La misma traducción repetida es redundante; dos traducciones distintas dejan ambiguo cuál debe prevalecer.
            problems.push(format!("{name}/i18n.rs: duplicate key «{ru}»: «{old}» / «{en}»"));
        }
        if CYR.is_match(&en) && !native(&en) {
            problems.push(format!("i18n.rs: English value of «{ru}» is Cyrillic: «{en}»"));
        }
        seen.insert(ru, en);
    }
    let parent2 = src.parent().and_then(Path::parent).unwrap_or(src);
    let rel = src.strip_prefix(parent2).map(|p| p.display().to_string()).unwrap_or_default();
    let mut portuguese: HashSet<String> = HashSet::new();
    for (en, pt) in pairs_of(&read("i18n_pt_br.rs")) {
        if portuguese.contains(&en) {
            problems.push(format!("{rel}/i18n_pt_br.rs: duplicate key «{en}»"));
        }
        if CYR.is_match(&pt) && !native(&pt) {
            problems.push(format!("{rel}/i18n_pt_br.rs: Portuguese of «{en}» is Cyrillic: «{pt}»"));
        }
        if fields(&en) != fields(&pt) {
            problems.push(format!("{rel}/i18n_pt_br.rs: placeholders differ for «{en}»"));
        }
        portuguese.insert(en);
    }
    for en in seen.values().collect::<BTreeSet<_>>() {
        if !portuguese.contains(en) {
            problems.push(format!("{rel}/i18n_pt_br.rs: no Portuguese for «{en}»"));
        }
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(src).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")).collect()).unwrap_or_default();
    files.sort();
    for f in files {
        let fname = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if fname == "i18n.rs" || fname.starts_with("i18n_") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let inline = text.contains("// i18n: inline pairs");
        for (idx, line) in text.lines().enumerate() {
            let n = idx + 1;
            if line.contains("i18n-ok") {
                continue;
            }
            let code = code_part(line);
            if inline {
                // tf! incluye su propia plantilla portuguesa; el catálogo solo hace falta para las demás parejas.
                let own: HashSet<(String, String)> = TEMPLATE.captures_iter(&code).map(|m| (m[1].to_string(), m[2].to_string())).collect();
                for (p, _) in code.match_indices('"') {
                    let Some(m) = TWO.captures(&code[p..]) else { continue };
                    let (ru, en) = (m[1].to_string(), m[2].to_string());
                    if has_table && CYR.is_match(&ru) && !en.is_empty() && !CYR.is_match(&en) && !portuguese.contains(&en) && !own.contains(&(ru, en.clone())) {
                        problems.push(format!("{rel}/{fname}:{n}: no Portuguese for the inline «{en}»"));
                    }
                }
            }
            for m in TEMPLATE.captures_iter(&code) {
                let (en, pt) = (&m[2], &m[3]);
                if fields(en) != fields(pt) {
                    problems.push(format!("{rel}/{fname}:{n}: tf! placeholders differ between English and Portuguese"));
                }
                if CYR.is_match(pt) {
                    problems.push(format!("{rel}/{fname}:{n}: the Portuguese tf! template is Cyrillic"));
                }
            }
            let lits: Vec<_> = LIT.captures_iter(&code).collect();
            for (j, m) in lits.iter().enumerate() {
                let s = &m[1];
                if !CYR.is_match(s) || seen.contains_key(s) {
                    continue;
                }
                let whole = m.get(0).map_or(0..0, |x| x.range());
                if inline {
                    if let Some(next) = lits.get(j + 1) {
                        let nw = next.get(0).map_or(0, |x| x.start());
                        if !CYR.is_match(&next[1]) && code[whole.end..nw].trim() == "," {
                            continue;
                        }
                    }
                }
                if TF_END.is_match(&code[..whole.start]) {
                    continue;
                }
                problems.push(format!("{rel}/{fname}:{n}: no translation for «{s}»"));
            }
        }
    }
    (problems, seen.len())
}

pub fn run(args: &[String]) -> i32 {
    let root = crate::root().join("shell");
    let dirs: Vec<PathBuf> = if args.is_empty() { vec![root.join("src"), root.join("agents/src")] } else { args.iter().map(|a| Path::new(a).canonicalize().unwrap_or_else(|_| PathBuf::from(a))).collect() };
    let (mut problems, mut n) = (vec![], 0);
    for d in &dirs {
        let (p, k) = check(d);
        problems.extend(p);
        n += k;
    }
    let (p, langs) = coverage(&dirs);
    problems.extend(p);
    // El instalador se comprueba junto con la shell (sin argumentos); los módulos no tienen esta tabla.
    let langs = if args.is_empty() {
        let (p, inst) = installer();
        problems.extend(p);
        [langs, inst].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ")
    } else {
        langs
    };
    for p in &problems {
        println!("{p}");
    }
    if !problems.is_empty() {
        eprintln!("check-i18n: {} problem(s). Add pairs to PAIRS in that crate's i18n.rs, use tf!(ru, en, pt, …), give each English text its line in i18n_pt_br.rs, or mark intentional Russian with // i18n-ok", problems.len());
        return 1;
    }
    println!("check-i18n: ok ({n} pairs){}", if langs.is_empty() { String::new() } else { format!("; {langs}") });
    0
}

/// Idiomas con traducción parcial: la tabla i18n_<código>.rs parte del inglés; las cadenas no traducidas
/// se muestran en inglés y la comprobación solo calcula el porcentaje. El portugués sí está completo y se valida arriba.
const PARTIAL: &[&str] = &["es", "de", "fr", "uk", "pl"];

fn table_file(code: &str) -> String {
    format!("i18n_{}.rs", code.to_ascii_lowercase().replace('-', "_"))
}

fn sorted_fields(s: &str) -> Vec<String> {
    let mut f = fields(s);
    f.sort();
    f
}

/// Cadenas en inglés que necesita el idioma: claves de la tabla portuguesa (contiene todas las etiquetas) y
/// plantillas inglesas de tf!. Los nombres nativos de idiomas escritos en cirílico no se traducen.
fn needed(src: &Path) -> BTreeSet<String> {
    let mut n: BTreeSet<String> = pairs_of(&std::fs::read_to_string(src.join("i18n_pt_br.rs")).unwrap_or_default()).into_iter().map(|p| p.0).filter(|k| !CYR.is_match(k)).collect();
    let files = std::fs::read_dir(src).map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    for f in files {
        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !name.ends_with(".rs") || name.starts_with("i18n") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        for m in TEMPLATE.captures_iter(&text) {
            n.insert(m[2].to_string());
        }
    }
    n
}

/// Devuelve errores de la tabla del idioma (duplicados, diferencias en {campos}, cirílico fuera del ucraniano) y cuántas cadenas necesarias contiene.
fn partial(src: &Path, code: &str, need: &BTreeSet<String>) -> (Vec<String>, usize) {
    let file = table_file(code);
    let mut problems = vec![];
    let mut have: HashSet<String> = HashSet::new();
    for (en, tr) in pairs_of(&std::fs::read_to_string(src.join(&file)).unwrap_or_default()) {
        if have.contains(&en) {
            problems.push(format!("{}/{file}: duplicate key «{en}»", src.display()));
        }
        if sorted_fields(&en) != sorted_fields(&tr) {
            problems.push(format!("{}/{file}: placeholders differ for «{en}»", src.display()));
        }
        if code != "uk" && CYR.is_match(&tr) {
            problems.push(format!("{}/{file}: «{en}» is Cyrillic: «{tr}»", src.display()));
        }
        have.insert(en);
    }
    (problems, need.iter().filter(|e| have.contains(*e)).count())
}

fn dir_arg(args: &[String], i: usize) -> PathBuf {
    args.get(i).map(PathBuf::from).unwrap_or_else(|| crate::root().join("shell/src"))
}

/// Devuelve las cadenas que faltan en la tabla del idioma, con formato «número<TAB>inglés»; los números sirven para i18n-add.
fn missing(src: &Path, code: &str) -> Vec<String> {
    let have: HashSet<String> = pairs_of(&std::fs::read_to_string(src.join(table_file(code))).unwrap_or_default()).into_iter().map(|p| p.0).collect();
    needed(src).into_iter().filter(|e| !have.contains(e)).collect()
}

pub fn todo(args: &[String]) -> i32 {
    let Some(code) = args.first().filter(|c| PARTIAL.contains(&c.as_str())) else {
        eprintln!("i18n-todo: CODE is one of {}", PARTIAL.join(" "));
        return 2;
    };
    // Si se indica «installer» en lugar de una carpeta, se listan las cadenas del instalador (installer/lang/<código>.sh).
    let list = if args.get(1).is_some_and(|a| a == "installer") { installer_missing(code) } else { missing(&dir_arg(args, 1), code) };
    for (i, e) in list.iter().enumerate() {
        println!("{}\t{e}", i + 1);
    }
    0
}

pub fn add(args: &[String]) -> i32 {
    let (Some(code), Some(file)) = (args.first().filter(|c| PARTIAL.contains(&c.as_str())), args.get(1)) else {
        eprintln!("i18n-add: CODE FILE [DIR], CODE is one of {}", PARTIAL.join(" "));
        return 2;
    };
    if args.get(2).is_some_and(|a| a == "installer") {
        return installer_add(code, file);
    }
    let src = dir_arg(args, 2);
    let list = missing(&src, code);
    let quote = Regex::new(r#"(^|[^\\])""#).unwrap();
    let (mut rows, mut bad) = (vec![], 0);
    for line in std::fs::read_to_string(file).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()) {
        let Some((n, tr)) = line.split_once('\t') else {
            eprintln!("i18n-add: no tab: {line}");
            bad += 1;
            continue;
        };
        let Some(en) = n.trim().parse::<usize>().ok().and_then(|n| list.get(n.wrapping_sub(1))) else {
            eprintln!("i18n-add: no string number {n}");
            bad += 1;
            continue;
        };
        // Los espacios iniciales y finales forman parte de la etiqueta, igual que en inglés; solo se elimina el fin de línea del archivo.
        let tr = tr.trim_end_matches(['\r', '\n']);
        let why = if tr.trim().is_empty() {
            "empty"
        } else if quote.is_match(tr) {
            "a bare quote"
        } else if sorted_fields(en) != sorted_fields(tr) {
            "placeholders differ"
        } else if *code != "uk" && CYR.is_match(tr) {
            "Cyrillic"
        } else {
            ""
        };
        if !why.is_empty() {
            eprintln!("i18n-add: {n}: {why}: «{en}» → «{tr}»");
            bad += 1;
            continue;
        }
        rows.push(format!("    (\"{en}\", \"{tr}\"),\n"));
    }
    let path = src.join(table_file(code));
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let Some(end) = text.rfind("];") else {
        eprintln!("i18n-add: {} has no table", path.display());
        return 1;
    };
    let out = format!("{}{}{}", &text[..end], rows.concat(), &text[end..]);
    if std::fs::write(&path, out).is_err() {
        eprintln!("i18n-add: cannot write {}", path.display());
        return 1;
    }
    println!("i18n-add: {} added to {}, {bad} refused, {} left", rows.len(), path.display(), list.len().saturating_sub(rows.len()));
    i32::from(bad > 0)
}

/// Para los idiomas parciales solo se informa del porcentaje; los errores en sus tablas sí se consideran errores reales.
fn coverage(dirs: &[PathBuf]) -> (Vec<String>, String) {
    let mut problems = vec![];
    let mut line = vec![];
    for code in PARTIAL {
        let (mut got, mut all) = (0, 0);
        for d in dirs {
            if !d.join(table_file(code)).exists() {
                continue;
            }
            let need = needed(d);
            let (p, k) = partial(d, code, &need);
            problems.extend(p);
            got += k;
            all += need.len();
        }
        if let Some(pct) = (got * 100).checked_div(all) {
            line.push(format!("{code} {pct}%"));
        }
    }
    (problems, line.join(", "))
}

/// Analiza el instalador: cadenas inglesas de `t "ruso" "inglés" ["portugués"]` (solo se permiten marcadores `{}` y los valores van después de las plantillas),
/// además de nombres en matrices *_EN=(…) en orden de archivo; también comprueba errores en las propias llamadas.
fn installer_needed() -> (Vec<String>, Vec<String>) {
    let root = crate::root();
    let call = Regex::new(&format!(r"(?:^|[\s(;|&])t {S} {S}")).unwrap();
    let arr = Regex::new(r"^[A-Z]+_EN=\(([^)]*)\)").unwrap();
    let mut files = vec![root.join("install.sh")];
    let mut parts: Vec<PathBuf> = std::fs::read_dir(root.join("installer")).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "sh")).collect()).unwrap_or_default();
    parts.sort();
    files.extend(parts);
    let (mut problems, mut need, mut seen) = (vec![], vec![], HashSet::new());
    let mut push = |s: String| {
        if seen.insert(s.clone()) {
            need.push(s);
        }
    };
    for f in &files {
        let name = f.strip_prefix(&root).unwrap_or(f).display().to_string();
        for (i, line) in std::fs::read_to_string(f).unwrap_or_default().lines().enumerate() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            for m in call.captures_iter(line) {
                if m[2].starts_with("${") && m[2].contains("_EN[") {
                    // El texto procede de una matriz *_EN; sus elementos se contabilizan más abajo.
                } else if m[2].contains('$') {
                    problems.push(format!("{name}:{}: «{}»: a variable inside the text, use {{}} and pass the value after the three texts", i + 1, &m[2]));
                } else {
                    push(m[2].to_string());
                }
            }
            if let Some(m) = arr.captures(line) {
                m[1].split_whitespace().for_each(|s| push(s.to_string()));
            }
        }
    }
    (problems, need)
}

fn installer_table(code: &str) -> PathBuf {
    crate::root().join(format!("installer/lang/{code}.sh"))
}

/// Analiza las filas de installer/lang/<código>.sh como (inglés, traducción); devuelve Err para las filas con formato inválido.
fn installer_rows(text: &str) -> Vec<Result<(String, String), String>> {
    let row = Regex::new(&format!(r"^  \[{S}\]={S}$")).unwrap();
    text.lines()
        .filter(|l| !l.starts_with('#') && *l != "TR=(" && *l != ")")
        .map(|l| row.captures(l).map(|m| (m[1].to_string(), m[2].to_string())).ok_or_else(|| l.to_string()))
        .collect()
}

/// Describe el error de una traducción del instalador (cadena vacía significa válida): Bash expandiría `$` y ``, y una comilla cerraría la cadena.
fn installer_bad(code: &str, en: &str, tr: &str) -> &'static str {
    if tr.trim().is_empty() {
        "empty"
    } else if tr.contains(['$', '`', '"', '\\']) {
        "a quote, $, ` or \\ (bash would read it)"
    } else if en.matches("{}").count() != tr.matches("{}").count() {
        "{} differ"
    } else if code != "uk" && CYR.is_match(tr) {
        "Cyrillic"
    } else {
        ""
    }
}

/// Devuelve, en orden, las cadenas del instalador que faltan en la tabla del idioma.
fn installer_missing(code: &str) -> Vec<String> {
    let have: HashSet<String> = installer_rows(&std::fs::read_to_string(installer_table(code)).unwrap_or_default()).into_iter().flatten().map(|r| r.0).collect();
    installer_needed().1.into_iter().filter(|e| !have.contains(e)).collect()
}

/// i18n-add … installer: convierte «número<TAB>traducción» en filas insertadas antes del cierre `)` de la tabla.
fn installer_add(code: &str, file: &str) -> i32 {
    let list = installer_missing(code);
    let (mut rows, mut bad) = (vec![], 0);
    for line in std::fs::read_to_string(file).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()) {
        let Some((n, tr)) = line.split_once('\t') else {
            eprintln!("i18n-add: no tab: {line}");
            bad += 1;
            continue;
        };
        let Some(en) = n.trim().parse::<usize>().ok().and_then(|n| list.get(n.wrapping_sub(1))) else {
            eprintln!("i18n-add: no string number {n}");
            bad += 1;
            continue;
        };
        let tr = tr.trim_end_matches(['\r', '\n']);
        match installer_bad(code, en, tr) {
            "" => rows.push(format!("  [\"{en}\"]=\"{tr}\"\n")),
            why => {
                eprintln!("i18n-add: {n}: {why}: «{en}» → «{tr}»");
                bad += 1;
            }
        }
    }
    let path = installer_table(code);
    let name = match code { "es" => "Español", "de" => "Deutsch", "fr" => "Français", "uk" => "Українська", "pl" => "Polski", c => c };
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        format!("# {name}: the installer's lines keyed by the English text (t in installer/ui.sh, lang_load).\n# A line missing here shows in English; aspire-dev check-i18n checks the keys and the {{}} of each line.\n# shellcheck shell=bash disable=SC2034\nTR=(\n)\n")
    });
    let Some(end) = text.rfind("\n)") else {
        eprintln!("i18n-add: {} has no table", path.display());
        return 1;
    };
    let out = format!("{}\n{}{}", &text[..end], rows.concat(), &text[end + 1..]);
    if std::fs::write(&path, out).is_err() {
        eprintln!("i18n-add: cannot write {}", path.display());
        return 1;
    }
    println!("i18n-add: {} added to {}, {bad} refused, {} left", rows.len(), path.display(), list.len().saturating_sub(rows.len()));
    i32::from(bad > 0)
}

/// Compara las tablas del instalador con sus cadenas; también admite traducciones parciales y calcula el porcentaje.
fn installer() -> (Vec<String>, String) {
    let (mut problems, need) = installer_needed();
    let need: HashSet<String> = need.into_iter().collect();
    let mut line = vec![];
    for code in PARTIAL {
        let file = format!("installer/lang/{code}.sh");
        let Ok(text) = std::fs::read_to_string(installer_table(code)) else { continue };
        let mut have: HashSet<String> = HashSet::new();
        for r in installer_rows(&text) {
            let (en, tr) = match r {
                Ok(r) => r,
                Err(l) => {
                    problems.push(format!("{file}: not a table row: {l}"));
                    continue;
                }
            };
            if !need.contains(&en) {
                problems.push(format!("{file}: «{en}» is no longer a line of the installer"));
            }
            match installer_bad(code, &en, &tr) {
                "" => {}
                why => problems.push(format!("{file}: {why}: «{en}» → «{tr}»")),
            }
            if !have.insert(en.clone()) {
                problems.push(format!("{file}: duplicate key «{en}»"));
            }
        }
        if !need.is_empty() {
            line.push(format!("{code} {}%", need.iter().filter(|e| have.contains(*e)).count() * 100 / need.len()));
        }
    }
    (problems, if line.is_empty() { String::new() } else { format!("installer {}", line.join(", ")) })
}
