use crate::model::{new_id, AppData, Category, LinkInput, LinkItem, TargetKind, DATA_VERSION};
use crate::validate::{default_link_name, validate_args, validate_name, validate_target};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const DATA_FILE: &str = "launchdock.json";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadResult {
    pub data: AppData,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub data: AppData,
    /// Number of paths that became links.
    pub added: usize,
    /// Paths that could not be added, with the reason.
    pub skipped: Vec<String>,
}

pub struct Store {
    path: PathBuf,
    data: AppData,
    warning: Option<String>,
}

impl Store {
    /// Loads the data file, repairing it when possible. Never fails: a broken
    /// file is backed up, defaults are used, and a warning is surfaced to the UI.
    pub fn load(path: PathBuf) -> Self {
        let (data, warning) = load_or_default(&path);
        let mut data = data;
        data.normalize();

        let store = Self {
            path,
            data,
            warning,
        };

        // Make the recovered state the on-disk state again, best effort.
        if store.warning.is_some() {
            let _ = store.persist();
        }

        store
    }

    pub fn snapshot(&self) -> AppData {
        self.data.clone()
    }

    pub fn warning(&self) -> Option<String> {
        self.warning.clone()
    }

    fn persist(&self) -> Result<(), String> {
        let dir = self
            .path
            .parent()
            .ok_or_else(|| "数据文件路径无效".to_string())?;
        fs::create_dir_all(dir).map_err(|err| format!("无法创建数据目录：{err}"))?;

        let json = serde_json::to_string_pretty(&self.data)
            .map_err(|err| format!("无法序列化数据：{err}"))?;

        let tmp = dir.join("launchdock.json.tmp");
        let backup = backup_path(&self.path);

        {
            let mut file =
                fs::File::create(&tmp).map_err(|err| format!("无法写入数据文件：{err}"))?;
            file.write_all(json.as_bytes())
                .map_err(|err| format!("无法写入数据文件：{err}"))?;
            file.sync_all()
                .map_err(|err| format!("无法写入数据文件：{err}"))?;
        }

        // Keep the last good file around; it is also used for recovery on load.
        if self.path.exists() {
            let _ = fs::remove_file(&backup);
            fs::rename(&self.path, &backup).map_err(|err| format!("无法备份数据文件：{err}"))?;
        }

        if let Err(err) = fs::rename(&tmp, &self.path) {
            // Put the previous valid file back so the user keeps their data.
            let _ = fs::rename(&backup, &self.path);
            let _ = fs::remove_file(&tmp);
            return Err(format!("无法保存数据：{err}"));
        }

        Ok(())
    }

    /// Applies a change on a copy of the data, then writes it to disk. If the
    /// write fails nothing changes in memory, so the UI keeps the last valid state.
    fn mutate<F>(&mut self, apply: F) -> Result<AppData, String>
    where
        F: FnOnce(&mut AppData) -> Result<(), String>,
    {
        let mut next = self.data.clone();
        apply(&mut next)?;
        next.normalize();

        let candidate = Self {
            path: self.path.clone(),
            data: next,
            warning: None,
        };
        candidate.persist()?;

        self.data = candidate.data;
        Ok(self.data.clone())
    }

    pub fn create_category(&mut self, name: &str) -> Result<(AppData, String), String> {
        let name = validate_name(name)?;
        if self.data.categories.iter().any(|c| c.name == name) {
            return Err(format!("已存在名为「{name}」的分类"));
        }

        let id = new_id();
        let data = self.mutate(|data| {
            data.categories.push(Category {
                id: id.clone(),
                name,
                starter: None,
            });
            Ok(())
        })?;
        Ok((data, id))
    }

    pub fn rename_category(&mut self, id: &str, name: &str) -> Result<AppData, String> {
        let name = validate_name(name)?;
        if self
            .data
            .categories
            .iter()
            .any(|c| c.id != id && c.name == name)
        {
            return Err(format!("已存在名为「{name}」的分类"));
        }

        self.mutate(|data| {
            let category = data
                .categories
                .iter_mut()
                .find(|c| c.id == id)
                .ok_or_else(|| "分类不存在".to_string())?;
            category.name = name;
            category.starter = None;
            Ok(())
        })
    }

    pub fn delete_category(&mut self, id: &str) -> Result<AppData, String> {
        if id == self.data.default_category_id {
            return Err("默认分类不能删除".into());
        }
        if !self.data.categories.iter().any(|c| c.id == id) {
            return Err("分类不存在".into());
        }

        self.mutate(|data| {
            let default_id = data.default_category_id.clone();
            data.categories.retain(|c| c.id != id);
            for link in data.links.iter_mut() {
                if link.category_id == id {
                    link.category_id = default_id.clone();
                }
            }
            Ok(())
        })
    }

    pub fn move_category(&mut self, id: &str, offset: i32) -> Result<AppData, String> {
        let index = self
            .data
            .categories
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| "分类不存在".to_string())?;
        let target = index as i32 + offset;
        if target < 0 || target as usize >= self.data.categories.len() {
            return Ok(self.snapshot());
        }

