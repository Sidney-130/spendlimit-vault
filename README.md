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

## Commands

### Build

```bash
anchor build
```

### Test

```bash
anchor test --skip-local-validator --skip-deploy
```

All 3 test cases run:

1. Initialize vault — verifies `VaultConfig` fields (owner, spend limit, time window)
2. Deposit SOL — verifies vault balance increases by deposit amount
3. Withdraw SOL — verifies `SpendRecord.amountSpent` and owner balance increase

### Deploy

```bash
anchor deploy --provider.cluster devnet
```

---

## Program ID

`FKWq1CgWbYSXeZdDXKa12mKYsW2FYhGYxcerioze5gjP`

---

## Tests Passed

![Tests Passed](tests-passed.png)
