use anyhow::Result;

use crate::browser;
use crate::context::Context;

pub fn run(ctx: &Context) -> Result<()> {
    browser::login(ctx)
}
