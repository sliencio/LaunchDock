use crate::launcher;
use crate::model::{AppData, LinkInput, LinkItem, TargetKind};
use crate::store::{ImportResult, LoadResult, Store};
use serde::Serialize;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

pub struct AppState(pub Mutex<Store>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateResult {
    pub data: AppData,
    pub id: String,
}

fn lock_store<'a>(state: &'a State<'_, AppState>) -> Result<MutexGuard<'a, Store>, String> {
    state
        .0
        .lock()
        .map_err(|_| "应用状态不可用，请重启 LaunchDock".to_string())
}

#[tauri::command]
pub fn load_data(state: State<'_, AppState>) -> Result<LoadResult, String> {
    let store = lock_store(&state)?;
    Ok(LoadResult {
        data: store.snapshot(),
        warning: store.warning(),
    })
}

#[tauri::command]
pub fn create_category(
    state: State<'_, AppState>,
    name: String,
) -> Result<CreateResult, String> {
    let (data, id) = lock_store(&state)?.create_category(&name)?;
    Ok(CreateResult { data, id })
}

#[tauri::command]
pub fn rename_category(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<AppData, String> {
    lock_store(&state)?.rename_category(&id, &name)
}

#[tauri::command]
pub fn delete_category(state: State<'_, AppState>, id: String) -> Result<AppData, String> {
    lock_store(&state)?.delete_category(&id)
}

#[tauri::command]
pub fn move_category(
    state: State<'_, AppState>,
    id: String,
    offset: i32,
) -> Result<AppData, String> {
    lock_store(&state)?.move_category(&id, offset)
}

#[tauri::command]
pub fn create_link(
    state: State<'_, AppState>,
    input: LinkInput,
) -> Result<CreateResult, String> {
    let (data, id) = lock_store(&state)?.create_link(input)?;
    Ok(CreateResult { data, id })
}

#[tauri::command]
pub fn update_link(
    state: State<'_, AppState>,
    id: String,
    input: LinkInput,
) -> Result<AppData, String> {
    lock_store(&state)?.update_link(&id, input)
}

#[tauri::command]
pub fn update_link_args(
    state: State<'_, AppState>,
    id: String,
    args: Option<String>,
    show_args: Option<bool>,
) -> Result<AppData, String> {
    lock_store(&state)?.update_link_args(&id, args.as_deref(), show_args)
}

#[tauri::command]
pub fn delete_link(state: State<'_, AppState>, id: String) -> Result<AppData, String> {
    lock_store(&state)?.delete_link(&id)
}

#[tauri::command]
pub fn delete_links(state: State<'_, AppState>, ids: Vec<String>) -> Result<AppData, String> {
    lock_store(&state)?.delete_links(&ids)
}

#[tauri::command]
pub fn move_links_to_category(state: State<'_, AppState>, ids: Vec<String>, category_id: String) -> Result<AppData, String> {
    lock_store(&state)?.move_links_to_category(&ids, &category_id)
}

#[tauri::command]
pub fn move_link(state: State<'_, AppState>, id: String, offset: i32) -> Result<AppData, String> {
    lock_store(&state)?.move_link(&id, offset)
}

#[tauri::command]
pub fn place_link(
    state: State<'_, AppState>,
    id: String,
    category_id: String,
    index: usize,
) -> Result<AppData, String> {
    lock_store(&state)?.place_link(&id, &category_id, index)
}

#[tauri::command]
pub fn place_category(
    state: State<'_, AppState>,
    id: String,
    index: usize,
) -> Result<AppData, String> {
    lock_store(&state)?.place_category(&id, index)
}

#[tauri::command]
pub fn import_paths(
    state: State<'_, AppState>,
    category_id: String,
    paths: Vec<String>,
) -> Result<ImportResult, String> {
    lock_store(&state)?.import_paths(&category_id, paths)
}

fn find_link(state: &State<'_, AppState>, id: &str) -> Result<LinkItem, String> {
    lock_store(state)?
        .snapshot()
        .links
        .into_iter()
        .find(|link| link.id == id)
        .ok_or_else(|| "条目不存在".to_string())
}

#[tauri::command]
pub fn open_link(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    launcher::open_link(&app, &find_link(&state, &id)?)
}

#[tauri::command]
pub fn reveal_link(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let link = find_link(&state, &id)?;
    if link.kind == TargetKind::Url {
        return Err("网址没有所在目录".into());
    }

    let target = Path::new(&link.target);
    #[cfg(target_os = "windows")]
    let resolved = crate::shortcut::resolve(target).ok();
    #[cfg(target_os = "windows")]
    let target = resolved.as_ref().map_or(target, |item| item.program.as_path());
    if target.exists() && app.opener().reveal_item_in_dir(target).is_ok() {
        return Ok(());
    }

    let directory = target.parent().filter(|parent| parent.is_dir());
    let directory = directory.ok_or_else(|| "所在目录不存在".to_string())?;
    app.opener()
        .open_path(directory.to_string_lossy(), None::<&str>)
        .map_err(|err| format!("无法打开所在目录：{err}"))
}