        self.mutate(|data| {
            let index = data
                .categories
                .iter()
                .position(|c| c.id == id)
                .ok_or_else(|| "分类不存在".to_string())?;
            data.categories.swap(index, target as usize);
            Ok(())
        })
    }

    pub fn create_link(&mut self, input: LinkInput) -> Result<(AppData, String), String> {
        let prepared = prepare_link(&self.data, input)?;
        let id = new_id();
        let data = self.mutate(|data| {
            data.links.push(LinkItem {
                id: id.clone(),
                name: prepared.name,
                target: prepared.target,
                kind: prepared.kind,
                category_id: prepared.category_id,
                args: prepared.args,
                show_args: false,
            });
            Ok(())
        })?;
        Ok((data, id))
    }

    pub fn update_link(&mut self, id: &str, input: LinkInput) -> Result<AppData, String> {
        let prepared = prepare_link(&self.data, input)?;
        if !self.data.links.iter().any(|link| link.id == id) {
            return Err("条目不存在".into());
        }

        self.mutate(|data| {
            let link = data
                .links
                .iter_mut()
                .find(|link| link.id == id)
                .ok_or_else(|| "条目不存在".to_string())?;
            link.name = prepared.name;
            link.target = prepared.target;
            link.kind = prepared.kind;
            link.category_id = prepared.category_id;
            link.args = prepared.args;
            Ok(())
        })
    }

    pub fn update_link_args(
        &mut self,
        id: &str,
        args: Option<&str>,
        show_args: Option<bool>,
    ) -> Result<AppData, String> {
        let (index, link) = self
            .data
            .links
            .iter()
            .enumerate()
            .find(|(_, link)| link.id == id)
            .ok_or_else(|| "条目不存在".to_string())?;
        if link.kind != TargetKind::App {
            return Err("只有应用条目支持编辑启动参数".into());
        }

        let args = args
            .map(|value| validate_args(link.kind, &link.target, value))
            .transpose()?;
        if args.as_ref().is_none_or(|value| value == &link.args)
            && show_args.is_none_or(|visible| visible == link.show_args)
        {
            return Ok(self.snapshot());
        }

        self.mutate(|data| {
            let link = &mut data.links[index];
            if let Some(args) = args {
                link.args = args;
            }
            if let Some(show_args) = show_args {
                link.show_args = show_args;
            }
            Ok(())
        })
    }

    pub fn delete_link(&mut self, id: &str) -> Result<AppData, String> {
        if !self.data.links.iter().any(|link| link.id == id) {
            return Err("条目不存在".into());
        }
        self.mutate(|data| {
            data.links.retain(|link| link.id != id);
            Ok(())
        })
    }

    pub fn delete_links(&mut self, ids: &[String]) -> Result<AppData, String> {
        self.validate_link_ids(ids)?;
        self.mutate(|data| {
            data.links.retain(|link| !ids.contains(&link.id));
            Ok(())
        })
    }

    pub fn move_links_to_category(&mut self, ids: &[String], category_id: &str) -> Result<AppData, String> {
        self.validate_link_ids(ids)?;
        if !self.data.categories.iter().any(|category| category.id == category_id) {
            return Err("分类不存在".into());
        }
        self.mutate(|data| {
            for link in &mut data.links {
                if ids.contains(&link.id) {
                    link.category_id = category_id.to_string();
                }
            }
            Ok(())
        })
    }

    fn validate_link_ids(&self, ids: &[String]) -> Result<(), String> {
        if ids.is_empty() || ids.iter().any(|id| !self.data.links.iter().any(|link| &link.id == id)) {
            return Err("条目不存在".into());
        }
        Ok(())
    }

    /// Moves a link one step within its category. Links of other categories
    /// keep their positions, and edges are no-ops.
    pub fn move_link(&mut self, id: &str, offset: i32) -> Result<AppData, String> {
        let category_id = self
            .data
            .links
            .iter()
            .find(|link| link.id == id)
            .map(|link| link.category_id.clone())
            .ok_or_else(|| "条目不存在".to_string())?;

        let positions: Vec<usize> = self
            .data
            .links
            .iter()
            .enumerate()
            .filter(|(_, link)| link.category_id == category_id)
            .map(|(index, _)| index)
            .collect();
        let position = positions
            .iter()
            .position(|&index| self.data.links[index].id == id)
            .ok_or_else(|| "条目不存在".to_string())?;

        let target = position as i32 + offset;
        if target < 0 || target as usize >= positions.len() {
            return Ok(self.snapshot());
        }

        let a = positions[position];
        let b = positions[target as usize];
        self.mutate(|data| {
            data.links.swap(a, b);
            Ok(())
        })
    }

    /// Moves a link to `category_id` at `index` among that category's links.
    /// `index` is the position without the dragged link itself.
    pub fn place_link(
        &mut self,
        id: &str,
        category_id: &str,
        index: usize,
    ) -> Result<AppData, String> {
        if !self.data.categories.iter().any(|c| c.id == category_id) {
            return Err("目标分类不存在".into());
        }
        let mut link = self
            .data
            .links
            .iter()
            .find(|link| link.id == id)
            .cloned()
            .ok_or_else(|| "条目不存在".to_string())?;
        link.category_id = category_id.to_string();

        self.mutate(move |data| {
            data.links.retain(|link| link.id != id);
            let position = insertion_point(data, category_id, index);
            data.links.insert(position, link);
            Ok(())
        })
    }

    /// Moves a category to `index`, ignoring the category itself when counting.
    pub fn place_category(&mut self, id: &str, index: usize) -> Result<AppData, String> {
        if !self.data.categories.iter().any(|c| c.id == id) {
            return Err("分类不存在".into());
        }

        self.mutate(|data| {
            let current = data
                .categories
                .iter()
                .position(|c| c.id == id)
                .ok_or_else(|| "分类不存在".to_string())?;
            let category = data.categories.remove(current);
            let target = index.min(data.categories.len());
            data.categories.insert(target, category);
            Ok(())
        })
    }

    /// Adds every dropped path to a category. Invalid paths are skipped and
    /// reported; everything else is saved in one write.
    pub fn import_paths(
        &mut self,
        category_id: &str,
        paths: Vec<String>,
    ) -> Result<ImportResult, String> {
        if !self.data.categories.iter().any(|c| c.id == category_id) {
            return Err("目标分类不存在".into());
        }
        if paths.is_empty() {
            return Ok(ImportResult {
                data: self.snapshot(),
                added: 0,
                skipped: Vec::new(),
            });
        }

        let mut added = 0usize;
        let mut skipped: Vec<String> = Vec::new();
        let data = self.mutate(|data| {
            for raw in &paths {
                let path = raw.trim();
                if path.is_empty() {
                    continue;
                }
                let kind = kind_from_path(Path::new(path));
                match validate_target(kind, path) {
                    Ok(target) => {
                        let name = default_link_name(kind, &target);
                        data.links.push(LinkItem {
                            id: new_id(),
                            name,
                            target,
                            kind,
                            category_id: category_id.to_string(),
                            args: String::new(),
                            show_args: false,
                        });
                        added += 1;
                    }
                    Err(reason) => skipped.push(format!("{path}（{reason}）")),
                }
            }
            Ok(())
        })?;

        Ok(ImportResult {
            data,
            added,
            skipped,
        })
    }
}

