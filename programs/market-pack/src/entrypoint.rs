use crate::processor::{process_callback_open_pack, process_initialize, process_open_pack};
use core::{mem::MaybeUninit, slice::from_raw_parts};
use pinocchio::{
    entrypoint::deserialize, error::ProgramError, no_allocator, nostd_panic_handler, AccountView,
    Address, ProgramResult, MAX_TX_ACCOUNTS, SUCCESS,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InstructionDiscriminator {
    Initialize,
    OpenPack,
    CallbackOpenPack,
}

impl InstructionDiscriminator {
    const INITIALIZE: [u8; 8] = 0_u64.to_le_bytes();
    const OPEN_PACK: [u8; 8] = 1_u64.to_le_bytes();
    const CALLBACK_OPEN_PACK: [u8; 8] = 2_u64.to_le_bytes();

    pub fn from_bytes(bytes: [u8; 8]) -> Result<Self, ProgramError> {
        match bytes {
            Self::INITIALIZE => Ok(Self::Initialize),
            Self::OPEN_PACK => Ok(Self::OpenPack),
            Self::CALLBACK_OPEN_PACK => Ok(Self::CallbackOpenPack),
            _ => Err(ProgramError::InvalidInstructionData),
        }
    }

    pub fn to_bytes(self) -> [u8; 8] {
        match self {
            Self::Initialize => Self::INITIALIZE,
            Self::OpenPack => Self::OPEN_PACK,
            Self::CallbackOpenPack => Self::CALLBACK_OPEN_PACK,
        }
    }
}

no_allocator!();
nostd_panic_handler!();

#[no_mangle]
#[allow(clippy::arithmetic_side_effects)]
pub unsafe extern "C" fn entrypoint(input: *mut u8) -> u64 {
    const UNINIT: MaybeUninit<AccountView> = MaybeUninit::<AccountView>::uninit();
    let mut accounts = [UNINIT; { MAX_TX_ACCOUNTS }];
    let (program_id, count, instruction_data) =
        deserialize::<MAX_TX_ACCOUNTS>(input, &mut accounts);
    match process_instruction(
        program_id,
        from_raw_parts(accounts.as_ptr() as _, count),
        instruction_data,
    ) {
        Ok(()) => SUCCESS,
        Err(error) => error.into(),
    }
}

/// Instruction data: 8-byte LE discriminator + payload.
/// - Initialize (0): no payload. Accounts: [payer(s,w), player_pda(w), system]
/// - OpenPack (1): payload [asset u8, direction u8, client_seed u8].
///   Accounts: [payer(s,w), player_pda(w), oracle_queue(w), program_identity,
///              vrf_program, slot_hashes, system]
/// - CallbackOpenPack (2): payload [randomness 32 bytes, asset, direction, seed]
///   (invoked by the MagicBlock VRF program only).
///   Accounts: [vrf_scoped_identity(s), player_pda(w)]
#[inline(always)]
pub fn process_instruction(
    program_id: &Address,
    accounts: &[AccountView],
    instruction_data: &[u8],
) -> ProgramResult {
    if instruction_data.len() < 8 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let discriminator: [u8; 8] = instruction_data[..8]
        .try_into()
        .map_err(|_| ProgramError::InvalidInstructionData)?;
    let discriminator = InstructionDiscriminator::from_bytes(discriminator)?;
    let payload = &instruction_data[8..];
    match discriminator {
        InstructionDiscriminator::Initialize => process_initialize(program_id, accounts),
        InstructionDiscriminator::OpenPack => {
            if payload.len() < 3 {
                return Err(ProgramError::InvalidInstructionData);
            }
            process_open_pack(program_id, accounts, payload[0], payload[1], payload[2])
        }
        InstructionDiscriminator::CallbackOpenPack => {
            if payload.len() < 35 {
                return Err(ProgramError::InvalidInstructionData);
            }
            let randomness: [u8; 32] = payload[..32]
                .try_into()
                .map_err(|_| ProgramError::InvalidInstructionData)?;
            process_callback_open_pack(
                program_id,
                accounts,
                randomness,
                payload[32],
                payload[33],
                payload[34],
            )
        }
    }
}
