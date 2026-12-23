// Elementos que instala `aspire-agents install`: archivos incluidos en el binario y preguntas a la persona usuaria (aspire_px::install).

use aspire_px::install::Spec;

pub const SPEC: Spec = Spec {
    name: "aspire-agents",
    version: env!("CARGO_PKG_VERSION"),
    about: ["окна паролей и автоподключение", "password windows and automount", "senhas e montagem automática"], // i18n-ok
    deps: "polkit; optional: udisks2, gvfs",
    assets: &[],
    choices: &[],
};
