//! Styles the user saved: a built-in style as the base plus the overrides, under a name.
//!
//! Parsing is lenient on purpose: a wrong field falls back to the base, a wrong entry is left
//! out, and nothing in the file can stop the app from starting.

use super::{CardFinish, KnobFinish, LedFinish, Skin};
use egui::Color32;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Longest name kept. ASSUMED: fits one chip of the Appearance page.
pub const NAME_MAX: usize = 32;
/// Most saved styles. ASSUMED: far more than a chip list stays readable with.
pub const STYLES_MAX: usize = 32;
/// Range of the corner rounding factor. ASSUMED: square up to well past pill shaped.
pub const ROUNDING_RANGE: (f32, f32) = (0.0, 2.5);

/// The colours a saved style can override, by their name in the file.
pub const COLOR_KEYS: [(&str, &str); 8] = [
    ("chassis", "Background"),
    ("surface", "Panels"),
    ("surface_2", "Buttons"),
    ("text", "Text"),
    ("organ", "Organ"),
    ("piano", "Piano"),
    ("synth", "Synth"),
    ("fx", "Effects"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct UserStyle {
    pub name: String,
    /// Id of the built-in style it starts from.
    pub base: String,
    pub colors: BTreeMap<String, Color32>,
    pub knob: Option<KnobFinish>,
    pub led: Option<LedFinish>,
    pub card: Option<CardFinish>,
    pub rounding: Option<f32>,
    pub mono_labels: Option<bool>,
}

const KNOBS: [(&str, KnobFinish); 4] = [
    ("arc", KnobFinish::Arc),
    ("flat", KnobFinish::Flat),
    ("glow", KnobFinish::Glow),
    ("ticks", KnobFinish::Ticks),
];
const LEDS: [(&str, LedFinish); 3] = [
    ("dot", LedFinish::Dot),
    ("square", LedFinish::Square),
    ("jewel", LedFinish::Jewel),
];
const CARDS: [(&str, CardFinish); 5] = [
    ("accent-bar", CardFinish::AccentBar),
    ("hairline", CardFinish::Hairline),
    ("shadow", CardFinish::Shadow),
    ("bevel", CardFinish::Bevel),
    ("double-frame", CardFinish::DoubleFrame),
];

/// The name of each value of a finish, for the file and the editor.
pub fn knob_finishes() -> &'static [(&'static str, KnobFinish)] {
    &KNOBS
}
pub fn led_finishes() -> &'static [(&'static str, LedFinish)] {
    &LEDS
}
pub fn card_finishes() -> &'static [(&'static str, CardFinish)] {
    &CARDS
}

fn parse_color(text: &str) -> Option<Color32> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn named<T: Copy>(table: &[(&str, T)], v: Option<&Value>) -> Option<T> {
    let id = v?.as_str()?;
    table.iter().find(|(n, _)| *n == id).map(|(_, t)| *t)
}

fn name_of<T: PartialEq>(table: &[(&'static str, T)], v: &T) -> &'static str {
    table.iter().find(|(_, t)| t == v).map_or("", |(n, _)| n)
}

/// `name` trimmed and cut to [`NAME_MAX`] characters; `None` when nothing is left or it is the
/// name of a built-in style.
pub fn clean_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(NAME_MAX).collect();
    let name = name.trim().to_string();
    let built_in = super::ALL
        .iter()
        .any(|s| s.id.eq_ignore_ascii_case(&name) || s.name.eq_ignore_ascii_case(&name));
    (!name.is_empty() && !built_in).then_some(name)
}

impl UserStyle {
    /// A style equal to `base`, to edit.
    pub fn from_base(base: &Skin) -> Self {
        Self {
            name: String::new(),
            base: base.id.to_string(),
            colors: BTreeMap::new(),
            knob: None,
            led: None,
            card: None,
            rounding: None,
            mono_labels: None,
        }
    }

    pub fn base_skin(&self) -> &'static Skin {
        Skin::by_id(&self.base).unwrap_or(&Skin::CURRENT)
    }

    /// The base style with the overrides.
    pub fn skin(&self) -> Skin {
        let mut s = *self.base_skin();
        let c = &mut s.colors;
        for (key, color) in &self.colors {
            let color = *color;
            match key.as_str() {
                "chassis" => c.chassis = color,
                "surface" => c.surface = color,
                "surface_2" => c.surface_2 = color,
                "text" => c.text = color,
                "organ" => c.organ = color,
                "piano" => c.piano = color,
                "synth" => c.synth = color,
                "fx" => c.fx = color,
                _ => {}
            }
        }
        s.knob = self.knob.unwrap_or(s.knob);
        s.led = self.led.unwrap_or(s.led);
        s.card = self.card.unwrap_or(s.card);
        if let Some(r) = self.rounding {
            s.radius_scale = r.clamp(ROUNDING_RANGE.0, ROUNDING_RANGE.1);
            s.radius_max = s.radius_max.max(18);
        }
        s.mono_labels = self.mono_labels.unwrap_or(s.mono_labels);
        s
    }

    /// The colour `key` as the style shows it.
    pub fn color(&self, key: &str) -> Color32 {
        let c = self.skin().colors;
        match key {
            "chassis" => c.chassis,
            "surface" => c.surface,
            "surface_2" => c.surface_2,
            "text" => c.text,
            "organ" => c.organ,
            "piano" => c.piano,
            "synth" => c.synth,
            _ => c.fx,
        }
    }

    pub(super) fn from_json(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let name = clean_name(o.get("name")?.as_str()?)?;
        let base = o.get("base").and_then(Value::as_str).unwrap_or("current");
        let mut style = Self::from_base(Skin::by_id(base).unwrap_or(&Skin::CURRENT));
        style.name = name;
        if let Some(colors) = o.get("colors").and_then(Value::as_object) {
            for (key, _) in COLOR_KEYS {
                if let Some(c) = colors
                    .get(key)
                    .and_then(Value::as_str)
                    .and_then(parse_color)
                {
                    style.colors.insert(key.to_string(), c);
                }
            }
        }
        style.knob = named(&KNOBS, o.get("knob"));
        style.led = named(&LEDS, o.get("led"));
        style.card = named(&CARDS, o.get("card"));
        style.rounding = o
            .get("rounding")
            .and_then(Value::as_f64)
            .map(|r| (r as f32).clamp(ROUNDING_RANGE.0, ROUNDING_RANGE.1));
        style.mono_labels = o.get("mono_labels").and_then(Value::as_bool);
        Some(style)
    }

    pub(super) fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("name".into(), self.name.clone().into());
        o.insert("base".into(), self.base.clone().into());
        let colors: Map<String, Value> = self
            .colors
            .iter()
            .map(|(k, c)| (k.clone(), hex(*c).into()))
            .collect();
        o.insert("colors".into(), colors.into());
        if let Some(k) = self.knob {
            o.insert("knob".into(), name_of(&KNOBS, &k).into());
        }
        if let Some(l) = self.led {
            o.insert("led".into(), name_of(&LEDS, &l).into());
        }
        if let Some(c) = self.card {
            o.insert("card".into(), name_of(&CARDS, &c).into());
        }
        if let Some(r) = self.rounding {
            o.insert("rounding".into(), f64::from(r).into());
        }
        if let Some(m) = self.mono_labels {
            o.insert("mono_labels".into(), m.into());
        }
        Value::Object(o)
    }
}

