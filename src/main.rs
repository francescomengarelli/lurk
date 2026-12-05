#[allow(dead_code)] // wired in task 7
mod browser;
mod cli;
mod commands;
mod config;
mod context;
mod format;
#[allow(dead_code)] // used from task 7
mod model;
mod pace;
mod reddit;
mod target;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use context::Context;

fn main() {
    if let Err(e) = real_main(Cli::parse()) {
        eprintln!("lurk: {e:#}");
        std::process::exit(1);
    }
}

fn real_main(cli: Cli) -> Result<()> {
    // needs no config: it must work even when the config is broken
    if let Commands::SelfUpgrade = cli.command {
        return commands::self_upgrade();
    }
    let ctx = Context::load(cli.config)?;
    match cli.command {
        Commands::Search {
            query,
            sub,
            sort,
            time,
            limit,
            json,
        } => commands::search(&ctx, &query, sub.as_deref(), sort, time, limit, json),
        Commands::Read {
            target,
            top,
            depth,
            max_chars,
            json,
        } => commands::read(&ctx, &target, top, depth, max_chars, json),
        Commands::Sub {
            name,
            sort,
            time,
            limit,
            json,
        } => commands::sub(&ctx, &name, sort, time, limit, json),
        Commands::Login => commands::login(&ctx),
        // handled above
        Commands::SelfUpgrade => Ok(()),
    }
}