fn insertion_point(data: &AppData, category_id: &str, index: usize) -> usize {
    let positions: Vec<usize> = data
        .links
        .iter()
        .enumerate()
        .filter(|(_, link)| link.category_id == category_id)
        .map(|(position, _)| position)
        .collect();
    positions.get(index).copied().unwrap_or(data.links.len())
}

/// Maps a dropped path to the kind that matches how it will be opened.
fn kind_from_path(path: &Path) -> TargetKind {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if path.is_dir() {
        return if extension == "app" {
            TargetKind::App
        } else {
            TargetKind::Directory
        };
    }

    if cfg!(target_os = "windows") {
        if ["exe", "lnk", "bat", "cmd", "com", "ps1"].contains(&extension.as_str()) {
            TargetKind::App
        } else {
            TargetKind::File
        }
    } else {
        let is_script = ["desktop", "sh", "bash", "zsh"].contains(&extension.as_str())
            || (cfg!(target_os = "macos") && extension == "command");
        if is_script || is_executable_file(path) {
            TargetKind::App
        } else {
            TargetKind::File
        }
    }
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(_path: &Path) -> bool {
    false
}

struct PreparedLink {
    name: String,
    target: String,
    kind: TargetKind,
    category_id: String,
    args: String,
}

fn prepare_link(data: &AppData, input: LinkInput) -> Result<PreparedLink, String> {
    if !data.categories.iter().any(|c| c.id == input.category_id) {
        return Err("目标分类不存在".into());
    }

    let target = validate_target(input.kind, &input.target)?;
    let args = validate_args(input.kind, &target, &input.args)?;
    let name = if input.name.trim().is_empty() {
        default_link_name(input.kind, &target)
    } else {
        validate_name(&input.name)?
    };

    Ok(PreparedLink {
        name,
        target,
        kind: input.kind,
        category_id: input.category_id,
        args,
    })
}

enum LoadError {
    NotFound,
    Corrupt(String),
}

fn read_data(path: &Path) -> Result<AppData, LoadError> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|err| LoadError::Corrupt(err.to_string())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(err) => Err(LoadError::Corrupt(err.to_string())),
    }
}

