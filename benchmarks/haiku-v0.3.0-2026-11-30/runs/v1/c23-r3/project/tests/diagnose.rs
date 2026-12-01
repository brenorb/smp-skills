// Compiler diagnostics with line numbers for every simf file (not an execution test).
#[test]
fn source_compiles() {
    use simplex::simplicityhl::{TemplateAst, UnstableFeatures, ast::ElementsJetHinter};
    use simplex::simplicityhl::resolution::DependencyMapBuilder;
    use simplex::simplicityhl::source::{CanonPath, CanonSourceFile};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("simf");
    let mut failures = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("simf") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let root = CanonPath::canonicalize(path.parent().unwrap()).unwrap();
        let deps = DependencyMapBuilder::new().build(root).unwrap_or_else(|_| panic!("dependency map"));
        let file = CanonSourceFile::new(CanonPath::canonicalize(&path).unwrap(), text.into());
        if let Err(errors) = TemplateAst::new_with_dep(
            file, &deps, &UnstableFeatures::all(), Box::new(ElementsJetHinter),
        ) {
            failures.push(format!("== {}\n{}", path.display(), errors.render_to_string()));
        }
    }
    if !failures.is_empty() {
        panic!("\n{}", failures.join("\n"));
    }
}