/// What a UI knows about saved styles: the list, the file it came from and the style being
/// edited.
#[derive(Debug, Clone, Default)]
pub struct Saved {
    pub list: Vec<UserStyle>,
    /// `None` in tests and where there is no settings folder: nothing is read or written.
    pub path: Option<std::path::PathBuf>,
    /// The style the Appearance page edits and previews.
    pub draft: Option<UserStyle>,
    pub name_input: String,
    /// What went wrong with the last save.
    pub error: Option<String>,
}

impl Saved {
    /// Reads the styles saved beside the preferences file `prefs`.
    pub fn load(&mut self, prefs: &std::path::Path) {
        let path = super::store::path_beside(prefs);
        self.list = super::store::load(&path);
        self.path = Some(path);
    }
}

/// The style `name` selects: a saved one, else a built-in one, else the shipped look.
pub fn resolve(name: &str, saved: &[UserStyle]) -> Skin {
    saved
        .iter()
        .find(|s| s.name == name)
        .map(UserStyle::skin)
        .or_else(|| Skin::by_id(name).copied())
        .unwrap_or(Skin::CURRENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_style_survives_the_file_and_overrides_only_what_it_names() {
        let mut style = UserStyle::from_base(&super::super::MIDNIGHT);
        style.name = "Stage blue".into();
        style
            .colors
            .insert("organ".into(), Color32::from_rgb(1, 2, 3));
        style.knob = Some(KnobFinish::Ticks);
        style.rounding = Some(0.5);
        assert_eq!(UserStyle::from_json(&style.to_json()), Some(style.clone()));
        let skin = style.skin();
        assert_eq!(skin.colors.organ, Color32::from_rgb(1, 2, 3));
        assert_eq!(skin.colors.piano, super::super::MIDNIGHT.colors.piano);
        assert_eq!((skin.knob, skin.radius_scale), (KnobFinish::Ticks, 0.5));
    }

    #[test]
    fn a_wrong_field_falls_back_and_a_wrong_entry_is_left_out() {
        let style = UserStyle::from_json(&json!({
            "name": "x", "base": "gone", "knob": 7, "rounding": 99,
            "colors": {"organ": "red", "fx": "#00ff00", "other": "#000000"}
        }))
        .unwrap();
        assert_eq!(style.base, "current");
        assert_eq!(style.knob, None);
        assert_eq!(style.rounding, Some(ROUNDING_RANGE.1));
        assert_eq!(style.colors.len(), 1);
        for bad in [
            json!(1),
            json!({}),
            json!({"name": "  "}),
            json!({"name": "Walnut"}),
        ] {
            assert_eq!(UserStyle::from_json(&bad), None, "{bad}");
        }
        assert!(parse_color("#12345").is_none() && parse_color("#ééé").is_none());
    }

    #[test]
    fn an_unknown_name_resolves_to_the_shipped_look() {
        assert_eq!(resolve("nope", &[]), Skin::CURRENT);
        assert_eq!(resolve("walnut", &[]), super::super::WALNUT);
        let mut mine = UserStyle::from_base(&super::super::GRAPHITE);
        mine.name = "Mine".into();
        assert_eq!(resolve("Mine", &[mine]).knob, super::super::GRAPHITE.knob);
    }
}
