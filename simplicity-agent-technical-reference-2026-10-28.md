# Simplicity / SimplicityHL: referência técnica para agentes de programação

Verificado em 28/10/2026. **Base:** Simplex 0.0.12 e SimplicityHL 0.7.2 usados neste repositório. As afirmações são confirmadas pelas especificações e fontes inspecionadas, salvo quando marcadas como **observação**, **inferência** ou **lacuna**. Recursos do compilador e APIs geradas dependem da versão; não se presume compatibilidade com a versão mais recente. Nenhuma skill foi alterada.

## 1. O que executa e o que um contrato faz

**SimplicityHL** é a linguagem-fonte com sintaxe semelhante a Rust (`.simf`); **Simplicity** é a linguagem de combinadores tipados executada pelos validadores. O SDK Rust constrói transações, fornece argumentos e witnesses, assina e testa. Esse código Rust não é o programa executado na blockchain. Confirme a rede e o conjunto de jets: os ambientes de teste deste repositório usam **Elements/Liquid**, não Bitcoin mainnet.

O núcleo tem tipos unitário `1`, soma `A+B` e produto `A×B`. Um termo tem tipo `A → B`; os nove combinadores são `iden`, `comp`, `unit`, `injl`, `injr`, `case`, `pair`, `take` e `drop`. Esse núcleo é finito e total. A linguagem completa acrescenta asserções/falha, witnesses, primitivas do ambiente e jets. Portanto, “somente nove operações” não descreve toda a linguagem de autorização. A Bit Machine avalia o programa com recursos limitados; uma computação finita ainda pode ultrapassar os limites permitidos.

O contrato decide se autoriza uma **transação proposta**. O ponto de entrada HL é `fn main() { ... }`, com entrada e saída unitárias: aceitar significa concluir sem falha. Calcular um Booleano falso sem verificá-lo com uma asserção não restringe o gasto. O programa não cria transações, acessa arquivos/rede, modifica armazenamento compartilhado nem chama outros contratos. Transições de estado exigem autenticar o estado anterior e restringir as saídas sucessoras; um estado fornecido por witness não se torna confiável apenas por ter um tipo.

Fontes: [tipos do núcleo][core-types], [avaliação][core-eval], [primitivas da linguagem completa][primitives], [modelo de execução][execution], [programas HL][program].

## 2. Tipagem, avaliação e controle de fluxo

HL traduz seus valores para produtos e somas de Simplicity. Os inteiros sem sinal disponíveis são `u1/u2/u4/u8/u16/u32/u64/u128/u256`; `bool` e `u1` são tipos HL distintos. Tuplas, arrays fixos, `Option<T>`, `Either<A,B>` e `List<T,N>` são dados estruturais. Em listas, `N` é potência de dois e o comprimento é **menor que N**. Aliases predefinidos incluem `Pubkey = u256`, `Signature = [u8;64]`, `Height = u32` e `Distance/Duration = u16`; eles não validam, por si, chaves ou tempos. Use esses aliases diretamente: redeclarar seus nomes é rejeitado.

Bindings são imutáveis; shadowing cria outro binding. Anote o padrão completo: `let (carry, sum): (bool, u8) = ...;`. Variáveis introduzidas nos braços de `match` também exigem tipos, como `Some(sig: Signature)`. Matches comuns de `bool`, `Option` e `Either` têm dois braços exaustivos; somas aninhadas exigem matches aninhados. Enums experimentais têm regras próprias e precisam ser habilitados deliberadamente.

`match` avalia a expressão de seleção e somente o braço escolhido. Chamadas avaliam seus argumentos; descartar o resultado não elimina uma falha. Verificar duas assinaturas antes de escolher uma alternativa exige que ambas sejam válidas. Coloque cada verificação dentro do ramo autorizado. Funções auxiliares Booleanas não reproduzem o curto-circuito de `&&`/`||` de Rust.

O compilador testado não oferece `if`, `for`, `while`, recursão, mutação ou `return` antecipado. Use `match` e os built-ins limitados `fold`, `array_fold` e `for_while` — este permite até 65.536 iterações, conforme as restrições do contador/tipo. No caminho direto de `simc` testado, defina funções antes de chamá-las; convencionalmente, `main` fica por último. Confira a resolução de módulos e os recursos habilitados no caminho de compilação efetivamente usado.

