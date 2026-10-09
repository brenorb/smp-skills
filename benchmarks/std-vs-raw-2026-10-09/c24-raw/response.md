**Incomplete:** I initialized `pq_hash_verifier` and prepared its offline build configuration and execution fixture, but did not implement or validate the verifier. The generated `p2pk` sample is still present and is not the requested policy.

The parameter list does not specify the WOTS chain and checksum rules, hash domain separation, tree construction, signature layout, or how stateful position and stateless recovery data are bound. Choosing these would define a different protocol. Without them, meaningful acceptance/rejection tests could give false confidence.

No build or test was run against the requested verifier. The interface, verification behavior, and both signature modes remain unimplemented.