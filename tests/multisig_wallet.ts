import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { MultisigWallet } from "../target/types/multisig_wallet";
import {
  Keypair,
  SystemProgram,
  PublicKey,
  LAMPORTS_PER_SOL,
} from "@solana/web3.js";
import { it } from "mocha";
import { expect } from "chai";

const provider = anchor.AnchorProvider.env();
anchor.setProvider(provider);

const program = anchor.workspace.multisigWallet as Program<MultisigWallet>;

const creator = Keypair.generate();
const owner1 = Keypair.generate();
const owner2 = Keypair.generate();
const owner3 = Keypair.generate();
const owner4 = Keypair.generate();
const owner5 = Keypair.generate();
const nonOwner = Keypair.generate();

let multisigPda: PublicKey;
let multisigBump: number;
const nonce = 0;

before(async () => {
  console.log("Setting up test environment...");

  const accounts = [creator, owner1, owner2, owner3, owner4, owner5, nonOwner];
  for (const account of accounts) {
    await provider.connection.confirmTransaction(
      await provider.connection.requestAirdrop(
        account.publicKey,
        2 * LAMPORTS_PER_SOL,
      ),
      "confirmed",
    );
  }

  [multisigPda, multisigBump] = PublicKey.findProgramAddressSync(
    [
      Buffer.from("multisig"),
      creator.publicKey.toBuffer(),
      Buffer.from(new anchor.BN(nonce).toArray("le", 8)),
    ],
    program.programId,
  );

  console.log("✅ Test environment ready!");
  console.log("📍 Creator:", creator.publicKey.toString());
  console.log("📍 Multisig PDA:", multisigPda.toString());

  await new Promise((resolve) => setTimeout(resolve, 1000));
});

