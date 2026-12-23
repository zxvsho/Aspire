// Что ставит `aspire-view install`: файлы, вшитые в бинарь, и вопросы к человеку (aspire_px::install).

use aspire_px::install::{Asset, Choice, Spec};

pub const SPEC: Spec = Spec {
    name: "aspire-view",
    version: env!("CARGO_PKG_VERSION"),
    about: ["просмотр и быстрая правка картинок", "image viewer and quick editor", "visualizador e editor rápido de imagens"], // i18n-ok
    deps: "wayland, libxkbcommon",
    assets: &[Asset { path: "applications/aspire-view.desktop", body: include_str!("../config/aspire-view.desktop") }],
    choices: &[Choice { ask: ["Открывать картинки в aspire-view по умолчанию?", "Open pictures in aspire-view by default?", "Abrir imagens no aspire-view por padrão?"], assets: &[], default_app: true, note: None }], // i18n-ok
};
