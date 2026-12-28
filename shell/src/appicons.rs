use crate::config::Settings;
use aspire_px::icons::App;
use std::collections::BTreeMap;

pub fn load(settings: &Settings) -> Vec<App> {
    let mut apps = aspire_px::icons::load_apps();
    apply_overrides(&mut apps, &settings.app_icons);
    apps
}

fn apply_overrides(apps: &mut [App], overrides: &BTreeMap<String, String>) {
    for app in apps {
        if let Some(icon) = overrides.get(&app.id) {
            app.icon.clone_from(icon);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::apply_overrides;
    use aspire_px::icons::App;
    use std::collections::BTreeMap;

    #[test]
    fn icon_overrides_only_change_the_matching_desktop_app() {
        let mut apps = vec![
            App { id: "editor.desktop".into(), icon: "editor".into(), ..App::default() },
            App { id: "browser.desktop".into(), icon: "browser".into(), ..App::default() },
        ];
        let overrides = BTreeMap::from([("editor.desktop".into(), "/home/test/editor.png".into())]);

        apply_overrides(&mut apps, &overrides);

        assert_eq!(apps[0].icon, "/home/test/editor.png");
        assert_eq!(apps[1].icon, "browser");
    }
}
