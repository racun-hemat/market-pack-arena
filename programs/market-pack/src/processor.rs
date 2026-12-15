use ephemeral_rollups_pinocchio::vrf::{
    program_identity_pda, scoped_vrf_identity, RequestRandomness, RequestRandomnessCpi,
    IDENTITY_SEED,
};
use pinocchio::cpi::{Seed, Signer};
use pinocchio::instruction::InstructionAccount;
use pinocchio::sysvars::rent::Rent;
use pinocchio::sysvars::Sysvar;
use pinocchio::{account::AccountView, error::ProgramError, Address, ProgramResult};
use pinocchio_system::instructions::CreateAccount;

use crate::entrypoint::InstructionDiscriminator;
use crate::state::{
    get_i32, get_i64, get_u32, put_i32, put_i64, put_u32, Player, ASSET_COUNT, VOLATILITY_BPS,
};

/// Create the player's Market Pack PDA (idempotent-ish: re-init only if empty).
pub fn process_initialize(program_id: &Address, accounts: &[AccountView]) -> ProgramResult {
    let [payer_account, player_account, _system_program] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    if !payer_account.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let player_pda = Player::find_pda(payer_account.address(), program_id);
    if &player_pda.0 != player_account.address() {
        return Err(ProgramError::InvalidSeeds);
    }
    if player_account.lamports() == 0 {
        let rent_exempt_lamports = Rent::get()?.try_minimum_balance(Player::SIZE)?;
        let bump_slice = &[player_pda.1];
        let seeds = Player::signer_seeds(payer_account.address(), bump_slice);
        let signer = Signer::from(&seeds);
        CreateAccount {
            from: payer_account,
            to: player_account,
            lamports: rent_exempt_lamports,
            space: Player::SIZE as u64,
            owner: program_id,
        }
        .invoke_signed(&[signer])?;
        let mut data = player_account.try_borrow_mut()?;
        Player::init(&mut data)?;
    }
    Ok(())
}

/// Open a market pack: the player has picked an asset card and a direction
/// (long/short). The market shock itself is drawn by MagicBlock VRF; this
/// instruction only enqueues the randomness request with our callback.
pub fn process_open_pack(
    program_id: &Address,
    accounts: &[AccountView],
    asset: u8,
    direction: u8,
    client_seed: u8,
) -> ProgramResult {
    let [payer, player, oracle_queue, program_identity, vrf_program, slot_hashes, system_program] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    if !payer.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if asset >= ASSET_COUNT || direction > 1 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let player_pda = Player::find_pda(payer.address(), program_id);
    if &player_pda.0 != player.address() {
        return Err(ProgramError::InvalidSeeds);
    }
    {
        let mut data = player.try_borrow_mut()?;
        Player::check(&data)?;
        data[56] = 1; // pending
    }

    let program_identity_pda = program_identity_pda(program_id);
    if program_identity.address() != &program_identity_pda.0 {
        return Err(ProgramError::InvalidSeeds);
    }
    let bump_slice = &[program_identity_pda.1];
    let seeds = [Seed::from(IDENTITY_SEED), Seed::from(bump_slice)];
    let signer = Signer::from(&seeds);

    // Callback args carry the player's pick so the callback is self-contained.
    let callback_args = [asset, direction, client_seed];
    let mut data = [0_u8; RequestRandomness::serialized_size_for(8, 3, 1)];
    RequestRandomnessCpi {
        payer,
        oracle_queue,
        program_identity,
        vrf_program,
        slot_hashes,
        system_program,
        request: RequestRandomness {
            high_priority: true,
            caller_seed: [client_seed; 32],
            callback_discriminator: &InstructionDiscriminator::CallbackOpenPack.to_bytes(),
            callback_args: &callback_args,
            callback_program_id: program_id,
            callback_accounts_metas: &[InstructionAccount {
                address: player.address(),
                is_signer: false,
                is_writable: true,
            }],
        },
    }
    .invoke_signed(&mut data, &[signer])?;
    Ok(())
}

/// VRF callback: settle the pack. Only callable by the MagicBlock VRF program
/// (scoped identity PDA must be the signer), with proof-verified randomness.
pub fn process_callback_open_pack(
    program_id: &Address,
    accounts: &[AccountView],
    randomness: [u8; 32],
    asset: u8,
    direction: u8,
    client_seed: u8,
) -> ProgramResult {
    let [program_identity, player] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    if program_identity.address() != &scoped_vrf_identity(program_id).0 {
        return Err(ProgramError::InvalidSeeds);
    }
    if !program_identity.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if asset >= ASSET_COUNT || direction > 1 {
        return Err(ProgramError::InvalidInstructionData);
    }

    // Draw the market shock uniformly from [-vol, +vol] bps for this asset.
    let vol = VOLATILITY_BPS[asset as usize];
    let mut le = [0u8; 8];
    le.copy_from_slice(&randomness[..8]);
    let draw = u64::from_le_bytes(le);
    let span = (2 * vol + 1) as u64;
    let shock_bps = (draw % span) as i32 - vol;

    // Rarity from how extreme the shock is within the asset's band.
    let magnitude = shock_bps.unsigned_abs() as i32;
    let rarity: u8 = if magnitude * 4 >= vol * 3 {
        3
    } else if magnitude * 2 >= vol {
        2
    } else if magnitude * 4 >= vol {
        1
    } else {
        0
    };

    let pnl = if direction == 0 { shock_bps } else { -shock_bps };
    let win = pnl > 0;
    let score = pnl + if win { rarity as i32 * 25 } else { 0 };

    pinocchio_log::log!(
        "MarketPack asset={} dir={} shock_bps={} rarity={} score={}",
        asset,
        direction,
        shock_bps,
        rarity,
        score
    );

    let mut data = player.try_borrow_mut()?;
    Player::check(&data)?;
    data[5] = asset;
    data[6] = direction;
    data[7] = rarity;
    let rolls = get_u32(&data, 8).saturating_add(1);
    let wins = get_u32(&data, 12).saturating_add(if win { 1 } else { 0 });
    let total = get_i64(&data, 16).saturating_add(score as i64);
    let best = get_i32(&data, 24);
    put_u32(&mut data, 8, rolls);
    put_u32(&mut data, 12, wins);
    put_i64(&mut data, 16, total);
    if score > best {
        put_i32(&mut data, 24, score);
    }
    put_i32(&mut data, 28, shock_bps);
    put_i32(&mut data, 32, score);
    data[36] = client_seed;
    data[40..56].copy_from_slice(&randomness[..16]);
    data[56] = 0; // no longer pending
    Ok(())
}
