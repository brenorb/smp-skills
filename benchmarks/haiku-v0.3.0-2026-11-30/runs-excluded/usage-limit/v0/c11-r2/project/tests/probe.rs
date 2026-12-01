// Temporary API probe for compiler diagnostics only; deleted after use.
#![allow(dead_code, unused)]
use simplex::program::ProgramTrait;
use simplex::simplicityhl::elements::pset::PartiallySignedTransaction;
use simplex::simplicityhl::{Arguments, TemplateProgram, WitnessValues};

fn probe(p: simplex::program::Program) {
    let pset = PartiallySignedTransaction::new_v2();
    let w = WitnessValues::default();
    let r = p.finalize(&pset, &w, 0, &simplex::provider::SimplicityNetwork::default());
    let _: () = r;
    let t = TemplateProgram::from_str("fn main() { assert!(true); }");
    let _: () = t;
    let a = p.get_arguments();
    let _: () = a;
    let ww = p.get_witness_types();
    let _: () = ww;
}
