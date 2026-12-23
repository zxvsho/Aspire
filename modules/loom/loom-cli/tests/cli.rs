//! Pruebas de integración de `loom` con `HOME` temporal y tinty simulado.

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

struct Fixture {
    directory: tempfile::TempDir,
    home: PathBuf,
    bin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().expect("tempdir");
        let home = directory.path().join("home");
        let bin = directory.path().join("bin");
        fs::create_dir_all(home.join(".config")).expect("config");
        fs::create_dir_all(home.join(".local/share")).expect("data");
        fs::create_dir_all(home.join(".cache")).expect("cache");
        fs::create_dir_all(&bin).expect("bin");

        let fixture = Self {
            directory,
            home,
            bin,
        };
        fixture.write_stubs();
        fixture.write_tinty();
        fixture.write_scheme("alpha", "Alpha", "#101010", "#f0f0f0");
        fixture.write_scheme("beta", "Beta", "#202020", "#e0e0e0");
        fixture.write_custom_scheme();
        fixture.write_mango_config();
        fs::write(fixture.home.join("tinty-current"), "base16-alpha").expect("current");
        fixture
    }

    fn write_mango_config(&self) {
        let path = self.config_dir().join("mango/config.toml");
        fs::create_dir_all(path.parent().expect("parent")).expect("mango dir");
        fs::write(
            path,
            "# configuración de prueba\nborder_color = 0x112233ff\nfocus_color = 0x445566ff\nurgent_color = 0xff5555ff\nborder_px = 1\n\n[global]\nborder_color = 0x112233ff\nfocus_color = 0x445566ff\nurgent_color = 0xff5555ff\nborder_px = 1\n",
        )
        .expect("mango config");
    }

    fn write_stubs(&self) {
        for name in [
            "mmsg",
            "pkill",
            "makoctl",
            "gsettings",
            "setsid",
            "swaybg",
            "waybar",
            "killall",
        ] {
            self.stub(name, "#!/bin/sh\nexit 0\n");
        }
        self.stub("pgrep", "#!/bin/sh\nexit 1\n");
    }

    fn stub(&self, name: &str, body: &str) {
        let path = self.bin.join(name);
        fs::write(&path, body).expect("escribir stub");
        let mut permissions = fs::metadata(&path).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("permisos");
    }

    fn write_tinty(&self) {
        let json = r#"[
            {"id":"base16-alpha","name":"Alpha","author":"Loom","system":"base16","variant":"dark","slug":"alpha"},
            {"id":"base16-beta","name":"Beta","author":"Loom","system":"base16","variant":"dark","slug":"beta"}
        ]"#;
        fs::write(self.home.join("tinty-fixtures.json"), json).expect("fixtures json");
        fs::write(
            self.home.join("tinty-custom-names"),
            "base16-aspire-custom\n",
        )
        .expect("custom names");
        let body = r#"#!/bin/sh
case "$1" in
  --version) echo "tinty 9.9.9" ;;
  list)
    if [ "$2" = "--json" ]; then cat "$HOME/tinty-fixtures.json";
    elif [ "$2" = "--custom-schemes" ]; then cat "$HOME/tinty-custom-names"; fi
    ;;
  current) cat "$HOME/tinty-current" 2>/dev/null ;;
  *) exit 2 ;;
