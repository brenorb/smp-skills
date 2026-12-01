// Not an execution test: reports line-numbered compiler diagnostics for simf/contract.simf
// (see simplex.md). Left in place as a compile-time source check.
#[test]
fn source_compiles() {
    use simplex::simplicityhl::{TemplateAst, UnstableFeatures, ast::ElementsJetHinter};
    use simplex::simplicityhl::resolution::DependencyMapBuilder;
    use simplex::simplicityhl::source::{CanonPath, CanonSourceFile};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("simf/contract.simf");
    let text = std::fs::read_to_string(&path).unwrap();
    let root = CanonPath::canonicalize(path.parent().unwrap()).unwrap();
    let deps = DependencyMapBuilder::new().build(root).unwrap_or_else(|_| panic!("dependency map"));
    let file = CanonSourceFile::new(CanonPath::canonicalize(&path).unwrap(), text.into());
    if let Err(errors) = TemplateAst::new_with_dep(
        file, &deps, &UnstableFeatures::all(), Box::new(ElementsJetHinter),
    ) {
        panic!("\n{}", errors.render_to_string());
    }
}