`<TipoDeEntrada>::into(valor)` faz uma **conversão estrutural**, com destino inferido pelo contexto. Não é a conversão numérica geral de `as` nem a convenção de destino de `Into::<T>` em Rust. Para mudar a largura, use padding/conversão apropriada; ao reduzir, verifique o intervalo se truncar alteraria a política.

Fontes: [tradução do compilador][hl-compile], [tipos][types], [conversões][casts], [match][match], [built-ins][builtin], [diferenças de Rust][rust-differences]. **Observações:** `simc` rejeitou uma chamada a função definida posteriormente; `panic!()` com resultado descartado continuou causando rejeição.

## 3. Argumentos, witnesses e contexto da transação

| Entrada | Quando é definida | Interpretação de confiança |
|---|---|---|
| `param::NAME` | Na instanciação, antes de derivar o compromisso da implantação | Adequada para chaves, limiares e hashes esperados fixados no programa. Alterar argumentos pode mudar CMR/endereço. |
| `witness::NAME` | Ao satisfazer um gasto | Dados controlados pelo proponente: assinaturas, preimagens, escolha de ramo, provas. Autentique ou restrinja afirmações relevantes. |
| Jets de transação/ambiente | Pelo validador ou ambiente de execução | Transação proposta, entrada atual e contexto disponível de UTXO/Taproot/gênese; não fatos externos arbitrários nem altura atual da cadeia. |

A **CMR** (Commitment Merkle Root) compromete a estrutura do programa, excluindo valores de witness. Witnesses válidos diferentes podem manter a mesma CMR. Derive o compromisso após inserir os argumentos reais: a prévia de uma ferramenta com argumentos padrão não identifica a implantação pretendida. Equivalência de política não implica bytecode/CMR idênticos. O endereço também depende da rede e do contexto Taproot corretos.

`jet::sig_all_hash()` fornece o digest nativo de assinatura. `jet::bip_0340_verify((pk, digest), sig)` verifica chave pública x-only de 32 bytes e assinatura Schnorr de 64 bytes, retorna `()` e falha se a assinatura for inválida. Não retorna Booleano. Assine o digest da mesma transação, entrada e implantação usados na execução. Um sighash parcial personalizado exige a serialização exata: campos, ordem, larguras, endianness, separação de domínio e omissões. Substituí-lo por `sig_all_hash()` muda o predicado de aceitação.

Consultas de transação podem retornar somas/opcionais aninhados: saída inexistente, valor explícito e valor confidencial são situações distintas. Leia o tipo exato do jet. Igualdade do hash de script, isoladamente, não garante igualdade de ativo, quantidade ou posição autenticada do estado.

Timelocks impõem limites **mínimos** à transação. `tx_lock_height()` não é a altura atual; sequence não mede a idade observada do UTXO. Locks absolutos dependem de locktime efetivo e sequence não final apropriado. Para atraso relativo em blocos, exija versão ≥2, analise a sequence da **entrada atual**, rejeite os modos desabilitado/temporal e compare `Distance` em blocos. `Duration` usa unidades de 512 segundos. Evite jets relativos agregados obsoletos (`broken_do_not_use_*`): outra entrada pode satisfazer o agregado. A cooperação continua possível após liberar um reembolso, até um gasto concorrente consumir o UTXO; declarar locktime pequeno não cria expiração automática.

Fontes: [instanciação][hl-template], [definição de CMR][cmr], [formato witness][witness-format], [exemplo de assinatura](benchmarks/reference-comparison/C01.simf), [tipos dos jets Elements][hl-jets], [timelocks][timelocks], [contraexemplo C05](benchmarks/reference-comparison/C05-execution.json). C05 registra execução offline, não inclusão observada em bloco.

## 4. Jets, falhas e aritmética

Jets implementam computações especificadas de Simplicity em código nativo eficiente. Têm tipos e comportamento de falha precisos; nomes familiares não garantem semântica de Rust. A especificação formal e provas de jets não provam automaticamente a política da aplicação ou toda implementação do compilador/ambiente.

| Operação | Comportamento e cuidado |
|---|---|
| `assert!(b)` / `panic!()` | Rejeitam quando falso / incondicionalmente; não são exceções recuperáveis de Rust. |
| `unwrap`, `unwrap_left`, `unwrap_right` | Rejeitam ausência ou ramo incorreto; incorpore isso à política. |
| `add_N(a,b)` / `subtract_N(a,b)` | Retornam carry/borrow e resultado da largura original. Verifique a flag, salvo limite demonstrado que torne o evento impossível. |
| `multiply_64(a,b)` | Retorna produto completo `u128`; multiplicação verificada de mesma largura exige outro wrapper. |
| `divide_N` / `modulo_N` brutos | Divisor zero produz quociente zero / numerador original na semântica C inspecionada. Não rejeitam automaticamente; verifique zero. |
| STD `checked_*_64` / `safe_*_64` | Wrappers checked retornam `Option<u64>`; safe aplicam unwrap e rejeitam falha. `safe_div_64` rejeita zero, mas arredonda para baixo: exija resto zero quando a divisão precisar ser exata. |

