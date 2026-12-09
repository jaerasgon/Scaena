//! Project data model. The JSON layout matches the original HTML app's export,
//! so old `.json` project files open unchanged.

use serde::{Deserialize, Serialize};

pub const FILE_FORMAT: &str = "scaena-project";
pub const FILE_VERSION: u32 = 1;
pub const TARGET_SECONDS: f32 = 90.0;

pub const ANGLES: &[&str] = &[
    "", "ECU - Extreme Close", "CU - Close Up", "MCU - Med Close", "MS - Medium",
    "MWS - Med Wide", "WS - Wide", "EWS - Extreme Wide", "OTS - Over Shoulder", "POV",
    "Insert / Detail", "Top-Down", "Low Angle", "High Angle", "Dutch",
];
pub const MOVES: &[&str] = &[
    "", "Static / Locked", "Push In", "Pull Out", "Pan Left", "Pan Right", "Tilt Up",
    "Tilt Down", "Tracking", "Crane / Boom", "Handheld", "Dolly Zoom", "Match Cut",
    "Rack Focus", "Whip Pan",
];
pub const STYLES: &[&str] = &["Real", "Clay"];
pub const PALETTE: &[&str] = &[
    "#d97757", "#d9a441", "#6a9bcc", "#788c5d", "#b0aea5", "#c15f3c", "#9a7bcc", "#5fa8a0",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stage {
    pub id: String,
    pub label: String,
    pub color: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Scene {
    pub id: String,
    pub title: String,
    pub character: String,
    pub desc: String,
    pub angle: String,
    #[serde(rename = "move")]
    pub movement: String,
    #[serde(deserialize_with = "num_lenient")]
    pub dur: f32,
    pub vo: String,
    pub music: String,
    pub sfx: String,
    pub status: String,
    pub prompt: String,
    pub style: String,
    /// Thumbnail as a data URL (`data:image/jpeg;base64,...`), as in the HTML app.
    pub img: Option<String>,
    /// Full-size frame as a data URL (only present in exports).
    #[serde(rename = "imgFull", skip_serializing_if = "Option::is_none")]
    pub img_full: Option<String>,
}

fn num_lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0) as f32,
        serde_json::Value::String(s) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Preset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub sort: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Project {
    pub format: String,
    pub version: u32,
    pub app: String,
    #[serde(rename = "exportedAt")]
    pub exported_at: String,
    pub project: String,
    pub statuses: Vec<Stage>,
    pub presets: Vec<Preset>,
    pub scenes: Vec<Scene>,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            format: FILE_FORMAT.into(),
            version: FILE_VERSION,
            app: "Scaena".into(),
            exported_at: String::new(),
            project: "Untitled".into(),
            statuses: default_stages(),
            presets: vec![],
            scenes: vec![],
        }
    }
}

pub fn default_stages() -> Vec<Stage> {
    [
        ("idea", "Backlog", "#b0aea5"),
        ("storyboard", "In Progress", "#d97757"),
        ("prompt", "Ready for Production", "#d9a441"),
        ("generated", "In Review", "#6a9bcc"),
        ("final", "Done", "#788c5d"),
    ]
    .iter()
    .map(|(i, l, c)| Stage { id: (*i).into(), label: (*l).into(), color: (*c).into() })
    .collect()
}

pub fn new_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("s_{:x}", n)
}

impl Project {
    /// Repair anything an older or hand-edited file might be missing.
    pub fn normalize(&mut self) {
        if self.statuses.is_empty() {
            self.statuses = default_stages();
        }
        let first = self.statuses[0].id.clone();
        let mut seen = std::collections::HashSet::new();
        for s in &mut self.scenes {
            if s.id.is_empty() || !seen.insert(s.id.clone()) {
                s.id = new_id();
                seen.insert(s.id.clone());
            }
            if !self.statuses.iter().any(|t| t.id == s.status) {
                s.status = first.clone();
            }
            if s.style.is_empty() {
                s.style = "Clay".into();
            }
            if s.img.is_none() {
                s.img = s.img_full.take();
            } else {
                s.img_full = None;
            }
        }
    }

    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }
    pub fn scene_mut(&mut self, id: &str) -> Option<&mut Scene> {
        self.scenes.iter_mut().find(|s| s.id == id)
    }
    pub fn stage(&self, id: &str) -> &Stage {
        self.statuses.iter().find(|s| s.id == id).unwrap_or(&self.statuses[0])
    }
    /// Match a stage by id or (case-insensitive) label.
    pub fn find_stage(&self, key: &str) -> Option<&Stage> {
        let k = key.trim().to_lowercase();
        self.statuses.iter().find(|s| s.id.to_lowercase() == k || s.label.to_lowercase() == k)
    }
    pub fn total_seconds(&self) -> f32 {
        self.scenes.iter().map(|s| s.dur).sum()
    }
    pub fn blank_scene(&self) -> Scene {
        Scene {
            id: new_id(),
            status: self.statuses[0].id.clone(),
            style: "Clay".into(),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub status: String,
    pub style: String,
    pub q: String,
}

impl Filter {
    pub fn matches(&self, s: &Scene) -> bool {
        if !self.status.is_empty() && s.status != self.status {
            return false;
        }
        if !self.style.is_empty() && s.style != self.style {
            return false;
        }
        if !self.q.is_empty() {
            let q = self.q.to_lowercase();
            let hay = [&s.title, &s.character, &s.desc, &s.vo, &s.music, &s.sfx, &s.prompt]
                .iter()
                .any(|f| f.to_lowercase().contains(&q));
            if !hay {
                return false;
            }
        }
        true
    }
}
