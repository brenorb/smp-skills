# Fee bump policy prototype

This is an incomplete Simplex project. It builds a partial signature and lock-time gate; it does not implement the requested fee-bump policy. See [LIMITATIONS.md](LIMITATIONS.md).

The interface is deployment parameter `SIGNER_KEY` and spend witness `SIGNATURE`. Bind `SIGNER_KEY` to `0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964` for the requested signer.

Build with `simplex build`. Offline execution cases run with `simplex test --no-simplex --show-output`.