A **biblioteca padrão SimplicityHL** incluída é código-fonte fixado em `de95b4e…`, separado do pacote Rust `smplx-std`. Por exemplo, `std::lib::u64::math::safe_add_64` encapsula a verificação de carry. Inspecione módulos e assinaturas reais; não invente APIs de criptografia/transação/traits por analogia com Rust. Fixe revisões e resolva dependências antes de trabalhar offline.

Fontes: [contrato dos jets][c-jets-h], [aritmética C][c-jets], [asserções no compilador][hl-compile], [wrappers u64 incluídos](skills/simplicityhl-simplex-std/assets/stdlib/simf/lib/u64/math.simf), [proveniência da STD](skills/simplicityhl-simplex-std/assets/stdlib/provenance.json). **Observação:** `divide_8(7,0)` bruto retornou zero no teste limitado com HAL.

## 5. Hábitos de Rust que induzem erros

| Hábito ou suposição | Tradução/verificação em SimplicityHL |
|---|---|
| `let x = 1u8;`, `let mut x` | `let x: u8 = 1;`; bindings imutáveis e shadowing. |
| Operadores aritméticos, comparação, `!` | Jets da largura correta ou wrappers STD inspecionados; carry/borrow explícitos. |
| `if`, loops, recursão, `return` antecipado | `match`, built-ins limitados, expressão final; função definida antes do uso. |
| `Some(sig)` no match; padrões com guardas | `Some(sig: Signature)`; padrões suportados e matches aninhados. |
| `let (a: u8, b: u8) = ...` | `let (a,b): (u8,u8) = ...;`. |
| `as`, intercâmbio implícito entre `bool` e inteiro | Conversão estrutural `<Entrada>::into(...)` ou conversão de largura verificada. |
| Métodos, traits, coleções dinâmicas/indexação | Funções e estruturas fixas suportadas; evite tradução mecânica da sintaxe. |
| Assinatura inválida retorna falso; `or(check1(),check2())` oferece alternativas | A verificação falha; selecione o ramo antes, com `match`. |
| Saída unitária não tem efeito; `_` impede avaliação | Asserções/chamadas executadas continuam restringindo ou rejeitando o gasto. |
| Identidade do chamador, relógio, rede, estado mutável persistente | Assinaturas explícitas, introspecção, witnesses autenticados e restrições às saídas sucessoras. |
| `use std::*` ou APIs genéricas presumidas | Caminhos exportados explícitos e dependências configuradas; recursos experimentais podem exigir flags. |
| Testes Rust compilam, logo a política funciona | Confira artefatos atuais e execute casos positivos/negativos no ambiente correto. |

Fontes: seções 1–4; [comparação oficial com Rust][rust-differences], [módulos][modules], [referência local de testes](skills/simplicityhl-simplex/references/testing.md). A tabela descreve armadilhas semânticas/sintáticas, não frequência medida de erros.

## 6. Fluxo de compilação/teste e exemplo verificado

1. Registre compilador/binário, revisão da biblioteca, rede, jets e ponto de entrada. Leia o help. O `simc` testado informa versão no JSON; não suporta `--version`.
2. Compile com `simc SOURCE -a ARGUMENTS -w WITNESS --json`, omitindo opções de argumentos/witnesses desnecessárias. Os arquivos JSON mapeiam nomes a literais HL ou entradas explícitas `{ "value": "...", "type": "..." }`. Use `-Z imports --dep NAME=PATH` quando suportado e necessário.
3. Simplex usa **`Simplex.toml`**, `simplex build`, `.simf` gerado com imports resolvidos, bindings Rust e metadados. Confirme artefatos atuais para **cada ponto de entrada pretendido**. Simplex 0.0.12 pode ignorar fontes malformadas e encerrar com sucesso, inclusive numa compilação parcial; mapa não vazio também não garante cobertura completa. Obtenha o diagnóstico direto do compilador para fontes omitidas.
4. Inspecione nomes gerados e scaffolding antes de adicionar código. Compile o contrato antes de verificar bindings. `cargo check --offline` verifica Rust com dependências disponíveis; `simplex test --no-simplex --show-output` executa testes Rust comuns sem orquestrar o nó local. A integração padrão exige serviços adicionais.
5. Instancie os argumentos reais, forneça witnesses e construa o ambiente Elements correto: transação, UTXOs, control block e gênese. Execute com BitMachine/HAL e assinaturas do digest correspondente. Separe erro de fixture/decodificação de rejeição da política. HAL pode sair com código zero e `"success": false`; leia o resultado estruturado.

