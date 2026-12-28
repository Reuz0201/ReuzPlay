use std::path::Path;
use westplay_mapdata::{archive::Archive, files::GameFiles, save};

pub const PATH: &str = "def/damage_data.sii";

pub fn enabled(path: &Path) -> Result<bool, String> {
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(false);
    }
    Ok(Archive::open(path).map_err(|e| e.to_string())?.contains(PATH))
}

pub fn definition(game: &GameFiles) -> Result<Vec<u8>, String> {
    let source = game.read(PATH).map_err(|e| e.to_string())?.ok_or(PATH)?;
    let bytes = save::text(&source).map_err(|e| format!("{e:?}"))?;
    patch(std::str::from_utf8(&bytes).map_err(|e| e.to_string())?)
}

// Only impact damage to the player's vehicle. Preserve trailer/cargo, transfer, mileage and comments.
fn patch(text: &str) -> Result<Vec<u8>, String> {
    let mut result = text.to_owned();
    for key in [
        "truck_damage_coef",
        "cabin_damage_ratio",
        "chassis_damage_ratio",
        "engine_damage_ratio",
        "transmission_damage_ratio",
        "wheel_damage_ratio",
        "cabin_unfixable_damage_ratio",
        "chassis_unfixable_damage_ratio",
        "engine_unfixable_damage_ratio",
        "transmission_unfixable_damage_ratio",
        "wheel_unfixable_damage_ratio",
    ] {
        let mut values = result.lines().filter_map(|line| {
            let (name, value) = line.split('#').next()?.split_once(':')?;
            (name.trim() == key).then(|| value.trim())
        });
        let value = values.next().ok_or_else(|| format!("{PATH}: missing {key}"))?;
        if values.next().is_some() || !value.parse::<f64>().is_ok_and(f64::is_finite) {
            return Err(format!("{PATH}: unexpected {key}"));
        }
        let start = value.as_ptr() as usize - result.as_ptr() as usize;
        result.replace_range(start..start + value.len(), "0.0");
    }
    Ok(result.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unknown_format() {
        assert!(patch("truck_damage_coef: 0.1").is_err());
    }

    #[test]
    #[ignore = "requires ETS2_DIR"]
    fn installed_game_round_trip() {
        let dir = std::env::var("ETS2_DIR").unwrap();
        let game = GameFiles::install(Path::new(&dir)).unwrap();
        let patched = definition(&game).unwrap();
        let raw = game.read(PATH).unwrap().unwrap();
        let source = save::text(&raw).unwrap();
        let original = std::str::from_utf8(&source).unwrap();
        let after = std::str::from_utf8(&patched).unwrap();
        let changed: Vec<_> = original.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(changed.len(), 11);
        for (_, line) in changed {
            assert!(!line.contains("trailer_") && !line.contains("wear") && !line.contains("cargo_"));
            assert_eq!(line.split_once(':').unwrap().1.split('#').next().unwrap().trim(), "0.0");
        }
        assert!(patch(&format!("{original}\ntruck_damage_coef: 2")).is_err());
        let path = std::env::temp_dir().join(format!("reuz-damage-{}.scs", std::process::id()));
        for on in [false, true, false] {
            let (archive, _) =
                crate::game_mod::build_with_protection(&game, &[], &Default::default(), &Default::default(), on)
                    .unwrap();
            std::fs::write(&path, archive).unwrap();
            assert_eq!(Archive::open(&path).unwrap().read(PATH).unwrap().as_ref(), on.then_some(&patched));
            assert_eq!(enabled(&path).unwrap(), on);
        }
        std::fs::remove_file(path).unwrap();
    }
}