esac
"#;
        self.stub("tinty", body);
    }

    fn write_custom_scheme(&self) {
        let path = self
            .home
            .join(".local/share/tinted-theming/tinty/custom-schemes/base16/aspire-custom.yaml");
        fs::create_dir_all(path.parent().expect("parent")).expect("dir custom");
        let yaml = fs::read_to_string(
            self.home
                .join(".local/share/tinted-theming/tinty/scheme-repos/schemes/base16/alpha.yaml"),
        )
        .expect("yaml base")
        .replace("slug: \"alpha\"", "slug: \"custom-slug\"")
        .replace("name: \"Alpha\"", "name: \"Aspire Custom\"")
        .replace("#101010", "#303030");
        fs::write(path, yaml).expect("yaml custom");
    }

    fn write_scheme(&self, slug: &str, name: &str, background: &str, foreground: &str) {
        let yaml = format!(
            r##"system: "base16"
name: "{name}"
slug: "{slug}"
author: "Loom"
variant: "dark"
palette:
  base00: "{background}"
  base01: "#181818"
  base02: "#282828"
  base03: "#383838"
  base04: "#888888"
  base05: "{foreground}"
  base06: "#f8f8f8"
  base07: "#ffffff"
  base08: "#ff5555"
  base09: "#ff8855"
  base0A: "#dddd55"
  base0B: "#55dd55"
  base0C: "#55dddd"
  base0D: "#5588ff"
  base0E: "#dd55dd"
  base0F: "#aa7744"
"##
        );
        let path = self
            .home
            .join(".local/share/tinted-theming/tinty/scheme-repos/schemes/base16")
            .join(format!("{slug}.yaml"));
        fs::create_dir_all(path.parent().expect("parent")).expect("dir del esquema");
        fs::write(path, yaml).expect("yaml del esquema");
    }

    fn command(&self) -> Command {
        let mut command = Command::cargo_bin("loom").expect("binario loom");
        command
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("XDG_DATA_HOME", self.home.join(".local/share"))
            .env("XDG_CACHE_HOME", self.home.join(".cache"))
            .env("XDG_STATE_HOME", self.home.join(".local/state"))
            .env("NO_COLOR", "1")
            .env("PATH", self.path());
        command
    }

    fn command_without_tinty(&self) -> Command {
        let empty = self.directory.path().join("empty-bin");
        fs::create_dir_all(&empty).expect("empty bin");
        let mut command = self.command();
        command.env("PATH", &empty);
        command
    }

    fn path(&self) -> std::ffi::OsString {
        let mut paths = vec![self.bin.clone()];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        std::env::join_paths(paths).expect("PATH")
    }

    fn config_dir(&self) -> PathBuf {
        self.home.join(".config")
    }

    fn theme_engine(&self) -> PathBuf {
        self.config_dir().join("theme-engine")
    }

    fn history(&self) -> PathBuf {
        self.home.join(".local/share/loom/history.json")
    }

    fn own_theme(&self, slug: &str) -> PathBuf {
        self.home
            .join(".local/share/loom/themes")
            .join(format!("{slug}.yaml"))
    }

    fn directory(&self) -> &Path {
        self.directory.path()
    }

    fn write_image(&self, name: &str) -> PathBuf {
        let path = self.directory.path().join(format!("{name}.bmp"));
        let width = 24_u32;
        let height = 16_u32;
        let row_bytes = width * 3;
        let data_size = row_bytes * height;
        let mut file = fs::File::create(&path).expect("crear imagen");
        file.write_all(b"BM").expect("cabecera");
        file.write_all(&(54_u32 + data_size).to_le_bytes())
            .expect("tamaño");
        file.write_all(&[0; 4]).expect("reservado");
        file.write_all(&54_u32.to_le_bytes()).expect("offset");
        file.write_all(&40_u32.to_le_bytes()).expect("DIB");
        file.write_all(&(width as i32).to_le_bytes())
            .expect("ancho");
        file.write_all(&(height as i32).to_le_bytes())
            .expect("alto");
        file.write_all(&1_u16.to_le_bytes()).expect("planos");
        file.write_all(&24_u16.to_le_bytes()).expect("bits");
        file.write_all(&0_u32.to_le_bytes()).expect("compresión");
        file.write_all(&data_size.to_le_bytes()).expect("datos");
        file.write_all(&[0; 16]).expect("metadatos");
        for y in 0..height {
            for x in 0..width {
                file.write_all(&[(x * 9) as u8, (y * 13) as u8, ((x + y) * 5) as u8])
                    .expect("píxel");
            }
        }
        path
    }
}