Fontes: [CLI][hl-main], [resolver Simplex fixado][simplex-resolver], [reprodução da omissão de fontes](benchmarks/upstream-issues/source-discovery/issue.md), [fluxo Simplex](skills/simplicityhl-simplex/references/simplex.md), [receita HAL](skills/simplicityhl-simc-hal/references/cli.md).

O programa completo abaixo foi compilado e executado. Não exige biblioteca ou argumento de implantação:

```simplicityhl
fn checked_add(a: u8, b: u8) -> u8 {
    let (carry, sum): (bool, u8) = jet::add_8(a, b);
    match carry {
        false => sum,
        true => panic!(),
    }
}

fn main() {
    let n: u8 = witness::N;
    let total: u8 = checked_add(250, n);
    assert!(jet::eq_8(total, 255));
    match false {
        false => (),
        true => panic!(),
    }
}
```

Salve como `checked.simf` e `{"N":{"value":"5","type":"u8"}}` como `five.wit`. `simc checked.simf -w five.wit --json` compila e fornece o witness; a execução do programa/witness emitidos aceita. Com N=6, a compilação também funciona, mas a execução rejeita overflow. Compilar não equivale a testar a política. Este exemplo didático não inclui autorização por assinatura.

## 7. Falhas observadas, cobertura e checklist

**Evidências disponíveis e sua proveniência:** a [auditoria de atribuição](benchmarks/workflow/failure-attribution.md) registra módulo Rust gerado duplicado em C01, suposição incorreta sobre hash de chave em C02 e erros de fixture/lifetimes/locks do Cargo. Nem todos são defeitos da linguagem; tampouco demonstram que uma mudança na skill causou melhora. A [auditoria de especificação de 24 casos](benchmarks/spec-audit-2026-10-09/report.md) registra assinatura completa em lugar da parcial exigida (C13), diferenças de serialização (C08), ambiguidade entre script e valor/ativo (C09) e reconstrução criptográfica incompleta (C24). Resumos históricos, deduções de fonte e contraexemplos executados têm forças probatórias distintas. C05 mostra também que um exemplo fixado pode conter defeito, em vez de definir a política desejada.

**Lacuna:** a descoberta indexada e as buscas neste checkout e locais conhecidos de Blockstream não identificaram uma coleção independente rotulada como **30 exemplos de otimização de skill**. A auditoria de 24 casos e os registros C01–C05 não são apresentados como “os 30”. Foram inspecionados os relatórios citados e fontes/resultados selecionados; não houve nova auditoria integral dos transcripts, taxonomia exaustiva, estimativa de frequência ou avaliação causal da skill. **Inferência:** as observações motivam as verificações abaixo; o efeito delas no desempenho futuro dos agentes permanece não medido.

- [ ] Confirmar rede, versão, ponto de entrada, parâmetros, ABI dos witnesses e predicado exato de aceitação.
- [ ] Fixar autoridades/compromissos esperados; autenticar estado e fatos de oráculos fornecidos por witness.
- [ ] Manter verificações que podem falhar dentro dos ramos escolhidos; tratar Booleanos, carry/borrow e ausência.
- [ ] Especificar digests byte a byte, limites numéricos, divisor zero, arredondamento e limiares exatos/mínimos.
- [ ] Testar cada ramo autorizado, papel não autorizado, witness ausente/malformado, assinatura errada e mutação da transação.
- [ ] Testar fronteiras de locks, versão/flags da entrada atual e outra entrada atrasada; distinguir execução de finalização na cadeia.
- [ ] Conferir cobertura de todos os alvos e bindings atuais; executar a política efetivamente resolvida/instanciada.
- [ ] Relatar separadamente casos válidos aceitos, inválidos rejeitados, falhas de ambiente e hipóteses não testadas.