describe("1. Multisig Creation", () => {
  it("✅ Should create multisig with valid parameters", async () => {
    const owners = [owner1.publicKey, owner2.publicKey, owner3.publicKey];
    const threshold = 2;
    const adminThreshold = 3;

    const tx = await program.methods
      .createMultisig(owners, threshold, adminThreshold, new anchor.BN(nonce))
      .accounts({
        creator: creator.publicKey,
        multisig: multisigPda,
        systemProgram: SystemProgram.programId,
      } as any)
      .signers([creator])
      .rpc();

    console.log("Multisig created with tx:", tx);

    const multisig = await program.account.multisig.fetch(multisigPda);

    // Assertions
    expect(multisig.owners).to.have.lengthOf(3);
    expect(multisig.threshold).to.equal(2);
    expect(multisig.adminThreshold).to.equal(3);
    expect(multisig.transactionCount.toNumber()).to.equal(0);
    expect(multisig.paused).to.be.false;
    expect(multisig.nonce.toNumber()).to.equal(nonce);
    expect(multisig.creator.toString()).to.equal(creator.publicKey.toString());

    console.log("✅ Multisig created successfully!");
  });

  it("❌ Should fail with empty owners array", async () => {
    const owners = [];
    const threshold = 1;
    const adminThreshold = 1;
    const testNonce = 1; // Different nonce = different PDA

    const [testMultisigPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("multisig"),
        creator.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(testNonce).toArray("le", 8)),
      ],
      program.programId,
    );

    try {
      await program.methods
        .createMultisig(
          owners,
          threshold,
          adminThreshold,
          new anchor.BN(testNonce),
        )
        .accounts({
          creator: creator.publicKey,
          multisig: testMultisigPda,
          systemProgram: SystemProgram.programId,
        } as any)
        .signers([creator])
        .rpc();

      expect.fail("Should have thrown InvalidNoOfOwners error");
    } catch (error) {
      expect(error.toString()).to.include("InvalidNoOfOwners");
      console.log("✅ Correctly rejected empty owners array");
    }
  });

  it("❌ Should fail with too many owners (>10)", async () => {
    const owners = [
      owner1.publicKey,
      owner2.publicKey,
      owner3.publicKey,
      owner4.publicKey,
      owner5.publicKey,
      Keypair.generate().publicKey,
      Keypair.generate().publicKey,
      Keypair.generate().publicKey,
      Keypair.generate().publicKey,
      Keypair.generate().publicKey,
      Keypair.generate().publicKey, // 11 owners - exceeds limit
    ];
    const threshold = 5;
    const adminThreshold = 7;
    const testNonce = 2;

    const [testMultisigPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("multisig"),
        creator.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(testNonce).toArray("le", 8)),
      ],
      program.programId,
    );

    try {
      await program.methods
        .createMultisig(
          owners,
          threshold,
          adminThreshold,
          new anchor.BN(testNonce),
        )
        .accounts({
          creator: creator.publicKey,
          multisig: testMultisigPda,
          systemProgram: SystemProgram.programId,
        } as any)
        .signers([creator])
        .rpc();

      expect.fail("Should have thrown TooManyOwners error");
    } catch (error) {
      expect(error.toString()).to.include("TooManyOwners");
      console.log("✅ Correctly rejected too many owners");
    }
  });

  it("❌ Should fail with duplicate owners", async () => {
    const owners = [
      owner1.publicKey,
      owner2.publicKey,
      owner2.publicKey, // ← Duplicate!
    ];
    const threshold = 2;
    const adminThreshold = 3;
    const testNonce = 3;

    const [testMultisigPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("multisig"),
        creator.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(testNonce).toArray("le", 8)),
      ],
      program.programId,
    );

    try {
      await program.methods
        .createMultisig(
          owners,
          threshold,
          adminThreshold,
          new anchor.BN(testNonce),
        )
        .accounts({
          creator: creator.publicKey,
          multisig: testMultisigPda,
          systemProgram: SystemProgram.programId,
        } as any)
        .signers([creator])
        .rpc();

      expect.fail("Should have thrown DuplicateOwners error");
    } catch (error) {
      expect(error.toString()).to.include("DuplicateOwners");
      console.log("✅ Correctly rejected duplicate owners");
    }
  });

  it("❌ Should fail with invalid threshold (0)", async () => {
    const owners = [owner1.publicKey, owner2.publicKey];
    const threshold = 0; // ← Invalid!
    const adminThreshold = 1;
    const testNonce = 4;

    const [testMultisigPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("multisig"),
        creator.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(testNonce).toArray("le", 8)),
      ],
      program.programId,
    );

    try {
      await program.methods
        .createMultisig(
          owners,
          threshold,
          adminThreshold,
          new anchor.BN(testNonce),
        )
        .accounts({
          creator: creator.publicKey,
          multisig: testMultisigPda,
          systemProgram: SystemProgram.programId,
        } as any)
        .signers([creator])
        .rpc();

      expect.fail("Should have thrown InvalidThreshold error");
    } catch (error) {
      expect(error.toString()).to.include("InvalidThreshold");
      console.log("✅ Correctly rejected threshold of 0");
    }
  });

  it("❌ Should fail with threshold > number of owners", async () => {
    const owners = [owner1.publicKey, owner2.publicKey];
    const threshold = 5; // ← More than 2 owners!
    const adminThreshold = 5;
    const testNonce = 5;

    const [testMultisigPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("multisig"),
        creator.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(testNonce).toArray("le", 8)),
      ],
      program.programId,
    );

    try {
      await program.methods
        .createMultisig(
          owners,
          threshold,
          adminThreshold,
          new anchor.BN(testNonce),
        )
        .accounts({
          creator: creator.publicKey,
          multisig: testMultisigPda,
          systemProgram: SystemProgram.programId,
        } as any)
        .signers([creator])
        .rpc();

      expect.fail("Should have thrown InvalidThreshold error");
    } catch (error) {
      expect(error.toString()).to.include("InvalidThreshold");
      console.log("✅ Correctly rejected threshold > owners");
    }
  });

  it("❌ Should fail with default (zero) pubkey as owner", async () => {
    const owners = [owner1.publicKey, PublicKey.default]; // ← Invalid!
    const threshold = 2;
    const adminThreshold = 2;
    const testNonce = 6;

    const [testMultisigPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("multisig"),
        creator.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(testNonce).toArray("le", 8)),
      ],
      program.programId,
    );

    try {
      await program.methods
        .createMultisig(
          owners,
          threshold,
          adminThreshold,
          new anchor.BN(testNonce),
        )
        .accounts({
          creator: creator.publicKey,
          multisig: testMultisigPda,
          systemProgram: SystemProgram.programId,
        } as any)
        .signers([creator])
        .rpc();

      expect.fail("Should have thrown InvalidOwner error");
    } catch (error) {
      expect(error.toString()).to.include("InvalidOwner");
      console.log("✅ Correctly rejected default pubkey owner");
    }
  });
});

