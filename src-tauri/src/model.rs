use serde::{Deserialize, Serialize};

/// Version of the on-disk data format.
/// 1 -> 2: links gained an optional `args` field for application arguments.
pub const DATA_VERSION: u32 = 2;

/// What a link points at. Kept lowercase on disk and over IPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    Url,
    File,
    Directory,
    App,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starter: Option<StarterCategory>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StarterCategory {
    StarterCommon,
    StarterWork,
    StarterTools,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkItem {
    pub id: String,
    pub name: String,
    pub target: String,
    pub kind: TargetKind,
    pub category_id: String,
    /// Extra command line arguments, only used for `app` targets.
    #[serde(default)]
    pub args: String,
    /// 是否在列表中显示此应用的参数输入框。
    #[serde(default)]
    pub show_args: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppData {
    pub version: u32,
    pub categories: Vec<Category>,
    pub links: Vec<LinkItem>,
    pub default_category_id: String,
}

/// Incoming payload for creating or updating a link.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkInput {
    pub name: String,
    pub target: String,
    pub kind: TargetKind,
    pub category_id: String,
    /// Extra command line arguments, only used for `app` targets.
    #[serde(default)]
    pub args: String,
}

impl AppData {
    /// Data used on first launch: three starter categories, the first one is the fallback.
    pub fn initial() -> Self {
        let default_id = new_id();
        Self {
            version: DATA_VERSION,
            categories: vec![
                Category {
                    id: default_id.clone(),
                    name: "常用".into(),
                    starter: Some(StarterCategory::StarterCommon),
                },
                Category {
                    id: new_id(),
                    name: "工作".into(),
                    starter: Some(StarterCategory::StarterWork),
                },
                Category {
                    id: new_id(),
                    name: "工具".into(),
                    starter: Some(StarterCategory::StarterTools),
                },
            ],
            links: Vec::new(),
            default_category_id: default_id,
        }
    }

    /// Repairs invariants after loading untrusted or older data.
    pub fn normalize(&mut self) {
        if self.categories.is_empty() {
            let id = new_id();
            self.categories.push(Category {
                id: id.clone(),
                name: "常用".into(),
                starter: Some(StarterCategory::StarterCommon),
            });
            self.default_category_id = id;
        }

        if !self
            .categories
            .iter()
            .any(|c| c.id == self.default_category_id)
        {
            self.default_category_id = self.categories[0].id.clone();
        }

        // Links whose category disappeared belong to the default category.
        let default_id = self.default_category_id.clone();
        for link in &mut self.links {
            if link.kind != TargetKind::App {
                link.show_args = false;
            }
            if !self.categories.iter().any(|c| c.id == link.category_id) {
                link.category_id = default_id.clone();
            }
        }

        self.version = DATA_VERSION;
    }
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
