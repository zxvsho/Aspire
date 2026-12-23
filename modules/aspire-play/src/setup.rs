// Qué instala `aspire-play install`: archivos integrados en el binario y preguntas al usuario (aspire_px::install).

use aspire_px::install::{Asset, Choice, Spec};

pub const SPEC: Spec = Spec {
    name: "aspire-play",
    version: env!("CARGO_PKG_VERSION"),
    about: ["плеер видео и музыки на libmpv", "video and music player on libmpv", "player de vídeo e música com libmpv"], // i18n-ok
    deps: "wayland, libxkbcommon, libmpv",
    assets: &[Asset { path: "applications/aspire-play.desktop", body: include_str!("../config/aspire-play.desktop") }],
    choices: &[Choice { ask: ["Открывать видео и музыку в aspire-play по умолчанию?", "Open video and music in aspire-play by default?", "Abrir vídeo e música no aspire-play por padrão?"], assets: &[], default_app: true, note: None }], // i18n-ok
};