fn json_stdout(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("stdout JSON")
}

#[test]
fn help_and_version_exit_zero() {
    let fixture = Fixture::new();
    fixture
        .command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("theme"))
        .stdout(predicate::str::contains("apply"));

    fixture
        .command()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("loom"));
}

#[test]
fn usage_errors_exit_one() {
    let fixture = Fixture::new();
    fixture
        .command()
        .args(["theme", "use"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Usage").or(predicate::str::contains("required")));

    fixture
        .command()
        .args(["config", "get", "clave_inventada"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("clave desconocida"));
}

#[test]
fn extract_in_scripts_requires_an_explicit_pick() {
    let fixture = Fixture::new();
    let image = fixture.write_image("fase3");
    fixture
        .command()
        .args(["extract"])
        .arg(image)
        .arg("--json")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("requiere `--pick N`"));
}

#[test]
fn extract_pick_returns_accessible_candidates_and_saves_without_applying() {
    let fixture = Fixture::new();
    let image = fixture.write_image("fase3");
    let output = fixture
        .command()
        .args(["extract"])
        .arg(image)
        .args(["--pick", "2", "--save", "Mi extracción", "--json"])
        .output()
        .expect("extraer imagen");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json_stdout(&output);
    assert_eq!(value["algorithm"], "kmeans");
    assert_eq!(value["selected"], 2);
    assert_eq!(value["candidates"].as_array().expect("array").len(), 4);
    assert_eq!(
        value["saved"],
        fixture
            .own_theme("loom-fase3-soft-kmeans")
            .to_string_lossy()
            .as_ref()
    );
    let selected = &value["candidates"][1];
    assert_eq!(selected["system"], "base24");
    assert_eq!(
        selected["colors"].as_object().expect("paleta Base24").len(),
        24
    );
    assert_eq!(selected["name"], "Mi extracción");
    assert!(selected["score"]["text_contrast"].as_f64().expect("ratio") >= 7.0);
    assert!(
        selected["score"]["min_accent_contrast"]
            .as_f64()
            .expect("ratio")
            >= 4.5
    );
    assert!(fixture.own_theme("loom-fase3-soft-kmeans").is_file());
    assert!(!fixture.history().exists());
}

#[test]
fn adjusts_all_base24_slots_offline_without_applying_a_theme() {
    let fixture = Fixture::new();
    let image = fixture.write_image("aurora");
    let offline = || {
        let mut cmd = fixture.command();
        cmd.env("PATH", fixture.directory().join("empty-bin"));
        cmd
    };
    offline()
        .arg("extract")
        .arg(&image)
        .args([
            "--pick",
            "1",
            "--style",
            "aurora",
            "--high-contrast",
            "--save",
            "Aurora",
        ])
        .assert()
        .success();
    let output = offline()
        .args([
            "adjust",
            "--source",
            "Aurora",
            "--gamma",
            "1.3",
            "--vibrance",
            "20",
            "--save",
            "Mi aurora",
            "--json",
        ])
        .output()
        .expect("ajustar sin tinty");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json_stdout(&output);
    assert_eq!(value["system"], "base24");
    assert!(value["colors"]["base17"].is_string());
    assert!(fixture.own_theme("loom-mi-aurora").is_file());
    assert!(!fixture.history().exists());
}

#[test]
fn copy_prefixes_new_theme_slugs_once_and_rejects_collisions() {
    let fixture = Fixture::new();
    fixture
        .command()
        .args(["theme", "copy", "base16-alpha", "loom-mi-tema"])
        .assert()
        .success();
    assert!(fixture.own_theme("loom-mi-tema").is_file());
    fixture
        .command()
        .args(["theme", "copy", "base16-alpha", "mi-tema"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("ya existe"));
}

#[test]
fn adjust_returns_a_constrained_candidate_from_current_theme() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .args(["adjust", "--hue", "15", "--sat", "10", "--json"])
        .output()
        .expect("ajustar");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json_stdout(&output);
    assert_eq!(value["slug"], "loom-alpha-ajustado");
    let colors = &value["colors"];
    let background = loom_core::color::Rgb::from_hex(colors["base00"].as_str().expect("base00"))
        .expect("hex base00");
    let foreground = loom_core::color::Rgb::from_hex(colors["base05"].as_str().expect("base05"))
        .expect("hex base05");
    assert!(loom_core::color::contrast_ratio(foreground, background) >= 7.0);
}

#[test]
fn theme_list_json_parses_and_marks_current() {
    let fixture = Fixture::new();
    fixture
        .command()
        .args(["theme", "copy", "base16-beta", "mio-beta"])
        .assert()
        .success();

    let output = fixture
        .command()
        .args(["theme", "list", "--json"])
        .output()
        .expect("ejecutar loom");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = json_stdout(&output);
    let rows = rows.as_array().expect("array");
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().any(|row| {
        row["source"] == "own" && row["id"] == "loom-mio-beta" && row["name"] == "Beta"
    }));
    assert!(rows.iter().any(|row| {
        row["source"] == "tinty" && row["id"] == "base16-alpha" && row["current"] == true
    }));
    assert!(rows
        .iter()
        .any(|row| row["id"] == "base16-aspire-custom" && row["name"] == "Aspire Custom"));
}

#[test]
fn custom_tinty_scheme_is_applied_by_filename_id() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .args(["theme", "use", "base16-aspire-custom", "--json"])
        .output()
        .expect("aplicar custom");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let colors = fs::read_to_string(fixture.theme_engine().join("colors.rasi"))
        .expect("colors.rasi del custom");
    assert!(colors.contains("#303030"));
}

