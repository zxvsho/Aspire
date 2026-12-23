//! Definiciones de `clap` para la CLI de Loom.

use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "loom",
    version,
    about = "Loom: motor de color del rice Aspire",
    disable_help_subcommand = true
)]
pub(crate) struct Cli {
    /// Salida JSON en comandos de lectura.
    #[arg(long, global = true)]
    pub(crate) json: bool,

    /// No imprime mensajes informativos.
    #[arg(long, global = true)]
    pub(crate) quiet: bool,

    /// Muestra detalles adicionales.
    #[arg(long, global = true)]
    pub(crate) verbose: bool,

    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Lista, aplica, edita y guarda temas.
    Theme {
        #[command(subcommand)]
        action: ThemeCommand,
    },

    /// Reaplica el tema activo.
    Apply(ApplyArgs),

    /// Extrae candidatas de color desde una imagen.
    Extract(ExtractArgs),

    /// Ajusta el tema activo y devuelve una candidata.
    Adjust(AdjustArgs),

    /// Vuelve al tema aplicado N posiciones atrás.
    Revert {
        /// Cuántos temas atrás volver (1 = el anterior).
        #[arg(default_value_t = 1)]
        steps: usize,
    },

    /// Historial de temas aplicados.
    History,

    /// Swatches, muestra ANSI y ratios de contraste.
    Preview {
        /// Tema a previsualizar; por defecto, el activo.
        scheme: Option<String>,
    },

    /// Resumen de tema, fondo, targets e historial.
    Status,

    /// Lee o cambia la configuración de Loom.
    Config {
        #[command(subcommand)]
        action: ConfigCommand,
    },

    /// Fija un override de rol en el motor de temas.
    Color {
        #[command(subcommand)]
        action: ColorCommand,
    },
    /// Lista o cambia los destinos de editor de Aspire.
    Targets {
        #[command(subcommand)]
        action: TargetsCommand,
    },

    /// Comprueba dependencias y configuración del entorno.
    Doctor,

    /// Genera el autocompletado de la shell.
    Completions { shell: CompletionShell },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum CompletionShell {
    Bash,
    Zsh,
    Fish,
}

impl From<CompletionShell> for Shell {
    fn from(shell: CompletionShell) -> Self {
        match shell {
            CompletionShell::Bash => Shell::Bash,
            CompletionShell::Zsh => Shell::Zsh,
            CompletionShell::Fish => Shell::Fish,
        }
    }
}

#[derive(Debug, Subcommand)]
pub(crate) enum ThemeCommand {
    /// Lista los esquemas de tinty y los temas propios.
    List,
    /// Muestra el tema activo.
    Current,
    /// Aplica un tema y lo registra en el historial.
    Use {
        /// Id de tinty, slug o nombre (coincidencia única).
        name: String,
    },
    /// Duplica un tema en «Míos» con otro slug.
    Copy {
        /// Tema de origen.
        source: String,
        /// Slug del nuevo tema propio.
        slug: String,
    },
    /// Edita un slot baseXX. Un tema de tinty se duplica en «Míos».
    Edit {
        /// Tema de origen.
        source: String,
        /// Slot base00…base17.
        slot: String,
        /// Color #RRGGBB.
        color: String,
    },
    /// Cambia el nombre visible de un tema propio.
    Rename {
        /// Slug del tema propio.
        slug: String,
        /// Nuevo nombre visible.
        name: String,
    },
    /// Borra un tema propio.
    Delete {
        /// Slug del tema propio.
        slug: String,
    },
    /// Importa un YAML base16/base24 en «Míos».
    Import {
        /// Archivo YAML de origen.
        path: PathBuf,
    },
    /// Exporta un tema propio (a stdout o a un archivo).
    Export {
        /// Slug del tema propio.
        slug: String,
        /// Archivo de destino; si se omite, escribe el YAML por stdout.
        path: Option<PathBuf>,
    },
    /// Añade o quita un tema de favoritos.
    Fav {
        /// Id de tinty o slug propio.
        id: String,
    },
}

#[derive(Debug, Parser)]
pub(crate) struct ApplyArgs {
    /// Muestra lo que se haría sin escribir nada.
    #[arg(long)]
    pub(crate) dry_run: bool,

