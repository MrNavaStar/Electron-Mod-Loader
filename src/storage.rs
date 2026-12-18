use crate::model::{AppResult, Config, ModFile};
use directories::ProjectDirs;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Paths {
    config: PathBuf,
    mods: PathBuf,
}

impl Paths {
    pub fn new() -> AppResult<Self> {
        let project = ProjectDirs::from("com", "ElectronModLoader", "Electron Mod Loader")
            .ok_or_else(|| "could not determine the application data directory".to_owned())?;
        let data_dir = project.data_local_dir();
        let paths = Self {
            config: data_dir.join("config.json"),
            mods: data_dir.join("mods"),
        };
        fs::create_dir_all(&paths.mods).map_err(|error| error.to_string())?;
        Ok(paths)
    }

    pub fn mods_dir(&self) -> &Path {
        &self.mods
    }

    pub fn load_config(&self) -> AppResult<Config> {
        if !self.config.exists() {
            return Ok(Config::default());
        }
        let contents = fs::read_to_string(&self.config).map_err(|error| error.to_string())?;
        serde_json::from_str(&contents).map_err(|error| error.to_string())
    }

    pub fn save_config(&self, config: &Config) -> AppResult<()> {
        let contents =
            serde_json::to_string_pretty(config).map_err(|error| error.to_string())?;
        fs::write(&self.config, contents).map_err(|error| error.to_string())
    }

    pub fn read_mods(&self) -> AppResult<Vec<ModFile>> {
        let mut mods = Vec::new();
        for entry in fs::read_dir(&self.mods).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            if !path.is_file()
                || path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .map_or(true, |extension| !extension.eq_ignore_ascii_case("js"))
            {
                continue;
            }

            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| format!("invalid mod filename: {}", path.display()))?
                .to_owned();
            let source = fs::read_to_string(&path)
                .map_err(|error| format!("could not read {}: {error}", path.display()))?;
            mods.push(ModFile {
                name,
                description: description_from_source(&source),
            });
        }
        mods.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
        Ok(mods)
    }
}

pub fn unique_mod_path(mod_dir: &Path, file_name: &str) -> PathBuf {
    let candidate = mod_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(file_name);
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("mod");
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("js");
    for suffix in 2.. {
        let candidate = mod_dir.join(format!("{stem} ({suffix}).{extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!("the suffix search always finds an unused filename")
}

fn description_from_source(source: &str) -> Option<String> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source).trim_start();
    if let Some(line) = source.strip_prefix("//") {
        return Some(line.lines().next()?.trim().to_owned());
    }
    if let Some(comment) = source.strip_prefix("/*") {
        let end = comment.find("*/")?;
        return Some(comment[..end].trim().trim_matches('*').trim().to_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::description_from_source;

    #[test]
    fn reads_line_comment_description_at_file_start() {
        assert_eq!(
            description_from_source("// A short mod description\nconsole.log('mod');"),
            Some("A short mod description".to_owned())
        );
    }

    #[test]
    fn reads_block_comment_description_at_file_start() {
        assert_eq!(
            description_from_source("/*\n * A block description\n */\n"),
            Some("A block description".to_owned())
        );
    }

    #[test]
    fn ignores_comments_that_do_not_start_the_file() {
        assert_eq!(
            description_from_source("const value = 1;\n// not a header"),
            None
        );
    }
}
