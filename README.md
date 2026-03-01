# Spend-Limit Vault (`timed_esv`)

An Anchor 0.32.1 program on Solana that lets an owner deposit SOL into a PDA vault and withdraw up to a configurable limit within a rolling time window.

---

## Architecture

### PDA Diagram

```
wallet (owner)
│
├─► VaultConfig  [seeds: "vault_config", owner]
│     owner: Pubkey
│     max_spend_limit: u64   (lamports)
│     time_window: i64       (seconds)
│     vault_bump: u8
│
├─► SpendRecord  [seeds: "spend_record", vault_config]
│     period_start: i64      (unix timestamp)
│     amount_spent: u64      (lamports this window)
│
└─► Vault        [seeds: "vault", owner]  ← raw SOL account (SystemAccount)
```

### Instructions

| Instruction                                | Signer     | Description                                            |
| ------------------------------------------ | ---------- | ------------------------------------------------------ |
| `initialize(max_spend_limit, time_window)` | owner      | Creates VaultConfig + SpendRecord; registers vault PDA |
| `deposit(amount)`                          | anyone     | Transfers SOL from caller into the vault PDA           |
| `withdraw(amount)`                         | owner only | Enforces spend limit; resets window when expired       |

---

## Constraint Logic

```rust
// In the Withdraw handler:
if now > spend_record.period_start + vault_config.time_window {
    spend_record.period_start = now;   // start a new window
    spend_record.amount_spent = 0;
}

require!(
    spend_record.amount_spent + amount <= vault_config.max_spend_limit,
    VaultError::SpendLimitExceeded
);
```

Owner-only access is enforced at the account-constraint level:

```rust
#[account(
    mut,
    address = vault_config.owner @ VaultError::Unauthorized
)]
pub owner: Signer<'info>,
```

Overflow-safe arithmetic is used throughout:

```rust
let new_spent = spend_record
    .amount_spent
    .checked_add(amount)
    .ok_or(VaultError::Overflow)?;
```

---

## Custom Errors

| Code                 | Message                                                      |
| -------------------- | ------------------------------------------------------------ |
| `SpendLimitExceeded` | Withdrawal would exceed the spend limit for this time window |
| `Unauthorized`       | Only the vault owner can perform this action                 |
| `ZeroAmount`         | Amount must be greater than zero                             |
| `InsufficientFunds`  | Vault has insufficient funds                                 |
| `Overflow`           | Arithmetic overflow                                          |

---

## Prerequisites

- Rust + Solana CLI + Anchor CLI 0.32.1
- Node.js + Yarn
- A funded Solana keypair at `~/.config/solana/id.json`

---

## Build

```bash
anchor build
```

## Test (localnet)

Change `cluster` in `Anchor.toml` to `"localnet"`, then:

```bash
anchor test
```

All 6 test cases run:

1. Initialize vault
2. Deposit SOL
3. Withdraw within limit (state verified)
4. Reject withdrawal exceeding spend limit
5. Reject withdrawal from non-owner
6. Time-window reset — second vault with 2 s window, 3 s sleep, re-withdrawal succeeds

## Deploy (devnet)

```bash
# Fund your wallet on devnet if needed
solana airdrop 2 --url devnet

# Build & deploy (Anchor.toml already targets devnet)
anchor build
anchor deploy --provider.cluster devnet
```

Program ID: `FKWq1CgWbYSXeZdDXKa12mKYsW2FYhGYxcerioze5gjP`

---

## Example Usage (TypeScript)

```typescript
import * as anchor from "@coral-xyz/anchor";
import { PublicKey, SystemProgram, LAMPORTS_PER_SOL } from "@solana/web3.js";

const provider = anchor.AnchorProvider.env();
anchor.setProvider(provider);
const program = anchor.workspace.TimedEsv;

const owner = provider.wallet.publicKey;

const [vaultConfig] = PublicKey.findProgramAddressSync(
  [Buffer.from("vault_config"), owner.toBuffer()],
  program.programId,
);
const [spendRecord] = PublicKey.findProgramAddressSync(
  [Buffer.from("spend_record"), vaultConfig.toBuffer()],
  program.programId,
);
const [vault] = PublicKey.findProgramAddressSync(
  [Buffer.from("vault"), owner.toBuffer()],
  program.programId,
);

// Initialize: 1 SOL limit per 1-hour window
await program.methods
  .initialize(new anchor.BN(1 * LAMPORTS_PER_SOL), new anchor.BN(3600))
  .accounts({
    owner,
    vaultConfig,
    spendRecord,
    vault,
    systemProgram: SystemProgram.programId,
  })
  .rpc();

// Deposit 2 SOL
await program.methods
  .deposit(new anchor.BN(2 * LAMPORTS_PER_SOL))
  .accounts({
    depositor: owner,
    vaultConfig,
    vault,
    systemProgram: SystemProgram.programId,
  })
  .rpc();

// Withdraw 0.5 SOL
await program.methods
  .withdraw(new anchor.BN(0.5 * LAMPORTS_PER_SOL))
  .accounts({
    owner,
    vaultConfig,
    spendRecord,
    vault,
    systemProgram: SystemProgram.programId,
  })
  .rpc();
```
