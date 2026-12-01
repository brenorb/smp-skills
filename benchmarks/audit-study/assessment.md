# Upstream assessment, frozen before audit adaptations

Prepared 2026-10-07. This assessment precedes the new skill changes and evaluated audit runs. It is a hypothesis about useful adaptations, not a claim of measured improvement.

## Evidence and scope

Upstream: [pashov/skills](https://github.com/pashov/skills), commit `92b0ea6786e6c210bc9a839e4813d50876c1c550`, MIT. Inspected `x-ray/SKILL.md` (especially invariant synthesis and branch scoping), `solidity-auditor/SKILL.md`, its shared rules and invariant specialty, and `fizz/SKILL.md` (property generation, SHOULD-HOLD vs EXPLORATORY, validation and repros). The checkout is preparation-only, outside all evaluated workspaces. The upstream orchestration instructions are material under review; they are not invoked as skills.

The repository currently has a Simplex development skill with language, timelock, binding and execution guidance, plus a separate simc/HAL development skill. It lacks an audit-specific map of untrusted inputs, state transitions, property derivation, and evidence-calibrated findings. Existing development trials are unsuitable for the requested three-condition audit comparison: some use a different model or task, the desktop restrictions leave other tools available, and completion is sometimes confused with policy correctness. They will not enter the new comparison.

Both user-supplied anonymized indexes were inspected. The implementation index contains public links rather than local contract directories. Preparation reads pinned local C01–C05 references and installed SimplicityHL 0.7.2 examples, and downloads indexed options, prediction-market code and AMM specification. Exact retrieved bytes and SHA256s are recorded in `sources/manifest.json`. These downloads are evidence for benchmark design, not allegations about live contracts.

Concrete evidence:

- `../reference-comparison/results.json`: C05's old aggregate relative-lock jet accepts current sequence 0 with another input at 1000. This is a demonstrated unauthorized early-refund path under the intended current-UTXO policy. It is an execution counterexample, not a blockchain inclusion test.
- Indexed `options.simf`: `divmod_eq` checks both quotient and remainder; `exercise_path` binds burn quantity, collateral ratio, settlement ratio, settlement asset and successor script. Removing one relation can release collateral against insufficient settlement.
- Indexed `prediction_market.simf`: `safe_multiply` rejects the high limb, and oracle signatures commit to market identity and outcome. These identify realistic wide-arithmetic and message-domain obligations.
- C09's stated hot-refresh requirement concerns protected state. A script hash alone identifies spending conditions, not the amount or asset carried by the output. A benchmark can specify exact preservation plus a separate fee input; that stronger policy must be declared, not silently attributed to the original example.
- C04–C08 requirements referring to current height require an expressibility check. Transaction lower-bound locks cannot enforce a standalone upper expiry or prove current UTXO age during offline execution.

## Adaptation decisions

| Upstream idea | Decision | Simplicity adaptation and benchmark connection |
|---|---|---|
| x-ray roles, entry points and trust levels | Adapt, highest priority | Map each `Either`/enum witness branch, committed parameters, free witnesses, jets, signing keys and successor outputs. C01 witness-key substitution; C05 refund role; C08 oracle/owner separation. |
| x-ray guards versus intended/global invariants | Adapt | Separate an assertion already enforced from the intended policy. Trace every branch and successor UTXO that must preserve an asset, amount or script relation. C09 refresh, C19 settlement, C22 redemption. |
| x-ray temporal analysis | Adapt with different semantics | Analyze nLockTime, transaction version, current input sequence and flags; no `block.timestamp`, timers, or arbitrary scheduling callbacks. C05 cross-input borrowing and C08 report/lock consistency. |
| auditor invariant, arithmetic, access-control and assumption perspectives | Adapt as focused passes in one session | Check authority provenance, digest contents, integer widths/flags, asset identities, state commitments, acceptance and rejection. Use executable counterexamples rather than Solidity pattern names. |
| auditor proof requirement and lead/finding distinction | Adapt | A security finding needs a reachable unauthorized spend/value loss/freeze, attacker controls and concrete evidence. Keep specification errors, compiler rejection and unconfirmed concerns separate. Avoid scoring unsupported claims as discoveries. |
| fizz SHOULD-HOLD vs EXPLORATORY | Adapt | Derive tests from the supplied policy. Mark stronger guessed conservation/freshness guarantees as exploratory. This reduces false positives on deliberately permissive clean contracts. |
| fizz boundary testing and reproducible violations | Adapt | Generate transaction/witness vectors for zero, adjacent thresholds, sequence flags, wrong keys/assets, output mutation, quotient/remainder, overflow and successor state. C05, C08, C19, C22. Use the normal Simplex CLI. |
| fizz snapshots/round trips and state machines | Adapt selectively | Snapshots become pre-spend UTXOs and enforced successor commitments. Multi-step tests require actual UTXO linkage; independent witnesses are insufficient. C19–C23 merit future linked-transaction suites. |
| cross-contract patterns | Adapt selectively | Check sibling spend branches and companion input contracts; prove a shared transaction layout and asset identity. Do not invent synchronous cross-contract calls. |
| git risk weighting, extensive readiness reports and SVG architecture | Defer | Helpful for large repository intake, but not a demonstrated gap in these predicate audits. Adds context and time without a present measured target. |
| twelve-agent ensemble, memory ledger, repeated passes and update fetches | Skip in this experiment | Changes cost/model/session semantics and contaminates independent runs. The selected audit skill uses one Luna High session without memory or version network calls. |
| Foundry, Hardhat, Echidna, Medusa harnesses and Solidity enumeration | Skip implementation | Incompatible execution/tooling model. Preserve property design, not EVM-specific harnesses or coverage percentages. |
| reentrancy, delegatecall, proxy/storage layout, ERC20 hooks, unchecked external returns | Skip for standalone predicates | Simplicity evaluates a finite typed DAG over transaction context; there are no arbitrary runtime calls, writable account storage or reentrant callback stack. Off-chain Rust/application integrations are a distinct scope. |
| MEV, price manipulation and rounding | Conditional | Still relevant where transaction order, external price trust or AMM value relations matter. Requires explicit economic assumptions and actual loss evidence; no blanket 'MEV vulnerability' finding. |
| gas exhaustion/unbounded runtime loops | Skip EVM formulation | DAG execution is bounded. Compilation size, witness/program resource limits, jet semantics and host DoS require their own evidence and limits. |

## Vulnerability versus correctness

Unauthorized signatures, unbound oracle fields, early refunds, wrong-asset payment, covenant value leakage and arithmetic underpayment are security vulnerabilities when the specified adversary can exploit them. Rejecting a valid spend is a correctness/liveness error; it becomes security-relevant only with a concrete adversarial freeze or deprivation. An impossible strict expiry is a specification/design mismatch, not automatically an exploitable implementation flaw. Compiler rejection is a separate preparation outcome. A bad source-discovery success exit is a tooling issue: confirm actual metadata/source compilation without calling the predicate secure.

## Contract coverage and prioritization

C01–C03 cover signatures, pubkey hashes and exact threshold counting. C04–C07 cover branch authority and absolute/relative locks; C08 covers oracle message binding. C09 tests successor script/asset/value coupling. C10–C11 are cryptographic verifier challenges: no practical positive witness is known, so absence of an exploit is not evidence of liveness. C12–C18 require a digest-component matrix; intentionally omitted fields are not bugs. C19–C22 add burn/payment conservation, partial state, arithmetic and oracle identity. C23 adds AMM fees, reserve identities and LP supply across several UTXOs. C24 requires specialist cryptographic test vectors and resource analysis; generic Solidity advice is especially unsuitable.

Initial measured scope: C01, C05, C08, C09, a self-contained C19 exercise/settlement predicate, and a C22 redemption predicate. The latter two retain realistic coupled output/asset/arithmetic obligations, but are explicitly reduced modules, not audits of the entire upstream protocols. Each family has a clean control and two seeded variants. Mix the controls and mutants across tasks so agents cannot assume every source is faulty. A compiler-rejected negative control is kept outside the scored runtime suite. Full C21/C23/C24 audits and multi-transaction fuzzing remain future work.

Implement an audit reference inside the existing Simplex package, with progressive disclosure from SKILL.md. Freeze it before running the experiment. Test the combined adaptation against documentation-only and neither conditions; this measures the package as a whole, not the causal contribution of each upstream idea or improvement over the old Simplex skill.