    /// Aplica solo una parte.
    #[arg(long, value_enum)]
    pub(crate) only: Option<Only>,
    /// Fondo a aplicar junto con la paleta, o por separado con --only fondo.
    #[arg(long)]
    pub(crate) wallpaper: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct ExtractArgs {
    /// Imagen PNG, JPEG, WebP o BMP.
    pub(crate) image: PathBuf,

    /// Algoritmo de cuantización.
    #[arg(long, value_enum, default_value_t = ExtractAlgorithm::Kmeans)]
    pub(crate) algo: ExtractAlgorithm,

    /// Variante de salida.
    #[arg(long, value_enum, default_value_t = ExtractMode::Dark)]
    pub(crate) mode: ExtractMode,

    /// Estilo de color.
    #[arg(long, default_value = loom_core::extract::Style::Soft.as_str(), value_parser = clap::builder::PossibleValuesParser::new(loom_core::extract::Style::ALL.map(|s| s.as_str())))]
    pub(crate) style: String,

    /// Exige contraste de texto ≥10:1 y de acentos ≥6:1.
    #[arg(long)]
    pub(crate) high_contrast: bool,

    /// Número de candidatas (3 o 4).
    #[arg(long, default_value_t = 4)]
    pub(crate) candidates: usize,

    /// Semilla determinista de k-means++.
    #[arg(long, default_value = "12648430")]
    pub(crate) seed: u64,

    /// Candidata seleccionada (índice desde 1); sin ella, requiere TTY.
    #[arg(long)]
    pub(crate) pick: Option<usize>,

    /// Guarda la candidata seleccionada con este nombre visible.
    #[arg(long)]
    pub(crate) save: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ExtractAlgorithm {
    Kmeans,
    #[value(name = "mediancut")]
    MedianCut,
    Hue,
}

impl From<ExtractAlgorithm> for loom_core::extract::Algorithm {
    fn from(value: ExtractAlgorithm) -> Self {
        match value {
            ExtractAlgorithm::Kmeans => Self::KMeans,
            ExtractAlgorithm::MedianCut => Self::MedianCut,
            ExtractAlgorithm::Hue => Self::HueHistogram,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ExtractMode {
    Dark,
    Light,
    Auto,
}

impl From<ExtractMode> for loom_core::extract::Mode {
    fn from(value: ExtractMode) -> Self {
        match value {
            ExtractMode::Dark => Self::Dark,
            ExtractMode::Light => Self::Light,
            ExtractMode::Auto => Self::Auto,
        }
    }
}

#[derive(Debug, clap::Args)]
pub(crate) struct AdjustArgs {
    /// Ajusta este tema en lugar del tema activo.
    #[arg(long)]
    pub(crate) source: Option<String>,

    /// Guarda el resultado como un tema propio nuevo.
    #[arg(long)]
    pub(crate) save: Option<String>,
    /// Desplazamiento de matiz en grados (−360…360).
    #[arg(long)]
    pub(crate) hue: Option<f32>,

    /// Saturación porcentual (−100…100).
    #[arg(long)]
    pub(crate) sat: Option<f32>,

    /// Luminosidad porcentual (−100…100).
    #[arg(long)]
    pub(crate) light: Option<f32>,

    /// Contraste porcentual (−100…100).
    #[arg(long)]
    pub(crate) contrast: Option<f32>,

    /// Temperatura porcentual (−100…100).
    #[arg(long)]
    pub(crate) temp: Option<f32>,
    /// Vibración selectiva en los colores con poco croma (−100…100).
    #[arg(long, default_value_t = 0.0)]
    pub(crate) vibrance: f32,
    #[arg(long, default_value_t = 0.0)]
    pub(crate) shadows: f32,
    #[arg(long, default_value_t = 0.0)]
    pub(crate) highlights: f32,
    #[arg(long, default_value_t = 0.0)]
    pub(crate) tint: f32,
    #[arg(long, default_value_t = 0.0)]
    pub(crate) black_point: f32,
    #[arg(long, default_value_t = 0.0)]
    pub(crate) white_point: f32,
    /// Gamma entre 0.5 y 2.0.
    #[arg(long)]
    pub(crate) gamma: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Only {
    #[value(name = "paleta")]
    Palette,
    #[value(name = "fondo")]
    Wallpaper,
    #[value(name = "bordes")]
    Borders,
}

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigCommand {
    /// Lee una clave.
    Get { key: String },
    /// Cambia una clave.
    Set { key: String, value: Option<String> },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ColorCommand {
    /// Muestra canales RGB/HSL/OKLCH, cinco armonías y once tonos.
    Inspect { color: String },
    /// Fija un rol: background, foreground, active, urgent, selected,
    /// selectedtext, focus o color0…color15.
    Set { role: String, color: String },
    /// Quita el override para la próxima publicación.
    Reset { role: String },
    /// Lista los overrides ANSI de las plantillas reconocidas.
    Templates,
    /// Cambia un slot ANSI de una plantilla; omite el color para restaurarlo.
    Template {
        output: String,
        index: usize,
        color: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum TargetsCommand {
    List,
    Set {
        target: String,
        state: TargetState,
    },
    /// Importa una plantilla y registra su salida como destino propio.
    Add {
        template: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum TargetState {
    On,
    Off,
}
