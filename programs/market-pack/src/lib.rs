#![no_std]
#![allow(unexpected_cfgs)]

//! Market Pack Arena — a Play-the-Market pack-opening game for Solana Blitz v11.
//!
//! Players pick an asset card (SOL/BTC/ETH/BONK/JUP/PYTH/RENDER/WIF) and a
//! direction (long/short), then open the pack. The market shock that settles
//! the pack is drawn by MagicBlock's verifiable random function (VRF): the
//! program CPIs into the VRF program, an oracle fulfills the request with a
//! cryptographic proof, and the VRF program calls back into
//! `CallbackOpenPack` with verified randomness. Rarity, PnL score, wins and
//! best score are stored in the player's PDA.

mod entrypoint;
mod processor;
mod state;

pub use crate::entrypoint::process_instruction;
