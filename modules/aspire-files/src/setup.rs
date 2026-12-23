// Qué instala `aspire-files install`: archivos integrados en el binario y preguntas al usuario (aspire_px::install).

use aspire_px::install::{Asset, Choice, Spec};

pub const SPEC: Spec = Spec {
    name: "aspire-files",
    version: env!("CARGO_PKG_VERSION"),
    about: ["файловый менеджер и диалог выбора файлов", "file manager and file dialog", "gerenciador e diálogo de arquivos"], // i18n-ok
    deps: "wayland, libxkbcommon; optional: ffmpegthumbnailer, libarchive, gvfs, udisks2",
    assets: &[Asset { path: "applications/aspire-files.desktop", body: include_str!("../config/aspire-files.desktop") }],
    choices: &[
        Choice {
            ask: ["Открывать папки в aspire-files по умолчанию?", "Open folders in aspire-files by default?", "Abrir pastas no aspire-files por padrão?"], // i18n-ok
            assets: &[],
            default_app: true,
            note: None,
        },
        Choice {
            ask: ["Зарегистрировать диалог выбора файлов для всех программ (портал)?", "Register the file dialog for every app (portal)?", "Registrar o diálogo de arquivos para todos os apps (portal)?"], // i18n-ok
            assets: &[
                Asset { path: "xdg-desktop-portal/portals/aspire.portal", body: include_str!("../config/aspire.portal") },
                Asset { path: "dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service", body: include_str!("../config/org.freedesktop.impl.portal.desktop.aspire.service") },
            ],
            default_app: false,
            note: Some(["В portals.conf добавь: org.freedesktop.impl.portal.FileChooser=aspire;gtk;", "Add to portals.conf: org.freedesktop.impl.portal.FileChooser=aspire;gtk;", "Adicione ao portals.conf: org.freedesktop.impl.portal.FileChooser=aspire;gtk;"]), // i18n-ok
        },
        Choice {
            ask: ["Показывать файлы в папке через aspire-files для всех программ?", "Use aspire-files for «show in folder» in every app?", "Usar o aspire-files para «mostrar na pasta» em todos os apps?"], // i18n-ok
            assets: &[Asset { path: "dbus-1/services/org.freedesktop.FileManager1.service", body: include_str!("../config/org.freedesktop.FileManager1.service") }],
            default_app: false,
            note: None,
        },
    ],
};
