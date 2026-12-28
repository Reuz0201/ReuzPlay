use std::path::{Path, PathBuf};
use tauri::Manager;
use westplay_setup::{
    bmw,
    game::{self, Kind},
    places, profiles,
};

const SOURCE: &str = "https://stmods.org/euro_truck_simulator_2/mods/bmw_m3_cs_g80_by_carbon901_for_ets2/";

fn downloaded(dir: &Path) -> Option<Vec<u8>> {
    let source = dir.join(bmw::CAR);
    if source.metadata().is_ok_and(|m| m.len() == bmw::SIZE as u64) {
        return std::fs::read(source).ok();
    }
    for file in std::fs::read_dir(dir).ok()?.flatten() {
        let name = file.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".zip") || !name.contains("bmw") || !file.metadata().is_ok_and(|m| m.len() < 150_000_000) {
            continue;
        }
        let Ok(zip) = westplay_mapdata::archive::Archive::open(&file.path()) else { continue };
        for name in [bmw::CAR.to_owned(), format!("BMW_M3_CS_v1.1/{}", bmw::CAR)] {
            if let Ok(Some(bytes)) = zip.read(&name) {
                return Some(bytes);
            }
        }
    }
    None
}

#[tauri::command]
pub async fn install_bmw(app: tauri::AppHandle, profile: PathBuf, poll: bool) -> Result<(), String> {
    let downloads = app.path().download_dir().ok();
    tauri::async_runtime::spawn_blocking(move || {
        static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _lock = BUSY.try_lock().map_err(|_| "busy")?;
        let docs = places::game_documents(Kind::Ets2).ok_or("noDocuments")?;
        let dir = docs.join("mod");
        let target = profile.join("profile.sii");
        let valid = || profiles::profile_files(Kind::Ets2, &docs, places::steam_user().as_deref()).contains(&target);
        if game::running() || !valid() {
            return Err("profileUnavailable".to_owned());
        }
        let mut source = None;
        if !dir.join(bmw::CAR).is_file() {
            let folder = downloads.ok_or("noDownloads")?;
            source = downloaded(&folder);
            if source.is_none() {
                if poll {
                    return Err("downloadBMW".into());
                }
                std::process::Command::new("explorer.exe").arg(SOURCE).spawn().map_err(|e| e.to_string())?;
                return Err("downloadBMW".to_string());
            }
        }
        if game::running() || !valid() {
            return Err("profileUnavailable".to_owned());
        }
        bmw::install(&dir, &target, source)
    })
    .await
    .map_err(|e| e.to_string())?
}
