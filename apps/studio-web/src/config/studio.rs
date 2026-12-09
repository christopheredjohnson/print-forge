use std::path::PathBuf;

use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Studio {
    /// Directory that template asset paths (fonts today) resolve against,
    /// relative to the application's base path.
    #[env("STUDIO_ASSET_DIR", default = "../../examples")]
    pub asset_dir: String,
}

impl Studio {
    pub fn asset_dir(&self) -> PathBuf {
        laravel::config().app.base_path.join(&self.asset_dir)
    }
}
