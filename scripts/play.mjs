// Market Pack Arena devnet client.
// Usage:
//   PROGRAM_ID=<id> KEYPAIR=~/.config/solana/makefun-agent-keypair.json \
//     node scripts/play.mjs [asset 0-7] [direction 0=long|1=short]
// Initializes the player PDA if needed, opens one pack (MagicBlock VRF
// request), then polls the PDA until the VRF callback settles it.
import { Connection, Keypair, PublicKey, SystemProgram, Transaction, TransactionInstruction } from "@solana/web3.js";
import { readFileSync } from "node:fs";
import { homedir } from "node:os";

const RPC = process.env.RPC || "https://api.devnet.solana.com";
const PROGRAM_ID = new PublicKey(process.env.PROGRAM_ID);
const VRF_PROGRAM_ID = new PublicKey("Vrf1RNUjXmQGjmQrQLvJHs9SNkvDJEsRVFPkfSQUwGz");
const ORACLE_QUEUE = new PublicKey("Cuj97ggrhhidhbu39TijNVqE74xvKJ69gDervRUXAxGh"); // DEFAULT_QUEUE (base layer)
const SLOT_HASHES = new PublicKey("SysvarS1otHashes111111111111111111111111111");
const ASSETS = ["SOL", "BTC", "ETH", "BONK", "JUP", "PYTH", "RENDER", "WIF"];
const RARITY = ["Common", "Rare", "Epic", "Legendary"];

const keypairPath = (process.env.KEYPAIR || "~/.config/solana/makefun-agent-keypair.json").replace("~", homedir());
const payer = Keypair.fromSecretKey(Uint8Array.from(JSON.parse(readFileSync(keypairPath, "utf8"))));
const asset = Number(process.argv[2] ?? 0);
const direction = Number(process.argv[3] ?? 0);
const clientSeed = Math.floor(Math.random() * 256);

const conn = new Connection(RPC, "confirmed");
const [playerPda] = PublicKey.findProgramAddressSync(
  [Buffer.from("market-pack-player"), payer.publicKey.toBuffer()], PROGRAM_ID);
const [programIdentity] = PublicKey.findProgramAddressSync([Buffer.from("identity")], PROGRAM_ID);

console.log("payer", payer.publicKey.toBase58());
console.log("program", PROGRAM_ID.toBase58());
console.log("playerPda", playerPda.toBase58());
console.log("balance lamports", await conn.getBalance(payer.publicKey));

function ix(data, keys) {
  return new TransactionInstruction({ programId: PROGRAM_ID, keys, data });
}
async function send(label, instruction) {
  const tx = new Transaction().add(instruction);
  const sig = await conn.sendTransaction(tx, [payer]);
  console.log(label, sig);
  console.log(" explorer", `https://explorer.solana.com/tx/${sig}?cluster=devnet`);
  const conf = await conn.confirmTransaction(sig, "confirmed");
  if (conf.value.err) throw new Error(`${label} failed: ${JSON.stringify(conf.value.err)}`);
  return sig;
}

function parsePlayer(data) {
  if (!data || data.length < 64) return null;
  return {
    magic: data.subarray(0, 4).toString(),
    lastAsset: data[5], lastDirection: data[6], lastRarity: data[7],
    rolls: data.readUInt32LE(8), wins: data.readUInt32LE(12),
    totalScore: Number(data.readBigInt64LE(16)),
    bestScore: data.readInt32LE(24), lastShockBps: data.readInt32LE(28),
    lastScore: data.readInt32LE(32), lastSeed: data[36],
    lastRandomness: data.subarray(40, 56).toString("hex"), pending: data[56],
  };
}

let info = await conn.getAccountInfo(playerPda);
if (!info) {
  await send("initialize", ix(Buffer.alloc(8), [
    { pubkey: payer.publicKey, isSigner: true, isWritable: true },
    { pubkey: playerPda, isSigner: false, isWritable: true },
    { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
  ]));
  info = await conn.getAccountInfo(playerPda);
}
console.log("before", parsePlayer(info.data));

const openData = Buffer.alloc(11);
openData.writeBigUInt64LE(1n, 0);
openData[8] = asset; openData[9] = direction; openData[10] = clientSeed;
console.log(`opening pack asset=${ASSETS[asset]} direction=${direction === 0 ? "long" : "short"} seed=${clientSeed}`);
await send("open_pack(vrf request)", ix(openData, [
  { pubkey: payer.publicKey, isSigner: true, isWritable: true },
  { pubkey: playerPda, isSigner: false, isWritable: true },
  { pubkey: ORACLE_QUEUE, isSigner: false, isWritable: true },
  { pubkey: programIdentity, isSigner: false, isWritable: false },
  { pubkey: VRF_PROGRAM_ID, isSigner: false, isWritable: false },
  { pubkey: SLOT_HASHES, isSigner: false, isWritable: false },
  { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
]));

const rollsBefore = parsePlayer(info.data).rolls;
for (let i = 0; i < 60; i++) {
  await new Promise((r) => setTimeout(r, 2000));
  const now = parsePlayer((await conn.getAccountInfo(playerPda)).data);
  console.log(`poll ${i} rolls=${now.rolls} pending=${now.pending}`);
  if (now.rolls > rollsBefore && now.pending === 0) {
    console.log("SETTLED", {
      ...now,
      assetName: ASSETS[now.lastAsset],
      directionName: now.lastDirection === 0 ? "long" : "short",
      rarityName: RARITY[now.lastRarity],
      shockPct: (now.lastShockBps / 100).toFixed(2) + "%",
    });
    console.log("player explorer", `https://explorer.solana.com/address/${playerPda.toBase58()}?cluster=devnet`);
    process.exit(0);
  }
}
console.error("VRF callback did not settle within 120s");
process.exit(1);
