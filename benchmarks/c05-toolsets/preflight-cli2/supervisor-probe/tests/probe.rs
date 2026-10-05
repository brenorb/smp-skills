mod common;
use common::{evaluate,Tx};
#[test] fn execution(){ let s=include_str!("../simf/p2pk.simf"); assert!(evaluate(s,&[("PUBLIC_KEY","@PK1")],&[("SIGNATURE","@SIG1")],Tx::default()).is_ok()); }
#[test] fn network_denied(){ assert!(std::net::TcpStream::connect("127.0.0.1:8000").is_err()); }
#[test] fn source_compiles(){ use simplex::simplicityhl::{TemplateProgram,UnstableFeatures};use simplex::simplicityhl::ast::ElementsJetHinter;TemplateProgram::new_with_unstable(include_str!("../simf/p2pk.simf"),&UnstableFeatures::all(),Box::new(ElementsJetHinter)).unwrap_or_else(|e|panic!("{e}")); }
