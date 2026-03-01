 Spend-Limit Vault – Implementation Plan                │
│                                                        │
│ Context                                                │
│                                                        │
│ Build a production-quality Anchor program on the       │
│ timed_esv scaffold (Anchor 0.32.1) that lets an owner  │
│ deposit SOL into a PDA vault but limits how much can   │
│ be withdrawn within a rolling time window. Designed to │
│  demonstrate advanced Anchor patterns: PDAs, CPIs,     │
│ custom constraints, and thorough testing.              │
│                                                        │
│ ---                                                    │
│ Architecture                                           │
│                                                        │
│ Accounts (PDAs)                                        │
│                                                        │
│ Account: VaultConfig                                   │
│ Seeds: [b"vault_config", owner]                        │
│ Purpose: Stores owner, spend limit, and time window    │
│   config                                               │
│ ────────────────────────────────────────               │
│ Account: SpendRecord                                   │
│ Seeds: [b"spend_record", vault_config_key]             │
│ Purpose: Tracks spent amount in current period (the    │
│ 2nd                                                    │
│   required PDA)                                        │
│ ────────────────────────────────────────               │
│ Account: Vault (SystemAccount)                         │
│ Seeds: [b"vault", owner]                               │
│ Purpose: Holds raw SOL — signs CPIs via invoke_signed  │
│                                                        │
│ Instructions                                           │
│                                                        │
│ 1. initialize(max_spend_limit: u64, time_window: i64)  │
│ — Creates VaultConfig + SpendRecord, references vault  │
│ PDA                                                    │
│ 2. deposit(amount: u64) — Anyone can deposit SOL; uses │
│  system_program::transfer CPI                          │
│ 3. withdraw(amount: u64) — Owner only; resets period   │
│ if window elapsed, enforces spend limit                │
│                                                        │
│ Unique Constraint Logic (in withdraw)                  │
│                                                        │
│ if now > spend_record.period_start +                   │
│ vault_config.time_window {                             │
│     spend_record.period_start = now;   // reset window │
│     spend_record.amount_spent = 0;                     │
│ }                                                      │
│ require!(                                              │
│     spend_record.amount_spent + amount <=              │
│ vault_config.max_spend_limit,                          │
│     VaultError::SpendLimitExceeded                     │
│ );                                                     │
│ Owner-only enforced via address = vault_config.owner @ │
│  VaultError::Unauthorized.                             │
│                                                        │
│ ---                                                    │
│ Files to Modify / Create                               │
│                                                        │
│ 1. programs/timed_esv/src/lib.rs – Full rewrite with:  │
│   - VaultConfig and SpendRecord account structs (using │
│  #[derive(InitSpace)])                                 │
│   - Initialize, Deposit, Withdraw context structs with │
│  all PDA + constraint annotations                      │
│   - initialize, deposit, withdraw instruction handlers │
│   - VaultError enum (SpendLimitExceeded, Unauthorized, │
│  ZeroAmount, InsufficientFunds, Overflow)              │
│ 2. tests/timed_esv.ts – Full rewrite covering:         │
│   - ✅ Initialize vault                                │
│   - ✅ Deposit SOL                                    │
│   - ✅ Withdraw within limit (verifies state)          │
│   - ✅ Reject withdrawal exceeding limit (expects      │
│ SpendLimitExceeded)                                    │
│   - ✅ Reject withdrawal from non-owner (expects       │
│ error)                                                 │
│   - ✅ Time window reset — second vault with 2s        │
│ window, wait 3s, withdraw again past original limit    │
│ 3. Anchor.toml – Add devnet cluster config             │
│ 4. README.md – Full project documentation including:   │
│ constraint logic explanation, PDA diagram, instruction │
│  reference, deploy steps, and example usage            │
│                                                        │
│ ---                                                    │
│ Key Implementation Details                             │
│                                                        │
│ - Vault as SystemAccount<'info> with mut + seeds/bump  │
│ (no init; system program creates it on first deposit)  │
│ - SOL withdrawal uses CpiContext::new_with_signer with │
│  vault seeds to have the PDA sign the transfer         │
│ - #[derive(InitSpace)] on both account structs; space  │
│ = 8 + StructName::INIT_SPACE                           │
│ - Overflow-safe arithmetic with                        │
│ .checked_add(...).ok_or(VaultError::Overflow)?         │
│ - Time-window test uses a separate keypair owner +     │
│ 2-second window + 3s sleep to prove reset              │
│                                                        │
│ ---                                                    │
│ Verification                                           │
│                                                        │
│ 1. anchor build — should compile cleanly               │
│ 2. anchor test — all 6 test cases pass on localnet     │
│ 3. anchor deploy --provider.cluster devnet — program   │
│ deploys to devnet                                      │
│ 4. README describes all steps    