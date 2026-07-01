use anchor_lang::prelude::*;
use anchor_lang::solana_program::{ed25519_program, sysvar::instructions};

use crate::error::ErrorCode;

const ED25519_OFFSETS_LEN: usize = 14;
const ED25519_SIGNATURE_LEN: usize = 64;
const ED25519_PUBKEY_LEN: usize = 32;
const ED25519_CURRENT_INSTRUCTION: u16 = u16::MAX;

pub fn verify_ed25519_signature(
    instructions_sysvar: &AccountInfo,
    signature_instruction_index: u16,
    expected_signer: &Pubkey,
    expected_message: &[u8],
) -> Result<()> {
    let current_instruction_index = instructions::load_current_index_checked(instructions_sysvar)?;
    require!(
        signature_instruction_index < current_instruction_index,
        ErrorCode::InvalidSignatureInstruction
    );

    let ix = instructions::load_instruction_at_checked(
        signature_instruction_index as usize,
        instructions_sysvar,
    )?;
    require!(
        ix.program_id == ed25519_program::id(),
        ErrorCode::InvalidSignatureInstruction
    );

    let signature_count = ix
        .data
        .first()
        .copied()
        .ok_or(ErrorCode::InvalidSignatureInstruction)? as usize;
    require!(signature_count > 0, ErrorCode::InvalidSignatureInstruction);
    require!(
        ix.data.len() >= 2 + ED25519_OFFSETS_LEN * signature_count,
        ErrorCode::InvalidSignatureInstruction
    );

    for signature_index in 0..signature_count {
        let offsets_start = 2 + ED25519_OFFSETS_LEN * signature_index;
        let signature_offset = read_u16(&ix.data, offsets_start)? as usize;
        let signature_instruction_index = read_u16(&ix.data, offsets_start + 2)?;
        let public_key_offset = read_u16(&ix.data, offsets_start + 4)? as usize;
        let public_key_instruction_index = read_u16(&ix.data, offsets_start + 6)?;
        let message_offset = read_u16(&ix.data, offsets_start + 8)? as usize;
        let message_size = read_u16(&ix.data, offsets_start + 10)? as usize;
        let message_instruction_index = read_u16(&ix.data, offsets_start + 12)?;

        require!(
            signature_instruction_index == ED25519_CURRENT_INSTRUCTION
                && public_key_instruction_index == ED25519_CURRENT_INSTRUCTION
                && message_instruction_index == ED25519_CURRENT_INSTRUCTION,
            ErrorCode::InvalidSignatureInstruction
        );
        require!(
            checked_slice(&ix.data, signature_offset, ED25519_SIGNATURE_LEN).is_some(),
            ErrorCode::InvalidSignatureInstruction
        );

        let public_key = checked_slice(&ix.data, public_key_offset, ED25519_PUBKEY_LEN)
            .ok_or(ErrorCode::InvalidSignatureInstruction)?;
        let message = checked_slice(&ix.data, message_offset, message_size)
            .ok_or(ErrorCode::InvalidSignatureInstruction)?;

        if public_key == expected_signer.as_ref() && message == expected_message {
            return Ok(());
        }
    }

    err!(ErrorCode::InvalidSignature)
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = checked_slice(data, offset, 2).ok_or(ErrorCode::InvalidSignatureInstruction)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn checked_slice(data: &[u8], offset: usize, len: usize) -> Option<&[u8]> {
    let end = offset.checked_add(len)?;
    data.get(offset..end)
}
