// Temporary API probe: deliberately mis-typed calls to read the real signatures.
use simplex::simplicityhl::TemplateProgram;

#[test]
fn probe() {
    let _a = TemplateProgram::from_str("fn main() {}");
    let _b = TemplateProgram::parse("fn main() {}");
    let _c = "fn main() {}".parse::<TemplateProgram>();
    let _d = TemplateProgram::new("fn main() {}", &simplex::simplicityhl::UnstableFeatures::all());
    let _e = TemplateProgram::new("fn main() {}");
    let _f = simplex::simplicityhl::WitnessValues::from(std::collections::HashMap::<String, String>::new());
}