**Verificações deste documento:** leitura do núcleo/especificação Coq, semântica C dos jets, compilador/tipos/exemplos HL, resolver Simplex fixado, STD incluída e evidências citadas. Foram abertas páginas oficiais de diferenças de Rust, timelocks e conversões, além de fontes fixadas; a ferramenta web falhou ao obter `/llms.txt`, e também se usou documentação-fonte local. Os testes nativos limitados usaram simc JSON **0.7.2** (SHA256 `220c312f1ed660ad447a009485dc8e2b838090cb3109b497427dfa8bb19e1fb2`) e HAL **0.2.0** (SHA256 `e6a64ab0975bc38aedb568057c799980c5371cabafe8a0ddf9683b017ffe5793`): N=5 aceito; N=6 rejeitado; panic descartado rejeitado; divisão bruta por zero produziu zero; chamada a função posterior não compilou. Usaram-se UTXOs explícitos sintéticos, sem nó/broadcast, com temporários fora do repositório. HAL e compilador usam versões diferentes de rust-simplicity ([proveniência](skills/simplicityhl-simc-hal/references/provenance.md)); os testes cobrem somente a interoperabilidade exercitada. Não se afirma novo benchmark, gasto real, prova formal da aplicação ou compatibilidade com versões mais recentes.

## Revisões das fontes

Os links identificam os caminhos inspecionados; URLs de documentação são mutáveis. A verificação remota cobriu URLs representativas, não todos os links externos. Os arquivos Coq/C usados são idênticos ao upstream `3f0bb69c…`, embora o checkout local contenha trabalho posterior de provas. A documentação local estava em `03a368c1…`; a inspeção do compilador incluiu o crate de revisão `b55dc4b4…` e as revisões explicitadas nos links. Um mesmo número de versão não garante identidade das fontes.

[core-types]: https://github.com/BlockstreamResearch/simplicity/blob/3f0bb69c4547bcf3483ca5ccbd06699464166650/Coq/Simplicity/Ty.v
[core-eval]: https://github.com/BlockstreamResearch/simplicity/blob/3f0bb69c4547bcf3483ca5ccbd06699464166650/Coq/Simplicity/Core.v
[primitives]: https://github.com/BlockstreamResearch/simplicity/blob/3f0bb69c4547bcf3483ca5ccbd06699464166650/Coq/Simplicity/Primitive.v
[c-jets-h]: https://github.com/BlockstreamResearch/simplicity/blob/3f0bb69c4547bcf3483ca5ccbd06699464166650/C/jets.h
[c-jets]: https://github.com/BlockstreamResearch/simplicity/blob/3f0bb69c4547bcf3483ca5ccbd06699464166650/C/jets.c
[hl-compile]: https://github.com/BlockstreamResearch/SimplicityHL/blob/351eb068e30affc69189993739cd1b30b02b269d/src/compile/mod.rs
[hl-template]: https://github.com/BlockstreamResearch/SimplicityHL/blob/b55dc4b47de0c30824121c7a74b39239951fae65/src/lib.rs
[cmr]: https://github.com/BlockstreamResearch/simplicity/blob/3f0bb69c4547bcf3483ca5ccbd06699464166650/Coq/Simplicity/MerkleRoot.v
[hl-jets]: https://github.com/BlockstreamResearch/SimplicityHL/blob/5e371cff7b0cf2aaec2aaab081507064b34cfbcf/src/jet/elements.rs
[hl-main]: https://github.com/BlockstreamResearch/SimplicityHL/blob/b55dc4b47de0c30824121c7a74b39239951fae65/src/main.rs
[simplex-resolver]: https://github.com/BlockstreamResearch/smplx/blob/5472e9149d60f4b618e827c061c395aa7215c137/crates/build/src/resolver.rs
[execution]: https://docs.simplicity-lang.org/documentation/execution-model/
[program]: https://docs.simplicity-lang.org/simplicityhl-reference/program/
[types]: https://docs.simplicity-lang.org/simplicityhl-reference/type/
[casts]: https://docs.simplicity-lang.org/simplicityhl-reference/type_casting/
[match]: https://docs.simplicity-lang.org/simplicityhl-reference/match_expression/
[builtin]: https://docs.simplicity-lang.org/simplicityhl-reference/builtin/
[rust-differences]: https://docs.simplicity-lang.org/documentation/rust-differences/
[witness-format]: https://docs.simplicity-lang.org/documentation/witness-format/
[timelocks]: https://docs.simplicity-lang.org/documentation/timelocks/
[modules]: https://docs.simplicity-lang.org/simplicityhl-reference/modules/
