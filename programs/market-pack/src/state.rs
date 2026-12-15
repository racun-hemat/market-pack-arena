use pinocchio::{cpi::Seed, error::ProgramError, Address};

/// Player PDA state, fixed 64-byte layout (manual offsets, no alignment traps):
///  0..4   magic "MPA1"
///  4      version (1)
///  5      last_asset (0..=7, 255 = none yet)
///  6      last_direction (0 = long, 1 = short, 255 = none yet)
///  7      last_rarity (0 common, 1 rare, 2 epic, 3 legendary)
///  8..12  rolls u32 LE
/// 12..16  wins u32 LE
/// 16..24  total_score i64 LE (sum of pack scores, in bps points)
/// 24..28  best_score i32 LE
/// 28..32  last_shock_bps i32 LE (signed market shock drawn by VRF)
/// 32..36  last_score i32 LE
/// 36      last_client_seed u8
/// 40..56  first 16 bytes of the last VRF randomness (public proof anchor)
/// 56      pending u8 (1 while a VRF request is in flight)
pub struct Player;

pub const ASSET_COUNT: u8 = 8;
/// Per-asset shock band in basis points: SOL, BTC, ETH, BONK, JUP, PYTH, RENDER, WIF.
pub const VOLATILITY_BPS: [i32; 8] = [600, 350, 450, 1800, 900, 1100, 1000, 1600];

impl Player {
    pub const SEED: &[u8] = b"market-pack-player";
    pub const SIZE: usize = 64;
    pub const MAGIC: &[u8; 4] = b"MPA1";

    pub fn signer_seeds<'a>(user: &'a Address, bump_slice: &'a [u8]) -> [Seed<'a>; 3] {
        [
            Seed::from(Self::SEED),
            Seed::from(user.as_ref()),
            Seed::from(bump_slice),
        ]
    }

    pub fn seeds(user: &Address) -> [&[u8]; 2] {
        [Self::SEED, user.as_ref()]
    }

    pub fn find_pda(user: &Address, program_id: &Address) -> (Address, u8) {
        Address::find_program_address(&Self::seeds(user), program_id)
    }

    pub fn init(data: &mut [u8]) -> Result<(), ProgramError> {
        if data.len() < Self::SIZE {
            return Err(ProgramError::InvalidAccountData);
        }
        for b in data.iter_mut().take(Self::SIZE) {
            *b = 0;
        }
        data[0..4].copy_from_slice(Self::MAGIC);
        data[4] = 1;
        data[5] = 255;
        data[6] = 255;
        Ok(())
    }

    pub fn check(data: &[u8]) -> Result<(), ProgramError> {
        if data.len() < Self::SIZE || &data[0..4] != Self::MAGIC {
            return Err(ProgramError::InvalidAccountData);
        }
        Ok(())
    }
}

pub fn get_u32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}
pub fn put_u32(data: &mut [u8], off: usize, v: u32) {
    data[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
pub fn get_i32(data: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}
pub fn put_i32(data: &mut [u8], off: usize, v: i32) {
    data[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
pub fn get_i64(data: &[u8], off: usize) -> i64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&data[off..off + 8]);
    i64::from_le_bytes(b)
}
pub fn put_i64(data: &mut [u8], off: usize, v: i64) {
    data[off..off + 8].copy_from_slice(&v.to_le_bytes());
}