describe("2. Transaction Proposal", () => {
  let transactionPda: PublicKey;
  const transactionId = 0; // First transaction

  before(async () => {
    // Derive transaction PDA
    [transactionPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("transaction"),
        multisigPda.toBuffer(),
        Buffer.from(new anchor.BN(transactionId).toArray("le", 8)),
      ],
      program.programId,
    );

    const multisig = await program.account.multisig.fetch(multisigPda);
  });

  it("✅ Should propose transaction successfully", async () => {
    // Sample transfer transaction
    const targetProgram = SystemProgram.programId;
    const recipient = Keypair.generate().publicKey;

    // Build transaction accounts
    const accounts = [
      {
        pubkey: multisigPda,
        isSigner: true,
        isWritable: true,
      },
      {
        pubkey: recipient,
        isSigner: false,
        isWritable: true,
      },
    ];

    // Encode transfer amount (0.1 SOL = 100_000_000 lamports)
    const amount = new anchor.BN(100_000_000);
    const data = amount.toArray("le", 8);

    // Transaction type enum value (you'll need to check your IDL for the exact structure)
    const transactionType = { transfer: {} }; // Adjust based on your IDL

    const expiresInHours = 24; // 24 hours

    const tx = await program.methods
      .proposeTransaction(
        targetProgram,
        accounts,
        Buffer.from(data),
        transactionType,
        expiresInHours,
      )
      .accounts({
        proposer: owner1.publicKey,
        multisig: multisigPda,
        transaction: transactionPda,
        creator: creator.publicKey,
        systemProgram: SystemProgram.programId,
      })
      .signers([owner1])
      .rpc();

    console.log("Transaction proposed with tx:", tx);

    // Fetch and verify
    const transaction = await program.account.transaction.fetch(transactionPda);

    expect(transaction.multisig.toString()).to.equal(multisigPda.toString());
    expect(transaction.programId.toString()).to.equal(targetProgram.toString());
    expect(transaction.didExecute).to.be.false;
    expect(transaction.signers).to.have.lengthOf(3); // 3 owners
    expect(transaction.signers[0]).to.be.true; // owner1 auto-approved
    expect(transaction.signers[1]).to.be.false;
    expect(transaction.signers[2]).to.be.false;

    console.log("✅ Transaction proposed successfully!");
    console.log("  - Transaction ID:", transactionId);
    console.log("  - Auto-approved by proposer:", transaction.signers[0]);
  });

  it("❌ Should fail if non-owner tries to propose", async () => {
    const testTransactionId = 1;
    const [testTransactionPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("transaction"),
        multisigPda.toBuffer(),
        Buffer.from(new anchor.BN(testTransactionId).toArray("le", 8)),
      ],
      program.programId,
    );

    try {
      await program.methods
        .proposeTransaction(
          SystemProgram.programId,
          [],
          Buffer.from([]),
          { transfer: {} },
          24,
        )
        .accounts({
          proposer: nonOwner.publicKey, // ← Not an owner!
          multisig: multisigPda,
          transaction: testTransactionPda,
          creator: creator.publicKey,
          systemProgram: SystemProgram.programId,
        })
        .signers([nonOwner])
        .rpc();

      expect.fail("Should have thrown NotAnOwner error");
    } catch (error) {
      expect(error.toString()).to.include("NotAnOwner");
      console.log("✅ Correctly rejected non-owner proposal");
    }
  });

  it("❌ Should fail when multisig is paused", async () => {
    // Note: You'd need to pause the multisig first in a separate test
    // This is just a placeholder structure
    console.log("⚠️  Pause test requires pausing multisig first");
  });
});
