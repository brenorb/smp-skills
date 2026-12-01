use simplex::simplicityhl::TemplateProgram;

#[test]
fn a() {
    let _ = TemplateProgram::new("", );
}

#[test]
fn b() {
    let t = TemplateProgram::new("fn main() {}").unwrap();
    let _ = t.instantiate(simplex::simplicityhl::Arguments::default(), false);
    let _ = t.witness_types();
}

#[test]
fn c() {
    let _ = simplex::program::Program::new("", simplex::simplicityhl::Arguments::default());
}

#[test]
fn d() {
    let _ = simplex::simplicityhl::elements::BlockHash::from_byte_array([0u8; 32]);
    let _ = simplex::simplicityhl::elements::BlockHash::all_zeros();
}
