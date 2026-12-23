// Qué instala `aspire-shot install`: archivos integrados en el binario y preguntas al usuario (aspire_px::install).

use aspire_px::install::Spec;

pub const SPEC: Spec = Spec {
    name: "aspire-shot",
    version: env!("CARGO_PKG_VERSION"),
    about: ["скриншоты: разметка, текст и QR со снимка", "screenshots: markup, text and QR from a shot", "capturas: anotações, texto e QR"], // i18n-ok
    deps: "grim, wl-clipboard; optional: tesseract, zbar, aspire-files or zenity",
    assets: &[],
    choices: &[],
};
