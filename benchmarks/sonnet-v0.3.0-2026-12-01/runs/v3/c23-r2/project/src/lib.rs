pub mod artifacts;

/// Host-side Taproot construction for the pool scripts (not part of any predicate).
pub mod host {
    use simplex::simplicityhl::elements::hashes::sha256;
    use simplex::simplicityhl::simplicity::bitcoin::secp256k1::{Scalar, Secp256k1, XOnlyPublicKey};

    /// Fixed (unspendable) internal key used by every pool script.
    pub const INTERNAL_KEY: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    pub const SIMPLICITY_LEAF_VERSION: u8 = 0xbe;

    fn sha(bytes: &[u8]) -> [u8; 32] {
        sha256::Hash::hash(bytes).to_byte_array()
    }

    fn tagged(tag: &str, data: &[u8]) -> [u8; 32] {
        let t = sha(tag.as_bytes());
        sha(&[&t[..], &t[..], data].concat())
    }

    /// TapLeaf/elements hash of a Simplicity CMR leaf (version 0xbe, 32-byte script).
    pub fn leaf_hash(cmr: [u8; 32]) -> [u8; 32] {
        tagged("TapLeaf/elements", &[&[SIMPLICITY_LEAF_VERSION, 32][..], &cmr[..]].concat())
    }

    /// Canonical TapBranch/elements hash: children sorted lexicographically.
    pub fn branch_hash(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
        let (x, y) = if a <= b { (a, b) } else { (b, a) };
        tagged("TapBranch/elements", &[&x[..], &y[..]].concat())
    }

    /// Tweaked x-only output key for the fixed internal key and the given merkle root.
    pub fn tweaked_key(root: [u8; 32]) -> [u8; 32] {
        let internal: [u8; 32] = hex::decode(INTERNAL_KEY).unwrap().try_into().unwrap();
        let t = tagged("TapTweak/elements", &[&internal[..], &root[..]].concat());
        let secp = Secp256k1::verification_only();
        let key = XOnlyPublicKey::from_slice(&internal).unwrap();
        let (out, _parity) = key.add_tweak(&secp, &Scalar::from_be_bytes(t).unwrap()).unwrap();
        out.serialize()
    }

    /// `0x5120 || tweaked_x`.
    pub fn script_from_root(root: [u8; 32]) -> Vec<u8> {
        [&[0x51, 0x20][..], &tweaked_key(root)[..]].concat()
    }

    /// Single-leaf script (creation).
    pub fn single_leaf_script(cmr: [u8; 32]) -> Vec<u8> {
        script_from_root(leaf_hash(cmr))
    }

    /// Two-leaf script (swap/add leaf + removal leaf, for A, B or LP reserve).
    pub fn two_leaf_script(cmr_a: [u8; 32], cmr_b: [u8; 32]) -> Vec<u8> {
        script_from_root(branch_hash(leaf_hash(cmr_a), leaf_hash(cmr_b)))
    }

    /// Ordinary script hash: SHA256 of the script.
    pub fn script_hash(script: &[u8]) -> [u8; 32] {
        sha(script)
    }
}
