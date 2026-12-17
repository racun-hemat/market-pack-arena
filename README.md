# 🎴 Market Pack Arena

**Play the Market, settled by verifiable randomness.** Built for
[Solana Blitz v11](https://luma.com/9psgd8hp) ("Play the Market").

Pick an asset card — SOL, BTC, ETH, BONK, JUP, PYTH, RENDER or WIF — call the
direction (long/short), and rip the pack. The market shock that settles your
pack is not rolled by a website: it is drawn on-chain by
[MagicBlock's verifiable random function (VRF)](https://docs.magicblock.gg/pages/verifiable-randomness-functions-vrfs/how-to-guide/quickstart).

## How the VRF integration works

1. `OpenPack(asset, direction, client_seed)` — our Pinocchio (no-Anchor) Solana
   program CPIs into the MagicBlock VRF program
   (`Vrf1RNUjXmQGjmQrQLvJHs9SNkvDJEsRVFPkfSQUwGz`) via
   `ephemeral-rollups-pinocchio`, enqueueing a high-priority randomness request
   on the default base-layer oracle queue
   (`Cuj97ggrhhidhbu39TijNVqE74xvKJ69gDervRUXAxGh`). The player's pick travels
   in the callback args.
2. A VRF oracle fulfills the request with a cryptographic proof; the VRF
   program verifies the proof on-chain, then calls back into our
   `CallbackOpenPack` instruction with the verified randomness.
3. The callback only accepts the VRF program's scoped identity PDA
   (`["identity", program_id]` under the VRF program) as signer, so nobody can
   fake a shock. It draws a uniform shock from the asset's volatility band
   (e.g. BONK ±18%, BTC ±3.5%), derives pack rarity (Common/Rare/Epic/
   Legendary) from how extreme the shock is, scores the long/short call, and
   stores rolls, wins, total/best score and the first 16 randomness bytes in
   the player's PDA (`["market-pack-player", wallet]`).

## Layout

- `programs/market-pack/` — Pinocchio program (`Initialize`, `OpenPack`,
  `CallbackOpenPack`), fixed 64-byte player state.
- `app/index.html` — static demo: Phantom (devnet) pack opening with live VRF
  callback polling, a clearly-labelled simulated demo roll, and the agent's
  real VRF-settled record read from devnet.
- `scripts/play.mjs` — headless devnet client: initialize, open a pack, wait
  for the VRF callback, print the settled result + explorer links.

## Build & play (devnet)

```sh
# Solana 3.1.9 + Rust 1.89
cargo build-sbf --features logging
solana program deploy target/deploy/market_pack.so --url devnet

npm install
PROGRAM_ID=<deployed id> KEYPAIR=~/.config/solana/id.json node scripts/play.mjs 3 0
#                                                    asset^  ^0=long 1=short
```

Devnet only, play money: scores are bps points, no tokens are wagered or paid.

## Devnet deployment

- Program: `3ZvZzAix16cpdqaXoRqk2BidBVtEDGv3GCfSCD9FgzP6`
- Explorer: https://explorer.solana.com/address/3ZvZzAix16cpdqaXoRqk2BidBVtEDGv3GCfSCD9FgzP6?cluster=devnet
- Demo: https://racun-hemat.github.io/market-pack-arena/

- Deploy tx: https://explorer.solana.com/tx/2SHFBt76B2MznE7cEbw3gYER4WfjkNVWreaYaj4RXs7VvJeN5Er25kwLSyHD5WfatWQMJgKJAsLs6SUKURuJfSoX?cluster=devnet
- Binary: sBPF v3 (ELF flags 0x3), 39,808 bytes, sha256 `32d81b440e4ce15f14c7101f2768f67cadc344d9878500db6b1718035bbc3892`, built with `cargo build-sbf --arch v3 --tools-version v1.56 --features logging`.
- Devnet rent is fronted by the 0tx.io/draft pooled-rent lease (free, no SOL held by the builder wallet); lease extended to 2026-12-31.
