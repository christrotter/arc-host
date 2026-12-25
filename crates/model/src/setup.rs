use std::collections::BTreeMap;

use crate::{Colour, Front, Layer, NamedKeycode, Place, Preset, Problem, When};

/// Everything that's set on one keyboard, its pedals' keys included.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    /// the template it was made from
    pub template: Option<Template>,
    /// each has a name of its own. The keyboard says which is above which ([`crate::Board`]): the files have them in
    /// another order
    pub layers: Vec<Layer>,
    pub app_place: Option<AppPlace>,
    pub keycodes: BTreeMap<String, NamedKeycode>,
    pub animations: BTreeMap<String, Preset>,
    /// what the files have that couldn't be read. There's nothing in the setup for these, and the files keep them as
    /// long as they're listed here
    pub unread: Vec<Problem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pub id: String,
    pub version: String,
}

/// The place app layers take among the keyboard's own. The label and colour here are for an app layer that has none.
#[derive(Clone, Debug, PartialEq)]
pub struct AppPlace {
    pub name: String,
    pub label: Option<String>,
    pub colour: Option<Colour>,
}

impl Setup {
    pub fn layer(&self, name: &str) -> Option<&Layer> {
        self.layers.iter().find(|l| l.name == name)
    }

    pub fn layer_mut(&mut self, name: &str) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.name == name)
    }

    pub fn is_unread(&self, place: &Place) -> bool {
        self.unread.iter().any(|problem| problem.at == *place)
    }

    /// The app layer for what's in front. A site beats an app, so a site has a layer of its own inside the browser; then
    /// the first by name.
    pub fn app_layer(&self, front: &Front) -> Option<&Layer> {
        let fits = |layer: &&Layer| match &layer.when {
            When::App(app) => app.fits(front).map(|site| (!site, layer.name.clone())),
            When::Always | When::Key | When::Trackball => None,
        };
        self.layers.iter().filter(|l| fits(l).is_some()).min_by_key(|l| fits(l))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Match};

    #[test]
    fn the_app_layer_for_whats_in_front() {
        let app = |name: &str, matches: Vec<Match>| Layer::new(name, When::App(App { matches, shortcuts_url: None }));
        let setup = Setup {
            layers: vec![
                Layer::new("_QWERTY", When::Always),
                app("Mail", vec![Match::Site("Mail.Example.com".into())]),
                app("Chrome", vec![Match::BundleId("com.example.chrome".into())]),
                app(
                    "Browser",
                    vec![Match::Name("Chrome".into()), Match::Other(serde_json::json!({"exe": "chrome.exe"}))],
                ),
            ],
            ..Default::default()
        };
        let at = |id: &str, name: &str, site: Option<&str>| {
            let front = Front { bundle_id: Some(id.into()), name: Some(name.into()), site: site.map(Into::into) };
            setup.app_layer(&front).map(|l| l.name.as_str())
        };
        assert_eq!(at("com.example.chrome", "Other", None), Some("Chrome"));
        assert_eq!(at("com.example.chrome", "Chrome", None), Some("Browser"), "the first by name");
        assert_eq!(at("com.example.chrome", "Chrome", Some("mail.example.com")), Some("Mail"), "a site beats an app");
        assert_eq!(at("com.example.chrome", "Chrome", Some("example.com")), Some("Browser"));
        assert_eq!(at("com.example.finder", "Finder", None), None);
    }
}
