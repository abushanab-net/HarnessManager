//! How journals travel between computers: a shared folder, the hub, and the direct connection between paired
//! computers; the accounts each computer shares (`accounts`); and, for the computers that turn it on, the API keys (`vault`).

pub mod accounts;
pub mod door;
pub mod folder;
pub mod hub;
pub mod kept;
pub mod library;
pub mod peer;
pub mod sealed;
pub mod transcripts;
pub mod vault;
