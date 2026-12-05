use anyhow::{Context as _, Result};
use std::path::PathBuf;

use crate::config::{self, Config, Paths};

// Fields are read by the commands of later tasks.
#[allow(dead_code)]
pub struct Context {
    pub paths: Paths,
    pub config: Config,
}

impl Context {
    pub fn load(config: Option<PathBuf>) -> Result<Context> {
        let home = dirs::home_dir().context("i couldn't find your home folder")?;
        let paths = Paths::from_home(&home, config);
        let config = config::load(&paths)?;
        Ok(Context { paths, config })
    }
}