fn load_or_default(path: &Path) -> (AppData, Option<String>) {
    match read_data(path) {
        Ok(data) if data.version <= DATA_VERSION => (data, None),
        Ok(data) => {
            backup_corrupt(path);
            (
                AppData::initial(),
                Some(format!(
                    "数据文件版本（{}）高于当前应用支持的版本（{}），已备份并重置。",
                    data.version, DATA_VERSION
                )),
            )
        }
        Err(LoadError::NotFound) => match read_data(&backup_path(path)) {
            Ok(data) if data.version <= DATA_VERSION => (
                data,
                Some("主数据文件缺失，已从上次的备份恢复。".into()),
            ),
            _ => (AppData::initial(), None),
        },
        Err(LoadError::Corrupt(err)) => {
            // Keep the damaged file for inspection and try the last good backup.
            backup_corrupt(path);
            match read_data(&backup_path(path)) {
                Ok(data) if data.version <= DATA_VERSION => (
                    data,
                    Some(format!(
                        "数据文件损坏（{err}），已从上次的备份恢复，损坏文件已保留。"
                    )),
                ),
                _ => (
                    AppData::initial(),
                    Some(format!(
                        "数据文件无法读取（{err}），已重置为默认分类，损坏文件已保留。"
                    )),
                ),
            }
        }
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(DATA_FILE);
    path.with_file_name(format!("{name}.bak"))
}

fn backup_corrupt(path: &Path) {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(DATA_FILE);
    let corrupt = path.with_file_name(format!("{name}.corrupt"));
    let _ = fs::remove_file(&corrupt);
    let _ = fs::rename(path, &corrupt);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestStore {
        store: Store,
        dir: PathBuf,
    }

    impl Drop for TestStore {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn test_store(tag: &str) -> TestStore {
        let dir = std::env::temp_dir().join(format!("launchdock-store-{tag}-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let store = Store::load(dir.join(DATA_FILE));
        TestStore { store, dir }
    }

    fn directory_link(category_id: &str, dir: &Path, name: &str) -> LinkInput {
        LinkInput {
            name: name.into(),
            target: dir.to_str().unwrap().into(),
            kind: TargetKind::Directory,
            category_id: category_id.into(),
            args: String::new(),
        }
    }

    fn link_names(data: &AppData, category_id: &str) -> Vec<String> {
        data.links
            .iter()
            .filter(|link| link.category_id == category_id)
            .map(|link| link.name.clone())
            .collect()
    }

    #[test]
    fn first_launch_has_default_categories() {
        let test = test_store("initial");
        let data = test.store.snapshot();
        assert_eq!(data.version, DATA_VERSION);
        assert_eq!(data.categories.len(), 3);
        assert!(data
            .categories
            .iter()
            .any(|c| c.id == data.default_category_id));
        assert!(data.links.is_empty());
        assert!(test.store.warning().is_none());
    }

    #[test]
    fn categories_round_trip_through_disk() {
        let mut test = test_store("roundtrip");
        let (data, id) = test.store.create_category("阅读").unwrap();
        assert!(data.categories.iter().any(|c| c.id == id && c.name == "阅读"));

        let path = test.dir.join(DATA_FILE);
        let reloaded = Store::load(path);
        assert_eq!(reloaded.snapshot().categories, data.categories);
    }

    #[test]
    fn batch_links_are_validated_and_persisted_together() {
        let mut test = test_store("batch-links");
        let source = test.store.snapshot().default_category_id;
        let target = test.store.snapshot().categories[1].id.clone();
        let (_, a) = test.store.create_link(directory_link(&source, &test.dir, "一")).unwrap();
        let (_, b) = test.store.create_link(directory_link(&source, &test.dir, "二")).unwrap();
        let (_, c) = test.store.create_link(directory_link(&source, &test.dir, "三")).unwrap();

        assert!(test.store.move_links_to_category(&[a.clone(), "missing".into()], &target).is_err());
        assert!(test.store.delete_links(&[a.clone(), "missing".into()]).is_err());
        assert_eq!(link_names(&test.store.snapshot(), &source), vec!["一", "二", "三"]);
        assert!(test.store.move_links_to_category(&[a.clone()], "missing").is_err());

        test.store.move_links_to_category(&[a.clone(), c.clone()], &target).unwrap();
        let reloaded = Store::load(test.dir.join(DATA_FILE));
        assert_eq!(link_names(&reloaded.snapshot(), &target), vec!["一", "三"]);
        assert_eq!(link_names(&reloaded.snapshot(), &source), vec!["二"]);
        test.store.delete_links(&[a, c]).unwrap();
        let reloaded = Store::load(test.dir.join(DATA_FILE));
        assert_eq!(link_names(&reloaded.snapshot(), &source), vec!["二"]);
        assert_eq!(reloaded.snapshot().links[0].id, b);
    }

    #[test]
    fn duplicate_and_blank_names_are_rejected() {
        let mut test = test_store("names");
        test.store.create_category("阅读").unwrap();
        assert!(test.store.create_category("阅读").is_err());
        assert!(test.store.create_category("   ").is_err());
        assert!(test.store.create_category(&"长".repeat(81)).is_err());
    }

    #[test]
    fn rename_category_trims_and_checks_duplicates() {
        let mut test = test_store("rename");
        let (_, id) = test.store.create_category("阅读").unwrap();
        let data = test.store.rename_category(&id, "  阅读清单  ").unwrap();
        let renamed = data.categories.iter().find(|c| c.id == id).unwrap();
        assert_eq!(renamed.name, "阅读清单");

        assert!(test.store.rename_category(&id, "工作").is_err());
        assert!(test.store.rename_category("missing", "x").is_err());
    }

    #[test]
    fn deleting_a_category_moves_links_to_default() {
        let mut test = test_store("delete-category");
        let (_, draft_id) = test.store.create_category("临时").unwrap();
        let default_id = test.store.snapshot().default_category_id.clone();
        let temp_dir = test.dir.join("targets");
        fs::create_dir_all(&temp_dir).unwrap();

        test.store
            .create_link(directory_link(&draft_id, &temp_dir, "一"))
            .unwrap();
        test.store
            .create_link(directory_link(&draft_id, &temp_dir, "二"))
            .unwrap();

        let data = test.store.delete_category(&draft_id).unwrap();
        assert!(!data.categories.iter().any(|c| c.id == draft_id));
        assert_eq!(link_names(&data, &default_id), vec!["一", "二"]);

        let reloaded = Store::load(test.dir.join(DATA_FILE));
        assert_eq!(link_names(&reloaded.snapshot(), &default_id), vec!["一", "二"]);
    }

    #[test]
    fn default_category_cannot_be_deleted() {
        let mut test = test_store("delete-default");
        let default_id = test.store.snapshot().default_category_id.clone();
        assert!(test.store.delete_category(&default_id).is_err());
        assert_eq!(
            test.store.snapshot().categories.len(),
            3,
            "failed delete must not change data"
        );
    }

    #[test]
    fn categories_reorder_and_stop_at_edges() {
        let mut test = test_store("move-category");
        let before = test.store.snapshot();
        let first = before.categories[0].id.clone();
        let second = before.categories[1].id.clone();

        let data = test.store.move_category(&first, 1).unwrap();
        assert_eq!(data.categories[0].id, second);
        assert_eq!(data.categories[1].id, first);

        // Moving up again restores the original order.
        let still = test.store.move_category(&first, -1).unwrap();
        assert_eq!(still.categories[0].id, first);
        assert_eq!(still.categories[1].id, second);

        // Moving the first category further up is a no-op.
        let edge = test.store.move_category(&first, -1).unwrap();
        assert_eq!(edge.categories[0].id, first);

        let edge = test.store.move_category(&second, -1).unwrap();
        assert_eq!(edge.categories[0].id, second);
        assert_eq!(edge.categories[1].id, first);
    }

    #[test]
    fn links_reorder_within_their_category_only() {
        let mut test = test_store("move-link");
        let data = test.store.snapshot();
        let first_cat = data.categories[0].id.clone();
        let second_cat = data.categories[1].id.clone();
        let targets = test.dir.join("targets");
        fs::create_dir_all(&targets).unwrap();

        let (_, a) = test
            .store
            .create_link(directory_link(&first_cat, &targets, "a"))
            .unwrap();
        let (_, b) = test
            .store
            .create_link(directory_link(&first_cat, &targets, "b"))
            .unwrap();
        let (_, c) = test
            .store
            .create_link(directory_link(&first_cat, &targets, "c"))
            .unwrap();
        test.store
            .create_link(directory_link(&second_cat, &targets, "x"))
            .unwrap();

        // c moves above b.
        let data = test.store.move_link(&c, -1).unwrap();
        assert_eq!(link_names(&data, &first_cat), vec!["a", "c", "b"]);
        // and above a.
        let data = test.store.move_link(&c, -1).unwrap();
        assert_eq!(link_names(&data, &first_cat), vec!["c", "a", "b"]);
        // boundary is a no-op but still succeeds.
        let data = test.store.move_link(&c, -1).unwrap();
        assert_eq!(link_names(&data, &first_cat), vec!["c", "a", "b"]);
        // the other category is untouched.
        assert_eq!(link_names(&data, &second_cat), vec!["x"]);

        let data = test.store.move_link(&a, 1).unwrap();
        assert_eq!(link_names(&data, &first_cat), vec!["c", "b", "a"]);
        let _ = b;
    }

    #[test]
    fn links_get_friendly_default_names() {
        let mut test = test_store("default-name");
        let category = test.store.snapshot().categories[0].id.clone();
        let targets = test.dir.join("targets");
        fs::create_dir_all(&targets).unwrap();

        let (data, _) = test
            .store
            .create_link(directory_link(&category, &targets, "   "))
            .unwrap();
        assert_eq!(data.links[0].name, "targets");

        let (data, _) = test
            .store
            .create_link(LinkInput {
                name: String::new(),
                target: "https://www.example.com/docs".into(),
                kind: TargetKind::Url,
                category_id: category,
                args: String::new(),
            })
            .unwrap();
        assert_eq!(data.links[1].name, "example.com");
    }

    #[test]
    fn invalid_links_are_rejected_without_changing_data() {
        let mut test = test_store("invalid-link");
        let category = test.store.snapshot().categories[0].id.clone();
        let before = test.store.snapshot().links.len();

        let bad_url = LinkInput {
            name: "x".into(),
            target: "ftp://example.com".into(),
            kind: TargetKind::Url,
            category_id: category.clone(),
            args: String::new(),
        };
        assert!(test.store.create_link(bad_url).is_err());

        let missing = LinkInput {
            name: "x".into(),
            target: test.dir.join("nope.txt").to_str().unwrap().into(),
            kind: TargetKind::File,
            category_id: category.clone(),
            args: String::new(),
        };
        assert!(test.store.create_link(missing).is_err());

        let wrong_category = LinkInput {
            name: "x".into(),
            target: "https://example.com".into(),
            kind: TargetKind::Url,
            category_id: "missing".into(),
            args: String::new(),
        };
        assert!(test.store.create_link(wrong_category).is_err());

        assert_eq!(test.store.snapshot().links.len(), before);
    }

    #[test]
    fn updating_a_link_can_move_it_between_categories() {
        let mut test = test_store("update-link");
        let categories = test.store.snapshot().categories;
        let first = categories[0].id.clone();
        let second = categories[1].id.clone();
        let targets = test.dir.join("targets");
        fs::create_dir_all(&targets).unwrap();

        let (_, id) = test
            .store
            .create_link(directory_link(&first, &targets, "旧名称"))
            .unwrap();

        let data = test
            .store
            .update_link(
                &id,
                LinkInput {
                    name: "新名称".into(),
                    target: targets.to_str().unwrap().into(),
                    kind: TargetKind::Directory,
                    category_id: second.clone(),
                    args: String::new(),
                },
            )
            .unwrap();

        let link = data.links.iter().find(|link| link.id == id).unwrap();
        assert_eq!(link.name, "新名称");
        assert_eq!(link.category_id, second);
        assert!(link_names(&data, &first).is_empty());
        assert_eq!(link_names(&data, &second), vec!["新名称"]);

        // The change survives a restart.
        let reloaded = Store::load(test.dir.join(DATA_FILE));
        let link = reloaded
            .snapshot()
            .links
            .into_iter()
            .find(|link| link.id == id)
            .unwrap();
        assert_eq!(link.category_id, second);
        assert_eq!(link.name, "新名称");

        // Invalid edits keep the stored data untouched.
        let before = reloaded.snapshot();
        let mut reloaded = reloaded;
        assert!(reloaded
            .update_link(
                &id,
                LinkInput {
                    name: "坏目标".into(),
                    target: test.dir.join("missing").to_str().unwrap().into(),
                    kind: TargetKind::Directory,
                    category_id: first.clone(),
                    args: String::new(),
                },
            )
            .is_err());
        assert_eq!(reloaded.snapshot().links, before.links);
    }

    #[test]
    fn place_link_reorders_and_moves_across_categories() {
        let mut test = test_store("place-link");
        let categories = test.store.snapshot().categories;
        let first = categories[0].id.clone();
        let second = categories[1].id.clone();
        let targets = test.dir.join("targets");
        fs::create_dir_all(&targets).unwrap();

        let (_, a) = test
            .store
            .create_link(directory_link(&first, &targets, "a"))
            .unwrap();
        let (_, b) = test
            .store
            .create_link(directory_link(&first, &targets, "b"))
            .unwrap();
        let (_, c) = test
            .store
            .create_link(directory_link(&first, &targets, "c"))
            .unwrap();
        test.store
            .create_link(directory_link(&second, &targets, "x"))
            .unwrap();

        let data = test.store.place_link(&c, &first, 0).unwrap();
        assert_eq!(link_names(&data, &first), vec!["c", "a", "b"]);

        let data = test.store.place_link(&a, &first, 2).unwrap();
        assert_eq!(link_names(&data, &first), vec!["c", "b", "a"]);

        let data = test.store.place_link(&b, &second, 0).unwrap();
        assert_eq!(link_names(&data, &first), vec!["c", "a"]);
        assert_eq!(link_names(&data, &second), vec!["b", "x"]);

        let reloaded = Store::load(test.dir.join(DATA_FILE));
        assert_eq!(link_names(&reloaded.snapshot(), &second), vec!["b", "x"]);

        assert!(test.store.place_link("missing", &first, 0).is_err());
        assert!(test.store.place_link(&a, "missing", 0).is_err());
    }

    #[test]
    fn place_category_moves_to_index() {
        let mut test = test_store("place-category");
        let ids: Vec<String> = test
            .store
            .snapshot()
            .categories
            .iter()
            .map(|category| category.id.clone())
            .collect();

        let data = test.store.place_category(&ids[0], 2).unwrap();
        let names: Vec<String> = data
            .categories
            .iter()
            .map(|category| category.name.clone())
            .collect();
        assert_eq!(names, vec!["工作", "工具", "常用"]);

        let data = test.store.place_category(&ids[0], 0).unwrap();
        assert_eq!(data.categories[0].id, ids[0]);

        assert!(test.store.place_category("missing", 0).is_err());
    }

    #[test]
    fn import_paths_adds_files_and_directories_once() {
        let mut test = test_store("import");
        let category = test.store.snapshot().categories[0].id.clone();
        let drops = test.dir.join("drops");
        fs::create_dir_all(&drops).unwrap();
        let file = drops.join("notes.txt");
        fs::write(&file, "hi").unwrap();
        let missing = drops.join("missing.txt");

        let result = test
            .store
            .import_paths(
                &category,
                vec![
                    drops.to_str().unwrap().to_string(),
                    file.to_str().unwrap().to_string(),
                    missing.to_str().unwrap().to_string(),
                    "   ".into(),
                ],
            )
            .unwrap();

        assert_eq!(result.added, 2);
        assert_eq!(result.skipped.len(), 1);
        assert!(result.skipped[0].contains("missing.txt"));
        assert_eq!(
            link_names(&result.data, &category),
            vec!["drops", "notes.txt"]
        );
        assert_eq!(result.data.links[0].kind, TargetKind::Directory);
        assert_eq!(result.data.links[1].kind, TargetKind::File);
        assert!(result.data.links.iter().all(|link| link.args.is_empty()));

        let reloaded = Store::load(test.dir.join(DATA_FILE));
        assert_eq!(
            link_names(&reloaded.snapshot(), &category),
            vec!["drops", "notes.txt"]
        );

        assert!(test.store.import_paths("missing", Vec::new()).is_err());
    }

    #[test]
    fn version_one_data_without_args_is_upgraded() {
        let dir = std::env::temp_dir().join(format!("launchdock-store-v1-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(DATA_FILE);
        fs::write(
            &path,
            r#"{
                "version": 1,
                "categories": [{"id": "c1", "name": "常用"}],
                "links": [{
                    "id": "l1",
                    "name": "示例",
                    "target": "https://example.com",
                    "kind": "url",
                    "categoryId": "c1"
                }],
                "defaultCategoryId": "c1"
            }"#,
        )
        .unwrap();

        let store = Store::load(path);
        let snapshot = store.snapshot();
        assert_eq!(snapshot.version, DATA_VERSION);
        assert_eq!(snapshot.links[0].args, "");
        assert!(!snapshot.links[0].show_args);
        assert!(store.warning().is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dropped_paths_are_classified_by_extension_and_type() {
        let dir = std::env::temp_dir().join(format!("launchdock-store-kinds-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let folder = dir.join("folder");
        fs::create_dir_all(&folder).unwrap();

        assert_eq!(kind_from_path(&folder), TargetKind::Directory);
        assert_eq!(
            kind_from_path(Path::new("C:\\apps\\tool.exe")),
            TargetKind::App
        );
        assert_eq!(
            kind_from_path(Path::new("C:\\apps\\run.bat")),
            TargetKind::App
        );
        assert_eq!(
            kind_from_path(Path::new("C:\\apps\\run.PS1")),
            TargetKind::App
        );
        assert_eq!(
            kind_from_path(Path::new("C:\\docs\\notes.txt")),
            TargetKind::File
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn imports_macos_command_files_with_or_without_execute_permission() {
        use std::os::unix::fs::PermissionsExt;

        let mut test = test_store("command-import");
        let category = test.store.snapshot().default_category_id;
        let script = test.dir.join("run.command");
        fs::write(&script, b"#!/bin/sh\n").unwrap();
        let paths = vec![script.to_str().unwrap().to_string()];

        let result = test.store.import_paths(&category, paths.clone()).unwrap();
        assert_eq!(result.added, 1);
        assert!(result.skipped.is_empty());
        assert_eq!(result.data.links[0].kind, TargetKind::App);
        assert_eq!(result.data.links[0].name, "run");

        let executable = test.dir.join("executable.command");
        fs::write(&executable, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        let result = test.store.import_paths(&category, vec![executable.to_str().unwrap().to_string()]).unwrap();
        assert_eq!(result.added, 1);
        assert_eq!(result.data.links[1].kind, TargetKind::App);
        assert_eq!(result.data.links[1].name, "executable");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn app_links_keep_custom_arguments() {
        let mut test = test_store("app-args");
        let category = test.store.snapshot().categories[0].id.clone();
        let exe = test.dir.join("tool.exe");
        fs::write(&exe, b"stub").unwrap();

        let (data, id) = test
            .store
            .create_link(LinkInput {
                name: "工具".into(),
                target: exe.to_str().unwrap().into(),
                kind: TargetKind::App,
                category_id: category.clone(),
                args: r#"--profile "work file""#.into(),
            })
            .unwrap();

        let link = data.links.iter().find(|link| link.id == id).unwrap();
        assert_eq!(link.args, r#"--profile "work file""#);

        let reloaded = Store::load(test.dir.join(DATA_FILE));
        assert_eq!(reloaded.snapshot().links[0].args, r#"--profile "work file""#);

        let bad = LinkInput {
            name: "网址".into(),
            target: "https://example.com".into(),
            kind: TargetKind::Url,
            category_id: category,
            args: "--x".into(),
        };
        assert!(test.store.create_link(bad).is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn inline_arguments_and_visibility_are_saved_independently() {
        let mut test = test_store("inline-args");
        let category = test.store.snapshot().default_category_id;
        let exe = test.dir.join("tool.exe");
        fs::write(&exe, b"stub").unwrap();
        let input = LinkInput {
            name: "工具".into(),
            target: exe.to_str().unwrap().into(),
            kind: TargetKind::App,
            category_id: category,
            args: "--old".into(),
        };
        let (data, id) = test.store.create_link(input.clone()).unwrap();
        let (_, other_id) = test.store.create_link(input.clone()).unwrap();
        assert!(!data.links[0].show_args);

        test.store.update_link_args(&id, None, Some(true)).unwrap();
        test.store
            .update_link_args(&id, Some(r#"  --profile "work file"  "#), None)
            .unwrap();
        assert!(test
            .store
            .update_link_args(&id, Some(r#""invalid"#), Some(false))
            .is_err());

        let path = test.dir.join(DATA_FILE);
        let data = Store::load(path.clone()).snapshot();
        let link = data.links.iter().find(|link| link.id == id).unwrap();
        let other = data.links.iter().find(|link| link.id == other_id).unwrap();
        assert!(link.show_args);
        assert_eq!(link.args, r#"--profile "work file""#);
        assert!(!other.show_args);
        assert_eq!(other.args, "--old");
        assert!(test.store.update_link(&id, input.clone()).unwrap().links[0].show_args);

        test.store.update_link_args(&id, None, Some(false)).unwrap();
        let data = Store::load(path).snapshot();
        assert!(!data.links[0].show_args);
        assert_eq!(data.links[0].args, "--old");

        let url = LinkInput {
            kind: TargetKind::Url,
            target: "https://example.com".into(),
            args: String::new(),
            ..input
        };
        let (_, url_id) = test.store.create_link(url).unwrap();
        assert!(test.store.update_link_args(&url_id, None, Some(true)).is_err());
    }

    #[test]
    fn delete_link_removes_only_that_link() {        let mut test = test_store("delete-link");
        let category = test.store.snapshot().categories[0].id.clone();
        let targets = test.dir.join("targets");
        fs::create_dir_all(&targets).unwrap();
        let (_, a) = test
            .store
            .create_link(directory_link(&category, &targets, "a"))
            .unwrap();
        test.store
            .create_link(directory_link(&category, &targets, "b"))
            .unwrap();

        let data = test.store.delete_link(&a).unwrap();
        assert_eq!(link_names(&data, &category), vec!["b"]);
        assert!(test.store.delete_link(&a).is_err());
    }

    #[test]
    fn failed_save_keeps_the_last_valid_data() {
        let dir = std::env::temp_dir().join(format!("launchdock-store-fail-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        // A file where the data directory should be makes saving impossible.
        let blocker = dir.join("blocker");
        fs::write(&blocker, "not a directory").unwrap();
        let mut store = Store::load(blocker.join(DATA_FILE));
        let before = store.snapshot();

        let result = store.create_category("新分类");
        assert!(result.is_err(), "save should fail inside a file path");
        assert_eq!(store.snapshot().categories, before.categories);
        assert_eq!(store.snapshot().links, before.links);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_is_backed_up_and_warns() {
        let dir = std::env::temp_dir().join(format!("launchdock-store-corrupt-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(DATA_FILE);
        fs::write(&path, "{ this is not json").unwrap();

        let store = Store::load(path.clone());
        assert!(store.warning().is_some());
        assert_eq!(store.snapshot().categories.len(), 3);
        assert!(dir.join(format!("{DATA_FILE}.corrupt")).exists());
        // The recovery is written back so the next launch is clean.
        assert!(path.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_is_used_when_main_file_is_corrupt() {
        let dir = std::env::temp_dir().join(format!("launchdock-store-backup-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(DATA_FILE);

        let mut good = AppData::initial();
        good.categories.push(Category {
            starter: None,
            id: new_id(),
            name: "来自备份".into(),
        });
        fs::write(backup_path(&path), serde_json::to_string(&good).unwrap()).unwrap();
        fs::write(&path, "broken").unwrap();

        let store = Store::load(path);
        assert!(store
            .snapshot()
            .categories
            .iter()
            .any(|c| c.name == "来自备份"));
        assert!(store.warning().is_some());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn orphan_links_are_moved_to_the_default_category() {
        let dir = std::env::temp_dir().join(format!("launchdock-store-orphan-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(DATA_FILE);

        let mut data = AppData::initial();
        data.links.push(LinkItem {
            id: new_id(),
            name: "孤儿".into(),
            target: "https://example.com".into(),
            kind: TargetKind::Url,
            category_id: "gone".into(),
            args: String::new(),
            show_args: false,
        });
        fs::write(&path, serde_json::to_string(&data).unwrap()).unwrap();

        let store = Store::load(path);
        let snapshot = store.snapshot();
        assert_eq!(snapshot.links.len(), 1);
        assert_eq!(snapshot.links[0].category_id, snapshot.default_category_id);

        let _ = fs::remove_dir_all(&dir);
    }
}
