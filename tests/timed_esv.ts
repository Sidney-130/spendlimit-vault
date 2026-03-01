import * as anchor from "@coral-xyz/anchor";
import { Program, BN } from "@coral-xyz/anchor";
import { TimedEsv } from "../target/types/timed_esv";
import {
  Keypair,
  PublicKey,
  LAMPORTS_PER_SOL,
  ConfirmOptions,
  SystemProgram,
  Transaction,
} from "@solana/web3.js";
import { expect } from "chai";

const confirmOpts: ConfirmOptions = { commitment: "confirmed" };

describe("timed_esv", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.TimedEsv as Program<TimedEsv>;
  const connection = provider.connection;

  const owner = Keypair.generate();
  const maxSpendLimit = new BN(2 * LAMPORTS_PER_SOL);
  const timeWindow = new BN(86400);

  async function airdrop(to: PublicKey, amount: number) {
    const tx = new Transaction().add(
      SystemProgram.transfer({
        fromPubkey: provider.wallet.publicKey,
        toPubkey: to,
        lamports: amount,
      })
    );
    await provider.sendAndConfirm(tx, [], confirmOpts);
  }

  function getVaultConfigPda(ownerKey: PublicKey): PublicKey {
    return PublicKey.findProgramAddressSync(
      [Buffer.from("vault_config"), ownerKey.toBuffer()],
      program.programId
    )[0];
  }

  function getSpendRecordPda(vaultConfig: PublicKey): PublicKey {
    return PublicKey.findProgramAddressSync(
      [Buffer.from("spend_record"), vaultConfig.toBuffer()],
      program.programId
    )[0];
  }

  function getVaultPda(ownerKey: PublicKey): PublicKey {
    return PublicKey.findProgramAddressSync(
      [Buffer.from("vault"), ownerKey.toBuffer()],
      program.programId
    )[0];
  }

  before(async () => {
    await airdrop(owner.publicKey, 2 * LAMPORTS_PER_SOL);
  });

  it("initialize", async () => {
    const vaultConfig = getVaultConfigPda(owner.publicKey);
    const spendRecord = getSpendRecordPda(vaultConfig);
    const vault = getVaultPda(owner.publicKey);

    await program.methods
      .initialize(maxSpendLimit, timeWindow)
      .accounts({
        owner: owner.publicKey,
        vaultConfig,
        spendRecord,
        vault,
        systemProgram: SystemProgram.programId,
      })
      .signers([owner])
      .rpc(confirmOpts);

    const config = await program.account.vaultConfig.fetch(vaultConfig);
    expect(config.owner.toBase58()).to.equal(owner.publicKey.toBase58());
    expect(config.maxSpendLimit.toNumber()).to.equal(maxSpendLimit.toNumber());
    expect(config.timeWindow.toNumber()).to.equal(timeWindow.toNumber());
  });

  it("deposit", async () => {
    const vaultConfig = getVaultConfigPda(owner.publicKey);
    const vault = getVaultPda(owner.publicKey);
    const depositAmount = new BN(1 * LAMPORTS_PER_SOL);

    const balanceBefore = await connection.getBalance(vault);

    await program.methods
      .deposit(depositAmount)
      .accounts({
        depositor: owner.publicKey,
        vaultConfig,
        vault,
        systemProgram: SystemProgram.programId,
      })
      .signers([owner])
      .rpc(confirmOpts);

    const balanceAfter = await connection.getBalance(vault);
    expect(balanceAfter - balanceBefore).to.equal(depositAmount.toNumber());
  });

  it("withdraw", async () => {
    const vaultConfig = getVaultConfigPda(owner.publicKey);
    const spendRecord = getSpendRecordPda(vaultConfig);
    const vault = getVaultPda(owner.publicKey);
    const withdrawAmount = new BN(0.5 * LAMPORTS_PER_SOL);

    const ownerBefore = await connection.getBalance(owner.publicKey);

    await program.methods
      .withdraw(withdrawAmount)
      .accounts({
        owner: owner.publicKey,
        vaultConfig,
        spendRecord,
        vault,
        systemProgram: SystemProgram.programId,
      })
      .signers([owner])
      .rpc(confirmOpts);

    const record = await program.account.spendRecord.fetch(spendRecord);
    expect(record.amountSpent.toNumber()).to.equal(withdrawAmount.toNumber());

    const ownerAfter = await connection.getBalance(owner.publicKey);
    expect(ownerAfter).to.be.above(ownerBefore + withdrawAmount.toNumber() - 10_000);
  });
});
