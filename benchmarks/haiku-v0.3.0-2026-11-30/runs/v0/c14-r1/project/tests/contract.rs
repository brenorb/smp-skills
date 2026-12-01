// Compile/instantiation check for the custom-signature gate.
// Execution (acceptance/rejection) tests are NOT present: the Simplex 0.3.0
// public API available offline did not expose a way to satisfy and run the
// program without a node; see the report.
use simplex_contract::artifacts::contract::{derived_contract::ContractArguments, ContractProgram};

// Fixed key A (x-only), as bytes.
const KEY_A: [u8; 32] = [
    0x79, 0xbe, 0x66, 0x7e, 0xf9, 0xdc, 0xbb, 0xac, 0x55, 0xa0, 0x62, 0x95, 0xce, 0x87, 0x0b, 0x07,
    0x02, 0x9b, 0xfc, 0xdb, 0x2d, 0xce, 0x28, 0xd9, 0x59, 0xf2, 0x81, 0x5b, 0x16, 0xf8, 0x17, 0x98,
];

#[test]
fn contract_program_instantiates_with_key_a() {
    let args = ContractArguments { public_key: KEY_A };
    let program = ContractProgram::new(args);
    let cmr = program.get_cmr();
    assert_ne!(cmr, [0u8; 32]);
}
