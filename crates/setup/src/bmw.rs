//! Generate a personal compatibility patch from the player's own BMW. No vehicle files are shipped.
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};
use westplay_mapdata::{archive::Archive, save};

pub const CAR: &str = "BMW_M3_CS_v1.1.scs";
pub const FIX: &str = "BMW_M3_CS_FuelFix.scs";
pub const SIZE: usize = 106131314;
const HASH: &str = "1cc53351d316a3585d94737961752651af9938120886775c1b493a0a546caaac";
const OLD: &str = "d58adb12fd5e001318df84e324cfe72c5a4a72e7164e187263579b4c61a77f8d";
const TOP: [&str; 2] = ["BMW_M3_CS_v1.1|BMW M3 CS (G80)", "BMW_M3_CS_FuelFix|BMW M3 CS - Fuel Fix (200 L)"];
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn definition(archive: &Archive, files: &mut Vec<(String, Vec<u8>)>, part: &str) -> Result<(), String> {
    let path = format!("def/vehicle/truck/bmw.m3cs/{part}.sii");
    let bytes = archive.read(&path).map_err(|e| e.to_string())?.ok_or("missingDefinition")?;
    let raw = save::text(&bytes).map_err(|_| "badDefinition")?;
    let s = std::str::from_utf8(&raw).map_err(|_| "badDefinition")?;
    let changed = if part.starts_with("engine/") {
        if s.matches("type: petrol").count() != 1 {
            return Err("wrongEngine".into());
        }
        s.replace("type: petrol\r\n", "").replace("type: petrol\n", "")
    } else {
        if s.matches("tank_size: 80").count() != 1 {
            return Err("wrongTank".into());
        }
        s.replace("tank_size: 80", "tank_size: 200").replace("59 @@unit_l@@", "200 @@unit_l@@")
    };
    if changed == s {
        return Err("badDefinition".into());
    }
    files.push((path, changed.into_bytes()));
    Ok(())
}

pub fn build(car: &Path) -> Result<Vec<u8>, String> {
    let data = fs::read(car).map_err(|e| e.to_string())?;
    if data.len() != SIZE || hash(&data) != HASH {
        return Err("wrongBMW".into());
    }
    drop(data);
    let archive = Archive::open(car).map_err(|e| e.to_string())?;
    let mut files = vec![(
        "manifest.sii".into(),
        br#"SiiNunit
{
mod_package : .bmwfuel {
 package_version: "2.0"
 display_name: "BMW M3 CS - Fuel Fix (200 L)"
 author: "ReuzPlay | BMW by carbon901 & Deppelover"
 mp_mod_optional: true
 category[]: "truck"
}
}
"#
        .to_vec(),
    )];
    for engine in ["s58", "s58_loud", "s58_nopops"] {
        definition(&archive, &mut files, &format!("engine/{engine}"))?;
    }
    for model in ["rw5", "rwd", "rwl"] {
        for colour in ["", "_black", "_blue", "_gold"] {
            definition(&archive, &mut files, &format!("chassis/{model}{colour}"))?;
        }
    }
    Ok(crate::game_mod::zip(&files))
}

fn write_new(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new().create_new(true).write(true).open(path)?;
    file.write_all(data)?;
    file.sync_all()
}

fn replace(path: &Path, old: Option<&[u8]>, new: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("reuz-{}.tmp", std::process::id()));
    if let Some(old) = old {
        let backup =
            path.with_extension(format!("{}.{}.bak", path.extension().unwrap().to_string_lossy(), &hash(old)[..12]));
        if !backup.exists() {
            write_new(&backup, old)?;
        }
        if fs::read(&backup)? != old || fs::read(path)? != old {
            return Err(std::io::Error::other("fileChanged"));
        }
    }
    write_new(&tmp, new)?;
    let result = if old.is_none() && path.try_exists()? {
        Err(std::io::Error::other("fileChanged"))
    } else {
        fs::rename(&tmp, path)
    };
    if old.is_none() || result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn install(dir: &Path, profile: &Path, source: Option<Vec<u8>>) -> Result<(), String> {
    let car = dir.join(CAR);
    let fix = dir.join(FIX);
    let io = |e: std::io::Error| e.to_string();
    let before = fs::read(profile).map_err(io)?;
    let next = save::prioritize(&before, &TOP).map_err(|_| "profileFormat")?;
    let previous = match fs::read(&fix) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    if let Some(bytes) = source {
        if bytes.len() != SIZE || hash(&bytes) != HASH {
            return Err("wrongBMW".into());
        }
        fs::create_dir_all(dir).map_err(io)?;
        replace(&car, None, &bytes).map_err(io)?;
    }
    let bytes = build(&car)?;
    if previous.as_deref() != Some(&bytes) {
        if previous.as_ref().is_some_and(|p| hash(p) != OLD) {
            return Err("customFix".into());
        }
        replace(&fix, previous.as_deref(), &bytes).map_err(io)?;
    }
    if let Some(next) = next {
        replace(profile, Some(&before), &next).map_err(io)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires BMW_DIR and BMW_TEST_OUT"]
    fn personal_patch() {
        let src = std::path::PathBuf::from(std::env::var_os("BMW_DIR").unwrap());
        let dir = std::path::PathBuf::from(std::env::var_os("BMW_TEST_OUT").unwrap());
        fs::create_dir_all(&dir).unwrap();
        let profile = dir.join("profile.sii");
        let p = std::env::var_os("BMW_PROFILE").unwrap();
        fs::copy(p, &profile).unwrap();
        let source = (!dir.join(CAR).exists()).then(|| fs::read(src.join(CAR)).unwrap());
        install(&dir, &profile, source).unwrap();
        install(&dir, &profile, None).unwrap();
        let mods = save::active_mods(&save::read(&fs::read(profile).unwrap()).unwrap());
        assert!(mods.ends_with(&TOP.map(String::from)));
        let archive = Archive::open(&dir.join(FIX)).unwrap();
        assert!(archive.contains("def/vehicle/truck/bmw.m3cs/chassis/rwd.sii"));
    }
}
