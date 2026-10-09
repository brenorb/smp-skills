#[test]
fn source_compiles() {
    use simplex::simplicityhl::{TemplateProgram, UnstableFeatures};
    use simplex::simplicityhl::ast::ElementsJetHinter;
    TemplateProgram::new_with_unstable(
        include_str!("../src/artifacts/simf/contract.simf"),
        &UnstableFeatures::all(),
        Box::new(ElementsJetHinter),
    ).unwrap_or_else(|error| panic!("{error}"));
}