#[test]
fn theme_current_json_reports_tinty_current() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .args(["theme", "current", "--json"])
        .output()
        .expect("ejecutar loom");
    assert!(output.status.success());
    let value = json_stdout(&output);
    assert_eq!(value["id"], "base16-alpha");
    assert_eq!(value["source"], "tinty");
}

#[test]
fn theme_use_history_and_revert_restore_the_previous_theme() {
    let fixture = Fixture::new();

    fixture
        .command()
        .args(["theme", "use", "base16-alpha", "--json"])
        .assert()
        .success();
    fixture
        .command()
        .args(["theme", "use", "base16-beta", "--json"])
        .assert()
        .success();

    let colors = fs::read_to_string(fixture.theme_engine().join("colors.rasi"))
        .expect("colors.rasi de beta");
    assert!(colors.contains("#202020"));

    let output = fixture
        .command()
        .args(["history", "--json"])
        .output()
        .expect("historial");
    let history = json_stdout(&output);
    assert_eq!(history.as_array().expect("array").len(), 2);
    assert_eq!(history[0]["name"], "base16-alpha");
    assert_eq!(history[1]["name"], "base16-beta");

    fixture
        .command()
        .args(["revert", "1", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("base16-alpha"));

    let colors = fs::read_to_string(fixture.theme_engine().join("colors.rasi"))
        .expect("colors.rasi tras revertir");
    assert!(colors.contains("#101010"));
    assert!(!colors.contains("#202020"));

    let output = fixture
        .command()
        .args(["theme", "current", "--json"])
        .output()
        .expect("actual");
    assert_eq!(json_stdout(&output)["id"], "base16-alpha");
}

#[test]
fn apply_dry_run_does_not_write_and_apply_does_not_grow_history() {
    let fixture = Fixture::new();

    fixture
        .command()
        .args(["apply", "--dry-run", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"dry_run\": true"));
    assert!(!fixture.theme_engine().join("colors.rasi").exists());
    assert!(!fixture.history().exists());

    fixture
        .command()
        .args(["apply", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"dry_run\": false"));
    assert!(fixture.theme_engine().join("colors.rasi").is_file());
    assert!(!fixture.history().exists());
}

#[test]
fn failed_editor_target_restores_the_palette_and_template_render() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.config_dir().join("zed")).unwrap();
    let engine = fixture.theme_engine();
    let templates = engine.join("templates");
    fs::create_dir_all(&templates).unwrap();
    fs::write(templates.join("editor.txt.tpl"), "${bg} ${color4}\n").unwrap();

    fixture
        .command()
        .args(["color", "template", "editor.txt", "4", "#123456"])
        .assert()
        .success();
    fixture
        .command()
        .args(["theme", "use", "base16-alpha"])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(engine.join("current/editor.txt")).unwrap(),
        "#101010 #123456\n"
    );

    let prior_render = fs::read_link(engine.join("current")).unwrap();
    let mango = fixture.config_dir().join("mango/config.toml");
    let prior_mango = fs::read(&mango).unwrap();
    let prior_history = fs::read(fixture.history()).unwrap();
    let zed = fixture.config_dir().join("zed/settings.json");
    fs::write(&zed, r#"{"theme_overrides":[]}"#).unwrap();

    fixture
        .command()
        .args(["theme", "use", "base16-beta"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("theme_overrides"));

    assert_eq!(fs::read_link(engine.join("current")).unwrap(), prior_render);
    assert_eq!(fs::read(&mango).unwrap(), prior_mango);
    assert_eq!(fs::read(fixture.history()).unwrap(), prior_history);
    assert!(fs::read_to_string(engine.join("colors.rasi"))
        .unwrap()
        .contains("#101010"));
    assert_eq!(
        fs::read_to_string(&zed).unwrap(),
        r#"{"theme_overrides":[]}"#
    );
}

#[test]
fn custom_targets_and_desktop_roles_are_used_by_aspire() {
    let fixture = Fixture::new();
    let template = fixture.directory().join("sample.conf.tpl");
    fs::write(
        &template,
        "focus=${focus}\nselected=${selected}\nfg=${fg}\n",
    )
    .unwrap();
    fixture
        .command()
        .args(["targets", "add"])
        .arg(&template)
        .assert()
        .success();
    fixture
        .command()
        .args(["targets", "add"])
        .arg(&template)
        .assert()
        .failure();
    fixture
        .command()
        .args(["color", "set", "focus", "#123456"])
        .assert()
        .success();
    fixture
        .command()
        .args(["color", "set", "selected", "#654321"])
        .assert()
        .success();
    fixture
        .command()
        .args(["color", "set", "foreground", "#aabbcc"])
        .assert()
        .success();
    fixture
        .command()
        .args(["color", "set", "border", "#223344"])
        .assert()
        .success();

    let mango = fixture.config_dir().join("mango/config.toml");
    let output = fixture.theme_engine().join("current/sample.conf");
    assert_eq!(
        fs::read_to_string(&output).unwrap(),
        "focus=#123456\nselected=#654321\nfg=#aabbcc\n"
    );
    let config = fs::read_to_string(&mango).unwrap();
    assert!(config.contains("focus_color = 0x123456ff"));
    assert!(config.contains("border_color = 0x223344ff"));

    fixture
        .command()
        .args(["targets", "set", "sample.conf", "off"])
        .assert()
        .success();
    fixture
        .command()
        .args(["color", "reset", "focus"])
        .assert()
        .success();
    fixture.command().args(["apply"]).assert().success();
    assert!(!output.exists());
    assert!(!fs::read_to_string(mango)
        .unwrap()
        .contains("focus_color = 0x123456ff"));
}

#[test]
fn apply_only_wallpaper_and_borders_support_dry_run() {
    let fixture = Fixture::new();
    fixture
        .command()
        .args(["apply", "--only", "fondo"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--wallpaper"));
    let wallpaper = fixture.config_dir().join("wallpaper.png");
    fs::create_dir_all(wallpaper.parent().unwrap()).unwrap();
    fs::write(&wallpaper, b"fixture").unwrap();
    fixture
        .command()
        .args(["apply", "--only", "fondo", "--dry-run", "--wallpaper"])
        .arg(&wallpaper)
        .assert()
        .success()
        .stdout(predicate::str::contains("simulado: aplicar fondo"));
    fixture
        .command()
        .args(["apply", "--only", "bordes", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("simulado: aplicar bordes"));
    assert!(!fixture.theme_engine().join("colors.rasi").exists());
}

#[test]
fn config_set_and_get_preserve_unknown_keys() {
    let fixture = Fixture::new();
    let config = fixture.config_dir().join("loom/config.toml");
    fs::create_dir_all(config.parent().expect("parent")).expect("config dir");
    fs::write(&config, "clave_desconocida = 42\n").expect("config inicial");

    fixture
        .command()
        .args(["config", "set", "wallpaper_folder", "~/fondos", "--json"])
        .assert()
        .success();
    fixture
        .command()
        .args(["config", "set", "live", "true"])
        .assert()
        .success();
    fixture
        .command()
        .args(["config", "set", "targets", "kitty,waybar"])
        .assert()
        .success();

    let output = fixture
        .command()
        .args(["config", "get", "wallpaper_folder", "--json"])
        .output()
        .expect("get");
    let value = json_stdout(&output);
    assert_eq!(
        value["value"],
        fixture.home.join("fondos").to_string_lossy().as_ref()
    );

    let text = fs::read_to_string(&config).expect("config final");
    assert!(text.contains("clave_desconocida = 42"));
    assert!(text.contains("live = true"));
    assert!(text.contains("targets = [\"kitty\", \"waybar\"]"));
}

#[test]
fn preview_json_has_colors_ratios_and_ansi() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .args(["preview", "base16-alpha", "--json"])
        .output()
        .expect("preview");
    assert!(output.status.success());
    let value = json_stdout(&output);
    assert_eq!(value["name"], "Alpha");
    assert_eq!(value["system"], "base16");
    assert_eq!(value["colors"]["base00"], "#101010");
    assert!(value["contrast"]["base05/base00"].as_f64().expect("ratio") >= 7.0);
    assert_eq!(value["ansi"].as_array().expect("ansi").len(), 16);
}

#[test]
fn editing_a_tinty_theme_duplicates_it_into_mios() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .args([
            "theme",
            "edit",
            "base16-alpha",
            "base05",
            "#ffffff",
            "--json",
        ])
        .output()
        .expect("editar");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json_stdout(&output);
    assert_eq!(value["slug"], "loom-alpha");
    assert_eq!(value["duplicated"], true);
    assert!(fixture.own_theme("loom-alpha").is_file());

    fixture
        .command()
        .args(["theme", "edit", "base16-alpha", "base05", "#ffffff"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("ya existe"));

    fixture
        .command()
        .args(["theme", "edit", "loom-alpha", "base0a", "#ffff00", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"duplicated\": false"));
}

#[test]
fn import_export_copy_rename_favorite_and_delete() {
    let fixture = Fixture::new();
    let source = fixture.directory().join("importado.yaml");
    let yaml = fs::read_to_string(
        fixture
            .home
            .join(".local/share/tinted-theming/tinty/scheme-repos/schemes/base16/alpha.yaml"),
    )
    .expect("yaml alpha")
    .replace("slug: \"alpha\"", "slug: \"importado\"")
    .replace("name: \"Alpha\"", "name: \"Importado\"");
    fs::write(&source, yaml).expect("yaml de importación");

    let imported = fixture
        .command()
        .args(["theme", "import", "--json"])
        .arg(&source)
        .assert()
        .success()
        .get_output()
        .clone();
    assert_eq!(json_stdout(&imported)["slug"], "loom-importado");
    fixture
        .command()
        .args(["theme", "import"])
        .arg(&source)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("ya existe"));

    let output = fixture
        .command()
        .args(["theme", "export", "loom-importado", "--json"])
        .output()
        .expect("export");
    let value = json_stdout(&output);
    assert!(value["yaml"].as_str().expect("yaml").contains("Importado"));

    let exported = fixture.directory().join("exportado.yaml");
    fixture
        .command()
        .args(["theme", "export", "loom-importado"])
        .arg(&exported)
        .assert()
        .success();
    assert!(exported.is_file());

    fixture
        .command()
        .args(["theme", "copy", "base16-beta", "mio-beta"])
        .assert()
        .success();
    fixture
        .command()
        .args(["theme", "rename", "loom-mio-beta", "Mi Beta"])
        .assert()
        .success();

    let output = fixture
        .command()
        .args(["theme", "fav", "loom-mio-beta", "--json"])
        .output()
        .expect("favorito");
    assert_eq!(json_stdout(&output)["favorite"], true);
    let output = fixture
        .command()
        .args(["theme", "fav", "loom-mio-beta", "--json"])
        .output()
        .expect("quitar favorito");
    assert_eq!(json_stdout(&output)["favorite"], false);

    fixture
        .command()
        .args(["theme", "delete", "loom-mio-beta"])
        .assert()
        .success();
    assert!(!fixture.own_theme("loom-mio-beta").exists());
}

#[test]
fn color_set_reapplies_and_persists_the_override() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .args(["color", "set", "focus", "#123456", "--json"])
        .output()
        .expect("color set");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json_stdout(&output);
    assert_eq!(value["role"], "focus");
    assert_eq!(value["color"], "#123456");
    assert_eq!(value["reapplied"], true);

    let settings = fixture.home.join(".config/color-engine/settings.toml");
    let text = fs::read_to_string(&settings).expect("settings del motor");
    assert!(text.contains("focus = \"#123456\""));

    fixture
        .command()
        .args(["color", "set", "rol-inventado", "#123456"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("rol desconocido"));
}

#[test]
fn broken_yaml_import_is_exit_one() {
    let fixture = Fixture::new();
    let broken = fixture.directory().join("roto.yaml");
    fs::write(&broken, "palette: [esto: no: es").expect("yaml roto");
    fixture
        .command()
        .args(["theme", "import"])
        .arg(&broken)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("esquema inválido"));
}

#[test]
fn status_json_reports_the_applied_theme() {
    let fixture = Fixture::new();
    fixture
        .command()
        .args(["theme", "use", "base16-alpha"])
        .assert()
        .success();

    let output = fixture
        .command()
        .args(["status", "--json"])
        .output()
        .expect("status");
    assert!(output.status.success());
    let value = json_stdout(&output);
    assert_eq!(value["current"]["id"], "base16-alpha");
    assert_eq!(value["current"]["source"], "tinty");
    assert_eq!(value["tinty"]["available"], true);
    assert_eq!(value["history"], 1);
}

#[test]
fn doctor_json_reports_checks() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .args(["doctor", "--json"])
        .output()
        .expect("doctor");
    assert!(
        output.status.success(),
        "código: {:?}",
        output.status.code()
    );
    let value = json_stdout(&output);
    let checks = value["checks"].as_array().expect("checks");
    assert!(checks
        .iter()
        .any(|check| check["name"] == "tinty" && check["status"] == "ok"));
    assert!(checks.iter().any(|check| check["name"] == "mango"));
}

#[test]
fn missing_tinty_is_exit_code_three() {
    let fixture = Fixture::new();
    fixture
        .command_without_tinty()
        .args(["theme", "use", "base16-alpha"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("tinty"));

    fixture
        .command_without_tinty()
        .arg("doctor")
        .assert()
        .code(3);
}

#[test]
fn completions_are_generated() {
    let fixture = Fixture::new();
    fixture
        .command()
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("_loom"));
}
