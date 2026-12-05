//! One function per command. Stubs until the tasks that fill them in.

use anyhow::Result;

use crate::cli::{SearchSort, SubSort, Time};
use crate::context::Context;

pub fn search(
    _ctx: &Context,
    _query: &str,
    _sub: Option<&str>,
    _sort: SearchSort,
    _time: Time,
    _limit: u8,
    _json: bool,
) -> Result<()> {
    Ok(())
}

pub fn read(
    _ctx: &Context,
    _target: &str,
    _top: usize,
    _depth: usize,
    _max_chars: usize,
    _json: bool,
) -> Result<()> {
    Ok(())
}

pub fn sub(
    _ctx: &Context,
    _name: &str,
    _sort: SubSort,
    _time: Time,
    _limit: u8,
    _json: bool,
) -> Result<()> {
    Ok(())
}

pub fn login(_ctx: &Context) -> Result<()> {
    Ok(())
}

pub fn self_upgrade() -> Result<()> {
    Ok(())
}
