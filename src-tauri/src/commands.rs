use crate::launcher;
use crate::model::{AppData, LinkInput};
use crate::store::{ImportResult, LoadResult, Store};
use serde::Serialize;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, State};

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
pub fn delete_link(state: State<'_, AppState>, id: String) -> Result<AppData, String> {
    lock_store(&state)?.delete_link(&id)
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

#[tauri::command]
pub fn open_link(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let link = {
        let store = lock_store(&state)?;
        store
            .snapshot()
            .links
            .into_iter()
            .find(|link| link.id == id)
    };
    let link = link.ok_or_else(|| "条目不存在".to_string())?;
    launcher::open_link(&app, &link)
}
