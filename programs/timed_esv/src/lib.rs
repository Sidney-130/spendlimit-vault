use anchor_lang::prelude::*;
use anchor_lang::system_program;

declare_id!("FKWq1CgWbYSXeZdDXKa12mKYsW2FYhGYxcerioze5gjP");

#[program]
pub mod timed_esv {
    use super::*;

    /// Creates VaultConfig + SpendRecord PDAs and references the vault PDA.
    pub fn initialize(
        ctx: Context<Initialize>,
        max_spend_limit: u64,
        time_window: i64,
    ) -> Result<()> {
        let vault_config = &mut ctx.accounts.vault_config;
        vault_config.owner = ctx.accounts.owner.key();
        vault_config.max_spend_limit = max_spend_limit;
        vault_config.time_window = time_window;
        vault_config.vault_bump = ctx.bumps.vault;

        let spend_record = &mut ctx.accounts.spend_record;
        spend_record.period_start = Clock::get()?.unix_timestamp;
        spend_record.amount_spent = 0;

        Ok(())
    }

    /// Anyone can deposit SOL into the vault PDA.
    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        require!(amount > 0, VaultError::ZeroAmount);

        let cpi_ctx = CpiContext::new(
            ctx.accounts.system_program.to_account_info(),
            system_program::Transfer {
                from: ctx.accounts.depositor.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
            },
        );
        system_program::transfer(cpi_ctx, amount)?;

        Ok(())
    }

    /// Owner-only withdrawal that enforces a rolling spend limit per time window.
    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        require!(amount > 0, VaultError::ZeroAmount);

        let now = Clock::get()?.unix_timestamp;

        // Copy values needed for later CPI to avoid simultaneous borrows.
        let time_window = ctx.accounts.vault_config.time_window;
        let max_spend_limit = ctx.accounts.vault_config.max_spend_limit;
        let owner_key = ctx.accounts.vault_config.owner;
        let vault_bump = ctx.accounts.vault_config.vault_bump;

        // Reset the spend window if it has elapsed.
        if now > ctx.accounts.spend_record.period_start + time_window {
            ctx.accounts.spend_record.period_start = now;
            ctx.accounts.spend_record.amount_spent = 0;
        }

        let new_spent = ctx
            .accounts
            .spend_record
            .amount_spent
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;

        require!(new_spent <= max_spend_limit, VaultError::SpendLimitExceeded);
        require!(
            ctx.accounts.vault.lamports() >= amount,
            VaultError::InsufficientFunds
        );

        // Vault PDA signs the transfer via invoke_signed.
        let seeds: &[&[u8]] = &[b"vault", owner_key.as_ref(), &[vault_bump]];
        let signer_seeds = &[seeds];

        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.system_program.to_account_info(),
            system_program::Transfer {
                from: ctx.accounts.vault.to_account_info(),
                to: ctx.accounts.owner.to_account_info(),
            },
            signer_seeds,
        );
        system_program::transfer(cpi_ctx, amount)?;

        ctx.accounts.spend_record.amount_spent = new_spent;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Account contexts
// ---------------------------------------------------------------------------

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(
        init,
        payer = owner,
        space = 8 + VaultConfig::INIT_SPACE,
        seeds = [b"vault_config", owner.key().as_ref()],
        bump
    )]
    pub vault_config: Account<'info, VaultConfig>,

    #[account(
        init,
        payer = owner,
        space = 8 + SpendRecord::INIT_SPACE,
        seeds = [b"spend_record", vault_config.key().as_ref()],
        bump
    )]
    pub spend_record: Account<'info, SpendRecord>,

    /// The raw SOL vault PDA. Not initialised here; lamports arrive on first deposit.
    #[account(
        mut,
        seeds = [b"vault", owner.key().as_ref()],
        bump
    )]
    pub vault: SystemAccount<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub depositor: Signer<'info>,

    /// The vault_config PDA for this vault; seeds validated against its stored owner.
    #[account(
        seeds = [b"vault_config", vault_config.owner.as_ref()],
        bump
    )]
    pub vault_config: Account<'info, VaultConfig>,

    #[account(
        mut,
        seeds = [b"vault", vault_config.owner.as_ref()],
        bump
    )]
    pub vault: SystemAccount<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    /// Must be the owner recorded in vault_config; enforced with address constraint.
    #[account(
        mut,
        address = vault_config.owner @ VaultError::Unauthorized
    )]
    pub owner: Signer<'info>,

    #[account(
        seeds = [b"vault_config", owner.key().as_ref()],
        bump
    )]
    pub vault_config: Account<'info, VaultConfig>,

    #[account(
        mut,
        seeds = [b"spend_record", vault_config.key().as_ref()],
        bump
    )]
    pub spend_record: Account<'info, SpendRecord>,

    #[account(
        mut,
        seeds = [b"vault", owner.key().as_ref()],
        bump
    )]
    pub vault: SystemAccount<'info>,

    pub system_program: Program<'info, System>,
}

// ---------------------------------------------------------------------------
// Account state
// ---------------------------------------------------------------------------

#[account]
#[derive(InitSpace)]
pub struct VaultConfig {
    /// The wallet that owns this vault and is the only one allowed to withdraw.
    pub owner: Pubkey,
    /// Maximum SOL (in lamports) that may be withdrawn in a single time window.
    pub max_spend_limit: u64,
    /// Length of the rolling window in seconds.
    pub time_window: i64,
    /// Canonical bump for the vault PDA; stored here so withdraw can sign CPIs.
    pub vault_bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct SpendRecord {
    /// Unix timestamp when the current window started.
    pub period_start: i64,
    /// Cumulative lamports withdrawn so far in the current window.
    pub amount_spent: u64,
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[error_code]
pub enum VaultError {
    #[msg("Withdrawal would exceed the spend limit for this time window")]
    SpendLimitExceeded,
    #[msg("Only the vault owner can perform this action")]
    Unauthorized,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Vault has insufficient funds")]
    InsufficientFunds,
    #[msg("Arithmetic overflow")]
    Overflow,
}
