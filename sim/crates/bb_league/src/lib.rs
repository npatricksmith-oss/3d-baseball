//! The league layer (PLAN §11, D27; docs/league-spec.md). Build step B0: the player
//! generator, career blueprints, development and aging, the startup history and the startup
//! draft. The league never invents a result (league-spec §1.3): this crate draws random
//! numbers only at creation, for a scout's fixed error and for exact ties.

pub mod attr;
pub mod chronicle;
pub mod develop;
pub mod exhibition;
pub mod export;
pub mod farm;
pub mod gamelog;
pub mod generate;
pub mod gm;
pub mod honors;
pub mod ledger;
pub mod live_game;
pub mod moves;
pub mod names;
pub mod nationality;
pub mod offseason;
pub mod parks;
pub mod picks;
pub mod player;
pub mod rest;
pub mod restore;
pub mod role;
pub mod runner;
pub mod save;
pub mod schedule;
pub mod scout;
pub mod season;
pub mod shirts;
pub mod signing;
pub mod skipper;
pub mod statbook;
pub mod statstore;
pub mod stream;
pub mod teams;
pub mod trade;
pub mod bootstrap;
pub mod codec;
pub mod game_spec;
pub mod lineup;
pub mod money;
pub mod value;
